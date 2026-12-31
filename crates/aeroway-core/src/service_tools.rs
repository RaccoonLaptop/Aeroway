//! Сервисные операции Flowseal: IPSet, hosts, активные фейки и кэш Discord.

use crate::dpi::ipset_status;
use crate::error::{AerowayError, Result};
use crate::hidden_command::hidden_command;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const IPSET_URL: &str =
    "https://raw.githubusercontent.com/Flowseal/zapret-discord-youtube/refs/heads/main/.service/ipset-service.txt";
const HOSTS_URL: &str =
    "https://raw.githubusercontent.com/Flowseal/zapret-discord-youtube/refs/heads/main/.service/hosts";
const NONE_MARKER: &str = "203.0.113.113/32\n";

/// Состояние IPSet для экрана «Сервис».
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpsetState {
    pub mode: String,
    pub lines: usize,
    pub backup_present: bool,
}

/// Результат обновления ipset-all.txt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpsetUpdateResult {
    pub mode: String,
    pub lines: usize,
    pub message: String,
}

/// Проверка системного hosts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostsCheck {
    pub current: bool,
    pub message: String,
}

/// Результат обновления hosts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostsUpdateResult {
    pub updated: bool,
    pub opened_manual: bool,
    pub message: String,
}

/// Активные UDP-фейки.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveFakes {
    pub files: Vec<String>,
    pub discord: String,
    pub game: String,
}

/// Отчёт очистки кэша Discord.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscordCacheReport {
    pub found: bool,
    pub lines: Vec<String>,
    pub text: String,
}

pub fn ipset_state(lists_dir: &Path) -> IpsetState {
    let path = lists_dir.join("ipset-all.txt");
    let lines = fs::read_to_string(&path)
        .map(|text| text.lines().filter(|line| !line.trim().is_empty()).count())
        .unwrap_or(0);
    IpsetState {
        mode: ipset_status(lists_dir).to_string(),
        lines,
        backup_present: lists_dir.join("ipset-all.txt.backup").exists(),
    }
}

/// Переключает ipset-all.txt между loaded / none / any с бэкапом.
pub fn set_ipset_mode(lists_dir: &Path, mode: &str) -> Result<IpsetState> {
    fs::create_dir_all(lists_dir)?;
    let list = lists_dir.join("ipset-all.txt");
    let backup = lists_dir.join("ipset-all.txt.backup");
    let current = ipset_status(lists_dir);
    match mode {
        "none" => {
            if current == "loaded" && list.exists() {
                if backup.exists() {
                    fs::remove_file(&backup)?;
                }
                fs::rename(&list, &backup)?;
            }
            fs::write(&list, NONE_MARKER)?;
        }
        "any" => {
            if current == "loaded" && list.exists() && !backup.exists() {
                fs::copy(&list, &backup)?;
            }
            fs::write(&list, "")?;
        }
        "loaded" => {
            if backup.exists() {
                if list.exists() {
                    fs::remove_file(&list)?;
                }
                fs::rename(&backup, &list)?;
            } else if current != "loaded" {
                return Err(AerowayError::msg(
                    "нет резервной копии ipset-all.txt.backup. Сначала обновите IPSet.",
                ));
            }
        }
        _ => return Err(AerowayError::msg("неизвестный режим IPSet")),
    }
    Ok(ipset_state(lists_dir))
}

/// Скачивает актуальный ipset-service.txt в ipset-all.txt.
pub async fn update_ipset(lists_dir: &Path) -> Result<IpsetUpdateResult> {
    fs::create_dir_all(lists_dir)?;
    let text = download_text(IPSET_URL).await?;
    let list = lists_dir.join("ipset-all.txt");
    let backup = lists_dir.join("ipset-all.txt.backup");
    if ipset_status(lists_dir) == "loaded" && list.exists() {
        let _ = fs::copy(&list, &backup);
    }
    fs::write(&list, text)?;
    let state = ipset_state(lists_dir);
    Ok(IpsetUpdateResult {
        mode: state.mode,
        lines: state.lines,
        message: format!("IPSet обновлён: {} строк, режим loaded", state.lines),
    })
}

