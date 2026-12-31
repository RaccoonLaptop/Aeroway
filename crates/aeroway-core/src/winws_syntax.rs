//! Статический синтаксический анализатор аргументов `winws2`.
//!
//! Словарь опций, форматы значений и правила шаблонов взяты из
//! `docs/manual.md` проекта bol-van/zapret2. Сокращения `getopt_long_only`
//! не принимаются: обрезанный флаг сразу считается ошибкой.

use crate::game_filter::GameFilterState;
use crate::strategies::{expand_args, LaunchContext, Strategy};
use crate::youtube_ws::YoutubeWsMode;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Одна найденная ошибка синтаксиса.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SyntaxIssue {
    pub message: String,
    pub token: String,
    /// Номер строки в исходном списке аргументов, начиная с 1.
    pub line: usize,
    /// Индекс аргумента в исходном списке, начиная с 0.
    pub index: usize,
}

#[derive(Clone, Copy)]
enum Need {
    None,
    Required,
    Optional,
}

struct Opt {
    name: &'static str,
    need: Need,
}

/// Полный словарь опций `winws2`: общие параметры zapret2, applist и WinDivert.
const OPTIONS: &[Opt] = &[
    Opt { name: "debug", need: Need::Optional },
    Opt { name: "version", need: Need::None },
    Opt { name: "dry-run", need: Need::None },
    Opt { name: "comment", need: Need::Required },
    Opt { name: "intercept", need: Need::Required },
    Opt { name: "interpreter", need: Need::None },
    Opt { name: "lua-mods", need: Need::Required },
    Opt { name: "daemon", need: Need::None },
    Opt { name: "chdir", need: Need::Optional },
    Opt { name: "pidfile", need: Need::Required },
    Opt { name: "ready-fd", need: Need::Required },
    Opt { name: "ctrack-timeouts", need: Need::Required },
    Opt { name: "ctrack-disable", need: Need::Optional },
    Opt { name: "payload-disable", need: Need::Optional },
    Opt { name: "server", need: Need::Optional },
    Opt { name: "ipcache-lifetime", need: Need::Required },
    Opt { name: "ipcache-hostname", need: Need::Optional },
    Opt { name: "reasm-disable", need: Need::Optional },
    Opt { name: "writable", need: Need::Optional },
    Opt { name: "blob", need: Need::Required },
    Opt { name: "lua-init", need: Need::Required },
    Opt { name: "lua-gc", need: Need::Required },
    Opt { name: "new", need: Need::Optional },
    Opt { name: "skip", need: Need::None },
    Opt { name: "name", need: Need::Required },
    Opt { name: "template", need: Need::Optional },
    Opt { name: "cookie", need: Need::Optional },
    Opt { name: "import", need: Need::Required },
    Opt { name: "filter-l3", need: Need::Required },
    Opt { name: "filter-tcp", need: Need::Required },
    Opt { name: "filter-udp", need: Need::Required },
    Opt { name: "filter-icmp", need: Need::Required },
    Opt { name: "filter-ipp", need: Need::Required },
    Opt { name: "filter-l7", need: Need::Required },
    Opt { name: "ipset", need: Need::Required },
    Opt { name: "ipset-ip", need: Need::Required },
    Opt { name: "ipset-exclude", need: Need::Required },
    Opt { name: "ipset-exclude-ip", need: Need::Required },
    Opt { name: "hostlist", need: Need::Required },
    Opt { name: "hostlist-domains", need: Need::Required },
    Opt { name: "hostlist-exclude", need: Need::Required },
    Opt { name: "hostlist-exclude-domains", need: Need::Required },
    Opt { name: "hostlist-auto", need: Need::Required },
    Opt { name: "hostlist-auto-fail-threshold", need: Need::Required },
    Opt { name: "hostlist-auto-fail-time", need: Need::Required },
    Opt { name: "hostlist-auto-retrans-threshold", need: Need::Required },
    Opt { name: "hostlist-auto-retrans-reset", need: Need::Optional },
    Opt { name: "hostlist-auto-retrans-maxseq", need: Need::Required },
    Opt { name: "hostlist-auto-incoming-maxseq", need: Need::Required },
    Opt { name: "hostlist-auto-udp-out", need: Need::Required },
    Opt { name: "hostlist-auto-udp-in", need: Need::Required },
    Opt { name: "hostlist-auto-debug", need: Need::Required },
    Opt { name: "payload", need: Need::Required },
    Opt { name: "out-range", need: Need::Required },
    Opt { name: "in-range", need: Need::Required },
    Opt { name: "lua-desync", need: Need::Required },
    Opt { name: "applist", need: Need::Required },
    Opt { name: "filter-applist", need: Need::Required },
    Opt { name: "filter-applist-neg", need: Need::Optional },
    Opt { name: "filter-app-status", need: Need::Required },
    Opt { name: "wf-iface", need: Need::Required },
    Opt { name: "wf-l3", need: Need::Required },
    Opt { name: "wf-tcp", need: Need::Required },
    Opt { name: "wf-udp", need: Need::Required },
    Opt { name: "wf-tcp-in", need: Need::Required },
    Opt { name: "wf-tcp-out", need: Need::Required },
    Opt { name: "wf-udp-in", need: Need::Required },
    Opt { name: "wf-udp-out", need: Need::Required },
    Opt { name: "wf-tcp-empty", need: Need::Optional },
    Opt { name: "wf-icmp-in", need: Need::Required },
    Opt { name: "wf-icmp-out", need: Need::Required },
    Opt { name: "wf-ipp-in", need: Need::Required },
    Opt { name: "wf-ipp-out", need: Need::Required },
    Opt { name: "wf-raw-part", need: Need::Required },
    Opt { name: "wf-raw-filter", need: Need::Required },
    Opt { name: "wf-filter-lan", need: Need::Required },
    Opt { name: "wf-raw", need: Need::Required },
    Opt { name: "wf-dup-check", need: Need::Optional },
    Opt { name: "wf-priority", need: Need::Required },
    Opt { name: "wf-save", need: Need::Required },
    Opt { name: "ssid-filter", need: Need::Required },
    Opt { name: "ssid-filter-neg", need: Need::Optional },
    Opt { name: "nlm-filter", need: Need::Required },
    Opt { name: "nlm-filter-neg", need: Need::Optional },
    Opt { name: "nlm-list", need: Need::Optional },
];

