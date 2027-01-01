use crate::admin;
use crate::autostart;
use crate::bypass::{BypassController, BypassStatus, LaunchMode};
use crate::diagnostics::{self, DiagnosticReport};
use crate::error::{AerowayError, Result};
use crate::game_filter::{self, GameFilterState};
use crate::lists::{self, ListFileInfo};
use crate::net_flow::{NetFlow, NetSpeed};
use crate::paths::AerowayPaths;
use crate::settings::AppSettings;
use crate::strategies::{
    allocate_strategy_id, clean_args, load_user_strategies, save_user_strategies,
    LaunchContext, Strategy, StrategyCatalog,
};
use crate::targets::{self, TestTarget};
use crate::test_runner::{self, TestController, TestMode, TestProgress, TestRequest};
use crate::update::{self, UpdateManifest};
use crate::windivert;
use crate::youtube_ws::{self, YoutubeWsMode};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Снимок состояния для интерфейса.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSnapshot {
    pub version: String,
    pub flowseal: String,
    pub elevated: bool,
    pub settings: AppSettings,
    pub strategies: Vec<Strategy>,
    pub lists: Vec<ListFileInfo>,
    pub bypass: BypassStatus,
    pub youtube_ws: YoutubeWsMode,
    pub hide_windivert: bool,
    pub preview: bool,
    pub data_dir: String,
    pub game_filter: GameFilterState,
    pub ipset: crate::service_tools::IpsetState,
    pub active_fakes: crate::service_tools::ActiveFakes,
    pub net: NetSpeed,
    pub test: TestProgress,
}

/// Фасад общего ядра для интерфейса Aeroway.
#[derive(Clone)]
pub struct Engine {
    inner: Arc<Mutex<EngineInner>>,
    bypass: BypassController,
    tests: TestController,
}

struct EngineInner {
    paths: AerowayPaths,
    settings: AppSettings,
    catalog: StrategyCatalog,
    game_filter: GameFilterState,
    lists: Vec<ListFileInfo>,
    net_flow: NetFlow,
}

impl Engine {
    pub fn load() -> Result<Self> {
        let paths = AerowayPaths::discover()?;
        Self::load_from(paths)
    }

    pub fn load_from(paths: AerowayPaths) -> Result<Self> {
        crate::legacy::migrate_legacy_install(&paths)?;
        paths.ensure_layout()?;
        crate::dpi::restore_interrupted_ipset(&paths.lists_dir);
        let catalog = StrategyCatalog::load_merged(&paths.strategies_json, &paths.user_strategies_json)?;
        let mut settings = AppSettings::load(&paths.settings_json);
        settings.youtube_ws = youtube_ws::read_mode(&paths.utils_dir);
        if settings.last_strategy.is_empty() || catalog.get(&settings.last_strategy).is_err() {
            settings.last_strategy = catalog
                .get("niko-alt11")
                .ok()
                .or_else(|| catalog.strategies.first())
                .map(|s| s.id.clone())
                .unwrap_or_else(|| "general".into());
        }
        if paths.preview {
            settings.run_as_service = false;
        }
        if settings.hide_windivert {
            let _ = windivert::apply_hide(&paths, true);
        }
        let game_filter = game_filter::read(&paths.utils_dir);
        let lists = lists::list_files(&paths.lists_dir)?;
        let tests = TestController::new();
        tests.restore(test_runner::load_store(&paths.test_results_json));
        let preview = paths.preview;
        Ok(Self {
            inner: Arc::new(Mutex::new(EngineInner {
                paths,
                settings,
                catalog,
                game_filter,
                lists,
                net_flow: NetFlow::default(),
            })),
            bypass: {
                let bypass = BypassController::new();
                bypass.set_preview(preview);
                bypass
            },
            tests,
        })
    }

    pub fn snapshot(&self) -> Result<AppSnapshot> {
        let mut inner = self.inner.lock();
        let net = inner.net_flow.snapshot();
        Ok(AppSnapshot {
            version: env!("CARGO_PKG_VERSION").into(),
            flowseal: crate::strategies::FLOWSEAL_VERSION.to_string(),
            elevated: admin::is_elevated(),
            settings: inner.settings.clone(),
            strategies: inner.catalog.strategies.clone(),
            lists: inner.lists.clone(),
            bypass: self.bypass.status(),
            youtube_ws: inner.settings.youtube_ws,
            hide_windivert: inner.settings.hide_windivert,
            preview: inner.paths.preview,
            data_dir: inner.paths.data_dir.to_string_lossy().into_owned(),
            game_filter: inner.game_filter.clone(),
            ipset: crate::service_tools::ipset_state(&inner.paths.lists_dir),
            active_fakes: crate::service_tools::list_active_fakes(&inner.paths.bin_dir),
            net,
            test: self.tests.progress(),
        })
    }

