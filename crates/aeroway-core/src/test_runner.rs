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
use futures_util::StreamExt;
use tokio::net::TcpStream;
use tokio::time::timeout;

/// Режим теста стратегий.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TestMode {
    Quick,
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

/// Сохраняет последние результаты теста рядом с настройками приложения.
pub fn save_results(path: &Path, results: &[StrategyTestResult]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serde_json::to_string_pretty(results)?)?;
    Ok(())
}

/// Загружает последние результаты теста, если файл уже есть.
pub fn load_results(path: &Path) -> Vec<StrategyTestResult> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut results: Vec<StrategyTestResult> = serde_json::from_str(&text).unwrap_or_default();
    sort_results(&mut results);
    results
}

/// Проверяет HTTPS/TLS цель и измеряет время ответа.
pub async fn check_https(url: &str, timeout_dur: Duration) -> TargetCheck {
    let started = Instant::now();
    let client = reqwest::Client::builder()
        .timeout(timeout_dur)
        .danger_accept_invalid_certs(false)
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent("AerowayStrategyTest/3.0")
        .build();
    let key = url.to_string();
    match client {
        Ok(client) => match client.get(url).send().await {
            Ok(resp) => {
                let ms = started.elapsed().as_millis() as u64;
                let status = resp.status();
                let ok = status.is_success() || status.is_redirection() || status.as_u16() == 403;
                TargetCheck {
                    key,
                    group: String::new(),
                    ok,
                    latency_ms: Some(ms),
                    ping_ms: None,
                    detail: format!("HTTP {}", status.as_u16()),
                    http: Some(if ok { "OK".into() } else { "ERR".into() }),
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
                http: Some("ERR".into()),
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
            http: Some("ERR".into()),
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
        .user_agent("AerowayStrategyTest/3.0")
        .build();
    match client {
        Ok(client) => match client.get(url).send().await {
            Ok(resp) if resp.status().is_success() || resp.status().is_redirection() || resp.status().as_u16() == 403 => {
                "OK".into()
            }
            Ok(_) => "ERR".into(),
            Err(_) => "ERR".into(),
        },
        Err(_) => "UNSUP".into(),
    }
}

/// Как закончилось чтение тела при DPI-проверке.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DpiReadEnd {
    ReachedLimit,
    Completed,
    Interrupted,
    TimedOut,
}

const DPI_OK_BYTES: usize = 20_480;
const DPI_FREEZE_MIN: usize = 16_000;
const DPI_FREEZE_MAX: usize = 20_480;

/// Классифицирует DPI-проверку: HTTP-ошибки и короткий штатный ответ не считаются FREEZE.
pub fn classify_dpi_download(status: u16, bytes: usize, end: DpiReadEnd) -> (bool, String) {
    if !(200..400).contains(&status) {
        return (false, format!("HTTP {status}"));
    }
    if bytes >= DPI_OK_BYTES || end == DpiReadEnd::ReachedLimit {
        return (true, format!("OK · {bytes} байт"));
    }
    let frozen = (DPI_FREEZE_MIN..=DPI_FREEZE_MAX).contains(&bytes);
    match end {
        DpiReadEnd::Interrupted | DpiReadEnd::TimedOut if frozen => {
            (false, format!("FREEZE · {bytes} байт"))
        }
        DpiReadEnd::TimedOut => (false, "таймаут".into()),
        DpiReadEnd::Interrupted => (false, format!("обрыв · {bytes} байт")),
        DpiReadEnd::Completed | DpiReadEnd::ReachedLimit => {
            (false, format!("мало данных · {bytes} байт"))
        }
    }
}

/// DPI-проверка: скачивание больше 20 КБ и детект зависания на 16–20 КБ.
pub async fn check_dpi(url: &str) -> (bool, String, Option<u64>) {
    let started = Instant::now();
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("AerowayStrategyTest/3.0")
        .build()
    {
        Ok(client) => client,
        Err(err) => return (false, sanitize_error(&err.to_string()), None),
    };
    let response = match client.get(url).send().await {
        Ok(response) => response,
        Err(err) => return (false, sanitize_error(&err.to_string()), Some(started.elapsed().as_millis() as u64)),
    };
    let status = response.status().as_u16();
    if !(200..400).contains(&status) {
        return (
            false,
            format!("HTTP {status}"),
            Some(started.elapsed().as_millis() as u64),
        );
    }
    let mut stream = response.bytes_stream();
    let mut total = 0usize;
    loop {
        match timeout(Duration::from_secs(3), stream.next()).await {
            Ok(Some(Ok(chunk))) => {
                total += chunk.len();
                if total >= DPI_OK_BYTES {
                    let (ok, detail) = classify_dpi_download(status, total, DpiReadEnd::ReachedLimit);
                    return (ok, detail, Some(started.elapsed().as_millis() as u64));
                }
            }
            Ok(Some(Err(_))) => {
                let (ok, detail) = classify_dpi_download(status, total, DpiReadEnd::Interrupted);
                return (ok, detail, Some(started.elapsed().as_millis() as u64));
            }
            Ok(None) => {
                let (ok, detail) = classify_dpi_download(status, total, DpiReadEnd::Completed);
                return (ok, detail, Some(started.elapsed().as_millis() as u64));
            }
            Err(_) => {
                let (ok, detail) = classify_dpi_download(status, total, DpiReadEnd::TimedOut);
                return (ok, detail, Some(started.elapsed().as_millis() as u64));
            }
        }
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
    text.chars()
        .filter(|c| !c.is_control())
        .take(180)
        .collect()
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

    pub fn restore(&self, mut results: Vec<StrategyTestResult>) {
        sort_results(&mut results);
        let mut progress = self.progress.lock();
        progress.finished = !results.is_empty();
        progress.results = results;
        if progress.finished {
            progress.message = "Показаны результаты последнего теста".into();
        }
    }

    pub fn request_cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        let mut progress = self.progress.lock();
        progress.cancelled = true;
        progress.message = "Остановка теста...".into();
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
            *progress = TestProgress {
                running: true,
                total: strategies.len(),
                message: "Подготовка теста".into(),
                ..TestProgress::default()
            };
        }

        let previous_running = bypass.status().running;
        let _ = bypass.stop();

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
            }

            let start = bypass.start(&paths, strategy, &ctx, LaunchMode::Process);
            if start.is_err() && cfg!(windows) {
                let mut failed = StrategyTestResult {
                    strategy_id: strategy.id.clone(),
                    strategy_name: strategy.name.clone(),
                    score: -1000,
                    ok_count: 0,
                    fail_count: targets.len(),
                    avg_latency_ms: None,
                    pass_percent: 0,
                    avg_ping_ms: None,
                    rank: None,
                    checks: vec![TargetCheck {
                        key: "winws2".into(),
                        group: "Система".into(),
                        ok: false,
                        latency_ms: None,
                        ping_ms: None,
                        detail: "не удалось запустить winws2".into(),
                        http: None,
                        tls12: None,
                        tls13: None,
                        dpi: None,
                    }],
                };
                failed.refresh_metrics();
                results.push(failed);
                continue;
            }

            tokio::time::sleep(Duration::from_millis(700)).await;
            let checks = probe_targets(&targets, &self.cancel, kind).await;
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
                checks,
            };
            row.refresh_metrics();
            results.push(row.clone());
            let mut progress = self.progress.lock();
            progress.results = results.clone();
            sort_results(&mut progress.results);
        }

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
        }
        Ok(results)
    }
}