const PAYLOADS: &[&str] = &[
    "all",
    "known",
    "unknown",
    "empty",
    "http_req",
    "http_reply",
    "tls_client_hello",
    "tls_server_hello",
    "xmpp_stream",
    "xmpp_starttls",
    "xmpp_proceed",
    "xmpp_features",
    "mtproto_initial",
    "bt_handshake",
    "quic_initial",
    "wireguard_initiation",
    "wireguard_response",
    "wireguard_cookie",
    "wireguard_keepalive",
    "dht",
    "utp_bt_handshake",
    "discord_ip_discovery",
    "stun",
    "dns_query",
    "dns_response",
    "dtls_client_hello",
    "dtls_server_hello",
    "ipv4",
    "ipv6",
    "icmp",
];

const L7_PROTOCOLS: &[&str] = &[
    "all", "known", "unknown", "http", "tls", "xmpp", "mtproto", "bt", "quic", "wireguard", "dht",
    "utp_bt", "discord", "stun", "dns", "dtls",
];

const FILE_OPTIONS: &[&str] = &[
    "hostlist",
    "hostlist-exclude",
    "hostlist-auto",
    "hostlist-auto-debug",
    "ipset",
    "ipset-exclude",
    "pidfile",
    "wf-save",
];

struct ExpandedArg {
    text: String,
    line: usize,
    index: usize,
    source: String,
}