    /// Сохраняет выбранную стратегию. Если обход уже работает, переключает его.
    pub fn select_strategy(&self, strategy_id: &str) -> Result<()> {
        {
            let mut inner = self.inner.lock();
            inner.catalog.get(strategy_id)?;
            inner.settings.last_strategy = strategy_id.to_string();
            inner.settings.save(&inner.paths.settings_json)?;
        }
        if self.bypass.status().running {
            self.start(strategy_id)?;
        }
        Ok(())
    }

    pub fn start(&self, strategy_id: &str) -> Result<BypassStatus> {
        if self.tests.is_running() {
            return Err(AerowayError::TestBusy);
        }
        let inner = self.inner.lock();
        let strategy = inner.catalog.get(strategy_id)?.clone();
        let ctx = launch_context(&inner);
        let mode = if inner.paths.preview {
            LaunchMode::Process
        } else if inner.settings.run_as_service {
            LaunchMode::Service
        } else {
            LaunchMode::Process
        };
        drop(inner);
        let status = self.bypass.start(&self.paths(), &strategy, &ctx, mode)?;
        let mut inner = self.inner.lock();
        inner.settings.last_strategy = strategy_id.to_string();
        inner.settings.save(&inner.paths.settings_json)?;
        Ok(status)
    }

    pub fn stop(&self) -> Result<BypassStatus> {
        self.bypass.stop()?;
        Ok(self.bypass.status())
    }

    pub fn set_youtube_ws(&self, mode: YoutubeWsMode) -> Result<()> {
        let mut inner = self.inner.lock();
        youtube_ws::write_mode(&inner.paths.utils_dir, mode)?;
        inner.settings.youtube_ws = mode;
        inner.settings.save(&inner.paths.settings_json)?;
        Ok(())
    }

    pub fn set_hide_windivert(&self, hide: bool) -> Result<()> {
        let _ = self.bypass.stop();
        let mut inner = self.inner.lock();
        windivert::apply_hide(&inner.paths, hide)?;
        inner.settings.hide_windivert = hide;
        inner.settings.save(&inner.paths.settings_json)?;
        Ok(())
    }

    pub fn set_autostart(&self, enabled: bool) -> Result<()> {
        autostart::set_enabled(enabled)?;
        let mut inner = self.inner.lock();
        inner.settings.autostart = enabled;
        inner.settings.save(&inner.paths.settings_json)?;
        Ok(())
    }

    pub fn set_run_as_service(&self, enabled: bool) -> Result<()> {
        let mut inner = self.inner.lock();
        if inner.paths.preview && enabled {
            return Err(AerowayError::msg(
                "в режиме Preview служба Windows недоступна, чтобы не трогать глобальный Aeroway",
            ));
        }
        inner.settings.run_as_service = enabled;
        inner.settings.save(&inner.paths.settings_json)?;
        Ok(())
    }

    pub fn set_game_filter(&self, update: crate::game_filter::GameFilterUpdate) -> Result<()> {
        let mut inner = self.inner.lock();
        let state = game_filter::apply_update(&inner.game_filter, update);
        game_filter::write(&inner.paths.utils_dir, &state)?;
        inner.game_filter = state;
        Ok(())
    }

    pub fn stop_windivert_services(&self) -> Result<String> {
        crate::windivert::stop_windivert_services()
    }

    pub fn read_list(&self, name: &str) -> Result<String> {
        let inner = self.inner.lock();
        lists::read_list(&inner.paths.lists_dir, name)
    }

    pub fn write_list(&self, name: &str, contents: &str) -> Result<()> {
        let mut inner = self.inner.lock();
        lists::write_list(&inner.paths.lists_dir, name, contents)?;
        inner.lists = lists::list_files(&inner.paths.lists_dir)?;
        Ok(())
    }

    pub fn winws_logs(&self) -> Vec<crate::bypass::WinwsLogLine> {
        self.bypass.logs()
    }

