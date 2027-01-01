//! DPI TCP 16–20 КБ по методике Flowseal / hyperion-cs dpi-checkers.
//!
//! Suite sourced from https://github.com/hyperion-cs/dpi-checkers (Apache-2.0).
//! Copyright hyperion-cs/dpi-checkers. Flowseal `utils/test zapret.ps1` uses the same suite.

use crate::hidden_command::hidden_command_capture;
use crate::targets::TestTarget;
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SUITE_URL: &str = "https://hyperion-cs.github.io/dpi-checkers/ru/tcp-16-20/suite.v2.json";
const SUITE_TIMEOUT: Duration = Duration::from_secs(5);
const DPI_TIMEOUT_SECS: u64 = 5;
const DPI_CONNECT_TIMEOUT_SECS: u64 = 3;
const DPI_RANGE_BYTES: usize = 65_536;

/// Цель DPI-проверки из suite.v2.json.
#[derive(Debug, Clone, Deserialize)]
pub struct DpiSuiteTarget {
    pub id: String,
    pub provider: String,
    pub country: String,
    pub host: String,
}

/// Итог одного протокола: HTTP, TLS 1.2 или TLS 1.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DpiVerdict {
    Ok,
    LikelyBlocked,
    Fail,
    Unsupported,
}

/// Сырые метрики curl для одной отправки 64 КБ.
#[derive(Debug, Clone)]
pub struct DpiProbeMetrics {
    pub exit_code: i32,
    pub http_code: String,
    pub up_bytes: u64,
    pub down_bytes: u64,
    pub time_total: f64,
    pub stderr: String,
}

/// Встроенный fallback suite.v2.json на случай недоступности github.io.
pub fn fallback_suite() -> Vec<DpiSuiteTarget> {
    FALLBACK_SUITE
        .iter()
        .map(|(id, provider, country, host)| DpiSuiteTarget {
            id: (*id).into(),
            provider: (*provider).into(),
            country: (*country).into(),
            host: (*host).into(),
        })
        .collect()
}

/// Загружает suite.v2.json, при ошибке возвращает встроенный набор.
pub async fn load_suite() -> Vec<DpiSuiteTarget> {
    let client = reqwest::Client::builder()
        .timeout(SUITE_TIMEOUT)
        .no_proxy()
        .user_agent("AerowayStrategyTest/3.0")
        .build();
    let Ok(client) = client else {
        return fallback_suite();
    };
    match client.get(SUITE_URL).send().await {
        Ok(response) if response.status().is_success() => match response.json::<Vec<DpiSuiteTarget>>().await {
            Ok(suite) if !suite.is_empty() => suite,
            _ => fallback_suite(),
        },
        _ => fallback_suite(),
    }
}

/// Превращает suite в цели теста с подписью `Id (Provider)`.
/// Код страны берётся из идентификатора (`US.CF-01`), без текстового `[US]`.
pub fn suite_targets(suite: &[DpiSuiteTarget]) -> Vec<TestTarget> {
    suite
        .iter()
        .map(|item| TestTarget {
            key: format!("{} ({})", item.id, item.provider),
            group: item.provider.clone(),
            url: Some(format!("https://{}", item.host)),
            ping_host: Some(item.host.clone()),
        })
        .collect()
}

/// Классифицирует ответ curl ровно как Flowseal v2.
pub fn classify_dpi_probe(metrics: &DpiProbeMetrics, timeout_secs: f64) -> DpiVerdict {
    let unsupported = metrics.exit_code == 35 || looks_unsupported(&metrics.stderr) || metrics.http_code == "UNSUP";
    if unsupported {
        return DpiVerdict::Unsupported;
    }
    if metrics.up_bytes > 0
        && metrics.down_bytes == 0
        && metrics.time_total >= timeout_secs
        && metrics.exit_code != 0
    {
        return DpiVerdict::LikelyBlocked;
    }
    if metrics.exit_code != 0 || metrics.http_code == "ERR" || metrics.http_code == "NA" {
        return DpiVerdict::Fail;
    }
    DpiVerdict::Ok
}

/// Короткая русская подпись для таблицы.
pub fn format_dpi_cell(verdict: DpiVerdict, metrics: &DpiProbeMetrics) -> String {
    match verdict {
        DpiVerdict::Ok => format!(
            "OK · {:.0} КБ · {:.1} с",
            metrics.up_bytes as f64 / 1024.0,
            metrics.time_total
        ),
        DpiVerdict::LikelyBlocked => format!(
            "DPI 16–20 · ↑{} ↓{} · {:.1} с",
            metrics.up_bytes, metrics.down_bytes, metrics.time_total
        ),
        DpiVerdict::Unsupported => "UNSUP".into(),
        DpiVerdict::Fail => friendly_fail(metrics),
    }
}

