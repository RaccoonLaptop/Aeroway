slint::include_modules!();

mod home_bg;

use aeroway_core::admin;
use aeroway_core::engine::Engine;
use aeroway_core::game_filter::GameFilterState;
use aeroway_core::test_runner::{TestMode, TestRequest};
use aeroway_core::youtube_ws::YoutubeWsMode;
use slint::{Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{TrayIconBuilder, TrayIconEvent};

fn matches_query(name: &str, description: &str, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    format!("{name} {description}").to_lowercase().contains(&q)
}

const TELEGRAM_URL: &str = "https://t.me/AerowayUI";
const GITHUB_URL: &str = "https://github.com/RaccoonLaptop/Aeroway";
const DONATE_URL: &str = "https://raccoonlaptop.github.io/Aeroway/donate.html";

fn open_external(url: &str) -> anyhow::Result<()> {
    match url {
        TELEGRAM_URL | GITHUB_URL | DONATE_URL => {}
        _ => anyhow::bail!("недопустимая ссылка"),
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::process::Command::new("xdg-open").arg(url).spawn()?;
    }
    Ok(())
}

fn format_uptime(secs: u64) -> String {
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}")
}

fn badge_for(personal: bool, result: Option<&aeroway_core::test_runner::StrategyTestResult>) -> String {
    if let Some(result) = result {
        if let Some(rank) = result.rank.filter(|rank| *rank <= 3) {
            return format!("Топ {rank} · {}%", result.pass_percent);
        }
        return match result.avg_ping_ms {
            Some(ping) => format!("{}% · {ping} мс", result.pass_percent),
            None => format!("{}%", result.pass_percent),
        };
    }
    if personal {
        "Авторская".into()
    } else {
        String::new()
    }
}

fn summary_for(result: Option<&aeroway_core::test_runner::StrategyTestResult>) -> String {
    match result {
        Some(result) => {
            let ping = result
                .avg_ping_ms
                .map(|ms| format!("{ms} мс"))
                .unwrap_or_else(|| "пинг —".into());
            if let Some(rank) = result.rank.filter(|rank| *rank <= 3) {
                format!("Топ {rank} · {}% · {ping}", result.pass_percent)
            } else {
                format!("{}% · {ping}", result.pass_percent)
            }
        }
        None => "Не тестировалась".into(),
    }
}

