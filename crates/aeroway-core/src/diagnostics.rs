use crate::admin;
use crate::bypass::BypassStatus;
use crate::paths::AerowayPaths;
use crate::windivert;
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use crate::hidden_command::hidden_command_capture;
#[cfg(windows)]
use std::path::Path;

/// Статус одной проверки диагностики.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Ok,
    Warn,
    Error,
    Info,
}

/// Одна проверка диагностики для интерфейса и копирования.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticCheck {
    pub id: String,
    pub name: String,
    pub status: CheckStatus,
    pub summary: String,
    #[serde(default)]
    pub detail: Option<String>,
}

/// Результат диагностики файлов и служб.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticReport {
    pub elevated: bool,
    pub winws2_present: bool,
    pub lists_present: bool,
    pub lua_present: bool,
    pub windivert_dll: bool,
    pub stock_driver: bool,
    pub hide_driver: bool,
    pub hide_active: bool,
    pub strategies_present: bool,
    pub bypass: BypassStatus,
    pub notes: Vec<String>,
    #[serde(default)]
    pub checks: Vec<DiagnosticCheck>,
    #[serde(default)]
    pub lines: Vec<String>,
    #[serde(default)]
    pub text: String,
}

pub fn run(paths: &AerowayPaths, bypass: BypassStatus) -> DiagnosticReport {
    let mut notes = Vec::new();
    let winws2_present = paths.winws2().exists() || paths.bin_dir.join("winws2.exe").exists();
    if !winws2_present {
        notes.push("Не найден winws2.exe. Добавьте папку программы в исключения антивируса.".into());
    }
    if !paths.lists_dir.join("list-general.txt").exists() {
        notes.push("Не найден lists/list-general.txt.".into());
    }
    if !paths.lua_dir.join("zapret-antidpi.lua").exists() {
        notes.push("Не найден lua/zapret-antidpi.lua.".into());
    }
    if !admin::is_elevated() {
        notes.push("Программа запущена без прав администратора. Обход не сможет открыть WinDivert.".into());
    }

    let checks = collect_checks(paths, &bypass, winws2_present);
    let mut report = DiagnosticReport {
        elevated: admin::is_elevated(),
        winws2_present,
        lists_present: paths.lists_dir.exists(),
        lua_present: paths.lua_dir.exists(),
        windivert_dll: paths.bin_dir.join("WinDivert.dll").exists(),
        stock_driver: paths.bin_dir.join("WinDivert64.sys").exists(),
        hide_driver: paths.bin_dir.join("Monkey64.sys").exists(),
        hide_active: windivert::hide_is_active(&paths.bin_dir),
        strategies_present: paths.strategies_json.exists(),
        bypass,
        notes,
        checks,
        lines: Vec::new(),
        text: String::new(),
    };
    report.lines = format_lines(&report);
    report.text = report.lines.join("\n");
    report
}

fn collect_checks(paths: &AerowayPaths, bypass: &BypassStatus, winws2_present: bool) -> Vec<DiagnosticCheck> {
    let mut checks = Vec::new();

    #[cfg(windows)]
    {
        checks.extend(windows_checks(paths, bypass));
    }
    #[cfg(not(windows))]
    {
        checks.push(check(
            "windows-only",
            "Системные проверки Windows",
            CheckStatus::Info,
            "доступны только на Windows",
            Some("BFE, прокси, TCP timestamps, Secure DNS, hosts и конфликтующие службы проверяются в установленной сборке.".into()),
        ));
    }

    #[cfg(not(windows))]
    checks.push(windivert_files_check(paths));
    checks.push(if admin::is_elevated() {
        check("admin", "Права администратора", CheckStatus::Ok, "есть", None)
    } else {
        check(
            "admin",
            "Права администратора",
            CheckStatus::Error,
            "нет прав администратора",
            Some("Обход не сможет открыть WinDivert.".into()),
        )
    });
    checks.push(file_check(
        "winws2",
        "Движок winws2.exe",
        winws2_present,
        "найден",
        "не найден",
    ));
    checks.push(list_files_check(paths));
    checks.push(lua_files_check(paths));
    checks.push(check(
        "strategies",
        "Каталог стратегий",
        if paths.strategies_json.exists() {
            CheckStatus::Ok
        } else {
            CheckStatus::Error
        },
        if paths.strategies_json.exists() {
            "загружен"
        } else {
            "не найден"
        },
        None,
    ));
    checks.push(bypass_check(bypass));
    checks
}

