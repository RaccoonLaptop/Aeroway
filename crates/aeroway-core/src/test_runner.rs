use crate::bypass::{BypassController, LaunchMode};
use crate::error::{AerowayError, Result};
use crate::paths::AerowayPaths;
use crate::strategies::{LaunchContext, Strategy};
use crate::targets::TestTarget;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::time::timeout;

/// Режим теста стратегий.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TestMode {
    /// Старый режим «Быстрый» больше не запускается и читается как полный тест.
    #[serde(alias = "quick")]
    Full,
    Custom,
}

/// Тип проверки целей.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum TestKind {
    #[default]
    Standard,
    Dpi,
}

/// Запрос на запуск теста.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestRequest {
    pub mode: TestMode,
    pub strategy_ids: Vec<String>,
    #[serde(default)]
    pub kind: TestKind,
}

/// Результат проверки одной цели.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetCheck {
    pub key: String,
    pub group: String,
    pub ok: bool,
    pub latency_ms: Option<u64>,
    pub ping_ms: Option<u64>,
    pub detail: String,
    #[serde(default)]
    pub http: Option<String>,
    #[serde(default)]
    pub tls12: Option<String>,
    #[serde(default)]
    pub tls13: Option<String>,
    #[serde(default)]
    pub dpi: Option<String>,
}

/// Итог одной стратегии.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyTestResult {
    pub strategy_id: String,
    pub strategy_name: String,
    pub score: i64,
    pub ok_count: usize,
    pub fail_count: usize,
    pub avg_latency_ms: Option<u64>,
    #[serde(default)]
    pub pass_percent: u8,
    #[serde(default)]
    pub avg_ping_ms: Option<u64>,
    #[serde(default)]
    pub rank: Option<u8>,
    #[serde(default)]
    pub dpi_blocked: bool,
    #[serde(default)]
    pub kind: TestKind,
    pub checks: Vec<TargetCheck>,
}

impl StrategyTestResult {
    /// Пересчитывает процент прохода, средний пинг и оценку по проверкам.
    pub fn refresh_metrics(&mut self) {
        let total = self.ok_count + self.fail_count;
        self.pass_percent = pass_percent(self.ok_count, total);
        self.avg_ping_ms = average_ping(&self.checks).or(self.avg_latency_ms);
        self.score = score_result(self.ok_count, self.fail_count, self.avg_ping_ms);
    }
}

/// Сохранённый прогресс одного режима теста.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TestModeProgress {
    pub finished: bool,
    pub cancelled: bool,
    pub current_strategy: Option<String>,
    pub current_index: usize,
    pub total: usize,
    pub results: Vec<StrategyTestResult>,
    pub message: String,
}

/// Живое состояние теста для интерфейса.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TestProgress {
    pub running: bool,
    pub cancelled: bool,
    pub finished: bool,
    pub current_strategy: Option<String>,
    pub current_index: usize,
    pub total: usize,
    pub results: Vec<StrategyTestResult>,
    pub message: String,
    #[serde(default)]
    pub kind: TestKind,
    #[serde(default)]
    pub standard: TestModeProgress,
    #[serde(default)]
    pub dpi: TestModeProgress,
}

/// Раздельное хранение результатов стандартного и DPI-теста.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TestResultsStore {
    #[serde(default)]
    pub standard: Vec<StrategyTestResult>,
    #[serde(default)]
    pub dpi: Vec<StrategyTestResult>,
    #[serde(default)]
    pub standard_status: TestModeProgress,
    #[serde(default)]
    pub dpi_status: TestModeProgress,
}

/// Процент успешных проверок доменов и сервисов.
pub fn pass_percent(ok: usize, total: usize) -> u8 {
    (ok * 100)
        .checked_div(total)
        .unwrap_or(0)
        .min(100) as u8
}