fn friendly_fail(metrics: &DpiProbeMetrics) -> String {
    let text = metrics.stderr.to_ascii_lowercase();
    if metrics.exit_code == 28 || text.contains("timed out") || text.contains("timeout") {
        "Таймаут".into()
    } else if metrics.exit_code == 56 || text.contains("reset") || text.contains("recv failure") {
        "Сброс".into()
    } else {
        "Сбой".into()
    }
}

fn looks_unsupported(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    [
        "not supported",
        "does not support",
        "unsupported protocol",
        "tls not supported",
        "unrecognized option",
        "unknown option",
        "unsupported option",
        "unsupported feature",
        "schannel",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// Отправляет 64 КБ на цель по HTTP/1.1, TLS 1.2 и TLS 1.3.
pub fn probe_dpi_target(host: &str, payload_path: &Path) -> (String, String, String, bool, bool) {
    let url = format!("https://{host}");
    let http = run_dpi_probe(&url, payload_path, DpiProtocol::Http);
    let tls12 = run_dpi_probe(&url, payload_path, DpiProtocol::Tls12);
    let tls13 = run_dpi_probe(&url, payload_path, DpiProtocol::Tls13);
    let verdicts = [http.0, tls12.0, tls13.0];
    let blocked = verdicts.contains(&DpiVerdict::LikelyBlocked);
    let ok = !blocked && verdicts.contains(&DpiVerdict::Ok);
    (
        format_dpi_cell(http.0, &http.1),
        format_dpi_cell(tls12.0, &tls12.1),
        format_dpi_cell(tls13.0, &tls13.1),
        ok,
        blocked,
    )
}

#[derive(Clone, Copy)]
enum DpiProtocol {
    Http,
    Tls12,
    Tls13,
}

fn run_dpi_probe(url: &str, payload_path: &Path, protocol: DpiProtocol) -> (DpiVerdict, DpiProbeMetrics) {
    let started = Instant::now();
    let range = format!("0-{}", DPI_RANGE_BYTES - 1);
    let timeout = DPI_TIMEOUT_SECS.to_string();
    let connect = DPI_CONNECT_TIMEOUT_SECS.to_string();
    let null_device = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let program = if cfg!(windows) { "curl.exe" } else { "curl" };
    let mut cmd = hidden_command_capture(program);
    cmd.args([
        "-q",
        "--noproxy",
        "*",
        "--range",
        &range,
        "-m",
        &timeout,
        "--connect-timeout",
        &connect,
        "-w",
        "%{http_code} %{size_upload} %{size_download} %{time_total}",
        "-o",
        null_device,
        "-X",
        "POST",
        "--data-binary",
        &format!("@{}", payload_path.display()),
        "-s",
    ]);
    match protocol {
        DpiProtocol::Http => {
            cmd.arg("--http1.1");
        }
        DpiProtocol::Tls12 => {
            cmd.args(["--tlsv1.2", "--tls-max", "1.2"]);
        }
        DpiProtocol::Tls13 => {
            cmd.args(["--tlsv1.3", "--tls-max", "1.3"]);
        }
    }
    cmd.arg(url);
    match cmd.output() {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let metrics = parse_curl_metrics(
                output.status.code().unwrap_or(1),
                &stdout,
                &stderr,
                started.elapsed().as_secs_f64(),
            );
            let verdict = classify_dpi_probe(&metrics, DPI_TIMEOUT_SECS as f64);
            (verdict, metrics)
        }
        Err(err) => {
            let metrics = DpiProbeMetrics {
                exit_code: 1,
                http_code: "NA".into(),
                up_bytes: 0,
                down_bytes: 0,
                time_total: started.elapsed().as_secs_f64(),
                stderr: err.to_string(),
            };
            (DpiVerdict::Fail, metrics)
        }
    }
}

fn parse_curl_metrics(exit_code: i32, stdout: &str, stderr: &str, elapsed: f64) -> DpiProbeMetrics {
    let line = stdout
        .lines()
        .rev()
        .find(|item| !item.trim().is_empty())
        .unwrap_or("")
        .trim();
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() >= 4 {
        DpiProbeMetrics {
            exit_code,
            http_code: parts[0].to_string(),
            up_bytes: parts[1].parse().unwrap_or(0),
            down_bytes: parts[2].parse().unwrap_or(0),
            time_total: parts[3].parse().unwrap_or(elapsed),
            stderr: if stderr.is_empty() {
                stdout.to_string()
            } else {
                stderr.to_string()
            },
        }
    } else {
        DpiProbeMetrics {
            exit_code,
            http_code: if exit_code == 35 { "UNSUP".into() } else { "NA".into() },
            up_bytes: 0,
            down_bytes: 0,
            time_total: elapsed,
            stderr: if stderr.is_empty() {
                stdout.to_string()
            } else {
                stderr.to_string()
            },
        }
    }
}

/// Пишет случайный буфер 64 КБ во временный файл.
pub fn write_payload_file() -> std::io::Result<PathBuf> {
    let mut payload = vec![0u8; DPI_RANGE_BYTES];
    fill_random(&mut payload);
    let path = std::env::temp_dir().join(format!(
        "aeroway-dpi-{}.bin",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0)
    ));
    fs::write(&path, payload)?;
    Ok(path)
}

