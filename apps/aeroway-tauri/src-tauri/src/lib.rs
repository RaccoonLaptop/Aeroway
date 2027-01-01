use aeroway_core::bypass::BypassStatus;
use aeroway_core::diagnostics::DiagnosticReport;
use aeroway_core::engine::{AppSnapshot, Engine};
use aeroway_core::strategies::{Strategy, StrategyValidation};
use aeroway_core::game_filter::GameFilterUpdate;
use aeroway_core::service_tools::{
    ActiveFakes, DiscordCacheReport, HostsCheck, HostsUpdateResult, IpsetState, IpsetUpdateResult,
};
use aeroway_core::test_runner::{TestProgress, TestRequest};
use aeroway_core::update::UpdateManifest;
use aeroway_core::youtube_ws::YoutubeWsMode;
use aeroway_core::admin;
use aeroway_core::single_instance;
use std::sync::Arc;
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::Mutex;

struct AppState {
    engine: Engine,
    runtime: Mutex<()>,
}

struct TrayUi {
    icon: TrayIcon,
    click: std::sync::Mutex<Option<(bool, f64, f64)>>,
}

fn err_text(err: impl ToString) -> String {
    err.to_string()
}

#[tauri::command]
fn snapshot(state: tauri::State<Arc<AppState>>) -> Result<AppSnapshot, String> {
    state.engine.snapshot().map_err(err_text)
}

#[tauri::command]
fn start_bypass(
    app: tauri::AppHandle,
    state: tauri::State<Arc<AppState>>,
    strategy_id: String,
) -> Result<BypassStatus, String> {
    let status = state.engine.start(&strategy_id).map_err(err_text)?;
    refresh_tray_icon(&app, &status);
    Ok(status)
}

#[tauri::command]
fn select_strategy(
    app: tauri::AppHandle,
    state: tauri::State<Arc<AppState>>,
    strategy_id: String,
) -> Result<(), String> {
    state.engine.select_strategy(&strategy_id).map_err(err_text)?;
    if let Ok(snap) = state.engine.snapshot() {
        refresh_tray_icon(&app, &snap.bypass);
    }
    Ok(())
}

#[tauri::command]
fn stop_bypass(app: tauri::AppHandle, state: tauri::State<Arc<AppState>>) -> Result<BypassStatus, String> {
    let status = state.engine.stop().map_err(err_text)?;
    refresh_tray_icon(&app, &status);
    Ok(status)
}

#[tauri::command]
fn set_youtube_ws(state: tauri::State<Arc<AppState>>, mode: String) -> Result<(), String> {
    state
        .engine
        .set_youtube_ws(YoutubeWsMode::parse(&mode))
        .map_err(err_text)
}

#[tauri::command]
fn set_hide_windivert(state: tauri::State<Arc<AppState>>, hide: bool) -> Result<(), String> {
    state.engine.set_hide_windivert(hide).map_err(err_text)
}

#[tauri::command]
fn set_autostart(state: tauri::State<Arc<AppState>>, enabled: bool) -> Result<(), String> {
    state.engine.set_autostart(enabled).map_err(err_text)
}

#[tauri::command]
fn set_run_as_service(state: tauri::State<Arc<AppState>>, enabled: bool) -> Result<(), String> {
    state.engine.set_run_as_service(enabled).map_err(err_text)
}

#[tauri::command]
fn set_game_filter(state: tauri::State<Arc<AppState>>, filter: GameFilterUpdate) -> Result<(), String> {
    state.engine.set_game_filter(filter).map_err(err_text)
}

#[tauri::command]
async fn stop_windivert_services(state: tauri::State<'_, Arc<AppState>>) -> Result<String, String> {
    let engine = state.engine.clone();
    tokio::task::spawn_blocking(move || engine.stop_windivert_services())
        .await
        .map_err(err_text)?
        .map_err(err_text)
}

#[tauri::command]
fn read_list(state: tauri::State<Arc<AppState>>, name: String) -> Result<String, String> {
    state.engine.read_list(&name).map_err(err_text)
}

#[tauri::command]
fn write_list(state: tauri::State<Arc<AppState>>, name: String, contents: String) -> Result<(), String> {
    state.engine.write_list(&name, &contents).map_err(err_text)
}