async fn probe_targets(targets: &[TestTarget], cancel: &AtomicBool, kind: TestKind) -> Vec<TargetCheck> {
    let mut handles = Vec::new();
    for target in targets {
        if cancel.load(Ordering::SeqCst) {
            break;
        }
        let target = target.clone();
        handles.push(tokio::spawn(async move {
            let timeout_dur = Duration::from_secs(6);
            if let Some(url) = &target.url {
                if kind == TestKind::Dpi {
                    let (ok, detail, latency_ms) = check_dpi(url).await;
                    let ping_ms = if let Some(host) = &target.ping_host {
                        tcp_ping(host, Duration::from_secs(3)).await
                    } else {
                        None
                    };
                    return TargetCheck {
                        key: target.key.clone(),
                        group: target.group.clone(),
                        ok,
                        latency_ms,
                        ping_ms,
                        detail: detail.clone(),
                        http: None,
                        tls12: None,
                        tls13: None,
                        dpi: Some(detail),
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
mod dpi_tests {
    use super::{classify_dpi_download, DpiReadEnd};

    #[test]
    fn http_errors_are_not_success_or_freeze() {
        let (ok, detail) = classify_dpi_download(403, 18_000, DpiReadEnd::TimedOut);
        assert!(!ok);
        assert_eq!(detail, "HTTP 403");
        let (ok, detail) = classify_dpi_download(500, 24_000, DpiReadEnd::ReachedLimit);
        assert!(!ok);
        assert_eq!(detail, "HTTP 500");
    }

    #[test]
    fn short_completed_response_is_not_freeze() {
        let (ok, detail) = classify_dpi_download(200, 18_000, DpiReadEnd::Completed);
        assert!(!ok);
        assert_eq!(detail, "мало данных · 18000 байт");
    }

    #[test]
    fn stall_in_16_20kb_is_freeze() {
        let (ok, detail) = classify_dpi_download(200, 18_432, DpiReadEnd::TimedOut);
        assert!(!ok);
        assert_eq!(detail, "FREEZE · 18432 байт");
        let (ok, detail) = classify_dpi_download(200, 17_000, DpiReadEnd::Interrupted);
        assert!(!ok);
        assert_eq!(detail, "FREEZE · 17000 байт");
    }

    #[test]
    fn download_over_20kb_is_ok() {
        let (ok, detail) = classify_dpi_download(200, 20_480, DpiReadEnd::ReachedLimit);
        assert!(ok);
        assert!(detail.starts_with("OK"));
    }
}
