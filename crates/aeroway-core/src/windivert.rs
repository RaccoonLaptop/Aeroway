use crate::error::{AerowayError, Result};
use crate::hidden_command::hidden_command;
use crate::paths::AerowayPaths;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

const DLL: &str = "WinDivert.dll";
const STOCK_SYS: &str = "WinDivert64.sys";
const HIDE_SYS: &str = "Monkey64.sys";

/// Включает или выключает скрытие WinDivert пакетом bol-van (служба Monkey).
pub fn apply_hide(paths: &AerowayPaths, hide: bool) -> Result<()> {
    if !paths.preview {
        stop_driver_services();
    }
    let source = paths.windivert_dir.join(if hide { "hide" } else { "stock" });
    if !source.join(DLL).exists() {
        return Err(AerowayError::msg(
            "не найден пакет WinDivert. Проверьте папку windivert рядом с программой.",
        ));
    }
    fs::create_dir_all(&paths.bin_dir)?;
    if hide {
        copy_retry(&source.join(HIDE_SYS), &paths.bin_dir.join(HIDE_SYS))?;
        copy_retry(&source.join(DLL), &paths.bin_dir.join(DLL))?;
        delete_retry(&paths.bin_dir.join(STOCK_SYS))?;
    } else {
        copy_retry(&source.join(STOCK_SYS), &paths.bin_dir.join(STOCK_SYS))?;
        copy_retry(&source.join(DLL), &paths.bin_dir.join(DLL))?;
        delete_retry(&paths.bin_dir.join(HIDE_SYS))?;
        if !paths.preview {
            let _ = hidden_command("sc").args(["stop", "Monkey"]).status();
            let _ = hidden_command("sc").args(["delete", "Monkey"]).status();
        }
    }
    Ok(())
}

pub fn hide_is_active(bin_dir: &Path) -> bool {
    bin_dir.join(HIDE_SYS).exists() && !bin_dir.join(STOCK_SYS).exists()
}

pub fn stop_driver_services() {
    for name in ["zapret", "WinDivert", "WinDivert14", "Monkey"] {
        let _ = hidden_command("sc").args(["stop", name]).status();
    }
    thread::sleep(Duration::from_millis(250));
}

#[cfg(windows)]
const WIN_DIVERT_SERVICES: [&str; 3] = ["WinDivert", "WinDivert14", "Monkey"];

/// Останавливает зависшие службы WinDivert, WinDivert14 и Monkey.
///
/// Без прав администратора показывает один запрос UAC на все три службы.
pub fn stop_windivert_services() -> Result<String> {
    #[cfg(windows)]
    {
        if !crate::admin::is_elevated() {
            elevate_stop_windivert()?;
        } else {
            stop_windivert_direct();
        }
        thread::sleep(Duration::from_millis(800));
        let still_running: Vec<&str> = WIN_DIVERT_SERVICES
            .iter()
            .copied()
            .filter(|name| service_is_active(name))
            .collect();
        if still_running.is_empty() {
            Ok("Службы WinDivert остановлены".into())
        } else {
            Err(AerowayError::msg(format!(
                "не удалось остановить службы: {}",
                still_running.join(", ")
            )))
        }
    }
    #[cfg(not(windows))]
    {
        Err(AerowayError::msg(
            "остановка служб WinDivert доступна только на Windows",
        ))
    }
}

#[cfg(windows)]
fn stop_windivert_direct() {
    for name in WIN_DIVERT_SERVICES {
        let _ = hidden_command("sc").args(["stop", name]).status();
    }
}

#[cfg(windows)]
fn elevate_stop_windivert() -> Result<()> {
    let command = "sc stop WinDivert & sc stop WinDivert14 & sc stop Monkey & exit 0";
    let script = format!(
        "try {{ $p = Start-Process -FilePath \"$env:SystemRoot\\System32\\cmd.exe\" -ArgumentList '/c {command}' -Verb RunAs -Wait -PassThru -WindowStyle Hidden; if ($null -eq $p) {{ exit 1223 }}; exit 0 }} catch {{ exit 1223 }}"
    );
    let status = hidden_command("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .status()
        .map_err(|err| AerowayError::msg(format!("не удалось запросить права администратора: {err}")))?;
    if status.code() == Some(1223) || !status.success() {
        return Err(AerowayError::msg("запрос прав администратора отменён"));
    }
    Ok(())
}

#[cfg(windows)]
fn service_is_active(name: &str) -> bool {
    let Ok(output) = crate::hidden_command::hidden_command_capture("sc")
        .args(["query", name])
        .output()
    else {
        return false;
    };
    let text = String::from_utf8_lossy(&output.stdout).to_ascii_uppercase();
    text.contains("RUNNING") || text.contains("START_PENDING") || text.contains("STOP_PENDING")
}

fn copy_retry(from: &Path, to: &Path) -> Result<()> {
    for attempt in 0..8 {
        match fs::copy(from, to) {
            Ok(_) => return Ok(()),
            Err(err) if attempt < 7 => {
                tracing::warn!("повтор копирования {}: {err}", from.display());
                thread::sleep(Duration::from_millis(250));
            }
            Err(err) => return Err(err.into()),
        }
    }
    Ok(())
}

fn delete_retry(path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    for attempt in 0..8 {
        match fs::remove_file(path) {
            Ok(_) => return Ok(()),
            Err(_) if attempt < 7 => thread::sleep(Duration::from_millis(250)),
            Err(err) => return Err(err.into()),
        }
    }
    Ok(())
}