#[tauri::command]
async fn diagnostics(state: tauri::State<'_, Arc<AppState>>) -> Result<DiagnosticReport, String> {
    let engine = state.engine.clone();
    let mut report = tokio::task::spawn_blocking({
        let engine = engine.clone();
        move || engine.diagnostics()
    })
    .await
    .map_err(err_text)?;
    if let Ok(hosts) = engine.check_hosts().await {
        if !hosts.current {
            aeroway_core::diagnostics::mark_hosts_outdated(&mut report);
        }
    }
    Ok(report)
}

#[tauri::command]
async fn enable_tcp_timestamps(state: tauri::State<'_, Arc<AppState>>) -> Result<(), String> {
    let engine = state.engine.clone();
    tokio::task::spawn_blocking(move || engine.enable_tcp_timestamps())
        .await
        .map_err(err_text)?
        .map_err(err_text)
}

#[tauri::command]
fn set_ipset_mode(state: tauri::State<Arc<AppState>>, mode: String) -> Result<IpsetState, String> {
    state.engine.set_ipset_mode(&mode).map_err(err_text)
}

#[tauri::command]
async fn update_ipset(state: tauri::State<'_, Arc<AppState>>) -> Result<IpsetUpdateResult, String> {
    state.engine.update_ipset().await.map_err(err_text)
}

#[tauri::command]
async fn check_hosts(state: tauri::State<'_, Arc<AppState>>) -> Result<HostsCheck, String> {
    state.engine.check_hosts().await.map_err(err_text)
}

#[tauri::command]
async fn update_hosts(state: tauri::State<'_, Arc<AppState>>) -> Result<HostsUpdateResult, String> {
    state.engine.update_hosts().await.map_err(err_text)
}

#[tauri::command]
fn open_hosts_folder(state: tauri::State<Arc<AppState>>) -> Result<(), String> {
    state.engine.open_hosts_folder().map_err(err_text)
}

#[tauri::command]
fn open_data_folder(state: tauri::State<Arc<AppState>>) -> Result<(), String> {
    state.engine.open_data_folder().map_err(err_text)
}

#[tauri::command]
fn reset_settings(state: tauri::State<Arc<AppState>>) -> Result<(), String> {
    state.engine.reset_settings().map_err(err_text)
}

#[tauri::command]
fn set_active_fake(
    state: tauri::State<Arc<AppState>>,
    kind: String,
    fake_name: String,
) -> Result<ActiveFakes, String> {
    state.engine.set_active_fake(&kind, &fake_name).map_err(err_text)
}

#[tauri::command]
async fn clear_discord_cache(state: tauri::State<'_, Arc<AppState>>) -> Result<DiscordCacheReport, String> {
    let engine = state.engine.clone();
    tokio::task::spawn_blocking(move || engine.clear_discord_cache())
        .await
        .map_err(err_text)
}

#[tauri::command]
async fn save_user_strategy(
    state: tauri::State<'_, Arc<AppState>>,
    id: Option<String>,
    name: String,
    description: String,
    args: Vec<String>,
) -> Result<Strategy, String> {
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || engine.save_user_strategy(id, name, description, args))
        .await
        .map_err(err_text)?
        .map_err(err_text)
}

#[tauri::command]
async fn duplicate_strategy(
    state: tauri::State<'_, Arc<AppState>>,
    source_id: String,
    new_name: String,
) -> Result<Strategy, String> {
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || engine.duplicate_strategy(&source_id, &new_name))
        .await
        .map_err(err_text)?
        .map_err(err_text)
}

#[tauri::command]
fn delete_user_strategy(state: tauri::State<Arc<AppState>>, id: String) -> Result<(), String> {
    state.engine.delete_user_strategy(&id).map_err(err_text)
}

#[tauri::command]
fn reset_strategy(state: tauri::State<Arc<AppState>>, id: String) -> Result<Strategy, String> {
    state.engine.reset_strategy(&id).map_err(err_text)
}

#[tauri::command]
async fn validate_strategy(
    state: tauri::State<'_, Arc<AppState>>,
    name: String,
    args: Vec<String>,
) -> Result<StrategyValidation, String> {
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || engine.validate_strategy(&name, &args))
        .await
        .map_err(err_text)
}