/// Проверяет аргументы стратегии по словарю `winws2` и возвращает все ошибки.
pub fn analyze(
    args: &[String],
    bin_dir: &Path,
    lists_dir: &Path,
    lua_dir: &Path,
    game_filter: &GameFilterState,
    youtube_ws: YoutubeWsMode,
) -> Vec<SyntaxIssue> {
    let ctx = LaunchContext {
        bin_dir: bin_dir.to_path_buf(),
        lists_dir: lists_dir.to_path_buf(),
        lua_dir: lua_dir.to_path_buf(),
        game_filter: game_filter.clone(),
        youtube_ws,
    };
    let expanded = expand_with_origin(args, &ctx);
    let mut issues = Vec::new();
    check_tokens(&expanded, bin_dir, lists_dir, lua_dir, &mut issues);
    check_profiles(&expanded, &mut issues);
    issues
}

fn expand_with_origin(args: &[String], ctx: &LaunchContext) -> Vec<ExpandedArg> {
    let mut out = Vec::new();
    for (index, raw) in args.iter().enumerate() {
        let source = raw.trim().to_string();
        if source.is_empty() || source.starts_with('#') || source.starts_with("::") {
            continue;
        }
        let stub = Strategy {
            id: String::new(),
            name: String::new(),
            description: String::new(),
            tags: Vec::new(),
            recommended: false,
            personal: false,
            editable: false,
            builtin: false,
            overridden: false,
            engine: "winws2".into(),
            source: String::new(),
            args: vec![source.clone()],
        };
        for text in expand_args(&stub, ctx) {
            out.push(ExpandedArg {
                text,
                line: index + 1,
                index,
                source: source.clone(),
            });
        }
    }
    out
}

fn check_tokens(
    args: &[ExpandedArg],
    bin_dir: &Path,
    lists_dir: &Path,
    lua_dir: &Path,
    issues: &mut Vec<SyntaxIssue>,
) {
    for arg in args {
        if arg.text.matches('"').count() % 2 != 0 {
            push(issues, arg, format!("Строка {}: непарная кавычка.", arg.line));
            continue;
        }
        if arg.text.starts_with('@') {
            check_existing_file(issues, arg, arg.text.trim_start_matches('@'), bin_dir, lists_dir, lua_dir);
            continue;
        }
        let Some(flag) = arg.text.strip_prefix("--") else {
            push(
                issues,
                arg,
                format!(
                    "Строка {}: «{}» не является параметром winws2. Ожидается флаг вида --имя=значение.",
                    arg.line, arg.source
                ),
            );
            continue;
        };
        let (name, value) = match flag.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (flag, None),
        };
        let Some(opt) = OPTIONS.iter().find(|item| item.name == name) else {
            push(issues, arg, unknown_flag_message(arg.line, name));
            continue;
        };
        match (opt.need, value) {
            (Need::None, Some(_)) => push(
                issues,
                arg,
                format!("Строка {}: параметр --{name} не принимает значение.", arg.line),
            ),
            (Need::Required, None) | (Need::Required, Some("")) => push(
                issues,
                arg,
                missing_value_message(arg.line, name),
            ),
            (Need::Optional, Some("")) if matches!(name, "template" | "new" | "cookie") => push(
                issues,
                arg,
                missing_value_message(arg.line, name),
            ),
            (_, Some(value)) => check_value(issues, arg, name, value, bin_dir, lists_dir, lua_dir),
            (_, None) => {}
        }
    }
}