pub fn hosts_path() -> PathBuf {
    #[cfg(windows)]
    {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        PathBuf::from(root).join("System32").join("drivers").join("etc").join("hosts")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/etc/hosts")
    }
}

pub fn hosts_dir() -> PathBuf {
    hosts_path()
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostsEncoding {
    Utf8,
    Utf8Bom,
    Cp1251,
}

#[derive(Debug, Clone)]
pub struct HostsFile {
    pub text: String,
    pub encoding: HostsEncoding,
    pub newline: &'static str,
    pub raw: Vec<u8>,
}

/// Читает hosts как байты: UTF-8 или Windows-1251. UTF-16 и неизвестная кодировка дают ошибку.
pub fn read_hosts_file(path: &Path) -> Result<HostsFile> {
    let raw = fs::read(path).map_err(|err| AerowayError::msg(format!("не удалось прочитать hosts: {err}")))?;
    decode_hosts_bytes(&raw)
}

pub fn decode_hosts_bytes(raw: &[u8]) -> Result<HostsFile> {
    if raw.starts_with(&[0xFF, 0xFE]) || raw.starts_with(&[0xFE, 0xFF]) {
        return Err(AerowayError::msg(
            "hosts сохранён в UTF-16. Aeroway не перезаписывает файл, чтобы не стереть ваши записи.",
        ));
    }
    let (encoding, body) = if raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
        (HostsEncoding::Utf8Bom, &raw[3..])
    } else {
        (HostsEncoding::Utf8, raw)
    };
    let text = if let Ok(text) = std::str::from_utf8(body) {
        text.to_string()
    } else if encoding == HostsEncoding::Utf8 {
        let (decoded, _, had_errors) = encoding_rs::WINDOWS_1251.decode(body);
        if had_errors {
            return Err(AerowayError::msg(
                "hosts записан в неизвестной кодировке. Файл не изменён.",
            ));
        }
        return Ok(HostsFile {
            newline: detect_newline(&decoded),
            text: decoded.into_owned(),
            encoding: HostsEncoding::Cp1251,
            raw: raw.to_vec(),
        });
    } else {
        return Err(AerowayError::msg(
            "hosts записан в неизвестной кодировке. Файл не изменён.",
        ));
    };
    Ok(HostsFile {
        newline: detect_newline(&text),
        text,
        encoding,
        raw: raw.to_vec(),
    })
}

pub fn encode_hosts_text(text: &str, encoding: HostsEncoding) -> Result<Vec<u8>> {
    match encoding {
        HostsEncoding::Utf8 => Ok(text.as_bytes().to_vec()),
        HostsEncoding::Utf8Bom => {
            let mut out = vec![0xEF, 0xBB, 0xBF];
            out.extend_from_slice(text.as_bytes());
            Ok(out)
        }
        HostsEncoding::Cp1251 => {
            let (encoded, _, had_errors) = encoding_rs::WINDOWS_1251.encode(text);
            if had_errors {
                return Err(AerowayError::msg(
                    "не удалось сохранить hosts в Windows-1251 без потери символов",
                ));
            }
            Ok(encoded.into_owned())
        }
    }
}

fn detect_newline(text: &str) -> &'static str {
    if text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

/// Сверяет системный hosts с эталоном Flowseal по первой и последней строке.
pub async fn check_hosts() -> Result<HostsCheck> {
    let reference = download_text(HOSTS_URL).await?;
    let current = read_hosts_file(&hosts_path())?.text;
    let conflicts = hosts_conflicts_against(&current, &reference);
    let ok = conflicts.is_empty() && hosts_contains_reference(&current, &reference);
    Ok(HostsCheck {
        current: ok,
        message: if ok {
            "Актуален".into()
        } else if !conflicts.is_empty() {
            format!("есть конфликтующие записи: {}", conflicts.join(", "))
        } else {
            "Требует обновления".into()
        },
    })
}