fn to_strategy_items(engine: &Engine, selected_for_test: &[String]) -> Vec<StrategyItem> {
    engine
        .snapshot()
        .map(|snap| {
            snap.strategies
                .into_iter()
                .map(|s| {
                    let result = snap.test.results.iter().find(|row| row.strategy_id == s.id);
                    StrategyItem {
                        id: s.id.clone().into(),
                        name: s.name.into(),
                        description: s.description.into(),
                        personal: s.personal,
                        selected_for_test: selected_for_test.iter().any(|id| id == &s.id),
                        badge: badge_for(s.personal, result).into(),
                        summary: summary_for(result).into(),
                        rank: result.and_then(|row| row.rank).unwrap_or(0) as i32,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn format_diagnostics(report: &aeroway_core::diagnostics::DiagnosticReport) -> String {
    let yn = |ok: bool| if ok { "да" } else { "нет" };
    let mut lines = vec![
        format!("Права администратора: {}", yn(report.elevated)),
        format!("winws2: {}", yn(report.winws2_present)),
        format!("strategies.json: {}", yn(report.strategies_present)),
        format!("Списки: {}", yn(report.lists_present)),
        format!("Lua: {}", yn(report.lua_present)),
        format!("WinDivert.dll: {}", yn(report.windivert_dll)),
        format!("WinDivert64.sys: {}", yn(report.stock_driver)),
        format!("Monkey64.sys: {}", yn(report.hide_driver)),
        format!("Скрытие Monkey активно: {}", yn(report.hide_active)),
        format!(
            "Обход: {}",
            if report.bypass.running {
                "работает"
            } else {
                "остановлен"
            }
        ),
    ];
    if report.notes.is_empty() {
        lines.push("Замечаний нет.".into());
    } else {
        lines.push("Замечания:".into());
        lines.extend(report.notes.iter().map(|note| format!("• {note}")));
    }
    lines.join("\n")
}

fn refresh(ui: &AerowayWindow, engine: &Engine, selected_for_test: &[String]) {
    if let Ok(snap) = engine.snapshot() {
        ui.set_running(snap.bypass.running);
        ui.set_test_running(snap.test.running);
        let connect_status = if snap.bypass.running {
            format!(
                "Подключено · {}",
                format_uptime(snap.bypass.uptime_secs.unwrap_or(0))
            )
        } else {
            "Отключено".into()
        };
        ui.set_connect_status(connect_status.into());
        ui.set_status_text(
            if snap.bypass.running {
                "Подключено".into()
            } else {
                "Отключено".into()
            },
        );
        ui.set_version_text(format!("v{} · winws2", snap.version).into());
        ui.set_autostart(snap.settings.autostart);
        ui.set_hide_windivert(snap.hide_windivert);
        ui.set_run_as_service(snap.settings.run_as_service);
        ui.set_net_live(snap.net.live_label.into());
        ui.set_net_ceiling(snap.net.ceiling_label.into());
        ui.set_youtube_ws(snap.youtube_ws.as_str().into());
        ui.set_youtube_index(match snap.youtube_ws {
            YoutubeWsMode::Disabled => 0,
            YoutubeWsMode::WsFake => 1,
            YoutubeWsMode::WsDisorder => 2,
            YoutubeWsMode::WsDisorder2 => 3,
        });
        ui.set_game_filter_mode(snap.game_filter.mode.clone().into());
        ui.set_game_filter_index(match snap.game_filter.mode.as_str() {
            "all" => 1,
            "tcp" => 2,
            "udp" => 3,
            _ => 0,
        });
        ui.set_game_filter_ports(
            format!(
                "TCP {} · UDP {}",
                snap.game_filter.tcp_range, snap.game_filter.udp_range
            )
            .into(),
        );
        let items = to_strategy_items(engine, selected_for_test);
        let filter = ui.get_filter_mode();
        let strategy_query = ui.get_strategy_query();
        let test_query = ui.get_test_query();
        let visible = items
            .iter()
            .filter(|item| match filter {
                1 => item.rank > 0 && item.rank <= 3,
                2 => item.personal,
                _ => true,
            })
            .filter(|item| {
                matches_query(
                    item.name.as_str(),
                    item.description.as_str(),
                    strategy_query.as_str(),
                )
            })
            .cloned()
            .collect::<Vec<_>>();
        let test_items = items
            .iter()
            .filter(|item| matches_query(item.name.as_str(), item.description.as_str(), test_query.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        if let Some(selected) = items.iter().find(|item| item.id == ui.get_selected_id()) {
            ui.set_selected_badge(selected.badge.clone());
            ui.set_selected_summary(selected.summary.clone());
        }
        ui.set_strategy_count(items.len() as i32);
        ui.set_selected_count(selected_for_test.len() as i32);
        ui.set_strategies(ModelRc::new(VecModel::from(items)));
        ui.set_visible_strategies(ModelRc::new(VecModel::from(visible)));
        ui.set_test_strategies(ModelRc::new(VecModel::from(test_items)));
        if let Some(name) = snap.bypass.strategy_name.clone() {
            ui.set_active_strategy(name.into());
        } else {
            ui.set_active_strategy(ui.get_selected_name());
        }
        let list_query = ui.get_list_query().to_lowercase();
        let selected_list = ui
            .get_list_names()
            .row_data(ui.get_list_index() as usize)
            .unwrap_or_default();
        let list_names = snap
            .lists
            .into_iter()
            .map(|l| l.name)
            .filter(|name| list_query.is_empty() || name.to_lowercase().contains(&list_query))
            .collect::<Vec<_>>();
        let next_index = list_names
            .iter()
            .position(|name| name == selected_list.as_str())
            .unwrap_or(0);
        ui.set_list_index(next_index as i32);
        ui.set_list_names(ModelRc::new(VecModel::from(
            list_names
                .into_iter()
                .map(SharedString::from)
                .collect::<Vec<_>>(),
        )));
        let results = snap
            .test
            .results
            .into_iter()
            .map(|row| {
                let mut groups = Vec::new();
                for check in &row.checks {
                    if !groups.iter().any(|(group, _): &(String, bool)| group == &check.group) {
                        let ok = row
                            .checks
                            .iter()
                            .filter(|item| item.group == check.group)
                            .all(|item| item.ok);
                        groups.push((check.group.clone(), ok));
                    }
                }
                let checks = groups
                    .into_iter()
                    .map(|(group, ok)| CheckBadge {
                        label: group.into(),
                        ok,
                    })
                    .collect::<Vec<_>>();
                ResultItem {
                    id: row.strategy_id.into(),
                    name: row.strategy_name.into(),
                    place: row
                        .rank
                        .filter(|rank| *rank <= 3)
                        .map(|rank| format!("Топ {rank}"))
                        .unwrap_or_else(|| "—".into())
                        .into(),
                    pass: format!("{}%", row.pass_percent).into(),
                    pass_ratio: (row.pass_percent as f32 / 100.0).clamp(0.06, 1.0),
                    ping: row
                        .avg_ping_ms
                        .map(|ms| format!("{ms} мс"))
                        .unwrap_or_else(|| "—".into())
                        .into(),
                    checks: ModelRc::new(VecModel::from(checks)),
                }
            })
            .collect::<Vec<_>>();
        ui.set_results(ModelRc::new(VecModel::from(results)));
        let progress = if snap.test.total == 0 {
            0.0
        } else {
            snap.test.current_index as f32 / snap.test.total as f32
        };
        ui.set_test_progress(progress);
        ui.set_test_percent((progress * 100.0).round() as i32);
        let test_message = if snap.test.running {
            snap.test
                .current_strategy
                .as_ref()
                .map(|current| format!("Сейчас: {current}"))
                .unwrap_or_else(|| {
                    if snap.test.message.is_empty() {
                        "Подготовка теста".into()
                    } else {
                        snap.test.message.clone()
                    }
                })
        } else if snap.test.message.is_empty() {
            "Тест ещё не запускался".into()
        } else {
            snap.test.message.clone()
        };
        ui.set_test_message(test_message.into());
    }
}

fn toast(ui: &AerowayWindow, text: &str) {
    ui.set_toast_text(text.into());
    ui.set_toast_visible(true);
    let ui_weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(2400), move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_toast_visible(false);
        }
    });
}

fn main() -> anyhow::Result<()> {
    if admin::relaunch_elevated_if_needed() {
        return Ok(());
    }

    #[cfg(target_os = "linux")]
    {
        let _ = gtk::init();
    }

    let engine = Arc::new(Engine::load()?);
    let ui = AerowayWindow::new()?;
    if let Ok(page) = std::env::var("AEROWAY_PAGE") {
        if let Ok(index) = page.parse::<i32>() {
            ui.set_page(index);
        }
    }
    if let Ok(mode) = std::env::var("AEROWAY_TEST_MODE") {
        ui.set_test_mode(mode.into());
    }
    let selected_for_test = Rc::new(RefCell::new(Vec::<String>::new()));

    if let Ok(snap) = engine.snapshot() {
        ui.set_selected_id(snap.settings.last_strategy.clone().into());
        if let Some(strategy) = snap.strategies.iter().find(|s| s.id == snap.settings.last_strategy) {
            ui.set_selected_name(strategy.name.clone().into());
        }
        if let Some(first) = snap.lists.first() {
            if let Ok(text) = engine.read_list(&first.name) {
                ui.set_list_lines(text.lines().filter(|l| !l.trim().is_empty()).count() as i32);
                ui.set_list_text(text.into());
            }
        }
    }
    refresh(&ui, &engine, &selected_for_test.borrow());

    ui.on_navigate({
        let ui = ui.as_weak();
        move |page| {
            if let Some(ui) = ui.upgrade() {
                ui.set_page(page);
            }
        }
    });

    ui.on_select_strategy({
        let ui = ui.as_weak();
        let engine = engine.clone();
        move |id| {
            if let Some(ui) = ui.upgrade() {
                ui.set_selected_id(id.clone());
                if let Ok(snap) = engine.snapshot() {
                    if let Some(strategy) = snap.strategies.iter().find(|s| s.id == id.as_str()) {
                        ui.set_selected_name(strategy.name.clone().into());
                    }
                }
            }
        }
    });

    ui.on_toggle_connect({
        let ui = ui.as_weak();
        let engine = engine.clone();
        let selected_for_test = selected_for_test.clone();
        move || {
            if let Some(ui) = ui.upgrade() {
                let result = if ui.get_running() {
                    engine.stop().map(|_| "Обход остановлен".to_string())
                } else {
                    engine
                        .start(ui.get_selected_id().as_str())
                        .map(|_| format!("Запущена стратегия {}", ui.get_selected_name()))
                };
                match result {
                    Ok(msg) => toast(&ui, &msg),
                    Err(err) => toast(&ui, &err.to_string()),
                }
                refresh(&ui, &engine, &selected_for_test.borrow());
            }
        }
    });

    ui.on_apply_strategy({
        let ui = ui.as_weak();
        let engine = engine.clone();
        let selected_for_test = selected_for_test.clone();
        move |id| {
            if let Some(ui) = ui.upgrade() {
                match engine.start(id.as_str()) {
                    Ok(_) => toast(&ui, "Стратегия применена"),
                    Err(err) => toast(&ui, &err.to_string()),
                }
                refresh(&ui, &engine, &selected_for_test.borrow());
            }
        }
    });

    ui.on_set_autostart({
        let ui = ui.as_weak();
        let engine = engine.clone();
        move |enabled| {
            if let Err(err) = engine.set_autostart(enabled) {
                if let Some(ui) = ui.upgrade() {
                    toast(&ui, &err.to_string());
                }
            }
        }
    });

    ui.on_set_hide({
        let ui = ui.as_weak();
        let engine = engine.clone();
        let selected_for_test = selected_for_test.clone();
        move |hide| {
            if let Some(ui) = ui.upgrade() {
                match engine.set_hide_windivert(hide) {
                    Ok(()) => toast(&ui, "Настройка WinDivert обновлена"),
                    Err(err) => toast(&ui, &err.to_string()),
                }
                refresh(&ui, &engine, &selected_for_test.borrow());
            }
        }
    });

    ui.on_set_service({
        let engine = engine.clone();
        move |enabled| {
            let _ = engine.set_run_as_service(enabled);
        }
    });

    ui.on_set_game_filter({
        let ui = ui.as_weak();
        let engine = engine.clone();
        let selected_for_test = selected_for_test.clone();
        move |index| {
            let mode = match index {
                1 => "all",
                2 => "tcp",
                3 => "udp",
                _ => "disabled",
            };
            if let Some(ui) = ui.upgrade() {
                let current = engine
                    .snapshot()
                    .map(|snap| snap.game_filter)
                    .unwrap_or_default();
                match engine.set_game_filter(GameFilterState {
                    mode: mode.into(),
                    tcp_range: current.tcp_range,
                    udp_range: current.udp_range,
                }) {
                    Ok(()) => toast(&ui, "Режим Game Filter сохранён"),
                    Err(err) => toast(&ui, &err.to_string()),
                }
                refresh(&ui, &engine, &selected_for_test.borrow());
            }
        }
    });

    ui.on_set_youtube({
        let ui = ui.as_weak();
        let engine = engine.clone();
        move |index| {
            let mode = match index {
                0 => YoutubeWsMode::Disabled,
                1 => YoutubeWsMode::WsFake,
                3 => YoutubeWsMode::WsDisorder2,
                _ => YoutubeWsMode::WsDisorder,
            };
            if let Some(ui) = ui.upgrade() {
                match engine.set_youtube_ws(mode) {
                    Ok(()) => toast(&ui, "Режим YouTube WS сохранён"),
                    Err(err) => toast(&ui, &err.to_string()),
                }
            }
        }
    });

    ui.on_select_list({
        let ui = ui.as_weak();
        let engine = engine.clone();
        move |index| {
            if let Some(ui) = ui.upgrade() {
                let names = ui.get_list_names();
                if let Some(name) = names.row_data(index as usize) {
                    if let Ok(text) = engine.read_list(name.as_str()) {
                        ui.set_list_lines(text.lines().filter(|l| !l.trim().is_empty()).count() as i32);
                        ui.set_list_text(text.into());
                    }
                }
            }
        }
    });

    ui.on_save_list({
        let ui = ui.as_weak();
        let engine = engine.clone();
        move || {
            if let Some(ui) = ui.upgrade() {
                let names = ui.get_list_names();
                if let Some(name) = names.row_data(ui.get_list_index() as usize) {
                    match engine.write_list(name.as_str(), ui.get_list_text().as_str()) {
                        Ok(()) => toast(&ui, "Список сохранён"),
                        Err(err) => toast(&ui, &err.to_string()),
                    }
                }
            }
        }
    });

    ui.on_set_filter({
        let ui = ui.as_weak();
        let engine = engine.clone();
        let selected_for_test = selected_for_test.clone();
        move |mode| {
            if let Some(ui) = ui.upgrade() {
                ui.set_filter_mode(mode);
                refresh(&ui, &engine, &selected_for_test.borrow());
            }
        }
    });

    ui.on_query_changed({
        let ui = ui.as_weak();
        let engine = engine.clone();
        let selected_for_test = selected_for_test.clone();
        move || {
            if let Some(ui) = ui.upgrade() {
                refresh(&ui, &engine, &selected_for_test.borrow());
            }
        }
    });

    ui.on_select_all_test({
        let ui = ui.as_weak();
        let engine = engine.clone();
        let selected_for_test = selected_for_test.clone();
        move || {
            if let Ok(snap) = engine.snapshot() {
                *selected_for_test.borrow_mut() = snap.strategies.into_iter().map(|s| s.id).collect();
            }
            if let Some(ui) = ui.upgrade() {
                refresh(&ui, &engine, &selected_for_test.borrow());
            }
        }
    });

    ui.on_clear_test({
        let ui = ui.as_weak();
        let engine = engine.clone();
        let selected_for_test = selected_for_test.clone();
        move || {
            selected_for_test.borrow_mut().clear();
            if let Some(ui) = ui.upgrade() {
                refresh(&ui, &engine, &selected_for_test.borrow());
            }
        }
    });

    ui.on_reset_list({
        let ui = ui.as_weak();
        let engine = engine.clone();
        move || {
            if let Some(ui) = ui.upgrade() {
                let names = ui.get_list_names();
                if let Some(name) = names.row_data(ui.get_list_index() as usize) {
                    if let Ok(text) = engine.read_list(name.as_str()) {
                        ui.set_list_text(text.into());
                    }
                }
            }
        }
    });

    ui.on_toggle_test_strategy({
        let ui = ui.as_weak();
        let engine = engine.clone();
        let selected_for_test = selected_for_test.clone();
        move |id| {
            {
                let mut selected = selected_for_test.borrow_mut();
                if let Some(pos) = selected.iter().position(|x| x == id.as_str()) {
                    selected.remove(pos);
                } else {
                    selected.push(id.to_string());
                }
            }
            if let Some(ui) = ui.upgrade() {
                refresh(&ui, &engine, &selected_for_test.borrow());
            }
        }
    });

    ui.on_start_test({
        let ui = ui.as_weak();
        let engine = engine.clone();
        let selected_for_test = selected_for_test.clone();
        move |mode| {
            let engine = engine.clone();
            let ui_weak = ui.clone();
            let ids = selected_for_test.borrow().clone();
            let request = TestRequest {
                mode: match mode.as_str() {
                    "full" => TestMode::Full,
                    "custom" => TestMode::Custom,
                    _ => TestMode::Quick,
                },
                strategy_ids: if mode == "custom" { ids.clone() } else { Vec::new() },
            };
            if mode == "custom" && request.strategy_ids.is_empty() {
                if let Some(ui) = ui_weak.upgrade() {
                    toast(&ui, "Выберите хотя бы одну стратегию");
                }
                return;
            }
            if let Some(ui) = ui_weak.upgrade() {
                toast(&ui, "Тест запущен");
                ui.set_test_message("Тест запущен".into());
            }
            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().expect("runtime");
                let _ = rt.block_on(engine.run_test(request));
                let _ = slint::invoke_from_event_loop({
                    let engine = engine.clone();
                    move || {
                        if let Some(ui) = ui_weak.upgrade() {
                            refresh(&ui, &engine, &ids);
                            toast(&ui, "Тест завершён");
                        }
                    }
                });
            });
        }
    });

    ui.on_stop_test({
        let ui = ui.as_weak();
        let engine = engine.clone();
        move || {
            engine.cancel_test();
            if let Some(ui) = ui.upgrade() {
                toast(&ui, "Остановка теста");
            }
        }
    });

    ui.on_apply_result({
        let ui = ui.as_weak();
        let engine = engine.clone();
        let selected_for_test = selected_for_test.clone();
        move |id| {
            if let Some(ui) = ui.upgrade() {
                match engine.start(id.as_str()) {
                    Ok(_) => toast(&ui, "Стратегия применена"),
                    Err(err) => toast(&ui, &err.to_string()),
                }
                refresh(&ui, &engine, &selected_for_test.borrow());
            }
        }
    });

    ui.on_run_diagnostics({
        let ui = ui.as_weak();
        let engine = engine.clone();
        move || {
            if let Some(ui) = ui.upgrade() {
                let report = engine.diagnostics();
                ui.set_diagnostics_text(format_diagnostics(&report).into());
                toast(&ui, "Диагностика завершена");
            }
        }
    });

    ui.on_copy_diagnostics({
        let ui = ui.as_weak();
        move || {
            if let Some(ui) = ui.upgrade() {
                let text = ui.get_diagnostics_text();
                match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text.to_string())) {
                    Ok(()) => toast(&ui, "Диагностика скопирована"),
                    Err(err) => toast(&ui, &format!("Не удалось скопировать: {err}")),
                }
            }
        }
    });

    ui.on_open_telegram({
        let ui = ui.as_weak();
        move || {
            if let Some(ui) = ui.upgrade() {
                if let Err(err) = open_external(TELEGRAM_URL) {
                    toast(&ui, &err.to_string());
                }
            }
        }
    });

    ui.on_open_github({
        let ui = ui.as_weak();
        move || {
            if let Some(ui) = ui.upgrade() {
                if let Err(err) = open_external(GITHUB_URL) {
                    toast(&ui, &err.to_string());
                }
            }
        }
    });

    ui.on_open_donate({
        let ui = ui.as_weak();
        move || {
            if let Some(ui) = ui.upgrade() {
                if let Err(err) = open_external(DONATE_URL) {
                    toast(&ui, &err.to_string());
                }
            }
        }
    });

    ui.on_check_updates({
        let ui = ui.as_weak();
        let engine = engine.clone();
        move || {
            let engine = engine.clone();
            let ui_weak = ui.clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().expect("runtime");
                let message = match rt.block_on(engine.check_update()) {
                    Ok(Some(manifest)) => format!("Доступна версия {}", manifest.version),
                    Ok(None) => "Установлена актуальная версия".into(),
                    Err(err) => err.to_string(),
                };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak.upgrade() {
                        toast(&ui, &message);
                    }
                });
            });
        }
    });

    let timer = slint::Timer::default();
    {
        let ui_weak = ui.as_weak();
        let engine = engine.clone();
        let selected_for_test = selected_for_test.clone();
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(250),
            move || {
                if let Some(ui) = ui_weak.upgrade() {
                    refresh(&ui, &engine, &selected_for_test.borrow());
                }
            },
        );
    }

    let tray_menu = Menu::new();
    let toggle = MenuItem::new("Включить / выключить", true, None);
    let open = MenuItem::new("Открыть окно", true, None);
    let quit = MenuItem::new("Выход", true, None);
    let toggle_id = toggle.id().clone();
    let open_id = open.id().clone();
    let quit_id = quit.id().clone();
    tray_menu.append(&toggle)?;
    tray_menu.append(&open)?;
    tray_menu.append(&quit)?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(tray_menu))
        .with_tooltip("Aeroway")
        .build();
    if let Err(err) = &tray {
        eprintln!("не удалось создать значок в трее: {err}");
    }

    let pulse_timer = slint::Timer::default();
    {
        let ui_weak = ui.as_weak();
        pulse_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(900),
            move || {
                if let Some(ui) = ui_weak.upgrade() {
                    if ui.window().is_visible() {
                        ui.set_pulse(!ui.get_pulse());
                    }
                }
            },
        );
    }

    let bg_timer = slint::Timer::default();
    {
        let ui_weak = ui.as_weak();
        let engine_bg = engine.clone();
        let started = std::time::Instant::now();
        let shown_flow = Rc::new(RefCell::new(0.0f64));
        let last_frame = Rc::new(RefCell::new(started));
        bg_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(33),
            move || {
                let Some(ui) = ui_weak.upgrade() else {
                    return;
                };
                if !ui.window().is_visible() || ui.get_page() != 0 {
                    return;
                }
                let now = std::time::Instant::now();
                let dt = now.duration_since(*last_frame.borrow()).as_secs_f64().clamp(0.001, 0.05);
                *last_frame.borrow_mut() = now;
                let Ok(snap) = engine_bg.snapshot() else {
                    return;
                };
                let target = if snap.bypass.running {
                    snap.net.flow.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                {
                    let mut flow = shown_flow.borrow_mut();
                    *flow += (target - *flow) * (1.0 - (-dt * 4.0).exp());
                }
                let size = ui.window().size();
                let width = size.width.saturating_sub(248).max(1);
                let height = size.height.max(1);
                ui.set_home_bg(home_bg::render_home_background(
                    width,
                    height,
                    started.elapsed().as_secs_f64() * 1000.0,
                    *shown_flow.borrow(),
                    snap.bypass.running,
                    &snap.net,
                ));
                ui.set_net_live(snap.net.live_label.into());
                ui.set_net_ceiling(snap.net.ceiling_label.into());
            },
        );
    }

    let tray_timer = slint::Timer::default();
    {
        let ui_weak = ui.as_weak();
        let engine_tray = engine.clone();
        tray_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(120),
            move || {
                if let Ok(event) = MenuEvent::receiver().try_recv() {
                    if event.id == quit_id {
                        let _ = engine_tray.stop();
                        let _ = slint::quit_event_loop();
                    } else if event.id == open_id {
                        if let Some(ui) = ui_weak.upgrade() {
                            let _ = ui.show();
                        }
                    } else if event.id == toggle_id {
                        if engine_tray.snapshot().map(|s| s.bypass.running).unwrap_or(false) {
                            let _ = engine_tray.stop();
                        } else if let Ok(snap) = engine_tray.snapshot() {
                            let _ = engine_tray.start(&snap.settings.last_strategy);
                        }
                    }
                }
                if let Ok(TrayIconEvent::Click { .. }) = TrayIconEvent::receiver().try_recv() {
                    if let Some(ui) = ui_weak.upgrade() {
                        let _ = ui.show();
                    }
                }
            },
        );
    }

    if let Ok(path) = std::env::var("AEROWAY_SCREENSHOT") {
        ui.show()?;
        let ui_weak = ui.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(2200), move || {
            if let Some(ui) = ui_weak.upgrade() {
                match ui.window().take_snapshot() {
                    Ok(buffer) => {
                        if let Err(err) = image::save_buffer(
                            &path,
                            buffer.as_bytes(),
                            buffer.width(),
                            buffer.height(),
                            image::ColorType::Rgba8,
                        ) {
                            eprintln!("не удалось сохранить снимок: {err}");
                        }
                    }
                    Err(err) => eprintln!("не удалось снять интерфейс: {err}"),
                }
                let _ = slint::quit_event_loop();
            }
        });
    }

    ui.run()?;
    Ok(())
}