    pub fn clear_winws_logs(&self) {
        self.bypass.clear_logs();
    }

    pub fn export_backup(&self) -> Result<crate::backup::BackupExport> {
        let inner = self.inner.lock();
        crate::backup::export_backup(&inner.paths)
    }

    pub fn import_backup(&self, json: &str) -> Result<String> {
        let backup = crate::backup::parse_backup(json)?;
        let mut inner = self.inner.lock();
        let report = crate::backup::apply_backup(&inner.paths, &backup)?;
        inner.settings = AppSettings::load(&inner.paths.settings_json);
        inner.settings.youtube_ws = youtube_ws::read_mode(&inner.paths.utils_dir);
        if inner.paths.preview {
            inner.settings.run_as_service = false;
        }
        let _ = windivert::apply_hide(&inner.paths, inner.settings.hide_windivert);
        inner.catalog = StrategyCatalog::load_merged(&inner.paths.strategies_json, &inner.paths.user_strategies_json)?;
        inner.lists = lists::list_files(&inner.paths.lists_dir)?;
        inner.game_filter = game_filter::read(&inner.paths.utils_dir);
        Ok(report)
    }

    pub fn diagnostics(&self) -> DiagnosticReport {
        let inner = self.inner.lock();
        diagnostics::run(&inner.paths, self.bypass.status())
    }

    pub fn enable_tcp_timestamps(&self) -> Result<()> {
        diagnostics::enable_tcp_timestamps()
    }

    pub fn set_ipset_mode(&self, mode: &str) -> Result<crate::service_tools::IpsetState> {
        let mut inner = self.inner.lock();
        let state = crate::service_tools::set_ipset_mode(&inner.paths.lists_dir, mode)?;
        inner.lists = lists::list_files(&inner.paths.lists_dir)?;
        Ok(state)
    }

    pub async fn update_ipset(&self) -> Result<crate::service_tools::IpsetUpdateResult> {
        let lists_dir = {
            let inner = self.inner.lock();
            inner.paths.lists_dir.clone()
        };
        let result = crate::service_tools::update_ipset(&lists_dir).await?;
        let mut inner = self.inner.lock();
        inner.lists = lists::list_files(&inner.paths.lists_dir)?;
        Ok(result)
    }

    pub async fn check_hosts(&self) -> Result<crate::service_tools::HostsCheck> {
        crate::service_tools::check_hosts().await
    }

    pub async fn update_hosts(&self) -> Result<crate::service_tools::HostsUpdateResult> {
        crate::service_tools::update_hosts().await
    }

    pub fn open_hosts_folder(&self) -> Result<()> {
        crate::service_tools::open_hosts_folder()
    }

    /// Открывает актуальную папку данных в проводнике.
    pub fn open_data_folder(&self) -> Result<()> {
        let dir = {
            let inner = self.inner.lock();
            inner.paths.data_dir.clone()
        };
        std::fs::create_dir_all(&dir)?;
        crate::service_tools::open_data_folder(&dir)
    }

    /// Сбрасывает settings.json, не трогая личные стратегии и списки *-user.txt.
    pub fn reset_settings(&self) -> Result<()> {
        let mut inner = self.inner.lock();
        let defaults = AppSettings::default();
        let _ = autostart::set_enabled(false);
        let _ = windivert::apply_hide(&inner.paths, false);
        youtube_ws::write_mode(&inner.paths.utils_dir, defaults.youtube_ws)?;
        inner.settings = defaults;
        if inner.paths.preview {
            inner.settings.run_as_service = false;
        }
        inner.settings.save(&inner.paths.settings_json)?;
        Ok(())
    }

    pub fn set_active_fake(&self, kind: &str, fake_name: &str) -> Result<crate::service_tools::ActiveFakes> {
        let inner = self.inner.lock();
        crate::service_tools::replace_active_fake(&inner.paths.bin_dir, kind, fake_name)
    }

    pub fn clear_discord_cache(&self) -> crate::service_tools::DiscordCacheReport {
        crate::service_tools::clear_discord_cache()
    }

    pub fn test_progress(&self) -> TestProgress {
        self.tests.progress()
    }

    pub fn cancel_test(&self) {
        self.tests.request_cancel();
        let _ = self.bypass.stop();
    }

