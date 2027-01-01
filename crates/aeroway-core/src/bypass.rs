use crate::error::{AerowayError, Result};
use crate::hidden_command::hidden_command;
use crate::paths::AerowayPaths;
use crate::strategies::{expand_args, LaunchContext, Strategy};
use crate::windivert;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::process::{Child, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Режим запуска winws2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LaunchMode {
    Process,
    Service,
}

/// Одна строка живого лога winws2.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WinwsLogLine {
    pub ts_ms: u64,
    pub stream: String,
    pub text: String,
}

const LOG_LIMIT: usize = 200;
/// Пауза стабилизации обычного запуска winws2.
const START_SETTLE: Duration = Duration::from_millis(400);
/// Пауза стабилизации запуска winws2 внутри теста стратегий.
pub const TEST_SETTLE: Duration = Duration::from_millis(350);

/// Текущее состояние обхода.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BypassStatus {
    pub running: bool,
    pub strategy_id: Option<String>,
    pub strategy_name: Option<String>,
    pub mode: LaunchMode,
    pub pid: Option<u32>,
    pub uptime_secs: Option<u64>,
}

struct Inner {
    child: Option<Child>,
    strategy_id: Option<String>,
    strategy_name: Option<String>,
    mode: LaunchMode,
    started_at: Option<Instant>,
}

/// Управляет процессом или службой winws2.
#[derive(Clone)]
pub struct BypassController {
    inner: Arc<Mutex<Inner>>,
    logs: Arc<Mutex<VecDeque<WinwsLogLine>>>,
}

impl Default for BypassController {
    fn default() -> Self {
        Self::new()
    }
}

impl BypassController {
    pub fn new() -> Self {
        Self {
            logs: Arc::new(Mutex::new(VecDeque::new())),
            inner: Arc::new(Mutex::new(Inner {
                child: None,
                strategy_id: None,
                strategy_name: None,
                mode: LaunchMode::Process,
                started_at: None,
            })),
        }
    }

    pub fn logs(&self) -> Vec<WinwsLogLine> {
        self.logs.lock().iter().cloned().collect()
    }

    pub fn clear_logs(&self) {
        self.logs.lock().clear();
    }

    pub fn status(&self) -> BypassStatus {
        let mut inner = self.inner.lock();
        if let Some(child) = inner.child.as_mut() {
            match child.try_wait() {
                Ok(Some(_)) => {
                    inner.child = None;
                    inner.strategy_id = None;
                    inner.strategy_name = None;
                    inner.started_at = None;
                }
                Ok(None) => {}
                Err(_) => {}
            }
        }
        let running = inner.child.is_some() || service_is_running() || inner.started_at.is_some();
        BypassStatus {
            running,
            strategy_id: inner.strategy_id.clone(),
            strategy_name: inner.strategy_name.clone(),
            mode: inner.mode,
            pid: inner.child.as_ref().map(|c| c.id()),
            uptime_secs: if running {
                inner.started_at.map(|started| started.elapsed().as_secs())
            } else {
                None
            },
        }
    }

    pub fn start(
        &self,
        paths: &AerowayPaths,
        strategy: &Strategy,
        ctx: &LaunchContext,
        mode: LaunchMode,
    ) -> Result<BypassStatus> {
        self.stop()?;
        self.launch(paths, strategy, ctx, mode, START_SETTLE)
    }

    /// Запускает winws2 для теста: между стратегиями останавливает только процесс.
    pub fn start_for_test(
        &self,
        paths: &AerowayPaths,
        strategy: &Strategy,
        ctx: &LaunchContext,
    ) -> Result<BypassStatus> {
        self.stop_process_only()?;
        self.launch(paths, strategy, ctx, LaunchMode::Process, TEST_SETTLE)
    }