fn list_files_check(paths: &AerowayPaths) -> DiagnosticCheck {
    let required = [
        "list-general.txt",
        "list-google.txt",
        "list-exclude.txt",
        "ipset-all.txt",
        "ipset-exclude.txt",
    ];
    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|name| !paths.lists_dir.join(name).exists())
        .collect();
    if missing.is_empty() {
        check("lists", "Списки доменов", CheckStatus::Ok, "найдены", None)
    } else {
        check(
            "lists",
            "Списки доменов",
            CheckStatus::Error,
            "не хватает файлов",
            Some(missing.join(", ")),
        )
    }
}

fn lua_files_check(paths: &AerowayPaths) -> DiagnosticCheck {
    let required = ["blobs.lua", "zapret-lib.lua", "zapret-antidpi.lua"];
    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|name| !paths.lua_dir.join(name).exists())
        .collect();
    if missing.is_empty() {
        check("lua", "Lua-скрипты", CheckStatus::Ok, "найдены", None)
    } else {
        check(
            "lua",
            "Lua-скрипты",
            CheckStatus::Error,
            "не хватает файлов",
            Some(missing.join(", ")),
        )
    }
}

fn windivert_files_check(paths: &AerowayPaths) -> DiagnosticCheck {
    let dll = paths.bin_dir.join("WinDivert.dll").exists();
    let stock = paths.bin_dir.join("WinDivert64.sys").exists();
    let hide = paths.bin_dir.join("Monkey64.sys").exists();
    if dll && (stock || hide) {
        let summary = if hide && !stock {
            "скрытие Monkey активно"
        } else {
            "WinDivert64.sys на месте"
        };
        check("windivert-files", "WinDivert64.sys", CheckStatus::Ok, summary, None)
    } else {
        check(
            "windivert-files",
            "WinDivert64.sys",
            CheckStatus::Error,
            "файл не найден",
            Some("Нужны WinDivert.dll и WinDivert64.sys либо Monkey64.sys.".into()),
        )
    }
}

fn bypass_check(bypass: &BypassStatus) -> DiagnosticCheck {
    if bypass.running {
        let name = bypass.strategy_name.clone().unwrap_or_else(|| "без имени".into());
        let mode = match bypass.mode {
            crate::bypass::LaunchMode::Service => "служба",
            crate::bypass::LaunchMode::Process => "процесс",
        };
        let pid = bypass.pid.map(|value| value.to_string()).unwrap_or_else(|| "—".into());
        let uptime = bypass
            .uptime_secs
            .map(|value| format!("{value} с"))
            .unwrap_or_else(|| "—".into());
        check(
            "bypass",
            "Обход",
            CheckStatus::Ok,
            format!("работает — {name}"),
            Some(format!("режим {mode}, PID {pid}, аптайм {uptime}")),
        )
    } else {
        check("bypass", "Обход", CheckStatus::Info, "остановлен", None)
    }
}

#[cfg(windows)]
fn windows_checks(paths: &AerowayPaths, bypass: &BypassStatus) -> Vec<DiagnosticCheck> {
    let services = query_services();
    let processes = query_processes();
    vec![
        bfe_check(),
        proxy_check(),
        tcp_timestamps_check(),
        adguard_check(&processes),
        named_conflict_check(
            "killer",
            "Killer",
            &services,
            |name| name.to_ascii_lowercase().contains("killer"),
            "Killer конфликтует с обходом.",
        ),
        intel_connectivity_check(&services),
        checkpoint_check(&services),
        named_conflict_check(
            "smartbyte",
            "SmartByte",
            &services,
            |name| name.to_ascii_lowercase().contains("smartbyte"),
            "Отключите SmartByte в services.msc.",
        ),
        windivert_files_check(paths),
        foreign_bypass_check(paths, bypass, &services),
        windivert_conflict_check(bypass, &services),
        vpn_check(&services),
        secure_dns_check(),
        hosts_check(),
        process_conflict_check(bypass, &processes),
    ]
}