/// Обновляет блок Flowseal в hosts, сохраняя чужие записи.
pub async fn update_hosts() -> Result<HostsUpdateResult> {
    let reference = download_text(HOSTS_URL).await?;
    let path = hosts_path();
    let current = read_hosts_file(&path)?;
    if hosts_is_clean(&current.text, &reference) {
        return Ok(HostsUpdateResult {
            updated: false,
            opened_manual: false,
            message: "Файл hosts уже актуален".into(),
        });
    }
    let backup = path.with_file_name("hosts.aeroway.bak");
    let merged = repair_hosts(&current.text, &reference, current.newline);
    let encoded = encode_hosts_text(&merged, current.encoding)?;
    match fs::write(&backup, &current.raw).and_then(|_| fs::write(&path, encoded)) {
        Ok(()) => Ok(HostsUpdateResult {
            updated: true,
            opened_manual: false,
            message: "hosts обновлён, резервная копия: hosts.aeroway.bak".into(),
        }),
        Err(_) => {
            let temp = std::env::temp_dir().join("aeroway-hosts.txt");
            fs::write(&temp, reference)?;
            open_path(&temp);
            open_path(&hosts_dir());
            Ok(HostsUpdateResult {
                updated: false,
                opened_manual: true,
                message: "Не хватает прав для записи hosts. Открыты скачанный файл и папка drivers\\etc.".into(),
            })
        }
    }
}

pub fn open_hosts_folder() -> Result<()> {
    open_path(&hosts_dir());
    Ok(())
}

/// Открывает папку данных Aeroway в системном проводнике.
pub fn open_data_folder(path: &Path) -> Result<()> {
    open_path(path);
    Ok(())
}

pub fn hosts_contains_reference(current: &str, reference: &str) -> bool {
    let lines: Vec<&str> = reference
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let Some(first) = lines.first() else {
        return true;
    };
    let last = lines.last().copied().unwrap_or(first);
    current.contains(first) && current.contains(last)
}

const HOSTS_BEGIN: &str = "# BEGIN Aeroway Flowseal hosts";
const HOSTS_END: &str = "# END Aeroway Flowseal hosts";

/// Эталон Flowseal на момент сборки. Строки этого блока не считаются конфликтом.
pub const FLOWSEAL_HOSTS: &str = "\
149.154.167.220 my.telegram.org
149.154.167.220 desktop.telegram.org
149.154.167.220 macos.telegram.org
149.154.167.220 oauth.telegram.org
149.154.167.220 oauth.tg.dev
149.154.167.220 cdn.telesco.pe
149.154.167.220 cdn1.telesco.pe
149.154.167.220 cdn2.telesco.pe
149.154.167.220 cdn3.telesco.pe
149.154.167.220 cdn4.telesco.pe
149.154.167.220 cdn5.telesco.pe
149.154.167.220 cdn6.telesco.pe
149.154.167.220 core.telegram.org
149.154.167.220 zws4.web.telegram.org
149.154.167.220 vesta.web.telegram.org
149.154.167.220 vesta-1.web.telegram.org
149.154.167.220 venus-1.web.telegram.org
149.154.167.220 telegram.me
149.154.167.220 telegram.dog
149.154.167.220 telegram.space
149.154.167.220 telesco.pe
149.154.167.220 tg.dev
149.154.167.220 telegram.org
149.154.167.220 t.me
149.154.167.220 api.telegram.org
149.154.167.220 td.telegram.org
149.154.167.220 venus.web.telegram.org
149.154.167.220 web.telegram.org
149.154.167.220 kws2-1.web.telegram.org
149.154.167.220 kws2.web.telegram.org
149.154.167.220 kws4-1.web.telegram.org
149.154.167.220 kws4.web.telegram.org
149.154.167.220 zws2-1.web.telegram.org
149.154.167.220 zws2.web.telegram.org
149.154.167.220 zws4-1.web.telegram.org
162.159.138.232 discord.com
162.159.137.232 discord.com
162.159.128.233 discord.com
162.159.135.232 discord.com
162.159.138.232 updates.discord.com
162.159.137.232 updates.discord.com
162.159.128.233 updates.discord.com
162.159.135.232 updates.discord.com
162.159.138.232 media.discordapp.net
162.159.137.232 media.discordapp.net
162.159.128.233 media.discordapp.net
162.159.135.232 media.discordapp.net
162.159.138.232 images-ext-1.discordapp.net
162.159.137.232 images-ext-1.discordapp.net
162.159.128.233 images-ext-1.discordapp.net
162.159.135.232 images-ext-1.discordapp.net
162.159.138.232 images-ext-2.discordapp.net
162.159.137.232 images-ext-2.discordapp.net
162.159.128.233 images-ext-2.discordapp.net
162.159.135.232 images-ext-2.discordapp.net
162.159.138.232 cdn.discordapp.com
162.159.137.232 cdn.discordapp.com
162.159.128.233 cdn.discordapp.com
162.159.135.232 cdn.discordapp.com
";