    pub async fn run_test(&self, request: TestRequest) -> Result<TestProgress> {
        let (paths, strategies, ctx, targets, restore) = {
            let inner = self.inner.lock();
            let mut strategies: Vec<Strategy> = if request.strategy_ids.is_empty() {
                inner.catalog.strategies.clone()
            } else {
                request
                    .strategy_ids
                    .iter()
                    .filter_map(|id| inner.catalog.get(id).ok().cloned())
                    .collect()
            };
            if request.mode == TestMode::Custom && request.strategy_ids.is_empty() {
                strategies.clear();
            }
            let targets: Vec<TestTarget> = targets::default_targets();
            let restore = inner
                .catalog
                .get(&inner.settings.last_strategy)
                .ok()
                .cloned()
                .map(|s| {
                    let mode = if inner.paths.preview {
                        LaunchMode::Process
                    } else if inner.settings.run_as_service {
                        LaunchMode::Service
                    } else {
                        LaunchMode::Process
                    };
                    (s, mode)
                });
            (
                inner.paths.clone(),
                strategies,
                launch_context(&inner),
                targets,
                restore,
            )
        };
        self.tests
            .run(
                paths.clone(),
                self.bypass.clone(),
                strategies,
                ctx,
                targets,
                restore,
                request.kind,
            )
            .await?;
        let progress = self.tests.progress();
        test_runner::save_store(&paths.test_results_json, &test_runner::store_from_progress(&progress))?;
        Ok(progress)
    }

    pub async fn check_update(&self) -> Result<Option<UpdateManifest>> {
        let url = {
            let inner = self.inner.lock();
            inner
                .settings
                .update_manifest_url
                .clone()
                .unwrap_or_else(|| update::DEFAULT_MANIFEST_URL.to_string())
        };
        let manifest = update::fetch_manifest(&url).await?;
        if update::is_newer(&manifest.version, env!("CARGO_PKG_VERSION")) {
            Ok(Some(manifest))
        } else {
            Ok(None)
        }
    }

    pub fn paths(&self) -> AerowayPaths {
        self.inner.lock().paths.clone()
    }