fn average_ping(checks: &[TargetCheck]) -> Option<u64> {
    let pings: Vec<u64> = checks.iter().filter_map(|check| check.ping_ms).collect();
    if pings.is_empty() {
        None
    } else {
        Some(pings.iter().sum::<u64>() / pings.len() as u64)
    }
}

/// Сортирует лучшие стратегии сверху: выше процент прохода, затем меньший пинг.
pub fn sort_results(results: &mut [StrategyTestResult]) {
    for row in results.iter_mut() {
        row.refresh_metrics();
    }
    results.sort_by(|a, b| {
        b.pass_percent
            .cmp(&a.pass_percent)
            .then_with(|| {
                a.avg_ping_ms
                    .unwrap_or(u64::MAX)
                    .cmp(&b.avg_ping_ms.unwrap_or(u64::MAX))
            })
            .then_with(|| a.strategy_name.cmp(&b.strategy_name))
    });
    let mut ranked = 0u8;
    for row in results.iter_mut() {
        if ranked < 3 && row.pass_percent > 0 {
            ranked += 1;
            row.rank = Some(ranked);
        } else {
            row.rank = None;
        }
    }
}

pub fn score_result(ok: usize, fail: usize, avg_latency_ms: Option<u64>) -> i64 {
    let latency_penalty = avg_latency_ms.unwrap_or(5_000) as i64 / 50;
    (ok as i64) * 100 - (fail as i64) * 40 - latency_penalty
}

/// Сохраняет результаты обоих режимов, не затирая соседнюю коллекцию.
pub fn save_store(path: &Path, store: &TestResultsStore) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serde_json::to_string_pretty(store)?)?;
    Ok(())
}

/// Сохраняет последние результаты теста рядом с настройками приложения.
pub fn save_results(path: &Path, results: &[StrategyTestResult]) -> Result<()> {
    let mut store = load_store(path);
    let kind = results.first().map(|row| row.kind).unwrap_or(TestKind::Standard);
    match kind {
        TestKind::Dpi => {
            store.dpi = results.to_vec();
            store.dpi_status.results = store.dpi.clone();
            store.dpi_status.finished = !store.dpi.is_empty();
            store.dpi_status.message = if store.dpi_status.finished {
                "Тест завершён".into()
            } else {
                String::new()
            };
        }
        TestKind::Standard => {
            store.standard = results.to_vec();
            store.standard_status.results = store.standard.clone();
            store.standard_status.finished = !store.standard.is_empty();
            store.standard_status.message = if store.standard_status.finished {
                "Тест завершён".into()
            } else {
                String::new()
            };
        }
    }
    save_store(path, &store)
}

/// Загружает результаты, раскладывая старый массив по полю kind.
pub fn load_store(path: &Path) -> TestResultsStore {
    let Ok(text) = fs::read_to_string(path) else {
        return TestResultsStore::default();
    };
    let trimmed = text.trim_start();
    let mut store = if trimmed.starts_with('[') {
        migrate_legacy_results(&text)
    } else {
        serde_json::from_str(&text).unwrap_or_default()
    };
    sort_results(&mut store.standard);
    sort_results(&mut store.dpi);
    store
}

/// Загружает последние результаты теста, если файл уже есть.
pub fn load_results(path: &Path) -> Vec<StrategyTestResult> {
    let store = load_store(path);
    if !store.standard.is_empty() {
        store.standard
    } else {
        store.dpi
    }
}

fn migrate_legacy_results(text: &str) -> TestResultsStore {
    let values: Vec<serde_json::Value> = serde_json::from_str(text).unwrap_or_default();
    let mut store = TestResultsStore::default();
    for value in values {
        let kind = legacy_kind(&value);
        let Ok(mut row) = serde_json::from_value::<StrategyTestResult>(value) else {
            continue;
        };
        row.kind = kind;
        match kind {
            TestKind::Dpi => store.dpi.push(row),
            TestKind::Standard => store.standard.push(row),
        }
    }
    if !store.standard.is_empty() {
        store.standard_status.finished = true;
        store.standard_status.message = "Тест завершён".into();
        store.standard_status.results = store.standard.clone();
    }
    if !store.dpi.is_empty() {
        store.dpi_status.finished = true;
        store.dpi_status.message = "Тест завершён".into();
        store.dpi_status.results = store.dpi.clone();
    }
    store
}