fn check_value(
    issues: &mut Vec<SyntaxIssue>,
    arg: &ExpandedArg,
    name: &str,
    value: &str,
    bin_dir: &Path,
    lists_dir: &Path,
    lua_dir: &Path,
) {
    let value = value.trim().trim_matches('"');
    match name {
        "filter-tcp" | "filter-udp" | "wf-tcp" | "wf-udp" | "wf-tcp-in" | "wf-tcp-out" | "wf-udp-in"
        | "wf-udp-out" => {
            if let Err(reason) = check_ports(value, matches!(name, "filter-tcp" | "filter-udp")) {
                push(
                    issues,
                    arg,
                    format!("Строка {}: некорректный список портов в --{name}: {reason}.", arg.line),
                );
            }
        }
        "payload" | "payload-disable" | "reasm-disable" => {
            if let Err(reason) = check_payloads(value, name != "payload") {
                push(
                    issues,
                    arg,
                    format!("Строка {}: некорректный --{name}: {reason}.", arg.line),
                );
            }
        }
        "filter-l7" => {
            if let Err(reason) = check_l7(value) {
                push(
                    issues,
                    arg,
                    format!("Строка {}: некорректный --filter-l7: {reason}.", arg.line),
                );
            }
        }
        "out-range" | "in-range" => {
            if let Err(reason) = check_range(value) {
                push(
                    issues,
                    arg,
                    format!("Строка {}: некорректный --{name}: {reason}.", arg.line),
                );
            }
        }
        "filter-l3" | "wf-l3" => {
            if value != "ipv4" && value != "ipv6" {
                push(
                    issues,
                    arg,
                    format!("Строка {}: --{name} принимает только ipv4 или ipv6.", arg.line),
                );
            }
        }
        "lua-desync" => {
            let func = value.split(':').next().unwrap_or("");
            if func.is_empty() || !func.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
                push(
                    issues,
                    arg,
                    format!("Строка {}: у --lua-desync должно быть имя Lua-функции.", arg.line),
                );
            }
        }
        "lua-init" => {
            if let Some(path) = value.strip_prefix('@') {
                check_lua_file(issues, arg, path, bin_dir, lists_dir, lua_dir);
            }
        }
        "blob" => check_blob(issues, arg, value, bin_dir, lists_dir, lua_dir),
        "wf-raw" | "wf-raw-part" | "wf-raw-filter" => {
            if let Some(path) = value.strip_prefix('@') {
                check_existing_file(issues, arg, path, bin_dir, lists_dir, lua_dir);
            }
        }
        other if FILE_OPTIONS.contains(&other) => {
            check_existing_file(issues, arg, value, bin_dir, lists_dir, lua_dir);
        }
        _ => {}
    }
}

fn check_profiles(args: &[ExpandedArg], issues: &mut Vec<SyntaxIssue>) {
    let mut templates: HashSet<String> = HashSet::new();
    let mut profile_name: Option<String> = None;
    let mut profile_is_template = false;
    let mut seen_profile_command = false;
    let mut previous_was_new = false;

    let close_profile = |templates: &mut HashSet<String>,
                         profile_name: &Option<String>,
                         profile_is_template: bool,
                         arg: &ExpandedArg,
                         issues: &mut Vec<SyntaxIssue>| {
        if profile_is_template {
            match profile_name {
                Some(name) if !name.is_empty() => {
                    templates.insert(name.clone());
                }
                _ => push(
                    issues,
                    arg,
                    format!(
                        "Строка {}: шаблон без имени. Задайте --template=<имя> или --name=<имя>.",
                        arg.line
                    ),
                ),
            }
        }
    };

    for arg in args {
        let Some(flag) = arg.text.strip_prefix("--") else {
            continue;
        };
        let (name, value) = match flag.split_once('=') {
            Some((name, value)) => (name, Some(value.trim())),
            None => (flag, None),
        };
        if name == "new" {
            if previous_was_new {
                push(
                    issues,
                    arg,
                    format!("Строка {}: два --new подряд оставляют пустой профиль.", arg.line),
                );
            }
            close_profile(
                &mut templates,
                &profile_name,
                profile_is_template,
                arg,
                issues,
            );
            profile_name = value.filter(|item| !item.is_empty()).map(str::to_string);
            profile_is_template = false;
            seen_profile_command = true;
            previous_was_new = true;
            continue;
        }
        previous_was_new = false;
        if name == "name" {
            if let Some(value) = value.filter(|item| !item.is_empty()) {
                profile_name = Some(value.to_string());
            }
            seen_profile_command = true;
        } else if name == "template" {
            // `--template=` без имени уже отклонено при разборе токена.
            if value != Some("") {
                profile_is_template = true;
                if let Some(value) = value.filter(|item| !item.is_empty()) {
                    profile_name = Some(value.to_string());
                }
            }
            seen_profile_command = true;
        } else if name == "import" {
            let imported = value.unwrap_or("");
            // Пустое `--import=` уже даёт одну ошибку при разборе токена.
            if !imported.is_empty() && !templates.contains(imported) {
                push(
                    issues,
                    arg,
                    format!(
                        "Строка {}: шаблон «{imported}» не найден. Сначала определите его через --template={imported} в предыдущем профиле.",
                        arg.line
                    ),
                );
            }
            seen_profile_command = true;
        } else if is_profile_option(name) {
            seen_profile_command = true;
        }
    }

    if let Some(last) = args.last() {
        if previous_was_new && seen_profile_command {
            push(
                issues,
                last,
                format!("Строка {}: пустой профиль в конце стратегии после --new.", last.line),
            );
        } else {
            close_profile(
                &mut templates,
                &profile_name,
                profile_is_template,
                last,
                issues,
            );
        }
    }
}