fn fill_random(buf: &mut [u8]) {
    let mut state = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15)
        ^ (buf.as_ptr() as u64);
    for chunk in buf.chunks_mut(8) {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let bytes = state.to_le_bytes();
        for (dst, src) in chunk.iter_mut().zip(bytes.iter()) {
            *dst = *src;
        }
    }
}

/// Режим ipset-all.txt: пустой файл означает `any`.
pub fn ipset_status(lists_dir: &Path) -> &'static str {
    let path = lists_dir.join("ipset-all.txt");
    let Ok(text) = fs::read_to_string(&path) else {
        return "none";
    };
    if text.trim().is_empty() {
        "any"
    } else if text.contains("203.0.113.113/32") {
        "none"
    } else {
        "loaded"
    }
}

/// Возвращает ipset-all.txt, если прошлый DPI-тест оборвался и оставил резервную копию.
pub fn restore_interrupted_ipset(lists_dir: &Path) {
    let list = lists_dir.join("ipset-all.txt");
    let backup = lists_dir.join("ipset-all.test-backup.txt");
    if backup.exists() {
        let _ = fs::rename(&backup, &list);
    }
}

/// На время DPI-теста переключает ipset-all.txt в режим any и возвращает файл назад.
pub struct IpsetAnyGuard {
    list: PathBuf,
    backup: PathBuf,
    active: bool,
}

impl IpsetAnyGuard {
    pub fn arm(lists_dir: &Path) -> Self {
        let list = lists_dir.join("ipset-all.txt");
        let backup = lists_dir.join("ipset-all.test-backup.txt");
        if backup.exists() {
            let _ = fs::rename(&backup, &list);
        }
        if ipset_status(lists_dir) == "any" {
            return Self {
                list,
                backup,
                active: false,
            };
        }
        if list.exists() {
            let _ = fs::copy(&list, &backup);
        } else {
            let _ = fs::write(&backup, "");
        }
        let _ = fs::write(&list, "");
        Self {
            list,
            backup,
            active: true,
        }
    }
}

impl Drop for IpsetAnyGuard {
    fn drop(&mut self) {
        if !self.active {
            return;
        }
        if self.backup.exists() {
            let _ = fs::rename(&self.backup, &self.list);
        }
        self.active = false;
    }
}