#[tauri::command]
fn show_main(app: tauri::AppHandle) {
    show_main_window(&app);
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle, state: tauri::State<Arc<AppState>>) {
    let _ = state.engine.stop();
    app.exit(0);
}

#[tauri::command]
fn hide_tray_menu(app: tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("tray-menu") {
        let _ = window.hide();
    }
}

#[tauri::command]
fn resize_tray_menu(app: tauri::AppHandle, width: f64, height: f64) {
    let Some(window) = app.get_webview_window("tray-menu") else {
        return;
    };
    let width = width.clamp(240.0, 360.0);
    let height = height.clamp(160.0, 520.0);
    let _ = window.set_size(tauri::LogicalSize::new(width, height));
    if let Some(tray) = app.try_state::<TrayUi>() {
        if let Ok(guard) = tray.click.lock() {
            if let Some((physical, x, y)) = *guard {
                place_tray_menu(&app, &window, physical, x, y);
            }
        }
    }
}

#[tauri::command]
fn winws_logs(state: tauri::State<Arc<AppState>>) -> Vec<aeroway_core::bypass::WinwsLogLine> {
    state.engine.winws_logs()
}

#[tauri::command]
fn clear_winws_logs(state: tauri::State<Arc<AppState>>) {
    state.engine.clear_winws_logs();
}

#[tauri::command]
fn export_backup(state: tauri::State<Arc<AppState>>) -> Result<aeroway_core::backup::BackupExport, String> {
    state.engine.export_backup().map_err(err_text)
}

#[tauri::command]
fn import_backup(state: tauri::State<Arc<AppState>>, json: String) -> Result<String, String> {
    state.engine.import_backup(&json).map_err(err_text)
}

#[tauri::command]
fn test_progress(state: tauri::State<Arc<AppState>>) -> TestProgress {
    state.engine.test_progress()
}

#[tauri::command]
fn cancel_test(state: tauri::State<Arc<AppState>>) {
    state.engine.cancel_test();
}

#[tauri::command]
async fn run_test(
    state: tauri::State<'_, Arc<AppState>>,
    request: TestRequest,
) -> Result<TestProgress, String> {
    let _guard = state.runtime.lock().await;
    state.engine.run_test(request).await.map_err(err_text)
}

#[tauri::command]
async fn check_update(state: tauri::State<'_, Arc<AppState>>) -> Result<Option<UpdateManifest>, String> {
    state.engine.check_update().await.map_err(err_text)
}

const EXTERNAL_URLS: [&str; 3] = [
    "https://t.me/AerowayUI",
    "https://github.com/RaccoonLaptop/Aeroway",
    "https://raccoonlaptop.github.io/Aeroway/donate.html",
];

#[tauri::command]
fn open_url(app: tauri::AppHandle, url: String) -> Result<(), String> {
    if !EXTERNAL_URLS.contains(&url.as_str()) {
        return Err("недопустимая ссылка".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(err_text)
}

fn ui_fingerprint() -> &'static str {
    option_env!("AEROWAY_UI_FINGERPRINT").unwrap_or("dev")
}

fn ui_page() -> String {
    format!("index.html?ui={}", ui_fingerprint())
}

fn ui_marker_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    let state = app.try_state::<Arc<AppState>>()?;
    let snap = state.engine.snapshot().ok()?;
    Some(std::path::PathBuf::from(snap.data_dir).join("ui-fingerprint"))
}

fn refresh_stale_webview(app: &AppHandle, window: &tauri::WebviewWindow) {
    let Some(marker) = ui_marker_path(app) else {
        return;
    };
    let current = ui_fingerprint();
    let previous = std::fs::read_to_string(&marker).unwrap_or_default();
    if previous.trim() == current {
        return;
    }
    // WebView2 кэширует index.html: без сброса после обновления окно показывает прошлую сборку.
    let _ = window.clear_all_browsing_data();
    let _ = window.eval("window.location.reload()");
    if let Some(parent) = marker.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(marker, current);
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        refresh_stale_webview(app, &window);
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let title = if aeroway_core::paths::preview_marker_present(&exe_dir)
        || std::env::var("AEROWAY_DATA_DIR")
            .ok()
            .map(|value| !value.trim().is_empty())
            .unwrap_or(false)
    {
        "Aeroway Preview"
    } else {
        "Aeroway"
    };
    let page = ui_page();
    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App(page.clone().into()))
        .title(title)
        .inner_size(1180.0, 760.0)
        .min_inner_size(960.0, 620.0)
        .decorations(false);
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone()).unwrap_or_else(|_| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App(page.clone().into()))
                .title(title)
                .inner_size(1180.0, 760.0)
                .min_inner_size(960.0, 620.0)
                .decorations(false)
        });
    }
    if let Ok(window) = builder.build() {
        refresh_stale_webview(app, &window);
    }
}