pub fn store_from_progress(progress: &TestProgress) -> TestResultsStore {
    TestResultsStore {
        standard: progress.standard.results.clone(),
        dpi: progress.dpi.results.clone(),
        standard_status: progress.standard.clone(),
        dpi_status: progress.dpi.clone(),
    }
}

fn mode_progress(mut results: Vec<StrategyTestResult>, status: TestModeProgress) -> TestModeProgress {
    sort_results(&mut results);
    let mut mode = status;
    if mode.results.is_empty() {
        mode.results = results;
    } else {
        sort_results(&mut mode.results);
    }
    if !mode.results.is_empty() && !mode.finished {
        mode.finished = true;
    }
    if mode.finished && mode.message.is_empty() {
        mode.message = "Тест завершён".into();
    }
    mode
}

fn legacy_kind(value: &serde_json::Value) -> TestKind {
    let raw = value
        .get("kind")
        .or_else(|| value.get("mode"))
        .and_then(|item| item.as_str())
        .unwrap_or("standard");
    if raw.eq_ignore_ascii_case("dpi") {
        TestKind::Dpi
    } else {
        TestKind::Standard
    }
}

fn launch_failed_result(
    strategy: &Strategy,
    kind: TestKind,
    fail_count: usize,
    detail: &str,
) -> StrategyTestResult {
    let mut failed = StrategyTestResult {
        strategy_id: strategy.id.clone(),
        strategy_name: strategy.name.clone(),
        score: -1000,
        ok_count: 0,
        fail_count,
        avg_latency_ms: None,
        pass_percent: 0,
        avg_ping_ms: None,
        rank: None,
        dpi_blocked: false,
        kind,
        checks: vec![TargetCheck {
            key: "winws2".into(),
            group: "Система".into(),
            ok: false,
            latency_ms: None,
            ping_ms: None,
            detail: detail.to_string(),
            http: None,
            tls12: None,
            tls13: None,
            dpi: None,
        }],
    };
    failed.refresh_metrics();
    failed
}

fn mode_slot(progress: &mut TestProgress, kind: TestKind) -> &mut TestModeProgress {
    match kind {
        TestKind::Dpi => &mut progress.dpi,
        TestKind::Standard => &mut progress.standard,
    }
}

/// Итог стандартной HTTPS-проверки: полученный статус или сетевой сбой.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StandardHttpResult {
    /// Сервер ответил любым HTTP-кодом после успешного TLS/HTTP обмена.
    Status(u16),
    /// Таймаут, обрыв, ошибка TLS или другая сетевая ошибка.
    Failed,
}

/// В стандартном тесте успех — любой полученный HTTP-ответ, как `curl` с кодом 0.
pub fn standard_http_ok(result: StandardHttpResult) -> bool {
    matches!(result, StandardHttpResult::Status(_))
}