    /// Создаёт или обновляет пользовательскую стратегию.
    pub fn save_user_strategy(
        &self,
        id: Option<String>,
        name: String,
        description: String,
        args: Vec<String>,
    ) -> Result<Strategy> {
        let args = clean_args(&args);
        let report = self.validate_strategy(&name, &args);
        if !report.ok {
            return Err(AerowayError::msg(report.errors.join("; ")));
        }
        let mut inner = self.inner.lock();
        let mut user = load_user_strategies(&inner.paths.user_strategies_json)?;
        let builtin = StrategyCatalog::load(&inner.paths.strategies_json)?;
        let strategy_id = match id.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
            Some(existing) => {
                let known_user = user.iter().any(|item| item.id == existing);
                let known_builtin = builtin.strategies.iter().any(|item| item.id == existing);
                if !known_user && !known_builtin {
                    return Err(AerowayError::UnknownStrategy(existing.to_string()));
                }
                existing.to_string()
            }
            None => {
                let taken: Vec<String> = builtin
                    .strategies
                    .iter()
                    .chain(user.iter())
                    .map(|item| item.id.clone())
                    .collect();
                allocate_strategy_id(&name, &taken)
            }
        };
        if id.is_none()
            && (user.iter().any(|item| item.id == strategy_id)
                || builtin.strategies.iter().any(|item| item.id == strategy_id))
        {
            return Err(AerowayError::msg("стратегия с таким идентификатором уже есть"));
        }
        let strategy = Strategy {
            id: strategy_id.clone(),
            name: name.trim().to_string(),
            description: description.trim().to_string(),
            tags: vec!["личная".into()],
            recommended: false,
            personal: true,
            editable: true,
            builtin: builtin.strategies.iter().any(|item| item.id == strategy_id),
            overridden: builtin.strategies.iter().any(|item| item.id == strategy_id),
            engine: "winws2".into(),
            source: "user".into(),
            args,
        };
        if let Some(existing) = user.iter_mut().find(|item| item.id == strategy_id) {
            *existing = strategy.clone();
        } else {
            user.push(strategy.clone());
        }
        save_user_strategies(&inner.paths.user_strategies_json, &user)?;
        inner.catalog = StrategyCatalog::load_merged(&inner.paths.strategies_json, &inner.paths.user_strategies_json)?;
        Ok(strategy)
    }

    /// Создаёт редактируемую копию любой стратегии.
    pub fn duplicate_strategy(&self, source_id: &str, new_name: &str) -> Result<Strategy> {
        let inner = self.inner.lock();
        let source = inner.catalog.get(source_id)?.clone();
        drop(inner);
        let name = if new_name.trim().is_empty() {
            format!("{} (копия)", source.name)
        } else {
            new_name.trim().to_string()
        };
        self.save_user_strategy(None, name, source.description, source.args)
    }

    /// Проверяет стратегию и возвращает список ошибок.
    pub fn validate_strategy(&self, name: &str, args: &[String]) -> crate::strategies::StrategyValidation {
        let (paths, ctx) = {
            let inner = self.inner.lock();
            (inner.paths.clone(), launch_context(&inner))
        };
        let cleaned = clean_args(args);
        let mut report = crate::strategies::validate_strategy_with(
            name,
            args,
            &paths.bin_dir,
            &paths.lists_dir,
            &paths.lua_dir,
            &ctx.game_filter,
            ctx.youtube_ws,
        );
        if !report.ok {
            return report;
        }
        let strategy = Strategy {
            id: String::new(),
            name: name.trim().to_string(),
            description: String::new(),
            tags: Vec::new(),
            recommended: false,
            personal: true,
            editable: true,
            builtin: false,
            overridden: false,
            engine: "winws2".into(),
            source: "user".into(),
            args: cleaned,
        };
        let expanded = crate::strategies::expand_args(&strategy, &ctx);
        if let Err(err) = crate::winws_probe::probe_strategy_args(&winws_exe(&paths), &expanded) {
            report.ok = false;
            report.errors.push(err.clone());
            let (line, index, token) = crate::winws_syntax::locate_source_issue(args, &err);
            report.issues.push(crate::winws_syntax::SyntaxIssue {
                message: if line > 0 && !err.contains("Строка ") {
                    format!("Строка {line}: {err}")
                } else {
                    err
                },
                token,
                line,
                index,
            });
            if line > 0 {
                if let Some(last) = report.errors.last_mut() {
                    if !last.contains("Строка ") {
                        *last = format!("Строка {line}: {last}");
                    }
                }
            }
        }
        report
    }

    /// Сбрасывает переопределение встроенной стратегии к стандартным аргументам.
    pub fn reset_strategy(&self, id: &str) -> Result<Strategy> {
        self.delete_user_strategy(id)?;
        let inner = self.inner.lock();
        inner.catalog.get(id).cloned()
    }

    /// Удаляет пользовательскую стратегию или снимает переопределение встроенной.
    pub fn delete_user_strategy(&self, id: &str) -> Result<()> {
        let mut inner = self.inner.lock();
        let mut user = load_user_strategies(&inner.paths.user_strategies_json)?;
        let before = user.len();
        user.retain(|item| item.id != id);
        if user.len() == before {
            return Err(AerowayError::msg("удалить можно только пользовательскую стратегию"));
        }
        save_user_strategies(&inner.paths.user_strategies_json, &user)?;
        inner.catalog = StrategyCatalog::load_merged(&inner.paths.strategies_json, &inner.paths.user_strategies_json)?;
        if inner.settings.last_strategy == id && inner.catalog.get(id).is_err() {
            inner.settings.last_strategy = inner
                .catalog
                .get("niko-alt11")
                .ok()
                .map(|item| item.id.clone())
                .or_else(|| inner.catalog.strategies.first().map(|item| item.id.clone()))
                .unwrap_or_else(|| "niko-alt11".into());
            inner.settings.save(&inner.paths.settings_json)?;
        }
        Ok(())
    }
}

fn winws_exe(paths: &AerowayPaths) -> std::path::PathBuf {
    let preferred = paths.winws2();
    if preferred.exists() {
        preferred
    } else {
        paths.bin_dir.join("winws2.exe")
    }
}

fn launch_context(inner: &EngineInner) -> LaunchContext {
    LaunchContext {
        bin_dir: inner.paths.bin_dir.clone(),
        lists_dir: inner.paths.lists_dir.clone(),
        lua_dir: inner.paths.lua_dir.clone(),
        game_filter: inner.game_filter.clone(),
        youtube_ws: inner.settings.youtube_ws,
    }
}
