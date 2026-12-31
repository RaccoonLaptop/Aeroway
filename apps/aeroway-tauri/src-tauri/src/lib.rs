use aeroway_core::bypass::BypassStatus;
use aeroway_core::diagnostics::DiagnosticReport;
use aeroway_core::engine::{AppSnapshot, Engine};
use aeroway_core::strategies::Strategy;
use aeroway_core::game_filter::GameFilterState;
use aeroway_core::test_runner::{TestProgress, TestRequest};
use aeroway_core::update::UpdateManifest;
use aeroway_core::youtube_ws::YoutubeWsMode;
use aeroway_core::admin;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::Mutex;

struct AppState {
    engine: Engine,
    runtime: Mutex<()>,
}

fn err_text(err: impl ToString) -> String {
    err.to_string()
}

#[tauri::command]
fn snapshot(state: tauri::State<Arc<AppState>>) -> Result<AppSnapshot, String> {
    state.engine.snapshot().map_err(err_text)
}

#[tauri::command]
fn start_bypass(state: tauri::State<Arc<AppState>>, strategy_id: String) -> Result<BypassStatus, String> {
    state.engine.start(&strategy_id).map_err(err_text)
}

#[tauri::command]
fn stop_bypass(state: tauri::State<Arc<AppState>>) -> Result<BypassStatus, String> {
    state.engine.stop().map_err(err_text)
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
fn set_game_filter(state: tauri::State<Arc<AppState>>, filter: GameFilterState) -> Result<(), String> {
    state.engine.set_game_filter(filter).map_err(err_text)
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
fn diagnostics(state: tauri::State<Arc<AppState>>) -> DiagnosticReport {
    state.engine.diagnostics()
}

#[tauri::command]
fn save_user_strategy(
    state: tauri::State<Arc<AppState>>,
    id: Option<String>,
    name: String,
    description: String,
    args: Vec<String>,
) -> Result<Strategy, String> {
    state
        .engine
        .save_user_strategy(id, name, description, args)
        .map_err(err_text)
}

#[tauri::command]
fn duplicate_strategy(
    state: tauri::State<Arc<AppState>>,
    source_id: String,
    new_name: String,
) -> Result<Strategy, String> {
    state
        .engine
        .duplicate_strategy(&source_id, &new_name)
        .map_err(err_text)
}

#[tauri::command]
fn delete_user_strategy(state: tauri::State<Arc<AppState>>, id: String) -> Result<(), String> {
    state.engine.delete_user_strategy(&id).map_err(err_text)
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

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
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
    let _ = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title(title)
        .inner_size(1180.0, 760.0)
        .min_inner_size(980.0, 640.0)
        .decorations(true)
        .build();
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

    let engine = Engine::load().expect("не удалось загрузить ядро Aeroway");
    let state = Arc::new(AppState {
        engine,
        runtime: Mutex::new(()),
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            snapshot,
            start_bypass,
            stop_bypass,
            set_youtube_ws,
            set_hide_windivert,
            set_autostart,
            set_run_as_service,
            set_game_filter,
            read_list,
            write_list,
            diagnostics,
            save_user_strategy,
            duplicate_strategy,
            delete_user_strategy,
            test_progress,
            cancel_test,
            run_test,
            check_update,
            open_url
        ])
        .setup(|app| {
            let toggle = MenuItem::with_id(app, "toggle", "Включить / выключить", true, None::<&str>)?;
            let open = MenuItem::with_id(app, "open", "Открыть окно", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[
                    &toggle,
                    &open,
                    &PredefinedMenuItem::separator(app)?,
                    &quit,
                ],
            )?;

            let _tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Aeroway")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "toggle" => {
                        if let Some(state) = app.try_state::<Arc<AppState>>() {
                            let snap = state.engine.snapshot().ok();
                            if let Some(snap) = snap {
                                if snap.bypass.running {
                                    let _ = state.engine.stop();
                                } else {
                                    let _ = state.engine.start(&snap.settings.last_strategy);
                                }
                            }
                        }
                    }
                    "quit" => {
                        if let Some(state) = app.try_state::<Arc<AppState>>() {
                            let _ = state.engine.stop();
                        }
                        app.exit(0);
                    }
                    id if id.starts_with("strategy:") => {
                        let strategy_id = id.trim_start_matches("strategy:");
                        if let Some(state) = app.try_state::<Arc<AppState>>() {
                            let _ = state.engine.start(strategy_id);
                        }
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;

            show_main_window(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.destroy();
                }
                WindowEvent::Focused(false) if window.is_minimized().unwrap_or(false) => {
                    let _ = window.destroy();
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("ошибка запуска Tauri")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                    destroy_main_window(app);
                }
            }
        });
}
