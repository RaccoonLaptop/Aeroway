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
use crate::strategies::{LaunchContext, Strategy, StrategyCatalog};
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
    pub game_filter: GameFilterState,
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
        paths.ensure_layout()?;
        let catalog = StrategyCatalog::load(&paths.strategies_json)?;
        let mut settings = AppSettings::load(&paths.settings_json);
        settings.youtube_ws = youtube_ws::read_mode(&paths.utils_dir);
        if settings.last_strategy.is_empty() {
            settings.last_strategy = catalog
                .strategies
                .first()
                .map(|s| s.id.clone())
                .unwrap_or_else(|| "general".into());
        }
        if settings.hide_windivert {
            let _ = windivert::apply_hide(&paths, true);
        }
        let game_filter = game_filter::read(&paths.utils_dir);
        let lists = lists::list_files(&paths.lists_dir)?;
        let tests = TestController::new();
        tests.restore(test_runner::load_results(&paths.test_results_json));
        Ok(Self {
            inner: Arc::new(Mutex::new(EngineInner {
                paths,
                settings,
                catalog,
                game_filter,
                lists,
                net_flow: NetFlow::default(),
            })),
            bypass: BypassController::new(),
            tests,
        })
    }

    pub fn snapshot(&self) -> Result<AppSnapshot> {
        let mut inner = self.inner.lock();
        let net = inner.net_flow.snapshot();
        Ok(AppSnapshot {
            version: env!("CARGO_PKG_VERSION").into(),
            flowseal: inner.catalog.flowseal.clone(),
            elevated: admin::is_elevated(),
            settings: inner.settings.clone(),
            strategies: inner.catalog.strategies.clone(),
            lists: inner.lists.clone(),
            bypass: self.bypass.status(),
            youtube_ws: inner.settings.youtube_ws,
            hide_windivert: inner.settings.hide_windivert,
            game_filter: inner.game_filter.clone(),
            net,
            test: self.tests.progress(),
        })
    }

    pub fn start(&self, strategy_id: &str) -> Result<BypassStatus> {
        if self.tests.is_running() {
            return Err(AerowayError::TestBusy);
        }
        let inner = self.inner.lock();
        let strategy = inner.catalog.get(strategy_id)?.clone();
        let ctx = launch_context(&inner);
        let mode = if inner.settings.run_as_service {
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
        inner.settings.run_as_service = enabled;
        inner.settings.save(&inner.paths.settings_json)?;
        Ok(())
    }

    pub fn set_game_filter(&self, state: GameFilterState) -> Result<()> {
        let mut inner = self.inner.lock();
        game_filter::write(&inner.paths.utils_dir, &state)?;
        inner.game_filter = state;
        Ok(())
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

    pub fn diagnostics(&self) -> DiagnosticReport {
        let inner = self.inner.lock();
        diagnostics::run(&inner.paths, self.bypass.status())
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
            if request.mode == TestMode::Quick && request.strategy_ids.is_empty() {
                strategies.retain(|s| s.recommended || s.personal);
                if strategies.len() < 4 {
                    strategies = inner.catalog.strategies.iter().take(6).cloned().collect();
                }
            }
            if request.mode == TestMode::Custom && request.strategy_ids.is_empty() {
                strategies.clear();
            }
            let targets: Vec<TestTarget> = if request.mode == TestMode::Quick {
                targets::quick_targets()
            } else {
                targets::default_targets()
            };
            let restore = inner
                .catalog
                .get(&inner.settings.last_strategy)
                .ok()
                .cloned()
                .map(|s| {
                    let mode = if inner.settings.run_as_service {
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
            )
            .await?;
        let progress = self.tests.progress();
        if !progress.results.is_empty() {
            test_runner::save_results(&paths.test_results_json, &progress.results)?;
        }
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