#[cfg(windows)]
fn bfe_check() -> DiagnosticCheck {
    match query_service_state("BFE") {
        ServiceState::Running => {
            check("bfe", "Base Filtering Engine", CheckStatus::Ok, "служба запущена", None)
        }
        ServiceState::Stopped => check(
            "bfe",
            "Base Filtering Engine",
            CheckStatus::Error,
            "служба не запущена",
            Some("BFE нужна WinDivert для перехвата пакетов.".into()),
        ),
        ServiceState::Missing => check(
            "bfe",
            "Base Filtering Engine",
            CheckStatus::Error,
            "служба не найдена",
            Some("BFE нужна WinDivert для перехвата пакетов.".into()),
        ),
    }
}

#[cfg(windows)]
fn proxy_check() -> DiagnosticCheck {
    let enabled = command_output(
        "reg",
        &[
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            "/v",
            "ProxyEnable",
        ],
    );
    let proxy_on = enabled.to_ascii_lowercase().contains("0x1");
    if !proxy_on {
        return check("proxy", "Системный прокси", CheckStatus::Ok, "выключен", None);
    }
    let server = command_output(
        "reg",
        &[
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            "/v",
            "ProxyServer",
        ],
    );
    let address = server
        .lines()
        .find(|line| line.to_ascii_lowercase().contains("proxyserver"))
        .and_then(|line| line.split_whitespace().last())
        .unwrap_or("адрес не указан");
    check(
        "proxy",
        "Системный прокси",
        CheckStatus::Warn,
        format!("включён: {address}"),
        Some("Проверьте адрес или отключите прокси, если он не нужен.".into()),
    )
}

#[cfg(windows)]
fn tcp_timestamps_check() -> DiagnosticCheck {
    let output = command_output("cmd", &["/C", "chcp 437 >nul && netsh interface tcp show global"]);
    let lower = output.to_ascii_lowercase();
    let timestamps_line = lower
        .lines()
        .find(|line| line.contains("timestamp"))
        .unwrap_or("");
    if timestamps_line.contains("enabled") || timestamps_line.contains("включ") {
        check("tcp-timestamps", "TCP timestamps", CheckStatus::Ok, "включены", None)
    } else if output.trim().is_empty() {
        check(
            "tcp-timestamps",
            "TCP timestamps",
            CheckStatus::Warn,
            "не удалось прочитать состояние",
            Some("Без timestamps часть стратегий работает хуже.".into()),
        )
    } else {
        check(
            "tcp-timestamps",
            "TCP timestamps",
            CheckStatus::Warn,
            "выключены",
            Some("Без timestamps часть стратегий работает хуже.".into()),
        )
    }
}

#[cfg(windows)]
fn adguard_check(processes: &[String]) -> DiagnosticCheck {
    if processes.iter().any(|name| name.eq_ignore_ascii_case("AdguardSvc.exe") || name.to_ascii_lowercase().contains("adguard")) {
        check(
            "adguard",
            "Adguard",
            CheckStatus::Error,
            "найден процесс Adguard",
            Some("Adguard может мешать Discord.".into()),
        )
    } else {
        check("adguard", "Adguard", CheckStatus::Ok, "не найден", None)
    }
}

#[cfg(windows)]
fn intel_connectivity_check(services: &[ServiceInfo]) -> DiagnosticCheck {
    let found = services.iter().any(|item| {
        let name = item.name.to_ascii_lowercase();
        let display = item.display.to_ascii_lowercase();
        display.contains("intel(r) connectivity network service")
            || name.contains("icps")
            || ((name.contains("intel") || display.contains("intel"))
                && (name.contains("connectivity") || display.contains("connectivity")))
    });
    if found {
        check(
            "intel-connectivity",
            "Intel Connectivity",
            CheckStatus::Error,
            "найдена конфликтующая служба",
            Some("Intel Connectivity Network Service конфликтует с обходом.".into()),
        )
    } else {
        check("intel-connectivity", "Intel Connectivity", CheckStatus::Ok, "не найдена", None)
    }
}