const TRAY_MENU_WIDTH: f64 = 280.0;
const TRAY_MENU_HEIGHT: f64 = 265.0;

fn started_in_tray() -> bool {
    std::env::args().any(|arg| arg == "--tray")
}

fn tray_click_point(position: tauri::Position) -> (bool, f64, f64) {
    match position {
        tauri::Position::Physical(pos) => (true, pos.x as f64, pos.y as f64),
        tauri::Position::Logical(pos) => (false, pos.x, pos.y),
    }
}

fn place_tray_menu(app: &AppHandle, window: &tauri::WebviewWindow, physical: bool, x: f64, y: f64) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let click_x = if physical { x } else { x * scale };
    let click_y = if physical { y } else { y * scale };
    let outer = window.outer_size().ok();
    let menu_w = outer
        .map(|size| size.width as i32)
        .unwrap_or_else(|| (TRAY_MENU_WIDTH * scale).round() as i32);
    let menu_h = outer
        .map(|size| size.height as i32)
        .unwrap_or_else(|| (TRAY_MENU_HEIGHT * scale).round() as i32);
    let mut left = click_x.round() as i32;
    let mut top = click_y.round() as i32 - menu_h;
    let monitor = app
        .monitor_from_point(click_x, click_y)
        .ok()
        .flatten()
        .or_else(|| window.current_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        let origin = monitor.position();
        let size = monitor.size();
        let min_x = origin.x;
        let min_y = origin.y;
        let max_x = origin.x + size.width as i32 - menu_w;
        let max_y = origin.y + size.height as i32 - menu_h;
        left = left.clamp(min_x, max_x.max(min_x));
        top = top.clamp(min_y, max_y.max(min_y));
    } else {
        left = left.max(8);
        top = top.max(8);
    }
    let _ = window.set_position(tauri::PhysicalPosition::new(left, top));
}

fn show_tray_menu(app: &AppHandle, physical: bool, x: f64, y: f64) {
    if let Some(tray) = app.try_state::<TrayUi>() {
        if let Ok(mut click) = tray.click.lock() {
            *click = Some((physical, x, y));
        }
    }
    let window = if let Some(window) = app.get_webview_window("tray-menu") {
        window
    } else {
        match WebviewWindowBuilder::new(app, "tray-menu", WebviewUrl::App("index.html?window=tray".into()))
            .title("Aeroway")
            .inner_size(TRAY_MENU_WIDTH, TRAY_MENU_HEIGHT)
            .background_color(tauri::window::Color(5, 11, 27, 255))
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(true)
            .visible(false)
            .build()
        {
            Ok(window) => window,
            Err(_) => return,
        }
    };
    place_tray_menu(app, &window, physical, x, y);
    let _ = window.show();
    let _ = window.set_focus();
}

fn refresh_tray_icon(app: &AppHandle, status: &BypassStatus) {
    let Some(tray) = app.try_state::<TrayUi>() else {
        return;
    };
    let tooltip = if status.running {
        format!(
            "Aeroway — работает{}",
            status
                .strategy_name
                .as_deref()
                .map(|name| format!(" · {name}"))
                .unwrap_or_default()
        )
    } else {
        "Aeroway — остановлено".into()
    };
    let _ = tray.icon.set_tooltip(Some(tooltip));
    if let Some(icon) = tray_status_icon(app, status.running) {
        let _ = tray.icon.set_icon(Some(icon));
    }
}