/// Проверяет HTTPS/TLS цель и измеряет время ответа.
pub async fn check_https(url: &str, timeout_dur: Duration) -> TargetCheck {
    let started = Instant::now();
    let client = reqwest::Client::builder()
        .timeout(timeout_dur)
        .danger_accept_invalid_certs(false)
        .redirect(reqwest::redirect::Policy::limited(5))
        .no_proxy()
        .user_agent("AerowayStrategyTest/3.0")
        .build();
    let key = url.to_string();
    match client {
        Ok(client) => match client.get(url).send().await {
            Ok(resp) => {
                let ms = started.elapsed().as_millis() as u64;
                let status = resp.status();
                let ok = standard_http_ok(StandardHttpResult::Status(status.as_u16()));
                TargetCheck {
                    key,
                    group: String::new(),
                    ok,
                    latency_ms: Some(ms),
                    ping_ms: None,
                    detail: format!("HTTP {}", status.as_u16()),
                    http: Some(if ok { "OK".into() } else { "Сбой".into() }),
                    tls12: None,
                    tls13: None,
                    dpi: None,
                }
            }
            Err(err) => TargetCheck {
                key,
                group: String::new(),
                ok: false,
                latency_ms: Some(started.elapsed().as_millis() as u64),
                ping_ms: None,
                detail: sanitize_error(&err.to_string()),
                http: Some("Сбой".into()),
                tls12: None,
                tls13: None,
                dpi: None,
            },
        },
        Err(err) => TargetCheck {
            key,
            group: String::new(),
            ok: false,
            latency_ms: None,
            ping_ms: None,
            detail: sanitize_error(&err.to_string()),
            http: Some("Сбой".into()),
            tls12: None,
            tls13: None,
            dpi: None,
        },
    }
}

async fn check_tls(url: &str, version: reqwest::tls::Version, timeout_dur: Duration) -> String {
    let client = reqwest::Client::builder()
        .timeout(timeout_dur)
        .min_tls_version(version)
        .max_tls_version(version)
        .no_proxy()
        .user_agent("AerowayStrategyTest/3.0")
        .build();
    match client {
        Ok(client) => match client.get(url).send().await {
            Ok(_) => "OK".into(),
            Err(_) => "Сбой".into(),
        },
        Err(_) => "UNSUP".into(),
    }
}

/// TCP ping до хоста:443 или указанного адреса.
pub async fn tcp_ping(host: &str, timeout_dur: Duration) -> Option<u64> {
    let started = Instant::now();
    let addr = if host.contains(':') {
        host.to_string()
    } else {
        format!("{host}:443")
    };
    match timeout(timeout_dur, TcpStream::connect(&addr)).await {
        Ok(Ok(_)) => Some(started.elapsed().as_millis() as u64),
        _ => {
            if !host.contains(':') {
                let addr = format!("{host}:80");
                let started = Instant::now();
                match timeout(timeout_dur, TcpStream::connect(&addr)).await {
                    Ok(Ok(_)) => Some(started.elapsed().as_millis() as u64),
                    _ => None,
                }
            } else {
                None
            }
        }
    }
}

fn sanitize_error(text: &str) -> String {
    friendly_net_error(text)
}

/// Короткая русская метка вместо сырого текста сетевой ошибки.
pub fn friendly_net_error(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    if lower.contains("timed out") || lower.contains("timeout") || lower.contains("time out") {
        "Таймаут".into()
    } else if lower.contains("reset") || lower.contains("connection reset") || lower.contains("forcibly closed") {
        "Сброс".into()
    } else if lower.contains("error sending request")
        || lower.contains("connect")
        || lower.contains("dns")
        || lower.contains("certificate")
        || lower.contains("tls")
    {
        "Сбой".into()
    } else {
        let cleaned: String = text.chars().filter(|c| !c.is_control()).take(48).collect();
        if cleaned.is_empty() {
            "Сбой".into()
        } else {
            cleaned
        }
    }
}

/// Управляет фоновым тестом стратегий.
#[derive(Clone)]
pub struct TestController {
    progress: Arc<Mutex<TestProgress>>,
    cancel: Arc<AtomicBool>,
}

impl Default for TestController {
    fn default() -> Self {
        Self::new()
    }
}