#[cfg(windows)]
fn checkpoint_check(services: &[ServiceInfo]) -> DiagnosticCheck {
    let found: Vec<String> = services
        .iter()
        .filter(|item| {
            let name = item.name.to_ascii_lowercase();
            name.contains("tracsrvwrapper") || name.contains("epwd")
        })
        .map(|item| item.name.clone())
        .collect();
    if found.is_empty() {
        check("checkpoint", "Check Point", CheckStatus::Ok, "не найден", None)
    } else {
        check(
            "checkpoint",
            "Check Point",
            CheckStatus::Error,
            "найдены конфликтующие службы",
            Some(found.join(", ")),
        )
    }
}

#[cfg(windows)]
fn named_conflict_check(
    id: &str,
    title: &str,
    services: &[ServiceInfo],
    matches: impl Fn(&str) -> bool,
    detail: &str,
) -> DiagnosticCheck {
    let found: Vec<String> = services
        .iter()
        .filter(|item| matches(&item.name) || matches(&item.display))
        .map(|item| item.name.clone())
        .collect();
    if found.is_empty() {
        check(id, title, CheckStatus::Ok, "не найден", None)
    } else {
        check(id, title, CheckStatus::Error, "найдены конфликтующие службы", Some(format!("{detail} {}", found.join(", "))))
    }
}

/// Включает TCP timestamps, как быстрое исправление в диагностике Flowseal.
pub fn enable_tcp_timestamps() -> crate::error::Result<()> {
    #[cfg(windows)]
    {
        let status = crate::hidden_command::hidden_command("netsh")
            .args(["interface", "tcp", "set", "global", "timestamps=enabled"])
            .status()
            .map_err(|err| crate::error::AerowayError::msg(format!("не удалось запустить netsh: {err}")))?;
        if status.success() {
            Ok(())
        } else {
            Err(crate::error::AerowayError::msg(
                "не удалось включить TCP timestamps. Нужны права администратора.",
            ))
        }
    }
    #[cfg(not(windows))]
    {
        Err(crate::error::AerowayError::msg(
            "включение TCP timestamps доступно только на Windows",
        ))
    }
}

#[cfg(windows)]
fn secure_dns_check() -> DiagnosticCheck {
    let output = command_output(
        "reg",
        &[
            "query",
            r"HKLM\SYSTEM\CurrentControlSet\Services\Dnscache\InterfaceSpecificParameters",
            "/s",
        ],
    );
    let enabled = output.lines().any(|line| {
        let lower = line.to_ascii_lowercase();
        if !lower.contains("dohflags") {
            return false;
        }
        lower
            .split_whitespace()
            .last()
            .and_then(|value| value.strip_prefix("0x").and_then(|hex| u32::from_str_radix(hex, 16).ok()).or_else(|| value.parse().ok()))
            .is_some_and(|flags| flags > 0)
    });
    if enabled {
        check("secure-dns", "Secure DNS", CheckStatus::Ok, "DoH настроен", None)
    } else {
        check(
            "secure-dns",
            "Secure DNS",
            CheckStatus::Warn,
            "системный DoH не найден",
            Some("Настройте защищённый DNS в браузере или в параметрах Windows.".into()),
        )
    }
}

#[cfg(windows)]
fn vpn_check(services: &[ServiceInfo]) -> DiagnosticCheck {
    let found: Vec<String> = services
        .iter()
        .filter(|item| {
            let name = item.name.to_ascii_lowercase();
            let display = item.display.to_ascii_lowercase();
            name.contains("vpn") || display.contains("vpn") || name.contains("happservice")
        })
        .map(|item| item.name.clone())
        .collect();
    if found.is_empty() {
        check("vpn", "VPN-службы", CheckStatus::Ok, "не найдены", None)
    } else {
        check(
            "vpn",
            "VPN-службы",
            CheckStatus::Warn,
            "найдены сторонние VPN",
            Some(format!("Отключите VPN на время обхода: {}", found.join(", "))),
        )
    }
}