    fn launch(
        &self,
        paths: &AerowayPaths,
        strategy: &Strategy,
        ctx: &LaunchContext,
        mode: LaunchMode,
        settle: Duration,
    ) -> Result<BypassStatus> {
        let exe = paths.winws2();
        if cfg!(windows) && !exe.exists() {
            return Err(AerowayError::MissingFile(exe.display().to_string()));
        }
        let args = expand_args(strategy, ctx);
        match mode {
            LaunchMode::Process => self.start_process(paths, strategy, &exe, &args, settle)?,
            LaunchMode::Service => self.start_service(paths, strategy, &exe, &args)?,
        }
        Ok(self.status())
    }

    fn start_process(
        &self,
        paths: &AerowayPaths,
        strategy: &Strategy,
        exe: &std::path::Path,
        args: &[String],
        settle: Duration,
    ) -> Result<()> {
        let mut cmd = hidden_command(exe);
        cmd.args(args)
            .current_dir(&paths.bin_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if !cfg!(windows) {
            // На Linux winws2 нет: имитируем успешный запуск для UI-проверки.
            let mut inner = self.inner.lock();
            inner.strategy_id = Some(strategy.id.clone());
            inner.strategy_name = Some(strategy.name.clone());
            inner.mode = LaunchMode::Process;
            inner.started_at = Some(Instant::now());
            return Ok(());
        }
        let mut child = cmd.spawn().map_err(|e| {
            AerowayError::msg(format!("не удалось запустить winws2: {e}"))
        })?;
        if let Some(stdout) = child.stdout.take() {
            spawn_log_reader(stdout, self.logs.clone(), "stdout");
        }
        if let Some(stderr) = child.stderr.take() {
            spawn_log_reader(stderr, self.logs.clone(), "stderr");
        }
        thread::sleep(settle);
        if matches!(child.try_wait(), Ok(Some(_))) {
            thread::sleep(Duration::from_millis(80));
        }
        if let Err(err) = ensure_spawned_process_alive(&mut child, &self.logs()) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(err);
        }
        let mut inner = self.inner.lock();
        inner.child = Some(child);
        inner.strategy_id = Some(strategy.id.clone());
        inner.strategy_name = Some(strategy.name.clone());
        inner.mode = LaunchMode::Process;
        inner.started_at = Some(Instant::now());
        Ok(())
    }

    fn start_service(
        &self,
        paths: &AerowayPaths,
        strategy: &Strategy,
        exe: &std::path::Path,
        args: &[String],
    ) -> Result<()> {
        let _ = hidden_command("sc").args(["stop", "zapret"]).status();
        let _ = hidden_command("sc").args(["delete", "zapret"]).status();
        thread::sleep(Duration::from_millis(300));
        let mut bin_path = format!("\"{}\" --chdir=\"{}\"", exe.display(), paths.bin_dir.display());
        for arg in args {
            if arg.contains(' ') {
                bin_path.push_str(&format!(" \"{arg}\""));
            } else {
                bin_path.push(' ');
                bin_path.push_str(arg);
            }
        }
        let create = hidden_command("sc")
            .args([
                "create",
                "zapret",
                "binPath=",
                &bin_path,
                "start=",
                "auto",
                "DisplayName=",
                "Aeroway zapret",
            ])
            .status();
        if !cfg!(windows) {
            let mut inner = self.inner.lock();
            inner.strategy_id = Some(strategy.id.clone());
            inner.strategy_name = Some(strategy.name.clone());
            inner.mode = LaunchMode::Service;
            inner.started_at = Some(Instant::now());
            return Ok(());
        }
        if !create.map(|s| s.success()).unwrap_or(false) {
            return Err(AerowayError::msg("не удалось создать службу zapret"));
        }
        let start = hidden_command("sc").args(["start", "zapret"]).status()?;
        if !start.success() {
            return Err(AerowayError::msg("не удалось запустить службу zapret"));
        }
        let mut inner = self.inner.lock();
        inner.strategy_id = Some(strategy.id.clone());
        inner.strategy_name = Some(strategy.name.clone());
        inner.mode = LaunchMode::Service;
        inner.started_at = Some(Instant::now());
        Ok(())
    }