fn is_profile_option(name: &str) -> bool {
    matches!(
        name,
        "skip"
            | "cookie"
            | "filter-l3"
            | "filter-tcp"
            | "filter-udp"
            | "filter-icmp"
            | "filter-ipp"
            | "filter-l7"
            | "filter-mark"
            | "ipset"
            | "ipset-ip"
            | "ipset-exclude"
            | "ipset-exclude-ip"
            | "hostlist"
            | "hostlist-domains"
            | "hostlist-exclude"
            | "hostlist-exclude-domains"
            | "hostlist-auto"
            | "payload"
            | "out-range"
            | "in-range"
            | "lua-desync"
            | "filter-applist"
            | "filter-ssid"
    )
}

fn check_ports(value: &str, allow_star: bool) -> Result<(), String> {
    if value.is_empty() {
        return Err("список пуст".into());
    }
    for raw in value.split(',') {
        let mut item = raw.trim();
        if item.is_empty() {
            return Err("пустой элемент списка".into());
        }
        if let Some(rest) = item.strip_prefix('~') {
            item = rest;
        }
        if item == "*" {
            if allow_star {
                continue;
            }
            return Err("символ * допустим только в --filter-tcp и --filter-udp".into());
        }
        if let Some((start, end)) = item.split_once('-') {
            let start = parse_port(start)?;
            let end = parse_port(end)?;
            if start > end {
                return Err(format!("начало диапазона {start} больше конца {end}"));
            }
        } else {
            parse_port(item)?;
        }
    }
    Ok(())
}

fn parse_port(text: &str) -> Result<u16, String> {
    let port: u32 = text
        .parse()
        .map_err(|_| format!("«{text}» не является номером порта"))?;
    if !(1..=65535).contains(&port) {
        return Err(format!("порт {port} вне диапазона 1–65535"));
    }
    Ok(port as u16)
}

fn check_payloads(value: &str, allow_empty: bool) -> Result<(), String> {
    if value.is_empty() {
        return if allow_empty {
            Ok(())
        } else {
            Err("список пуст".into())
        };
    }
    for raw in value.split(',') {
        let mut item = raw.trim();
        if let Some(rest) = item.strip_prefix('~') {
            item = rest;
        }
        if item.is_empty() || !PAYLOADS.contains(&item) {
            return Err(format!("неизвестный тип «{raw}»"));
        }
    }
    Ok(())
}

fn check_l7(value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err("список пуст".into());
    }
    for raw in value.split(',') {
        let item = raw.trim();
        if !L7_PROTOCOLS.contains(&item) {
            return Err(format!("неизвестный протокол «{item}»"));
        }
    }
    Ok(())
}