#[cfg(windows)]
fn foreign_bypass_check(paths: &AerowayPaths, bypass: &BypassStatus, services: &[ServiceInfo]) -> DiagnosticCheck {
    let names = ["GoodbyeDPI", "discordfix_zapret", "winws1", "winws2", "zapret"];
    let mut found = Vec::new();
    for name in names {
        if let Some(service) = services.iter().find(|item| item.name.eq_ignore_ascii_case(name)) {
            let ours = name.eq_ignore_ascii_case("zapret")
                && !paths.preview
                && bypass.running
                && bypass.mode == crate::bypass::LaunchMode::Service;
            if !ours {
                found.push(service.name.clone());
            }
        }
    }
    if found.is_empty() {
        check("foreign-bypass", "Чужие службы обхода", CheckStatus::Ok, "не найдены", None)
    } else {
        check(
            "foreign-bypass",
            "Чужие службы обхода",
            CheckStatus::Warn,
            "найдены установленные службы",
            Some(found.join(", ")),
        )
    }
}

#[cfg(windows)]
fn windivert_conflict_check(bypass: &BypassStatus, services: &[ServiceInfo]) -> DiagnosticCheck {
    let active: Vec<String> = services
        .iter()
        .filter(|item| {
            matches!(item.name.to_ascii_lowercase().as_str(), "windivert" | "windivert14") && item.active
        })
        .map(|item| item.name.clone())
        .collect();
    if active.is_empty() {
        check("windivert-conflict", "Служба WinDivert", CheckStatus::Ok, "нет зависшего экземпляра", None)
    } else if bypass.running {
        check(
            "windivert-conflict",
            "Служба WinDivert",
            CheckStatus::Info,
            "используется текущим обходом",
            Some(active.join(", ")),
        )
    } else {
        check(
            "windivert-conflict",
            "Служба WinDivert",
            CheckStatus::Warn,
            "служба активна при остановленном обходе",
            Some(format!("Возможен зависший или чужой экземпляр: {}", active.join(", "))),
        )
    }
}

#[cfg(windows)]
fn hosts_check() -> DiagnosticCheck {
    let path = std::env::var("SystemRoot")
        .map(|root| Path::new(&root).join("System32").join("drivers").join("etc").join("hosts"))
        .unwrap_or_else(|_| Path::new(r"C:\Windows\System32\drivers\etc\hosts").to_path_buf());
    match crate::service_tools::read_hosts_file(&path) {
        Ok(file) => {
            let hits = crate::service_tools::hosts_conflicts(&file.text);
            let youtube = hits.iter().any(|item| item == "youtube.com" || item == "youtu.be");
            if hits.is_empty() {
                check("hosts", "Файл hosts", CheckStatus::Ok, "нет записей youtube.com и youtu.be", None)
            } else if youtube {
                check(
                    "hosts",
                    "Файл hosts",
                    CheckStatus::Warn,
                    "есть записи youtube.com или youtu.be",
                    Some(hits.join(", ")),
                )
            } else {
                check(
                    "hosts",
                    "Файл hosts",
                    CheckStatus::Warn,
                    "есть записи, которые ломают обход",
                    Some(hits.join(", ")),
                )
            }
        }
        Err(err) => check(
            "hosts",
            "Файл hosts",
            CheckStatus::Warn,
            err.to_string(),
            Some(path.display().to_string()),
        ),
    }
}

#[cfg(windows)]
fn process_conflict_check(bypass: &BypassStatus, processes: &[String]) -> DiagnosticCheck {
    let mut problems = Vec::new();
    if processes.iter().any(|name| name.eq_ignore_ascii_case("winws.exe")) {
        problems.push("winws.exe".to_string());
    }
    if processes.iter().any(|name| name.eq_ignore_ascii_case("goodbyedpi.exe")) {
        problems.push("goodbyedpi.exe".to_string());
    }
    let winws2 = processes.iter().any(|name| name.eq_ignore_ascii_case("winws2.exe"));
    if winws2 && !bypass.running {
        problems.push("чужой winws2.exe".to_string());
    }
    if problems.is_empty() {
        let summary = if winws2 { "работает winws2.exe Aeroway" } else { "конфликтующих процессов нет" };
        check("processes", "Процессы обхода", CheckStatus::Ok, summary, None)
    } else {
        check(
            "processes",
            "Процессы обхода",
            CheckStatus::Error,
            "найдены конфликтующие процессы",
            Some(problems.join(", ")),
        )
    }
}

/// Ищет в hosts записи discord/youtube/googlevideo вне блока Flowseal.
pub fn hosts_conflicts(text: &str) -> Vec<String> {
    crate::service_tools::hosts_conflicts(text)
}