    /// Останавливает winws2 и выгружает WinDivert, WinDivert14 и Monkey.
    pub fn stop(&self) -> Result<()> {
        self.stop_inner(true)
    }

    /// Останавливает только процесс winws2, не выгружая драйвер WinDivert.
    pub fn stop_process_only(&self) -> Result<()> {
        self.stop_inner(false)
    }

    fn stop_inner(&self, unload_windivert: bool) -> Result<()> {
        let mut inner = self.inner.lock();
        if let Some(mut child) = inner.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        drop(inner);
        kill_winws2();
        let _ = hidden_command("sc").args(["stop", "zapret"]).status();
        if unload_windivert {
            windivert::stop_driver_services();
        }
        let mut inner = self.inner.lock();
        inner.strategy_id = None;
        inner.strategy_name = None;
        inner.started_at = None;
        Ok(())
    }
}

/// Проверяет, что только что запущенный процесс ещё жив.
///
/// Если процесс уже завершился, возвращает русскую ошибку с кодом выхода
/// или последними строками журнала.
pub fn ensure_spawned_process_alive(child: &mut Child, logs: &[WinwsLogLine]) -> Result<()> {
    match child.try_wait() {
        Ok(None) => Ok(()),
        Ok(Some(status)) => Err(AerowayError::msg(immediate_exit_message(
            status.code(),
            logs,
        ))),
        Err(err) => Err(AerowayError::msg(format!(
            "winws2.exe завершился сразу после запуска: не удалось проверить процесс ({err})"
        ))),
    }
}

/// Собирает текст ошибки немедленного выхода winws2.
pub fn immediate_exit_message(code: Option<i32>, logs: &[WinwsLogLine]) -> String {
    let recent: Vec<String> = logs
        .iter()
        .rev()
        .map(|line| line.text.trim())
        .filter(|text| !text.is_empty())
        .take(4)
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let detail = if recent.is_empty() {
        match code {
            Some(code) => format!("код выхода {code}"),
            None => "процесс завершился без кода выхода".into(),
        }
    } else {
        recent.join("; ")
    };
    format!("winws2.exe завершился сразу после запуска: {detail}")
}

fn kill_winws2() {
    #[cfg(windows)]
    {
        for image in ["winws2.exe", "winws.exe"] {
            let _ = hidden_command("taskkill")
                .args(["/F", "/IM", image, "/T"])
                .status();
        }
    }
}

fn spawn_log_reader<R: std::io::Read + Send + 'static>(
    stream: R,
    logs: Arc<Mutex<VecDeque<WinwsLogLine>>>,
    name: &'static str,
) {
    thread::spawn(move || {
        let reader = BufReader::new(stream);
        for line in reader.lines().map_while(|line| line.ok()) {
            let ts_ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|value| value.as_millis() as u64)
                .unwrap_or(0);
            let mut buf = logs.lock();
            if buf.len() >= LOG_LIMIT {
                buf.pop_front();
            }
            buf.push_back(WinwsLogLine {
                ts_ms,
                stream: name.into(),
                text: line,
            });
        }
    });
}

fn service_is_running() -> bool {
    #[cfg(windows)]
    {
        windows_service_is_running("zapret")
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
fn windows_service_is_running(name: &str) -> bool {
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_MANAGER_CONNECT,
        SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_STATUS,
    };

    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return false;
        }
        let service = OpenServiceW(scm, wide.as_ptr(), SERVICE_QUERY_STATUS);
        if service.is_null() {
            CloseServiceHandle(scm);
            return false;
        }
        let mut status = SERVICE_STATUS {
            dwServiceType: 0,
            dwCurrentState: 0,
            dwControlsAccepted: 0,
            dwWin32ExitCode: 0,
            dwServiceSpecificExitCode: 0,
            dwCheckPoint: 0,
            dwWaitHint: 0,
        };
        let ok = QueryServiceStatus(service, &mut status);
        CloseServiceHandle(service);
        CloseServiceHandle(scm);
        ok != 0 && status.dwCurrentState == SERVICE_RUNNING
    }
}