fn check_range(value: &str) -> Result<(), String> {
    if value == "a" || value == "x" {
        return Ok(());
    }
    let bytes = value.as_bytes();
    let mut index = 0;
    let starts_with_bound = bytes.first().is_some_and(|ch| *ch == b'-' || *ch == b'<');
    if !starts_with_bound {
        index = parse_counter(bytes, index)?;
    }
    if index >= bytes.len() {
        return if starts_with_bound {
            Err("после знака границы нет счётчика".into())
        } else {
            Ok(())
        };
    }
    let separator = bytes[index];
    if separator != b'-' && separator != b'<' {
        return Err("ожидается -, < или режим a/x".into());
    }
    index += 1;
    if index >= bytes.len() {
        return if starts_with_bound {
            Err("нет верхней границы".into())
        } else {
            Ok(())
        };
    }
    parse_counter(bytes, index).and_then(|end| {
        if end == bytes.len() {
            Ok(())
        } else {
            Err("лишние символы после диапазона".into())
        }
    })
}

fn parse_counter(bytes: &[u8], mut index: usize) -> Result<usize, String> {
    let mode = *bytes.get(index).ok_or_else(|| "нет режима счётчика".to_string())?;
    if !matches!(mode, b'n' | b'd' | b'b' | b's' | b'p') {
        return Err(format!("неизвестный режим счётчика «{}»", mode as char));
    }
    index += 1;
    let start = index;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        index += 1;
    }
    if index == start {
        return Err("после режима счётчика нужно число".into());
    }
    Ok(index)
}

fn check_blob(
    issues: &mut Vec<SyntaxIssue>,
    arg: &ExpandedArg,
    value: &str,
    bin_dir: &Path,
    lists_dir: &Path,
    lua_dir: &Path,
) {
    let Some((name, spec)) = value.split_once(':') else {
        push(
            issues,
            arg,
            format!("Строка {}: --blob задаётся как имя:файл или имя:0xHEX.", arg.line),
        );
        return;
    };
    if name.is_empty() || spec.is_empty() {
        push(
            issues,
            arg,
            format!("Строка {}: у --blob пустое имя или значение.", arg.line),
        );
        return;
    }
    if is_hex_blob(spec) {
        return;
    }
    let path = spec
        .rsplit_once('@')
        .map(|(_, path)| path)
        .unwrap_or(spec);
    check_existing_file(issues, arg, path, bin_dir, lists_dir, lua_dir);
}

fn is_hex_blob(spec: &str) -> bool {
    let hex = spec.strip_prefix("0x").or_else(|| spec.strip_prefix("0X"));
    hex.is_some_and(|digits| !digits.is_empty() && digits.chars().all(|ch| ch.is_ascii_hexdigit()))
}

fn check_lua_file(
    issues: &mut Vec<SyntaxIssue>,
    arg: &ExpandedArg,
    value: &str,
    bin_dir: &Path,
    lists_dir: &Path,
    lua_dir: &Path,
) {
    let Some(path) = resolve_file(value, bin_dir, lists_dir, lua_dir) else {
        push(
            issues,
            arg,
            format!("Строка {}: не удалось разобрать путь Lua «{value}».", arg.line),
        );
        return;
    };
    let gz = PathBuf::from(format!("{}.gz", path.display()));
    if !path.exists() && !gz.exists() {
        push(
            issues,
            arg,
            format!("Строка {}: файл не найден: {}.", arg.line, path.display()),
        );
    }
}

fn check_existing_file(
    issues: &mut Vec<SyntaxIssue>,
    arg: &ExpandedArg,
    value: &str,
    bin_dir: &Path,
    lists_dir: &Path,
    lua_dir: &Path,
) {
    let value = value.trim().trim_matches('"').trim_start_matches('@');
    let Some(path) = resolve_file(value, bin_dir, lists_dir, lua_dir) else {
        push(
            issues,
            arg,
            format!("Строка {}: не удалось разобрать путь «{value}».", arg.line),
        );
        return;
    };
    if !path.exists() {
        push(
            issues,
            arg,
            format!("Строка {}: файл не найден: {}.", arg.line, path.display()),
        );
    }
}