#[cfg(windows)]
#[derive(Debug, Clone)]
struct ServiceInfo {
    name: String,
    display: String,
    active: bool,
}

#[cfg(windows)]
enum ServiceState {
    Running,
    Stopped,
    Missing,
}

#[cfg(windows)]
fn query_service_state(name: &str) -> ServiceState {
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_MANAGER_CONNECT,
        SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_STATUS,
    };

    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return ServiceState::Missing;
        }
        let service = OpenServiceW(scm, wide.as_ptr(), SERVICE_QUERY_STATUS);
        if service.is_null() {
            CloseServiceHandle(scm);
            return ServiceState::Missing;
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
        if ok == 0 {
            ServiceState::Stopped
        } else if status.dwCurrentState == SERVICE_RUNNING {
            ServiceState::Running
        } else {
            ServiceState::Stopped
        }
    }
}

#[cfg(windows)]
fn query_services() -> Vec<ServiceInfo> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_MORE_DATA};
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, EnumServicesStatusExW, OpenSCManagerW, ENUM_SERVICE_STATUS_PROCESSW,
        SC_ENUM_PROCESS_INFO, SC_MANAGER_ENUMERATE_SERVICE, SERVICE_DRIVER, SERVICE_RUNNING,
        SERVICE_STATE_ALL, SERVICE_STOP_PENDING, SERVICE_WIN32,
    };

    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ENUMERATE_SERVICE);
        if scm.is_null() {
            return Vec::new();
        }
        let mut resume = 0u32;
        let mut buffer = vec![0u64; 8 * 1024];
        let mut services = Vec::new();
        loop {
            let mut needed = 0u32;
            let mut returned = 0u32;
            let ok = EnumServicesStatusExW(
                scm,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32 | SERVICE_DRIVER,
                SERVICE_STATE_ALL,
                buffer.as_mut_ptr().cast::<u8>(),
                (buffer.len() * std::mem::size_of::<u64>()) as u32,
                &mut needed,
                &mut returned,
                &mut resume,
                std::ptr::null(),
            );
            let entries = buffer.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>();
            for index in 0..returned as usize {
                let entry = &*entries.add(index);
                let state = entry.ServiceStatusProcess.dwCurrentState;
                services.push(ServiceInfo {
                    name: wide_ptr_to_string(entry.lpServiceName),
                    display: wide_ptr_to_string(entry.lpDisplayName),
                    active: state == SERVICE_RUNNING || state == SERVICE_STOP_PENDING,
                });
            }
            if ok != 0 {
                break;
            }
            if GetLastError() != ERROR_MORE_DATA {
                break;
            }
            let words = (needed as usize).div_ceil(std::mem::size_of::<u64>());
            if words > buffer.len() {
                buffer.resize(words, 0);
            }
        }
        CloseServiceHandle(scm);
        services
    }
}

#[cfg(windows)]
fn wide_ptr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
    }
}

#[cfg(windows)]
fn query_processes() -> Vec<String> {
    let output = command_output("tasklist", &["/FO", "CSV", "/NH"]);
    output
        .lines()
        .filter_map(|line| {
            let name = line.trim().trim_start_matches('"');
            name.split('"').next().map(|value| value.to_string())
        })
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(windows)]
fn command_output(program: &str, args: &[&str]) -> String {
    let mut cmd = hidden_command_capture(program);
    cmd.args(args);
    match cmd.output() {
        Ok(output) => {
            let stdout = decode_windows_output(&output.stdout);
            if stdout.trim().is_empty() {
                decode_windows_output(&output.stderr)
            } else {
                stdout
            }
        }
        Err(_) => String::new(),
    }
}

#[cfg(windows)]
fn decode_windows_output(bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    let (decoded, _, _) = encoding_rs::IBM866.decode(bytes);
    decoded.into_owned()
}

fn file_check(id: &str, name: &str, ok: bool, yes: &str, no: &str) -> DiagnosticCheck {
    check(
        id,
        name,
        if ok { CheckStatus::Ok } else { CheckStatus::Error },
        if ok { yes } else { no },
        None,
    )
}

