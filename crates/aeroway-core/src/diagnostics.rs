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
        lines: Vec::new(),
        text: String::new(),
    };
    report.lines = format_lines(&report);
    report.text = report.lines.join("\n");
    report
}

/// Собирает понятный русский текст диагностики.
pub fn format_lines(report: &DiagnosticReport) -> Vec<String> {
    let mut lines = vec![
        if report.elevated {
            "✓ Права администратора: есть".into()
        } else {
            "✗ Нет прав администратора".into()
        },
        mark(report.winws2_present, "Движок winws2.exe: найден", "Движок winws2.exe: не найден"),
        mark(report.lists_present, "Списки доменов: найдены", "Списки доменов: не найдены"),
        mark(report.lua_present, "Lua-скрипты: найдены", "Lua-скрипты: не найдены"),
        if report.hide_active {
            "✓ Драйвер WinDivert: активно скрытие Monkey".into()
        } else {
            "✓ Драйвер WinDivert: штатный (скрытие Monkey выключено)".into()
        },
        mark(
            report.strategies_present,
            "Каталог стратегий: загружен",
            "Каталог стратегий: не найден",
        ),
    ];
    if report.bypass.running {
        let name = report
            .bypass
            .strategy_name
            .clone()
            .unwrap_or_else(|| "без имени".into());
        let mode = match report.bypass.mode {
            crate::bypass::LaunchMode::Service => "служба",
            crate::bypass::LaunchMode::Process => "процесс",
        };
        let pid = report
            .bypass
            .pid
            .map(|value| value.to_string())
            .unwrap_or_else(|| "—".into());
        let uptime = report
            .bypass
            .uptime_secs
            .map(|value| format!("{value} с"))
            .unwrap_or_else(|| "—".into());
        lines.push(format!(
            "● Обход: работает — {name} (режим {mode}, PID {pid}, аптайм {uptime})"
        ));
    } else {
        lines.push("○ Обход: остановлен".into());
    }
    for note in &report.notes {
        lines.push(format!("! {note}"));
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