impl TestController {
    pub fn new() -> Self {
        Self {
            progress: Arc::new(Mutex::new(TestProgress::default())),
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn progress(&self) -> TestProgress {
        self.progress.lock().clone()
    }

    pub fn restore(&self, store: TestResultsStore) {
        let mut progress = self.progress.lock();
        progress.standard = mode_progress(store.standard, store.standard_status);
        progress.dpi = mode_progress(store.dpi, store.dpi_status);
        progress.kind = TestKind::Standard;
        progress.finished = progress.standard.finished;
        progress.results = progress.standard.results.clone();
        progress.message = progress.standard.message.clone();
    }

    pub fn request_cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        let mut progress = self.progress.lock();
        progress.cancelled = true;
        progress.message = "Остановка теста...".into();
        let kind = progress.kind;
        let slot = mode_slot(&mut progress, kind);
        slot.cancelled = true;
        slot.message = "Остановка теста...".into();
    }

    pub fn is_running(&self) -> bool {
        self.progress.lock().running
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn run(
        &self,
        paths: AerowayPaths,
        bypass: BypassController,
        strategies: Vec<Strategy>,
        ctx: LaunchContext,
        targets: Vec<TestTarget>,
        restore: Option<(Strategy, LaunchMode)>,
        kind: TestKind,
    ) -> Result<Vec<StrategyTestResult>> {
        if self.is_running() {
            return Err(AerowayError::TestBusy);
        }
        self.cancel.store(false, Ordering::SeqCst);
        {
            let mut progress = self.progress.lock();
            let standard = progress.standard.clone();
            let dpi = progress.dpi.clone();
            *progress = TestProgress {
                running: true,
                total: strategies.len(),
                message: "Подготовка теста".into(),
                kind,
                standard,
                dpi,
                ..TestProgress::default()
            };
            let slot = mode_slot(&mut progress, kind);
            slot.total = strategies.len();
            slot.message = "Подготовка теста".into();
            slot.results.clear();
            slot.finished = false;
            slot.cancelled = false;
        }

        let previous_running = bypass.status().running;
        let _ = bypass.stop();
        let _ipset_guard = if kind == TestKind::Dpi {
            Some(crate::dpi::IpsetAnyGuard::arm(&paths.lists_dir))
        } else {
            None
        };
        let targets = if kind == TestKind::Dpi {
            let suite = crate::dpi::load_suite().await;
            crate::dpi::suite_targets(&suite)
        } else {
            targets
        };
        let dpi_payload = if kind == TestKind::Dpi {
            crate::dpi::write_payload_file().ok()
        } else {
            None
        };

        let mut results = Vec::new();
        for (index, strategy) in strategies.iter().enumerate() {
            if self.cancel.load(Ordering::SeqCst) {
                break;
            }
            {
                let mut progress = self.progress.lock();
                progress.current_index = index + 1;
                progress.current_strategy = Some(strategy.name.clone());
                progress.message = format!("Проверка {}", strategy.name);
                let slot = mode_slot(&mut progress, kind);
                slot.current_index = index + 1;
                slot.current_strategy = Some(strategy.name.clone());
                slot.message = format!("Проверка {}", strategy.name);
            }

            let start = bypass.start(&paths, strategy, &ctx, LaunchMode::Process);
            if let Err(err) = start {
                let failed = launch_failed_result(strategy, kind, targets.len(), &err.to_string());
                results.push(failed.clone());
                let mut progress = self.progress.lock();
                progress.results = results.clone();
                progress.message = err.to_string();
                sort_results(&mut progress.results);
                let sorted = progress.results.clone();
                mode_slot(&mut progress, kind).results = sorted;
                mode_slot(&mut progress, kind).message = err.to_string();
                continue;
            }

            tokio::time::sleep(Duration::from_millis(700)).await;
            if cfg!(windows) && !bypass.status().running {
                let detail = "winws2.exe завершился сразу после запуска: процесс не остался в работе";
                let failed = launch_failed_result(strategy, kind, targets.len(), detail);
                results.push(failed.clone());
                let mut progress = self.progress.lock();
                progress.results = results.clone();
                progress.message = detail.into();
                sort_results(&mut progress.results);
                let sorted = progress.results.clone();
                mode_slot(&mut progress, kind).results = sorted;
                mode_slot(&mut progress, kind).message = detail.into();
                let _ = bypass.stop();
                continue;
            }
            let checks = probe_targets(&targets, &self.cancel, kind, dpi_payload.as_deref()).await;
            let _ = bypass.stop();

            let ok_count = checks.iter().filter(|c| c.ok).count();
            let fail_count = checks.len().saturating_sub(ok_count);
            let latencies: Vec<u64> = checks.iter().filter_map(|c| c.latency_ms).collect();
            let avg = if latencies.is_empty() {
                None
            } else {
                Some(latencies.iter().sum::<u64>() / latencies.len() as u64)
            };
            let mut row = StrategyTestResult {
                strategy_id: strategy.id.clone(),
                strategy_name: strategy.name.clone(),
                score: score_result(ok_count, fail_count, avg),
                ok_count,
                fail_count,
                avg_latency_ms: avg,
                pass_percent: 0,
                avg_ping_ms: None,
                rank: None,
                kind,
                dpi_blocked: checks.iter().any(|check| {
                    check.detail.contains("DPI 16–20")
                        || check.http.as_deref().is_some_and(|value| value.starts_with("DPI 16–20"))
                        || check.tls12.as_deref().is_some_and(|value| value.starts_with("DPI 16–20"))
                        || check.tls13.as_deref().is_some_and(|value| value.starts_with("DPI 16–20"))
                }),
                checks,
            };
            row.refresh_metrics();
            results.push(row.clone());
            let mut progress = self.progress.lock();
            progress.results = results.clone();
            sort_results(&mut progress.results);
            let sorted = progress.results.clone();
            mode_slot(&mut progress, kind).results = sorted;
        }

        if let Some(path) = dpi_payload {
            let _ = fs::remove_file(path);
        }
        drop(_ipset_guard);

        let _ = bypass.stop();
        if previous_running {
            if let Some((strategy, mode)) = restore {
                let _ = bypass.start(&paths, &strategy, &ctx, mode);
            }
        }

        let cancelled = self.cancel.load(Ordering::SeqCst);
        sort_results(&mut results);
        {
            let mut progress = self.progress.lock();
            progress.running = false;
            progress.finished = true;
            progress.cancelled = cancelled;
            progress.results = results.clone();
            progress.current_strategy = None;
            progress.message = if cancelled {
                "Тест остановлен".into()
            } else {
                "Тест завершён".into()
            };
            let current_index = progress.current_index;
            let total = progress.total;
            let message = progress.message.clone();
            let slot = mode_slot(&mut progress, kind);
            slot.finished = true;
            slot.cancelled = cancelled;
            slot.results = results.clone();
            slot.current_strategy = None;
            slot.current_index = current_index;
            slot.total = total;
            slot.message = message;
        }
        Ok(results)
    }
}

const DPI_PARALLEL: usize = 10;

async fn probe_targets(
    targets: &[TestTarget],
    cancel: &AtomicBool,
    kind: TestKind,
    dpi_payload: Option<&Path>,
) -> Vec<TargetCheck> {
    let dpi_limit = std::sync::Arc::new(tokio::sync::Semaphore::new(DPI_PARALLEL));
    let mut handles = Vec::new();
    for target in targets {
        if cancel.load(Ordering::SeqCst) {
            break;
        }
        let target = target.clone();
        let payload = dpi_payload.map(|path| path.to_path_buf());
        let dpi_limit = dpi_limit.clone();
        handles.push(tokio::spawn(async move {
            let timeout_dur = Duration::from_secs(6);
            if let Some(url) = &target.url {
                if kind == TestKind::Dpi {
                    let _permit = dpi_limit.acquire_owned().await.ok();
                    let host = target
                        .ping_host
                        .clone()
                        .unwrap_or_else(|| url.trim_start_matches("https://").to_string());
                    let started = Instant::now();
                    let (http, tls12, tls13, ok, blocked) = if let Some(path) = payload {
                        tokio::task::spawn_blocking(move || crate::dpi::probe_dpi_target(&host, &path))
                            .await
                            .unwrap_or_else(|_| ("Сбой".into(), "Сбой".into(), "Сбой".into(), false, false))
                    } else {
                        ("Сбой".into(), "Сбой".into(), "Сбой".into(), false, false)
                    };
                    let detail = if blocked {
                        "DPI 16–20".into()
                    } else if ok {
                        "OK".into()
                    } else {
                        "Сбой".into()
                    };
                    return TargetCheck {
                        key: target.key.clone(),
                        group: target.group.clone(),
                        ok,
                        latency_ms: Some(started.elapsed().as_millis() as u64),
                        ping_ms: None,
                        detail,
                        http: Some(http),
                        tls12: Some(tls12),
                        tls13: Some(tls13),
                        dpi: None,
                    };
                }
                let mut check = check_https(url, timeout_dur).await;
                check.key = target.key.clone();
                check.group = target.group.clone();
                check.tls12 = Some(check_tls(url, reqwest::tls::Version::TLS_1_2, timeout_dur).await);
                check.tls13 = Some(check_tls(url, reqwest::tls::Version::TLS_1_3, timeout_dur).await);
                if let Some(host) = &target.ping_host {
                    check.ping_ms = tcp_ping(host, Duration::from_secs(3)).await;
                }
                check
            } else if let Some(host) = &target.ping_host {
                let ping_ms = tcp_ping(host, Duration::from_secs(3)).await;
                TargetCheck {
                    key: target.key.clone(),
                    group: target.group.clone(),
                    ok: ping_ms.is_some(),
                    latency_ms: ping_ms,
                    ping_ms,
                    detail: ping_ms
                        .map(|ms| format!("{ms} мс"))
                        .unwrap_or_else(|| "нет ответа".into()),
                    http: Some("UNSUP".into()),
                    tls12: Some("UNSUP".into()),
                    tls13: Some("UNSUP".into()),
                    dpi: None,
                }
            } else {
                TargetCheck {
                    key: target.key.clone(),
                    group: target.group.clone(),
                    ok: false,
                    latency_ms: None,
                    ping_ms: None,
                    detail: "пустая цель".into(),
                    http: None,
                    tls12: None,
                    tls13: None,
                    dpi: None,
                }
            }
        }));
    }
    let mut checks = Vec::new();
    for handle in handles {
        if cancel.load(Ordering::SeqCst) {
            handle.abort();
            continue;
        }
        if let Ok(check) = handle.await {
            checks.push(check);
        }
    }
    checks
}

#[cfg(test)]
mod net_error_tests {
    use super::{friendly_net_error, standard_http_ok, StandardHttpResult};

    #[test]
    fn raw_reqwest_errors_become_short_russian_labels() {
        assert_eq!(
            friendly_net_error("error sending request for url (https://discord.com/)"),
            "Сбой"
        );
        assert_eq!(friendly_net_error("operation timed out"), "Таймаут");
        assert_eq!(friendly_net_error("connection reset by peer"), "Сброс");
    }

    #[test]
    fn standard_http_accepts_any_completed_response() {
        for status in [200, 301, 400, 403, 404, 405, 500] {
            assert!(
                standard_http_ok(StandardHttpResult::Status(status)),
                "HTTP {status} должен считаться успехом стандартного теста"
            );
        }
        assert!(!standard_http_ok(StandardHttpResult::Failed));
        assert_eq!(friendly_net_error("operation timed out"), "Таймаут");
        assert_eq!(
            friendly_net_error("error sending request for url (https://i.ytimg.com/)"),
            "Сбой"
        );
        assert_eq!(friendly_net_error("tls handshake eof"), "Сбой");
    }
}
