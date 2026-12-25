slint::include_modules!();

use aeroway_core::admin;
use aeroway_core::engine::Engine;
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

fn to_strategy_items(engine: &Engine, selected_for_test: &[String]) -> Vec<StrategyItem> {
    engine
        .snapshot()
        .map(|snap| {
            snap.strategies
                .into_iter()
                .map(|s| StrategyItem {
                    id: s.id.clone().into(),
                    name: s.name.into(),
                    description: s.description.into(),
                    personal: s.personal,
                    recommended: s.recommended,
                    selected_for_test: selected_for_test.iter().any(|id| id == &s.id),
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
        ui.set_status_text(
            if snap.bypass.running {
                format!(
                    "Работает — {}",
                    snap.bypass.strategy_name.clone().unwrap_or_default()
                )
            } else {
                "Остановлен".into()
            }
            .into(),
        );
        ui.set_version_text(format!("v{} · winws2", snap.version).into());
        ui.set_autostart(snap.settings.autostart);
        ui.set_hide_windivert(snap.hide_windivert);
        ui.set_run_as_service(snap.settings.run_as_service);
        ui.set_youtube_ws(snap.youtube_ws.as_str().into());
        ui.set_youtube_index(match snap.youtube_ws {
            YoutubeWsMode::Disabled => 0,
            YoutubeWsMode::WsFake => 1,
            YoutubeWsMode::WsDisorder => 2,
            YoutubeWsMode::WsDisorder2 => 3,
        });
        let items = to_strategy_items(engine, selected_for_test);
        let filter = ui.get_filter_mode();
        let home_query = ui.get_home_query();
        let strategy_query = ui.get_strategy_query();
        let test_query = ui.get_test_query();
        let home = items
            .iter()
            .filter(|item| matches_query(item.name.as_str(), item.description.as_str(), home_query.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        let visible = items
            .iter()
            .filter(|item| match filter {
                1 => item.recommended,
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
        ui.set_strategy_count(items.len() as i32);
        ui.set_selected_count(selected_for_test.len() as i32);
        ui.set_strategies(ModelRc::new(VecModel::from(items)));
        ui.set_home_strategies(ModelRc::new(VecModel::from(home)));
        ui.set_visible_strategies(ModelRc::new(VecModel::from(visible)));
        ui.set_test_strategies(ModelRc::new(VecModel::from(test_items)));
        if let Some(name) = snap.bypass.strategy_name.clone() {
            ui.set_active_strategy(name.into());
        } else {
            ui.set_active_strategy(ui.get_selected_name());
        }
        ui.set_list_names(ModelRc::new(VecModel::from(
            snap.lists
                .into_iter()
                .map(|l| SharedString::from(l.name))
                .collect::<Vec<_>>(),
        )));
        let results = snap
            .test
            .results
            .into_iter()
            .map(|row| {
                let badges = row
                    .checks
                    .iter()
                    .map(|c| format!("{}:{}", c.group, if c.ok { "OK" } else { "нет" }))
                    .collect::<Vec<_>>()
                    .join("  ");
                let checks = row
                    .checks
                    .iter()
                    .map(|c| CheckBadge {
                        label: format!("{} {}", c.group, if c.ok { "OK" } else { "нет" }).into(),
                        ok: c.ok,
                    })
                    .collect::<Vec<_>>();
                let score_ratio = ((row.score.max(0) as f32) / 400.0).clamp(0.08, 1.0);
                ResultItem {
                    id: row.strategy_id.into(),
                    name: row.strategy_name.into(),
                    badges: badges.into(),
                    ping: row
                        .avg_latency_ms
                        .map(|ms| format!("{ms} мс"))
                        .unwrap_or_else(|| "—".into())
                        .into(),
                    score: row.score.to_string().into(),
                    score_ratio,
                    checks: ModelRc::new(VecModel::from(checks)),
                }
            })
            .collect::<Vec<_>>();
        ui.set_results(ModelRc::new(VecModel::from(results)));
        ui.set_test_message(snap.test.message.into());
        let progress = if snap.test.total == 0 {
            0.0
        } else {
            snap.test.current_index as f32 / snap.test.total as f32
        };
        ui.set_test_progress(progress);
        ui.set_test_percent((progress * 100.0).round() as i32);
        if let Some(current) = snap.test.current_strategy {
            ui.set_test_message(format!("Сейчас: {current}").into());
        }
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

    ui.on_select_popular_test({
        let ui = ui.as_weak();
        let engine = engine.clone();
        let selected_for_test = selected_for_test.clone();
        move || {
            if let Ok(snap) = engine.snapshot() {
                *selected_for_test.borrow_mut() = snap
                    .strategies
                    .into_iter()
                    .filter(|s| s.recommended || s.personal)
                    .map(|s| s.id)
                    .collect();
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
                mode: if mode == "full" {
                    TestMode::Full
                } else {
                    TestMode::Quick
                },
                strategy_ids: ids.clone(),
            };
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
            std::time::Duration::from_millis(800),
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
        slint::Timer::single_shot(std::time::Duration::from_millis(900), move || {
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