fn check(
    id: &str,
    name: &str,
    status: CheckStatus,
    summary: impl Into<String>,
    detail: Option<String>,
) -> DiagnosticCheck {
    DiagnosticCheck {
        id: id.into(),
        name: name.into(),
        status,
        summary: summary.into(),
        detail,
    }
}

/// Помечает hosts устаревшим, если эталон Flowseal уже не совпадает с файлом.
pub fn mark_hosts_outdated(report: &mut DiagnosticReport) {
    if let Some(hosts) = report.checks.iter_mut().find(|item| item.id == "hosts") {
        if hosts.status == CheckStatus::Ok {
            hosts.status = CheckStatus::Warn;
            hosts.summary = "файл устарел".into();
            hosts.detail = Some("Эталон Flowseal в hosts отсутствует или отличается.".into());
        }
    }
    report.lines = format_lines(report);
    report.text = report.lines.join("\n");
}

/// Собирает понятный русский текст диагностики.
pub fn format_lines(report: &DiagnosticReport) -> Vec<String> {
    if report.checks.is_empty() {
        return legacy_lines(report);
    }
    report.checks.iter().map(format_check).collect()
}

fn format_check(check: &DiagnosticCheck) -> String {
    let icon = match check.status {
        CheckStatus::Ok => "✓",
        CheckStatus::Warn => "⚠",
        CheckStatus::Error => "✗",
        CheckStatus::Info => "○",
    };
    match &check.detail {
        Some(detail) if !detail.is_empty() => {
            format!("{icon} {}: {} — {detail}", check.name, check.summary)
        }
        _ => format!("{icon} {}: {}", check.name, check.summary),
    }
}

fn legacy_lines(report: &DiagnosticReport) -> Vec<String> {
    let mut lines = vec![
        if report.elevated {
            "✓ Права администратора: есть".into()
        } else {
            "✗ Нет прав администратора".into()
        },
        mark(report.winws2_present, "Движок winws2.exe: найден", "Движок winws2.exe: не найден"),
        mark(report.lists_present, "Списки доменов: найдены", "Списки доменов: не найдены"),
        mark(report.lua_present, "Lua-скрипты: найдены", "Lua-скрипты: не найдены"),
        mark(
            report.strategies_present,
            "Каталог стратегий: загружен",
            "Каталог стратегий: не найден",
        ),
    ];
    if report.bypass.running {
        lines.push("✓ Обход: работает".into());
    } else {
        lines.push("○ Обход: остановлен".into());
    }
    lines
}

fn mark(ok: bool, yes: &str, no: &str) -> String {
    if ok {
        format!("✓ {yes}")
    } else {
        format!("✗ {no}")
    }
}

#[cfg(test)]
mod tests {
    use super::hosts_conflicts;

    #[test]
    fn hosts_conflicts_finds_discord_and_youtube() {
        let text = "127.0.0.1 localhost\n0.0.0.0 youtube.com\n# discord.com ignored\n1.2.3.4 googlevideo.com\n";
        let hits = hosts_conflicts(text);
        assert!(hits.iter().any(|item| item == "youtube.com"));
        assert!(hits.iter().any(|item| item == "googlevideo"));
        assert!(!hits.iter().any(|item| item == "discord"));
    }

    #[test]
    fn hosts_repair_clears_conflicts_and_keeps_flowseal_block() {
        let reference = "162.159.138.232 discord.com\n162.159.135.232 cdn.discordapp.com\n";
        let broken = "127.0.0.1 localhost\r\n0.0.0.0 youtube.com\r\n0.0.0.0 discord.com\r\n162.159.138.232 discord.com\r\n";
        assert!(!crate::service_tools::hosts_conflicts_against(broken, reference).is_empty());
        let fixed = crate::service_tools::repair_hosts(broken, reference, "\r\n");
        assert!(fixed.contains("\r\n"));
        assert!(fixed.contains("127.0.0.1 localhost"));
        assert!(!fixed.contains("0.0.0.0 youtube.com"));
        assert!(!fixed.contains("0.0.0.0 discord.com"));
        assert!(crate::service_tools::hosts_conflicts_against(&fixed, reference).is_empty());
        assert!(crate::service_tools::hosts_is_clean(&fixed, reference));
    }
}