fn tray_status_icon(app: &AppHandle, running: bool) -> Option<tauri::image::Image<'static>> {
    let base = app.default_window_icon()?;
    let mut rgba = base.rgba().to_vec();
    let width = base.width() as usize;
    let height = base.height() as usize;
    if width < 8 || height < 8 {
        return Some(base.clone().to_owned());
    }
    let color = if running { [80, 200, 96, 255] } else { [148, 163, 184, 255] };
    let radius = (width.min(height) / 6).max(2);
    let cx = width - radius - 1;
    let cy = height - radius - 1;
    for y in 0..height {
        for x in 0..width {
            let dx = x as i32 - cx as i32;
            let dy = y as i32 - cy as i32;
            if dx * dx + dy * dy <= (radius as i32) * (radius as i32) {
                let idx = (y * width + x) * 4;
                if idx + 3 < rgba.len() {
                    rgba[idx..idx + 4].copy_from_slice(&color);
                }
            }
        }
    }
    Some(tauri::image::Image::new_owned(rgba, base.width(), base.height()))
}

fn destroy_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.destroy();
    }
}

pub fn run() {
    if admin::relaunch_elevated_if_needed() {
        return;
    }

    let preview = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(".preview").exists()))
        .unwrap_or(false);
    if !single_instance::acquire(preview) {
        return;
    }

    let engine = Engine::load().expect("не удалось загрузить ядро Aeroway");
    let state = Arc::new(AppState {
        engine,
        runtime: Mutex::new(()),
    });

    let builder = tauri::Builder::default().plugin(tauri_plugin_opener::init());
    #[cfg(all(debug_assertions, feature = "pilot"))]
    let builder = builder.plugin(tauri_plugin_pilot::init());
    builder
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            snapshot,
            start_bypass,
            select_strategy,
            stop_bypass,
            set_youtube_ws,
            set_hide_windivert,
            set_autostart,
            set_run_as_service,
            set_game_filter,
            read_list,
            write_list,
            diagnostics,
            enable_tcp_timestamps,
            stop_windivert_services,
            set_ipset_mode,
            update_ipset,
            check_hosts,
            update_hosts,
            open_hosts_folder,
            open_data_folder,
            reset_settings,
            set_active_fake,
            clear_discord_cache,
            save_user_strategy,
            duplicate_strategy,
            delete_user_strategy,
            reset_strategy,
            validate_strategy,
            show_main,
            quit_app,
            hide_tray_menu,
            resize_tray_menu,
            winws_logs,
            clear_winws_logs,
            export_backup,
            import_backup,
            test_progress,
            cancel_test,
            run_test,
            check_update,
            open_url
        ])
        .setup(|app| {
            let mut tray = TrayIconBuilder::new()
                .tooltip("Aeroway")
                .on_tray_icon_event(|tray, event| match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } => show_main_window(tray.app_handle()),
                    TrayIconEvent::Click {
                        button: MouseButton::Right,
                        button_state: MouseButtonState::Up,
                        rect,
                        ..
                    } => {
                        let (physical, x, y) = tray_click_point(rect.position);
                        show_tray_menu(tray.app_handle(), physical, x, y);
                    }
                    _ => {}
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            let tray = tray.build(app)?;
            app.manage(TrayUi {
                icon: tray,
                click: std::sync::Mutex::new(None),
            });
            if let Ok(snap) = app.state::<Arc<AppState>>().engine.snapshot() {
                refresh_tray_icon(app.handle(), &snap.bypass);
            }

            if !started_in_tray() {
                show_main_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "tray-menu" {
                if let WindowEvent::Focused(false) = event {
                    let _ = window.hide();
                }
                return;
            }
            if window.label() != "main" {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.destroy();
            }
        })
        .build(tauri::generate_context!())
        .expect("ошибка запуска Tauri")
        .run(|app, event| {
            match event {
                tauri::RunEvent::ExitRequested { api, code, .. } => {
                    if code.is_none() {
                        api.prevent_exit();
                        destroy_main_window(app);
                    } else if let Some(state) = app.try_state::<Arc<AppState>>() {
                        let _ = state.engine.stop();
                    }
                }
                tauri::RunEvent::Exit => {
                    if let Some(state) = app.try_state::<Arc<AppState>>() {
                        let _ = state.engine.stop();
                    }
                }
                _ => {}
            }
        });
}