/// Вставляет или заменяет блок Flowseal, не затирая остальные записи.
pub fn merge_hosts(current: &str, reference: &str) -> String {
    merge_hosts_with_newline(current, reference, "\n")
}

/// Конфликтующие записи вне управляемого блока Flowseal.
pub fn hosts_conflicts(text: &str) -> Vec<String> {
    hosts_conflicts_against(text, FLOWSEAL_HOSTS)
}

pub fn hosts_conflicts_against(text: &str, reference: &str) -> Vec<String> {
    let allowed = reference_lines(reference);
    let mut hits = Vec::new();
    let mut in_block = false;
    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed == HOSTS_BEGIN {
            in_block = true;
            continue;
        }
        if in_block {
            if trimmed == HOSTS_END {
                in_block = false;
            }
            continue;
        }
        let line = trimmed.split('#').next().unwrap_or("").trim();
        if line.is_empty() || allowed.iter().any(|item| item == line) {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        for needle in ["youtube.com", "youtu.be", "googlevideo", "discord"] {
            if lower.contains(needle) && !hits.iter().any(|item| item == needle) {
                hits.push(needle.to_string());
            }
        }
    }
    hits
}

/// hosts зелёный, если нет конфликтов и эталон Flowseal уже на месте.
pub fn hosts_is_clean(text: &str, reference: &str) -> bool {
    hosts_conflicts_against(text, reference).is_empty() && hosts_contains_reference(text, reference)
}

/// Убирает конфликтующие строки и записывает актуальный блок Flowseal.
pub fn repair_hosts(current: &str, reference: &str, newline: &str) -> String {
    let allowed = reference_lines(reference);
    let mut kept = Vec::new();
    let mut in_block = false;
    for line in current.lines() {
        let trimmed = line.trim();
        if trimmed == HOSTS_BEGIN {
            in_block = true;
            continue;
        }
        if in_block {
            if trimmed == HOSTS_END {
                in_block = false;
            }
            continue;
        }
        let body = trimmed.split('#').next().unwrap_or("").trim();
        if !body.is_empty() && allowed.iter().any(|item| item == body) {
            continue;
        }
        let lower = body.to_ascii_lowercase();
        if !body.is_empty()
            && ["youtube.com", "youtu.be", "googlevideo", "discord"]
                .iter()
                .any(|needle| lower.contains(needle))
        {
            continue;
        }
        kept.push(line.to_string());
    }
    let mut text = kept.join(newline);
    if !text.is_empty() && !text.ends_with(newline) {
        text.push_str(newline);
    }
    merge_hosts_with_newline(&text, reference, newline)
}

fn reference_lines(reference: &str) -> Vec<String> {
    reference
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// То же слияние, но сохраняет исходные переводы строк Windows или Unix.
pub fn merge_hosts_with_newline(current: &str, reference: &str, newline: &str) -> String {
    let mut out = Vec::new();
    let mut skipping = false;
    for line in current.lines() {
        let trimmed = line.trim();
        if trimmed == HOSTS_BEGIN {
            skipping = true;
            continue;
        }
        if skipping {
            if trimmed == HOSTS_END {
                skipping = false;
            }
            continue;
        }
        out.push(line.to_string());
    }
    if !out.is_empty() && !out.last().map(|line| line.is_empty()).unwrap_or(true) {
        out.push(String::new());
    }
    out.push(HOSTS_BEGIN.into());
    out.extend(reference.lines().map(|line| line.to_string()));
    out.push(HOSTS_END.into());
    let mut text = out.join(newline);
    if !text.ends_with(newline) {
        text.push_str(newline);
    }
    text
}

pub fn list_active_fakes(bin_dir: &Path) -> ActiveFakes {
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(bin_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".bin") && !name.starts_with("ACTIVE_") {
                files.push(name.trim_end_matches(".bin").to_string());
            }
        }
    }
    files.sort();
    ActiveFakes {
        discord: match_active_fake(bin_dir, "ACTIVE_DISCORD_UDP.bin", &files),
        game: match_active_fake(bin_dir, "ACTIVE_GAME_UDP.bin", &files),
        files,
    }
}

