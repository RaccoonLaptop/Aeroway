use crate::error::{AerowayError, Result};
use crate::paths::AerowayPaths;
use crate::strategies::{expand_args, LaunchContext, Strategy};
use crate::windivert;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// Режим запуска winws2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LaunchMode {
    Process,
    Service,
}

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
}

impl Default for BypassController {
    fn default() -> Self {
        Self::new()
    }
}

impl BypassController {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                child: None,
                strategy_id: None,
                strategy_name: None,
                mode: LaunchMode::Process,
                started_at: None,
            })),
        }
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
        let service_running = service_is_running();
        let running = inner.child.is_some() || service_running || inner.started_at.is_some();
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
        let exe = paths.winws2();
        if cfg!(windows) && !exe.exists() {
            return Err(AerowayError::MissingFile(exe.display().to_string()));
        }
        let args = expand_args(strategy, ctx);
        match mode {
            LaunchMode::Process => self.start_process(paths, strategy, &exe, &args)?,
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
    ) -> Result<()> {
        let mut cmd = Command::new(exe);
        cmd.args(args)
            .current_dir(&paths.bin_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        if !cfg!(windows) {
            // На Linux winws2 нет: имитируем успешный запуск для UI-проверки.
            let mut inner = self.inner.lock();
            inner.strategy_id = Some(strategy.id.clone());
            inner.strategy_name = Some(strategy.name.clone());
            inner.mode = LaunchMode::Process;
            inner.started_at = Some(Instant::now());
            return Ok(());
        }
        let child = cmd.spawn().map_err(|e| {
            AerowayError::msg(format!("не удалось запустить winws2: {e}"))
        })?;
        thread::sleep(Duration::from_millis(400));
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
        let _ = Command::new("sc").args(["stop", "zapret"]).status();
        let _ = Command::new("sc").args(["delete", "zapret"]).status();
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
        let create = Command::new("sc")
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
        let start = Command::new("sc").args(["start", "zapret"]).status()?;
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

    pub fn stop(&self) -> Result<()> {
        let mut inner = self.inner.lock();
        if let Some(mut child) = inner.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        drop(inner);
        kill_winws2();
        let _ = Command::new("sc").args(["stop", "zapret"]).status();
        windivert::stop_driver_services();
        let mut inner = self.inner.lock();
        inner.strategy_id = None;
        inner.strategy_name = None;
        inner.started_at = None;
        Ok(())
    }
}

fn kill_winws2() {
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", "winws2.exe", "/T"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

fn service_is_running() -> bool {
    #[cfg(windows)]
    {
        Command::new("sc")
            .args(["query", "zapret"])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains("RUNNING"))
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}
