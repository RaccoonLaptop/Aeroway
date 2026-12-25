use crate::admin;
use crate::bypass::BypassStatus;
use crate::paths::AerowayPaths;
use crate::windivert;
use serde::{Deserialize, Serialize};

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
    DiagnosticReport {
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
    }
}