fn resolve_file(value: &str, bin_dir: &Path, lists_dir: &Path, lua_dir: &Path) -> Option<PathBuf> {
    let value = value.trim().trim_matches('"');
    if value.is_empty() || is_hex_blob(value) {
        return None;
    }
    for (token, dir) in [("{bin}", bin_dir), ("{lists}", lists_dir), ("{lua}", lua_dir)] {
        if let Some(rest) = value.strip_prefix(token) {
            return Some(join_path(dir, rest));
        }
    }
    let path = PathBuf::from(value.replace('/', std::path::MAIN_SEPARATOR_STR));
    if path.is_absolute() || value.contains('/') || value.contains('\\') {
        Some(path)
    } else {
        Some(bin_dir.join(value))
    }
}

fn join_path(dir: &Path, rest: &str) -> PathBuf {
    let mut path = dir.to_path_buf();
    for part in rest.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        path.push(part);
    }
    path
}

fn missing_value_message(line: usize, name: &str) -> String {
    match name {
        "import" => format!("Строка {line}: параметр --import требует имя шаблона"),
        "template" => format!("Строка {line}: параметр --template требует имя шаблона"),
        "name" => format!("Строка {line}: параметр --name требует имя профиля"),
        _ => format!("Строка {line}: параметр --{name} требует значение."),
    }
}

fn unknown_flag_message(line: usize, name: &str) -> String {
    match nearest_flag(name) {
        Some(suggestion) => format!(
            "Строка {line}: неизвестный параметр «--{name}». Возможно, вы имели в виду «--{suggestion}»?"
        ),
        None => format!("Строка {line}: неизвестный параметр «--{name}»."),
    }
}

/// Находит исходную строку редактора для ошибки `winws2`.
///
/// Номер считается по тексту пользователя до разворачивания плейсхолдеров.
pub fn locate_source_issue(args: &[String], error: &str) -> (usize, usize, String) {
    let lower = error.to_lowercase();
    let mut best: Option<(usize, String)> = None;
    for (index, raw) in args.iter().enumerate() {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        let flag = token.split('=').next().unwrap_or(token);
        let mentioned = lower.contains(&token.to_lowercase())
            || (flag.starts_with("--") && lower.contains(&flag.to_lowercase()))
            || import_mentioned(token, &lower);
        if mentioned {
            best = Some((index, token.to_string()));
        }
    }
    match best {
        Some((index, token)) => (index + 1, index, token),
        None => (0, 0, String::new()),
    }
}

fn import_mentioned(token: &str, error: &str) -> bool {
    let Some(name) = token.strip_prefix("--import=") else {
        return false;
    };
    !name.is_empty() && error.contains(&format!("template '{name}'"))
}

fn nearest_flag(name: &str) -> Option<&'static str> {
    let mut best: Option<(&'static str, usize)> = None;
    for opt in OPTIONS {
        let distance = levenshtein(name, opt.name);
        if distance == 0 {
            continue;
        }
        let limit = if name.len() <= 4 { 1 } else { 3 };
        if distance <= limit && best.is_none_or(|(_, best_distance)| distance < best_distance) {
            best = Some((opt.name, distance));
        }
    }
    best.map(|(name, _)| name)
}

fn levenshtein(left: &str, right: &str) -> usize {
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();
    let mut prev: Vec<usize> = (0..=right.len()).collect();
    let mut current = vec![0; right.len() + 1];
    for (i, left_ch) in left.iter().enumerate() {
        current[0] = i + 1;
        for (j, right_ch) in right.iter().enumerate() {
            let cost = usize::from(left_ch != right_ch);
            current[j + 1] = (prev[j + 1] + 1).min(current[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut current);
    }
    prev[right.len()]
}

fn push(issues: &mut Vec<SyntaxIssue>, arg: &ExpandedArg, message: String) {
    issues.push(SyntaxIssue {
        message,
        token: arg.source.clone(),
        line: arg.line,
        index: arg.index,
    });
}