const FALLBACK_SUITE: &[(&str, &str, &str, &str)] = &[
    ("US.GH-HPRN", "Self check", "🧠", "hyperion-cs.github.io"),
    ("PL.AKM-01", "Akamai", "🇵🇱", "www.mobil.com.se"),
    ("SE.AKM-01", "Akamai", "🇸🇪", "cdn.apple-mapkit.com"),
    ("DE.AWS-01", "AWS", "🇩🇪", "amplifon.com"),
    ("US.AWS-01", "AWS", "🇺🇸", "optout.aboutads.info"),
    ("US.CDN77-01", "CDN77", "🇺🇸", "cdn.eso.org"),
    ("CA.CF-01", "Cloudflare", "🇨🇦", "go.coveo.com"),
    ("CA.CF-02", "Cloudflare", "🇨🇦", "justice.gov"),
    ("US.CF-01", "Cloudflare", "🇺🇸", "img.wzstats.gg"),
    ("US.CF-02", "Cloudflare", "🇺🇸", "esm.sh"),
    ("FR.CNTB-01", "Contabo", "🇫🇷", "antoniotartaglia.it"),
    ("FR.CNTB-02", "Contabo", "🇫🇷", "test.aqiqa.org"),
    ("DE.DO-01", "DigitalOcean", "🇩🇪", "ui-arts.com"),
    ("UK.DO-01", "DigitalOcean", "🇬🇧", "app.thecuriositylibrary.com"),
    ("UK.DO-02", "DigitalOcean", "🇬🇧", "admin.survey54.com"),
    ("CA.FST-01", "Fastly", "🇨🇦", "ssl.p.jwpcdn.com"),
    ("US.FST-01", "Fastly", "🇺🇸", "www.jetblue.com"),
    ("US.FTBVM-01", "FT/BuyVM", "🇺🇸", "buyvm.net"),
    ("US.FTBVM-02", "FT/BuyVM", "🇺🇸", "box.pctechforhire.com"),
    ("LU.GCORE-01", "Gcore", "🇱🇺", "gcore.com"),
    ("US.GC-01", "Google Cloud", "🇺🇸", "api.usercentrics.eu"),
    ("US.GC-02", "Google Cloud", "🇺🇸", "widgets.reputation.com"),
    ("DE.HE-01", "Hetzner", "🇩🇪", "king.hr"),
    ("DE.HE-02", "Hetzner", "🇩🇪", "mail.server.apaone.com"),
    ("FI.HE-01", "Hetzner", "🇫🇮", "nioges.com"),
    ("FI.HE-02", "Hetzner", "🇫🇮", "ilmastodev.alfonsdigital.dev"),
    ("FI.HE-03", "Hetzner", "🇫🇮", "net4u.de"),
    ("US.MBCOM-01", "Melbicom", "🇺🇸", "ecchia.ecchidreams.com"),
    ("NL.MS-01", "Microsoft/Azure", "🇳🇱", "store.takeda.com"),
    ("ES.OR-01", "Oracle", "🇪🇸", "sh00065.hostgator.com"),
    ("SG.OR-01", "Oracle", "🇸🇬", "ged.com.sg"),
    ("FR.OVH-01", "OVH", "🇫🇷", "idg.srv-adbinfo.fr"),
    ("FR.OVH-02", "OVH", "🇫🇷", "itbility.pl"),
    ("NL.SW-01", "Scaleway", "🇳🇱", "tools.zorgoporde.nl"),
    ("DE.VLTR-01", "Vultr", "🇩🇪", "baltocode.com"),
    ("US.VLTR-01", "Vultr", "🇺🇸", "us.rudder.qntmnet.com"),
];

#[cfg(test)]
mod tests {
    use super::{
        classify_dpi_probe, fallback_suite, format_dpi_cell, ipset_status, suite_targets, DpiProbeMetrics,
        DpiVerdict, IpsetAnyGuard,
    };

    fn metrics(exit: i32, code: &str, up: u64, down: u64, time: f64) -> DpiProbeMetrics {
        DpiProbeMetrics {
            exit_code: exit,
            http_code: code.into(),
            up_bytes: up,
            down_bytes: down,
            time_total: time,
            stderr: String::new(),
        }
    }

    #[test]
    fn fallback_suite_is_not_empty() {
        let suite = fallback_suite();
        assert!(suite.len() >= 30);
        let targets = suite_targets(&suite);
        assert!(targets[0].key.contains("US.GH-HPRN"));
        assert!(targets.iter().any(|item| item.key.contains("US.CF-01")));
        assert!(targets.iter().all(|item| !item.key.contains("[US]") && !item.key.contains('[')));
    }

    #[test]
    fn likely_blocked_matches_flowseal_rule() {
        let verdict = classify_dpi_probe(&metrics(28, "000", 17_000, 0, 5.0), 5.0);
        assert_eq!(verdict, DpiVerdict::LikelyBlocked);
        let cell = format_dpi_cell(verdict, &metrics(28, "000", 17_000, 0, 5.0));
        assert!(cell.starts_with("DPI 16–20"));
    }

    #[test]
    fn unsupported_and_fail_are_short() {
        let mut unsup = metrics(35, "UNSUP", 0, 0, 0.2);
        unsup.stderr = "protocol not supported".into();
        assert_eq!(classify_dpi_probe(&unsup, 5.0), DpiVerdict::Unsupported);
        let fail = classify_dpi_probe(&metrics(7, "NA", 0, 0, 0.4), 5.0);
        assert_eq!(fail, DpiVerdict::Fail);
        assert_eq!(format_dpi_cell(fail, &metrics(7, "NA", 0, 0, 0.4)), "Сбой");
    }

    #[test]
    fn ipset_guard_restores_original_file() {
        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join("ipset-all.txt");
        std::fs::write(&list, "203.0.113.113/32\n").unwrap();
        {
            let _guard = IpsetAnyGuard::arm(dir.path());
            assert_eq!(ipset_status(dir.path()), "any");
        }
        assert_eq!(std::fs::read_to_string(&list).unwrap(), "203.0.113.113/32\n");
    }
}