pub fn replace_active_fake(bin_dir: &Path, kind: &str, fake_name: &str) -> Result<ActiveFakes> {
    let target = match kind {
        "discord" => "ACTIVE_DISCORD_UDP.bin",
        "game" => "ACTIVE_GAME_UDP.bin",
        _ => return Err(AerowayError::msg("неизвестный тип активного фейка")),
    };
    let source_name = if fake_name.ends_with(".bin") {
        fake_name.to_string()
    } else {
        format!("{fake_name}.bin")
    };
    if source_name.contains(['/', '\\']) || source_name.contains("..") || source_name.starts_with("ACTIVE_") {
        return Err(AerowayError::msg("недопустимое имя фейка"));
    }
    let source = bin_dir.join(&source_name);
    if !source.exists() {
        return Err(AerowayError::msg("файл фейка не найден"));
    }
    fs::copy(&source, bin_dir.join(target))?;
    Ok(list_active_fakes(bin_dir))
}

fn match_active_fake(bin_dir: &Path, active_name: &str, files: &[String]) -> String {
    let Ok(active_hash) = file_sha256(&bin_dir.join(active_name)) else {
        return "не найден".into();
    };
    for name in files {
        if file_sha256(&bin_dir.join(format!("{name}.bin"))).ok().as_deref() == Some(active_hash.as_str()) {
            return name.clone();
        }
    }
    "свой файл".into()
}

