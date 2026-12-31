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