fn file_sha256(path: &Path) -> Result<String> {
    let bytes = fs::read(path)?;
    let digest = Sha256::digest(bytes);
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Чистит Cache, Code Cache и GPUCache у Discord / PTB / Canary / Development.
pub fn clear_discord_cache() -> DiscordCacheReport {
    let mut lines = Vec::new();
    let mut found = false;
    for (process, title, dir) in discord_installs() {
        if !dir.exists() {
            continue;
        }
        found = true;
        close_discord_process(process, title, &mut lines);
        for folder in ["Cache", "Code Cache", "GPUCache"] {
            let path = dir.join(folder);
            if !path.exists() {
                lines.push(format!("○ {title}: {folder} нет"));
                continue;
            }
            match fs::remove_dir_all(&path) {
                Ok(()) => lines.push(format!("✓ {title}: удалён {folder}")),
                Err(err) => lines.push(format!("✗ {title}: не удалось удалить {folder} ({err})")),
            }
        }
    }
    if !found {
        lines.push("✗ Установки Discord не найдены".into());
    }
    DiscordCacheReport {
        found,
        text: lines.join("\n"),
        lines,
    }
}

fn discord_installs() -> Vec<(&'static str, &'static str, PathBuf)> {
    let root = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    #[cfg(windows)]
    let root = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or(root);
    vec![
        ("Discord.exe", "Discord", root.join("discord")),
        ("DiscordPTB.exe", "Discord PTB", root.join("discordptb")),
        ("DiscordCanary.exe", "Discord Canary", root.join("discordcanary")),
        (
            "DiscordDevelopment.exe",
            "Discord Development",
            root.join("discorddevelopment"),
        ),
    ]
}

fn close_discord_process(process: &str, title: &str, lines: &mut Vec<String>) {
    #[cfg(windows)]
    {
        let running = crate::hidden_command::hidden_command_capture("tasklist")
            .args(["/FI", &format!("IMAGENAME eq {process}")])
            .output()
            .ok()
            .map(|output| String::from_utf8_lossy(&output.stdout).contains(process))
            .unwrap_or(false);
        if running {
            let ok = hidden_command("taskkill")
                .args(["/IM", process, "/F"])
                .status()
                .map(|status| status.success())
                .unwrap_or(false);
            if ok {
                lines.push(format!("✓ {title} закрыт"));
            } else {
                lines.push(format!("✗ не удалось закрыть {title}"));
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (process, title, lines);
    }
}

async fn download_text(url: &str) -> Result<String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .no_proxy()
        .user_agent("AerowayService/3.0")
        .build()
        .map_err(|err| AerowayError::msg(err.to_string()))?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|err| AerowayError::msg(format!("не удалось скачать список: {err}")))?;
    if !response.status().is_success() {
        return Err(AerowayError::msg(format!(
            "сервер вернул HTTP {}",
            response.status().as_u16()
        )));
    }
    response
        .text()
        .await
        .map_err(|err| AerowayError::msg(err.to_string()))
}

fn open_path(path: &Path) {
    #[cfg(windows)]
    {
        let _ = hidden_command("explorer").arg(path).status();
    }
    #[cfg(not(windows))]
    {
        let _ = hidden_command("xdg-open").arg(path).status();
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_hosts_bytes, merge_hosts, merge_hosts_with_newline, replace_active_fake, set_ipset_mode, HostsEncoding};
    use std::fs;

    #[test]
    fn ipset_switch_backs_up_loaded_list() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("ipset-all.txt"), "1.1.1.1\n8.8.8.8\n").unwrap();
        let none = set_ipset_mode(dir.path(), "none").unwrap();
        assert_eq!(none.mode, "none");
        assert!(dir.path().join("ipset-all.txt.backup").exists());
        let loaded = set_ipset_mode(dir.path(), "loaded").unwrap();
        assert_eq!(loaded.mode, "loaded");
        assert_eq!(
            fs::read_to_string(dir.path().join("ipset-all.txt")).unwrap(),
            "1.1.1.1\n8.8.8.8\n"
        );
    }

    #[test]
    fn hosts_merge_keeps_foreign_lines() {
        let current = "127.0.0.1 localhost\n1.2.3.4 old.example\n";
        let reference = "9.9.9.9 discord.com\n9.9.9.9 youtube.com\n";
        let merged = merge_hosts(current, reference);
        assert!(merged.contains("127.0.0.1 localhost"));
        assert!(merged.contains("9.9.9.9 discord.com"));
        let updated = merge_hosts(&merged, "8.8.8.8 discord.com\n8.8.8.8 youtube.com\n");
        assert!(updated.contains("127.0.0.1 localhost"));
        assert!(updated.contains("8.8.8.8 youtube.com"));
        assert!(!updated.contains("9.9.9.9 discord.com"));
        assert!(updated.contains("# BEGIN Aeroway Flowseal hosts"));
        let crlf = merge_hosts_with_newline("127.0.0.1 localhost\r\n", "9.9.9.9 discord.com\n", "\r\n");
        assert!(crlf.contains("\r\n"));
        assert!(!crlf.contains("localhost\n9"));
    }

    #[test]
    fn hosts_cp1251_keeps_user_comments() {
        let (encoded, _, _) = encoding_rs::WINDOWS_1251.encode("127.0.0.1 localhost\r\n# комментарий\r\n");
        let decoded = decode_hosts_bytes(&encoded).unwrap();
        assert_eq!(decoded.encoding, HostsEncoding::Cp1251);
        assert!(decoded.text.contains("комментарий"));
        assert_eq!(decoded.newline, "\r\n");
        assert_eq!(decoded.raw, encoded.as_ref());
    }

    #[test]
    fn active_fake_replace_copies_selected_bin() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("stun.bin"), b"aaa").unwrap();
        fs::write(dir.path().join("ACTIVE_DISCORD_UDP.bin"), b"bbb").unwrap();
        fs::write(dir.path().join("ACTIVE_GAME_UDP.bin"), b"ccc").unwrap();
        let state = replace_active_fake(dir.path(), "discord", "stun").unwrap();
        assert_eq!(state.discord, "stun");
        assert_eq!(fs::read(dir.path().join("ACTIVE_DISCORD_UDP.bin")).unwrap(), b"aaa");
    }
}
