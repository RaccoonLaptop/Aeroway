use aeroway_core::bypass::{BypassController, BypassStatus, LaunchMode};
use aeroway_core::diagnostics;
use aeroway_core::game_filter::{self, GameFilterState};
use aeroway_core::paths::AerowayPaths;
use aeroway_core::test_runner::{TestController, TestMode, TestRequest};
use aeroway_core::engine::Engine;
use aeroway_core::strategies::{
    expand_args, load_user_strategies, merge_catalog, validate_strategy, validate_strategy_fields,
    LaunchContext, StrategyCatalog,
};
use aeroway_core::targets::parse_targets;
use aeroway_core::test_runner::{score_result, sort_results, StrategyTestResult, TargetCheck};
use aeroway_core::update::{is_newer, UpdateManifest};
use aeroway_core::youtube_ws::{self, YoutubeWsExpansion, YoutubeWsMode};
use pretty_assertions::assert_eq;
use std::path::{Path, PathBuf};
/// `BypassController::stop()` на Windows делает `taskkill /IM winws2.exe`.
/// Этот замок не даёт параллельным тестам убить stub `winws2.exe` соседнего теста.
static WINWS_TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn lock_winws_tests() -> tokio::sync::MutexGuard<'static, ()> {
    WINWS_TEST_LOCK.blocking_lock()
}

async fn lock_winws_tests_async() -> tokio::sync::MutexGuard<'static, ()> {
    WINWS_TEST_LOCK.lock().await
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn catalog() -> StrategyCatalog {
    StrategyCatalog::load(&repo_root().join("packaging/strategies.json")).expect("strategies.json")
}

fn ctx(mode: YoutubeWsMode) -> LaunchContext {
    LaunchContext {
        bin_dir: PathBuf::from("/opt/aeroway/zapret/bin"),
        lists_dir: PathBuf::from("/opt/aeroway/lists"),
        lua_dir: PathBuf::from("/opt/aeroway/zapret/lua"),
        game_filter: GameFilterState::default(),
        youtube_ws: mode,
    }
}

#[test]
fn catalog_contains_flowseal_and_niko() {
    let catalog = catalog();
    assert_eq!(catalog.engine, "winws2");
    assert_eq!(catalog.flowseal, aeroway_core::FLOWSEAL_VERSION);
    assert_eq!(aeroway_core::FLOWSEAL_VERSION, "2.0.0");
    assert_eq!(catalog.strategies.len(), 25);
    assert_eq!(catalog.strategies[0].id, "niko-alt11");
    for id in [
        "general",
        "general-alt",
        "general-alt2",
        "general-alt3",
        "general-alt4",
        "general-alt5",
        "general-alt6",
        "general-alt7",
        "general-alt8",
        "general-alt9",
        "general-alt10",
        "general-alt11",
        "general-alt12",
        "general-alt13",
        "general-alt14",
        "general-exp",
        "general-fake-tls-auto",
        "general-fake-tls-auto-alt",
        "general-fake-tls-auto-alt2",
        "general-fake-tls-auto-alt3",
        "general-fake-tls-auto-alt4",
        "general-simple-fake",
        "general-simple-fake-alt",
        "general-simple-fake-alt2",
        "niko-alt11",
    ] {
        assert!(catalog.get(id).is_ok(), "нет стратегии {id}");
    }
    assert!(catalog.get("general").is_ok());
    assert!(catalog.get("general-alt14").is_ok());
    assert!(catalog.get("general-exp").is_ok());
    assert!(catalog.get("general-fake-tls-auto").is_ok());
    assert!(catalog.get("general-simple-fake").is_ok());
    let niko = catalog.get("niko-alt11").expect("niko");
    assert!(niko.personal);
    assert!(niko.recommended);
    assert!(niko.tags.iter().any(|t| t == "авторская"));
}

#[test]
fn strategies_use_winws2_syntax_only() {
    let catalog = catalog();
    for strategy in &catalog.strategies {
        let joined = strategy.args.join(" ");
        assert!(
            !joined.to_ascii_lowercase().contains("winws.exe"),
            "{}",
            strategy.id
        );
        assert!(!joined.contains("--dpi-desync"), "{}", strategy.id);
        assert!(
            strategy.args.iter().any(|a| a.contains("lua-desync") || a.contains("lua-init")),
            "{}",
            strategy.id
        );
        assert!(strategy.args.iter().any(|a| a == "{youtube_ws_options}"));
        assert!(strategy.args.iter().any(|a| a == "{youtube_ws_profile}"));
    }
}

#[test]
fn niko_alt11_winws2_arguments() {
    let catalog = catalog();
    let niko = catalog.get("niko-alt11").unwrap();
    let args = expand_args(niko, &ctx(YoutubeWsMode::Disabled));
    let joined = args.join(" ");
    assert!(joined.contains("--wf-tcp-out="));
    assert!(joined.contains("--lua-desync=fake:blob=quic_google:repeats=11"));
    assert!(joined.contains("--lua-desync=fake:blob=ACTIVE_DISCORD:repeats=6"));
    assert!(joined.contains("seqovl=681:seqovl_pattern=tls_google"));
    assert!(joined.contains("seqovl=664:seqovl_pattern=tls_onetrust"));
    assert!(joined.contains("--hostlist=/opt/aeroway/lists/list-google.txt"));
    assert!(joined.contains("--lua-init=@/opt/aeroway/zapret/lua/blobs.lua"));
    assert!(!joined.contains("winws.exe"));
    assert!(!joined.contains("--dpi-desync"));
    assert!(!joined.contains("GooglevideoWS"));
}

#[test]
fn youtube_ws_default_and_modes() {
    assert_eq!(YoutubeWsMode::default(), YoutubeWsMode::WsDisorder);
    let lua = Path::new("/opt/aeroway/zapret/lua");
    let disabled = YoutubeWsExpansion::expand(YoutubeWsMode::Disabled, lua);
    assert!(disabled.options.is_empty());
    assert!(disabled.profile.is_empty());

    let disorder = YoutubeWsExpansion::expand(YoutubeWsMode::WsDisorder, lua);
    assert!(disorder.options.iter().any(|a| a == "--wf-tcp-empty=1"));
    assert!(disorder
        .profile
        .iter()
        .any(|a| a.contains("multidisorder:pos=1,midsld-1")));

    let fake = YoutubeWsExpansion::expand(YoutubeWsMode::WsFake, lua);
    assert!(fake.options.iter().any(|a| a == "--blob=gz:0x00000000"));

    let disorder2 = YoutubeWsExpansion::expand(YoutubeWsMode::WsDisorder2, lua);
    assert!(disorder2
        .profile
        .iter()
        .any(|a| a.contains("endhost-3")));
}

#[test]
fn youtube_ws_applied_on_expand() {
    let catalog = catalog();
    let general = catalog.get("general").unwrap();
    let args = expand_args(general, &ctx(YoutubeWsMode::WsDisorder));
    assert!(args.iter().any(|a| a == "--name=GooglevideoWS"));
    assert!(args.iter().any(|a| a.contains("wssize-compensate.lua")));
}

#[test]
fn youtube_ws_file_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(youtube_ws::read_mode(dir.path()), YoutubeWsMode::WsDisorder);
    youtube_ws::write_mode(dir.path(), YoutubeWsMode::WsFake).unwrap();
    assert_eq!(youtube_ws::read_mode(dir.path()), YoutubeWsMode::WsFake);
}

#[test]
fn game_filter_disabled_uses_port_12() {
    let state = GameFilterState::default();
    assert_eq!(state.resolved_tcp(), "12");
    assert_eq!(state.resolved_udp(), "12");
    let catalog = catalog();
    let general = catalog.get("general").unwrap();
    let args = expand_args(general, &ctx(YoutubeWsMode::Disabled));
    assert!(args.iter().any(|a| a.contains("--wf-tcp-out=") && a.ends_with(",12")));
}

#[test]
fn parse_update_manifest() {
    let text = r#"{
        "version": "2.1.20",
        "installerUrl": "https://github.com/RaccoonLaptop/Aeroway/releases/download/v2.1.20/Aeroway-Setup.exe"
    }"#;
    let manifest = UpdateManifest::parse(text).unwrap();
    assert_eq!(manifest.version, "2.1.20");
    assert!(manifest.installer_url.contains("Aeroway-Setup.exe"));
    assert!(is_newer("3.0.0", "2.1.20"));
    assert!(!is_newer("2.1.20", "3.0.0"));
}

#[test]
fn parse_update_json_from_repo() {
    let text = std::fs::read_to_string(repo_root().join("update.json")).unwrap();
    let manifest = UpdateManifest::parse(&text).unwrap();
    assert!(!manifest.version.is_empty());
    assert!(manifest.installer_url.ends_with("/Aeroway-Setup.exe"));
    let packaged = std::fs::read_to_string(repo_root().join("packaging/update.json")).unwrap();
    assert_eq!(
        UpdateManifest::parse(&packaged).unwrap(),
        manifest
    );
    assert_eq!(manifest.version, "3.0.0");
    assert_eq!(
        manifest.installer_url,
        "https://github.com/RaccoonLaptop/Aeroway/releases/download/v3.0.0/Aeroway-Setup.exe"
    );
}

#[test]
fn production_installer_keeps_v2120_app_id_and_cleans_csharp_files() {
    let iss = std::fs::read_to_string(repo_root().join("installer/Aeroway.iss")).unwrap();
    assert!(iss.contains("AppId={{8F4E2A91-3C7D-4B6E-9F12-0A1B2C3D4E5F}"));
    assert!(iss.contains("DefaultDirName={code:ResolveInstallDir}"));
    assert!(iss.contains(r"{localappdata}\Aeroway"));
    assert!(iss.contains("UsePreviousAppDir=yes"));
    assert!(iss.contains("OutputBaseFilename=Aeroway-Setup"));
    assert!(iss.contains("CloseApplications=yes"));
    assert!(iss.contains("winws2.exe"));
    assert!(iss.contains("Aeroway-Preview.exe"));
    assert!(iss.contains("taskkill /F /T /IM Aeroway.exe") || iss.contains("/F /T /IM "));
    assert!(iss.contains("sc stop WinDivert"));
    assert!(iss.contains("sc stop WinDivert14"));
    assert!(iss.contains("sc stop Monkey"));
    assert!(iss.contains("sc stop Aeroway"));
    assert!(iss.contains("sc stop AerowayService"));
    assert!(iss.contains("sc stop zapret"));
    assert!(iss.contains("'runas'"));
    assert!(iss.contains("Sleep(1000)"));
    assert!(iss.contains("PrepareToInstall"));
    assert!(iss.contains("WaitUntilFileFree"));
    assert!(iss.contains("FindPreviousInstallDir"));
    assert!(iss.contains("HKLM64"));
    assert!(iss.contains("HKCU"));
    assert!(iss.contains("OutputBaseFilename=Aeroway-Preview-Setup"));
    assert!(iss.contains(r"{app}\Aeroway.dll"));
    assert!(iss.contains(r"{app}\Aeroway.deps.json"));
    assert!(iss.contains(r"{app}\Aeroway.runtimeconfig.json"));
    assert!(iss.contains("Filename: \"{app}\\Aeroway.exe\""));
    assert!(!iss.contains("skipifsilent"));
    assert!(!iss.contains(r"{app}\settings.json"));
    assert!(iss.contains("BackupLegacyUserData"));
    assert!(iss.contains("*-user.txt"));
}

#[test]
fn parse_targets_file() {
    let targets = aeroway_core::targets::default_targets();
    assert!(targets.iter().any(|t| t.key == "DiscordMain"));
    assert!(targets.iter().any(|t| t.key == "YouTubeWeb"));
    assert!(targets.iter().any(|t| t.ping_only()));
    let parsed = parse_targets(
        "### Discord\nDiscordMain = \"https://discord.com\"\nCloudflareDNS = \"PING:1.1.1.1\"\n",
    );
    assert_eq!(parsed.len(), 2);
}

#[test]
fn sort_best_results_first() {
    let mut results = vec![
        StrategyTestResult {
            strategy_id: "b".into(),
            strategy_name: "B".into(),
            score: 10,
            ok_count: 1,
            fail_count: 3,
            avg_latency_ms: Some(80),
            pass_percent: 0,
            avg_ping_ms: Some(80),
            rank: None,
            dpi_blocked: false,
            kind: aeroway_core::test_runner::TestKind::Standard,
            checks: vec![],
        },
        StrategyTestResult {
            strategy_id: "a".into(),
            strategy_name: "A".into(),
            score: 200,
            ok_count: 4,
            fail_count: 0,
            avg_latency_ms: Some(40),
            pass_percent: 0,
            avg_ping_ms: Some(40),
            rank: None,
            dpi_blocked: false,
            kind: aeroway_core::test_runner::TestKind::Standard,
            checks: vec![],
        },
        StrategyTestResult {
            strategy_id: "c".into(),
            strategy_name: "C".into(),
            score: 200,
            ok_count: 4,
            fail_count: 0,
            avg_latency_ms: Some(20),
            pass_percent: 0,
            avg_ping_ms: Some(20),
            rank: None,
            dpi_blocked: false,
            kind: aeroway_core::test_runner::TestKind::Standard,
            checks: vec![],
        },
    ];
    sort_results(&mut results);
    assert_eq!(results[0].strategy_id, "c");
    assert_eq!(results[0].rank, Some(1));
    assert_eq!(results[1].strategy_id, "a");
    assert_eq!(results[1].pass_percent, 100);
    assert_eq!(results[2].rank, Some(3));
    let mut zero = vec![StrategyTestResult {
        strategy_id: "zero".into(),
        strategy_name: "zero".into(),
        score: 0,
        ok_count: 0,
        fail_count: 4,
        avg_latency_ms: None,
        pass_percent: 0,
        avg_ping_ms: None,
        rank: None,
        dpi_blocked: false,
        kind: aeroway_core::test_runner::TestKind::Standard,
        checks: vec![],
    }];
    sort_results(&mut zero);
    assert_eq!(zero[0].pass_percent, 0);
    assert_eq!(zero[0].rank, None);
    assert_eq!(aeroway_core::test_runner::pass_percent(4, 5), 80);
    assert!(score_result(4, 0, Some(40)) > score_result(1, 3, Some(80)));
}

#[test]
fn save_and_load_test_results() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test_results.json");
    let mut results = vec![StrategyTestResult {
        strategy_id: "niko-alt11".into(),
        strategy_name: "Niko_ALT11".into(),
        score: 0,
        ok_count: 19,
        fail_count: 1,
        avg_latency_ms: Some(42),
        pass_percent: 0,
        avg_ping_ms: Some(42),
        rank: None,
        dpi_blocked: false,
        kind: aeroway_core::test_runner::TestKind::Dpi,
        checks: vec![],
    }];
    sort_results(&mut results);
    aeroway_core::test_runner::save_results(&path, &results).unwrap();
    let loaded = aeroway_core::test_runner::load_results(&path);
    assert_eq!(loaded[0].pass_percent, 95);
    assert_eq!(loaded[0].rank, Some(1));
    assert_eq!(loaded[0].kind, aeroway_core::test_runner::TestKind::Dpi);
}

fn sample_result(id: &str, kind: aeroway_core::test_runner::TestKind) -> StrategyTestResult {
    StrategyTestResult {
        strategy_id: id.into(),
        strategy_name: id.into(),
        score: 0,
        ok_count: 4,
        fail_count: 0,
        avg_latency_ms: Some(40),
        pass_percent: 0,
        avg_ping_ms: Some(40),
        rank: None,
        dpi_blocked: false,
        kind,
        checks: vec![],
    }
}

#[test]
fn saving_standard_results_keeps_dpi_results() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test_results.json");
    aeroway_core::test_runner::save_results(&path, &[sample_result("dpi-one", aeroway_core::test_runner::TestKind::Dpi)]).unwrap();
    aeroway_core::test_runner::save_results(&path, &[sample_result("std-one", aeroway_core::test_runner::TestKind::Standard)]).unwrap();
    let store = aeroway_core::test_runner::load_store(&path);
    assert_eq!(store.dpi.len(), 1);
    assert_eq!(store.dpi[0].strategy_id, "dpi-one");
    assert_eq!(store.standard.len(), 1);
    assert_eq!(store.standard[0].strategy_id, "std-one");
}

#[test]
fn saving_dpi_results_keeps_standard_results() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test_results.json");
    aeroway_core::test_runner::save_results(&path, &[sample_result("std-one", aeroway_core::test_runner::TestKind::Standard)]).unwrap();
    aeroway_core::test_runner::save_results(&path, &[sample_result("dpi-one", aeroway_core::test_runner::TestKind::Dpi)]).unwrap();
    let store = aeroway_core::test_runner::load_store(&path);
    assert_eq!(store.standard.len(), 1);
    assert_eq!(store.standard[0].strategy_id, "std-one");
    assert_eq!(store.dpi.len(), 1);
    assert_eq!(store.dpi[0].strategy_id, "dpi-one");
}

#[test]
fn legacy_test_results_array_migrates_by_kind() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test_results.json");
    let legacy = serde_json::json!([
        {
            "strategy_id": "std-one",
            "strategy_name": "std-one",
            "score": 10,
            "ok_count": 4,
            "fail_count": 0,
            "avg_latency_ms": 40,
            "kind": "standard",
            "checks": []
        },
        {
            "strategy_id": "dpi-one",
            "strategy_name": "dpi-one",
            "score": 8,
            "ok_count": 3,
            "fail_count": 1,
            "avg_latency_ms": 50,
            "mode": "dpi",
            "checks": []
        }
    ]);
    std::fs::write(&path, serde_json::to_string_pretty(&legacy).unwrap()).unwrap();
    let store = aeroway_core::test_runner::load_store(&path);
    assert_eq!(store.standard.len(), 1);
    assert_eq!(store.standard[0].strategy_id, "std-one");
    assert_eq!(store.dpi.len(), 1);
    assert_eq!(store.dpi[0].strategy_id, "dpi-one");
    assert_eq!(store.dpi[0].kind, aeroway_core::test_runner::TestKind::Dpi);
}

#[test]
fn reset_settings_keeps_user_strategies_and_lists() {
    let (_dir, paths) = isolated_paths();
    let engine = Engine::load_from(paths.clone()).unwrap();
    engine.set_autostart(true).unwrap();
    std::fs::write(paths.lists_dir.join("list-general-user.txt"), "user.example\n").unwrap();
    std::fs::write(
        &paths.user_strategies_json,
        r#"{"strategies":[{"id":"mine","name":"Mine","description":"","args":["--filter-tcp=443"],"personal":true}]}"#,
    )
    .unwrap();
    engine.reset_settings().unwrap();
    let snap = engine.snapshot().unwrap();
    assert!(!snap.settings.autostart);
    assert_eq!(snap.settings.last_strategy, "niko-alt11");
    assert_eq!(
        std::fs::read_to_string(paths.lists_dir.join("list-general-user.txt")).unwrap(),
        "user.example\n"
    );
    assert!(std::fs::read_to_string(&paths.user_strategies_json)
        .unwrap()
        .contains("mine"));
}

#[test]
fn cancel_flag_and_score_helpers() {
    let check = TargetCheck {
        key: "DiscordMain".into(),
        group: "Discord".into(),
        ok: true,
        latency_ms: Some(12),
        ping_ms: Some(10),
        detail: "HTTP 200".into(),
        http: Some("OK".into()),
        tls12: Some("OK".into()),
        tls13: Some("OK".into()),
        dpi: None,
    };
    assert!(check.ok);
    assert_eq!(score_result(0, 4, None) < 0, true);
}

#[tokio::test]
async fn test_controller_cancel_stops_run() {
    let _guard = lock_winws_tests_async().await;
    let root = repo_root();
    let paths = AerowayPaths::from_install_dir(root).unwrap();
    let catalog = catalog();
    let controller = TestController::new();
    let bypass = BypassController::new();
    let ctx = ctx(YoutubeWsMode::Disabled);
    let strategies = catalog.strategies.iter().take(2).cloned().collect::<Vec<_>>();
    let runner = controller.clone();
    let handle = tokio::spawn({
        let controller = controller.clone();
        async move {
            controller
                .run(
                    paths,
                    bypass,
                    strategies,
                    ctx,
                    aeroway_core::targets::default_targets(),
                    None,
                    aeroway_core::test_runner::TestKind::Standard,
                )
                .await
        }
    });
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    runner.request_cancel();
    let results = handle.await.unwrap().unwrap();
    let progress = controller.progress();
    assert!(progress.cancelled || progress.finished);
    assert!(!progress.running);
    let _ = results;
}

#[tokio::test]
async fn test_empty_strategy_list_finishes() {
    let _guard = lock_winws_tests_async().await;
    let root = repo_root();
    let paths = AerowayPaths::from_install_dir(root).unwrap();
    let controller = TestController::new();
    let results = controller
        .run(
            paths,
            BypassController::new(),
            vec![],
            ctx(YoutubeWsMode::Disabled),
            vec![],
            None,
            aeroway_core::test_runner::TestKind::Standard,
        )
        .await
        .unwrap();
    assert!(results.is_empty());
    assert!(controller.progress().finished);
}

#[test]
fn test_request_modes_deserialize() {
    let legacy_quick: TestRequest =
        serde_json::from_str(r#"{"mode":"quick","strategy_ids":[]}"#).unwrap();
    assert_eq!(legacy_quick.mode, TestMode::Full);
    let full: TestRequest =
        serde_json::from_str(r#"{"mode":"full","strategy_ids":["general","niko-alt11"]}"#).unwrap();
    assert_eq!(full.mode, TestMode::Full);
    assert_eq!(full.strategy_ids.len(), 2);
    let custom: TestRequest =
        serde_json::from_str(r#"{"mode":"custom","strategy_ids":["niko-alt11"]}"#).unwrap();
    assert_eq!(custom.mode, TestMode::Custom);
}

#[test]
fn game_filter_mode_switch_keeps_custom_ports_and_defaults() {
    let current = GameFilterState {
        mode: "disabled".into(),
        tcp_range: "2000-3000".into(),
        udp_range: "4000-5000".into(),
    };
    for mode in ["all", "tcp", "udp", "disabled"] {
        let next = game_filter::apply_update(
            &current,
            aeroway_core::game_filter::GameFilterUpdate {
                mode: mode.into(),
                tcp_range: None,
                udp_range: None,
            },
        );
        assert_eq!(next.mode, mode);
        assert_eq!(next.tcp_range, "2000-3000");
        assert_eq!(next.udp_range, "4000-5000");
    }
    let empty = GameFilterState {
        mode: "tcp".into(),
        tcp_range: String::new(),
        udp_range: "   ".into(),
    };
    let fallback = game_filter::apply_update(
        &empty,
        aeroway_core::game_filter::GameFilterUpdate {
            mode: "all".into(),
            tcp_range: None,
            udp_range: None,
        },
    );
    assert_eq!(fallback.tcp_range, "1024-65535");
    assert_eq!(fallback.udp_range, "1024-65535");
}

#[test]
fn game_filter_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let state = GameFilterState {
        mode: "tcp".into(),
        tcp_range: "1024-65535".into(),
        udp_range: "1024-65535".into(),
    };
    game_filter::write(dir.path(), &state).unwrap();
    let read = game_filter::read(dir.path());
    assert_eq!(read.mode, "tcp");
    assert_eq!(read.resolved_tcp(), "1024-65535");
    assert_eq!(read.resolved_udp(), "12");
}

fn isolated_paths() -> (tempfile::TempDir, AerowayPaths) {
    let dir = tempfile::tempdir().unwrap();
    let mut paths = AerowayPaths::from_install_dir(repo_root()).unwrap();
    paths.data_dir = dir.path().to_path_buf();
    paths.utils_dir = paths.data_dir.clone();
    paths.lists_dir = dir.path().join("lists");
    paths.bin_dir = dir.path().join("bin");
    paths.user_strategies_json = dir.path().join("user_strategies.json");
    paths.settings_json = dir.path().join("settings.json");
    paths.test_results_json = dir.path().join("test_results.json");
    seed_packaged_lists(&paths.lists_dir);
    copy_bin_files(&repo_root().join("packaging/zapret/bin"), &paths.bin_dir);
    install_fake_winws2(&paths.bin_dir, "ok");
    (dir, paths)
}

fn copy_bin_files(source: &Path, dest: &Path) {
    std::fs::create_dir_all(dest).unwrap();
    for entry in std::fs::read_dir(source).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, dest.join(path.file_name().unwrap())).unwrap();
        }
    }
}

fn install_fake_winws2(bin_dir: &Path, mode: &str) -> PathBuf {
    install_fake_winws2_as(
        bin_dir,
        mode,
        if cfg!(windows) { "winws2.exe" } else { "winws2" },
    )
}

/// Probe принимает путь к бинарю, поэтому stub не обязан называться `winws2.exe`.
/// Так `taskkill /IM winws2.exe` из параллельного `stop()` его не убивает.
fn install_fake_probe_stub(bin_dir: &Path, mode: &str) -> PathBuf {
    install_fake_winws2_as(
        bin_dir,
        mode,
        if cfg!(windows) {
            "aeroway-probe-stub.exe"
        } else {
            "aeroway-probe-stub"
        },
    )
}

fn install_fake_winws2_as(bin_dir: &Path, mode: &str, file_name: &str) -> PathBuf {
    std::fs::create_dir_all(bin_dir).unwrap();
    let exe = bin_dir.join(file_name);
    // На Windows нельзя перезаписывать уже запускавшийся .exe: файл ещё может
    // быть занят, и следующий CreateProcess завершается с ошибкой без вывода.
    if !exe.exists() {
        std::fs::copy(fake_winws2_binary(), &exe).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = std::fs::metadata(&exe).unwrap().permissions();
            permissions.set_mode(0o755);
            std::fs::set_permissions(&exe, permissions).unwrap();
        }
    }
    std::fs::write(bin_dir.join("fake-winws2.mode"), mode).unwrap();
    exe
}

fn fake_winws2_binary() -> PathBuf {
    static BUILT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("aeroway-fake-winws2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("fake_winws2.rs");
        std::fs::write(&source, FAKE_WINWS2_SOURCE).unwrap();
        let exe = dir.join(if cfg!(windows) { "fake-winws2.exe" } else { "fake-winws2" });
        let status = std::process::Command::new("rustc")
            .args(["-O", "-o"])
            .arg(&exe)
            .arg(&source)
            .status()
            .expect("rustc");
        assert!(status.success(), "не собрался тестовый winws2");
        exe
    }).clone()
}

const FAKE_WINWS2_SOURCE: &str = r#"
use std::env;
use std::fs;
use std::io::{self, Write};
use std::thread;
use std::time::Duration;

fn fail(message: &str) -> ! {
    let _ = writeln!(io::stderr(), "{message}");
    let _ = io::stderr().flush();
    std::process::exit(1);
}

fn main() {
    let exe = env::current_exe().unwrap();
    let dir = exe.parent().unwrap();
    let mode = fs::read_to_string(dir.join("fake-winws2.mode")).unwrap_or_else(|_| "ok".into());
    let args: Vec<String> = env::args().skip(1).collect();
    let _ = fs::write(
        dir.join("fake-winws2.log"),
        format!("mode={mode}\nargs={args:?}\n"),
    );
    let dry = args.iter().any(|item| item == "--dry-run");
    if mode.trim() == "hang" && dry {
        fail("unknown option --dry-run");
    }
    if args.iter().any(|item| item == "--templat" || item.starts_with("--templat=")) {
        fail("template 'h' not found");
    }
    if args.iter().any(|item| item == "--unknown-broken-flag" || item.starts_with("--unknown-broken-flag=")) {
        fail("unrecognized option '--unknown-broken-flag'");
    }
    if mode.trim() == "exit" {
        let _ = writeln!(io::stderr(), "winws2 failed");
        let _ = io::stderr().flush();
        std::process::exit(2);
    }
    if !dry {
        fs::write(dir.join("fake-winws2.pid"), std::process::id().to_string()).unwrap();
        // Не использовать timeout: на Windows при перенаправленном stdin он сразу падает.
        // Ожидание только через sleep, без чтения stdin.
        thread::sleep(Duration::from_secs(30));
    }
}
"#;

fn valid_dry_run_args() -> Vec<String> {
    vec!["--wf-tcp-out=443".into(), "--lua-desync=fake".into()]
}

fn seed_packaged_lists(dest: &Path) {
    std::fs::create_dir_all(dest).unwrap();
    let source = repo_root().join("packaging").join("lists");
    for entry in std::fs::read_dir(&source).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("txt") {
            continue;
        }
        let Some(name) = path.file_name() else {
            continue;
        };
        std::fs::copy(&path, dest.join(name)).unwrap();
    }
}

#[test]
fn diagnostics_returns_structured_russian_checks() {
    let (_dir, paths) = isolated_paths();
    paths.ensure_layout().unwrap();
    let report = diagnostics::run(
        &paths,
        BypassStatus {
            running: false,
            strategy_id: None,
            strategy_name: None,
            mode: LaunchMode::Process,
            pid: None,
            uptime_secs: None,
        },
    );
    assert!(!report.checks.is_empty());
    assert!(report.checks.iter().any(|item| item.id == "admin"));
    assert!(report.checks.iter().any(|item| item.id == "lists"));
    assert!(report.text.contains("Права администратора"));
    assert!(report.lines.iter().all(|line| {
        line.starts_with('✓') || line.starts_with('⚠') || line.starts_with('✗') || line.starts_with('○')
    }));
}

#[test]
fn winws2_probe_accepts_valid_args_and_kills_fallback_process() {
    let dir = tempfile::tempdir().unwrap();
    let exe = install_fake_probe_stub(dir.path(), "ok");
    aeroway_core::winws_probe::probe_strategy_args(&exe, &["--wf-tcp-out=443".into()]).unwrap();

    install_fake_probe_stub(dir.path(), "hang");
    let started = std::time::Instant::now();
    if let Err(err) = aeroway_core::winws_probe::probe_strategy_args(&exe, &["--wf-tcp-out=443".into()]) {
        let log = std::fs::read_to_string(dir.path().join("fake-winws2.log")).unwrap_or_default();
        panic!("{err}; stub log: {log}");
    }
    assert!(started.elapsed() < std::time::Duration::from_secs(3));
    let pid: u32 = std::fs::read_to_string(dir.path().join("fake-winws2.pid")).unwrap().parse().unwrap();
    assert!(!process_alive(pid), "тестовый winws2 остался запущенным");
}

#[test]
fn winws2_probe_reports_template_error_and_nonzero_exit() {
    let dir = tempfile::tempdir().unwrap();
    let exe = install_fake_probe_stub(dir.path(), "ok");
    let err = aeroway_core::winws_probe::probe_strategy_args(&exe, &["--templat=h".into()]).unwrap_err();
    assert!(err.contains("template 'h' not found"), "{err}");

    install_fake_probe_stub(dir.path(), "exit");
    let err = aeroway_core::winws_probe::probe_strategy_args(&exe, &["--wf-tcp-out=443".into()]).unwrap_err();
    assert!(err.contains("winws2 failed") || err.contains("код выхода"), "{err}");
}

#[test]
fn save_rejects_strategy_when_winws2_reports_bad_args() {
    let _guard = lock_winws_tests();
    let (_dir, paths) = isolated_paths();
    let engine = Engine::load_from(paths.clone()).unwrap();
    let err = engine
        .save_user_strategy(
            None,
            "Сломанная".into(),
            "".into(),
            vec!["--wf-tcp-out=443".into(), "--unknown-broken-flag".into()],
        )
        .unwrap_err();
    let message = err.to_string();
    assert!(
        message.contains("unknown-broken-flag")
            || message.contains("unrecognized")
            || message.contains("unrecognised")
            || message.contains("unknown option")
            || message.contains("invalid option"),
        "{message}"
    );
    assert!(load_user_strategies(&paths.user_strategies_json).unwrap().is_empty());
}

fn process_alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(windows)]
    {
        let output = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}")])
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stdout).contains(&pid.to_string())
    }
}

#[test]
fn user_strategy_validation_rejects_empty_and_legacy_syntax() {
    assert!(validate_strategy_fields("", &["--new".into()]).is_err());
    assert!(validate_strategy_fields("Моя", &[]).is_err());
    assert!(validate_strategy_fields("Моя", &["winws.exe".into()]).is_err());
    assert!(validate_strategy_fields("Моя", &["--dpi-desync=fake".into()]).is_err());
    assert!(validate_strategy_fields("Моя", &["--new".into()]).is_ok());
}

#[test]
fn validate_strategy_finds_placeholder_files_with_mixed_separators() {
    let (_dir, paths) = isolated_paths();
    paths.ensure_layout().unwrap();
    let general = catalog().get("general").unwrap().clone();
    let report = validate_strategy(
        &general.name,
        &general.args,
        &paths.bin_dir,
        &paths.lists_dir,
        &paths.lua_dir,
    );
    assert!(report.ok, "{:?}", report.errors);

    let missing = validate_strategy(
        "Проверка",
        &["--lua-init=@{lua}/missing-script.lua".into()],
        &paths.bin_dir,
        &paths.lists_dir,
        &paths.lua_dir,
    );
    assert!(!missing.ok);
    assert!(missing.errors.iter().any(|item| item.contains("missing-script.lua")));
}

fn syntax_dirs() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf) {
    let root = repo_root();
    let dir = tempfile::tempdir().unwrap();
    let lists = dir.path().join("lists");
    std::fs::create_dir_all(&lists).unwrap();
    for entry in std::fs::read_dir(root.join("packaging/lists")).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, lists.join(path.file_name().unwrap())).unwrap();
        }
    }
    aeroway_core::paths::ensure_user_lists(&lists).unwrap();
    (
        dir,
        root.join("packaging/zapret/bin"),
        lists,
        root.join("packaging/zapret/lua"),
    )
}

fn syntax_report(args: &[&str]) -> aeroway_core::strategies::StrategyValidation {
    let (_dir, bin, lists, lua) = syntax_dirs();
    let args: Vec<String> = args.iter().map(|item| (*item).to_string()).collect();
    validate_strategy("Проверка", &args, &bin, &lists, &lua)
}

#[test]
fn builtin_strategies_pass_static_winws2_validator() {
    let (_dir, bin, lists, lua) = syntax_dirs();
    let catalog = catalog();
    assert_eq!(catalog.strategies.len(), 25);
    for strategy in &catalog.strategies {
        let report = validate_strategy(&strategy.name, &strategy.args, &bin, &lists, &lua);
        assert!(report.ok, "{}: {:?}", strategy.id, report.errors);
    }
    assert!(catalog.get("niko-alt11").is_ok());
}

#[test]
fn static_validator_rejects_truncated_flag_and_missing_template() {
    let truncated = syntax_report(&["--wf-tcp-out=443", "--templat=h"]);
    assert!(!truncated.ok);
    assert!(
        truncated.errors.iter().any(|item| item.contains("--templat") && item.contains("--template")),
        "{:?}",
        truncated.errors
    );
    assert!(truncated.errors.iter().any(|item| item.contains("Строка 2")), "{:?}", truncated.errors);
    assert_eq!(truncated.issues[0].token, "--templat=h");

    let bare = syntax_report(&["--wf-tcp-out=443", "--templat"]);
    assert!(!bare.ok);
    assert!(bare.errors.iter().any(|item| item.contains("--template")), "{:?}", bare.errors);

    let missing = syntax_report(&["--wf-tcp-out=443", "--import=h", "--lua-desync=fake"]);
    assert!(!missing.ok);
    assert!(
        missing.errors.iter().any(|item| item.contains("шаблон") && item.contains('h')),
        "{:?}",
        missing.errors
    );
}

fn editor_lines_with_error(error_line: &str) -> Vec<String> {
    [
        "--wf-tcp-out=443",
        "--wf-udp-out=443",
        "{youtube_ws_options}",
        "--lua-init=@{lua}/zapret-lib.lua",
        "{youtube_ws_profile}",
        error_line,
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

#[test]
fn placeholder_expansion_keeps_source_line_and_single_import_error() {
    let lines = editor_lines_with_error("--import=");
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let report = syntax_report(&refs);
    assert!(!report.ok, "{:?}", report.errors);
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert_eq!(report.issues.len(), 1, "{:?}", report.issues);
    assert_eq!(report.issues[0].line, 6);
    assert!(
        report.errors[0].contains("Строка 6") && report.errors[0].contains("--import") && report.errors[0].contains("шаблон"),
        "{:?}",
        report.errors
    );

    for broken in ["--template=", "--templat", "--import=h"] {
        let lines = editor_lines_with_error(broken);
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let report = syntax_report(&refs);
        assert!(!report.ok, "{broken}: {:?}", report.errors);
        assert_eq!(report.issues.len(), 1, "{broken}: {:?}", report.issues);
        assert_eq!(report.issues[0].line, 6, "{broken}: {:?}", report.issues);
        assert!(report.errors[0].contains("Строка 6"), "{broken}: {:?}", report.errors);
    }
}

#[test]
fn static_validator_rejects_bad_ports_payload_range_and_files() {
    let port = syntax_report(&["--wf-tcp-out=70000"]);
    assert!(!port.ok, "{:?}", port.errors);
    let reversed = syntax_report(&["--filter-tcp=443-80"]);
    assert!(!reversed.ok, "{:?}", reversed.errors);
    let payload = syntax_report(&["--payload=not_a_payload"]);
    assert!(!payload.ok, "{:?}", payload.errors);
    let range = syntax_report(&["--out-range=nope"]);
    assert!(!range.ok, "{:?}", range.errors);

    let hostlist = syntax_report(&["--hostlist={lists}/missing-hostlist.txt"]);
    assert!(hostlist.errors.iter().any(|item| item.contains("missing-hostlist.txt")), "{:?}", hostlist.errors);
    let lua = syntax_report(&["--lua-init=@{lua}/missing-script.lua"]);
    assert!(lua.errors.iter().any(|item| item.contains("missing-script.lua")), "{:?}", lua.errors);
    let ipset = syntax_report(&["--ipset={lists}/missing-ipset.txt"]);
    assert!(ipset.errors.iter().any(|item| item.contains("missing-ipset.txt")), "{:?}", ipset.errors);
    let blob = syntax_report(&["--blob=demo:@{bin}/missing-blob.bin"]);
    assert!(!blob.ok, "{:?}", blob.errors);
    assert!(blob.errors.iter().any(|item| item.contains("blob") || item.contains("missing-blob.bin")), "{:?}", blob.errors);
}

#[test]
fn merge_keeps_builtin_and_adds_user_override() {
    let builtin = catalog();
    assert!(!builtin.get("niko-alt11").unwrap().editable);
    let user = vec![aeroway_core::Strategy {
        id: "niko-alt11".into(),
        name: "Niko_ALT11 правка".into(),
        description: "переопределение".into(),
        tags: vec!["личная".into()],
        recommended: false,
        personal: true,
        editable: true,
        builtin: true,
        overridden: false,
        engine: "winws2".into(),
        source: "user".into(),
        args: vec!["--new".into(), "{youtube_ws_options}".into()],
    }, aeroway_core::Strategy {
        id: "user-demo".into(),
        name: "Демо".into(),
        description: "личная".into(),
        tags: vec![],
        recommended: false,
        personal: false,
        editable: false,
        builtin: false,
        overridden: false,
        engine: "winws2".into(),
        source: "user".into(),
        args: vec!["--new".into()],
    }];
    let merged = merge_catalog(builtin, user);
    assert_eq!(merged.strategies.len(), 26);
    let niko = merged.get("niko-alt11").unwrap();
    assert!(niko.editable);
    assert!(niko.overridden);
    assert_eq!(niko.name, "Niko_ALT11 правка");
    let demo = merged.get("user-demo").unwrap();
    assert!(demo.personal);
    assert!(demo.editable);
    assert!(!demo.overridden);
    assert!(!catalog().get("general").unwrap().overridden);
}

#[test]
fn save_update_duplicate_and_delete_user_strategy() {
    let _guard = lock_winws_tests();
    let (_dir, paths) = isolated_paths();
    let engine = Engine::load_from(paths.clone()).unwrap();
    let created = engine
        .save_user_strategy(
            None,
            "Домашняя".into(),
            "проверка".into(),
            valid_dry_run_args(),
        )
        .unwrap();
    assert!(created.editable);
    assert!(created.id.starts_with("user-"));
    let stored = load_user_strategies(&paths.user_strategies_json).unwrap();
    assert_eq!(stored.len(), 1);

    let updated = engine
        .save_user_strategy(
            Some(created.id.clone()),
            "Домашняя 2".into(),
            "обновлено".into(),
            valid_dry_run_args(),
        )
        .unwrap();
    assert_eq!(updated.name, "Домашняя 2");
    assert_eq!(
        engine.snapshot().unwrap().strategies.iter().find(|item| item.id == created.id).unwrap().description,
        "обновлено"
    );

    let copy = engine.duplicate_strategy("general", "general копия").unwrap();
    assert_ne!(copy.id, "general");
    assert!(copy.editable);
    assert_eq!(copy.args, catalog().get("general").unwrap().args);

    engine.delete_user_strategy(&created.id).unwrap();
    engine.delete_user_strategy(&copy.id).unwrap();
    assert!(load_user_strategies(&paths.user_strategies_json).unwrap().is_empty());
    assert!(engine.delete_user_strategy("general").is_err());
}

#[test]
fn deleting_selected_user_strategy_falls_back_to_niko() {
    let _guard = lock_winws_tests();
    let (_dir, paths) = isolated_paths();
    let engine = Engine::load_from(paths.clone()).unwrap();
    let created = engine
        .save_user_strategy(
            None,
            "Временная".into(),
            "".into(),
            valid_dry_run_args(),
        )
        .unwrap();
    let mut settings = aeroway_core::settings::AppSettings::load(&paths.settings_json);
    settings.last_strategy = created.id.clone();
    settings.save(&paths.settings_json).unwrap();
    let engine = Engine::load_from(paths.clone()).unwrap();
    engine.delete_user_strategy(&created.id).unwrap();
    assert_eq!(engine.snapshot().unwrap().settings.last_strategy, "niko-alt11");
}

#[test]
fn preview_install_keeps_lists_and_settings_out_of_global_aeroway() {
    let install = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    fs_write_preview_install(install.path());
    let paths = AerowayPaths::from_install_dir_with_data_dir(install.path().to_path_buf(), data.path()).unwrap();
    assert!(paths.preview);
    assert_eq!(paths.data_dir, data.path());
    assert_eq!(paths.settings_json, data.path().join("settings.json"));
    assert_eq!(paths.test_results_json, data.path().join("test_results.json"));
    assert_eq!(paths.user_strategies_json, data.path().join("user_strategies.json"));
    assert_eq!(paths.lists_dir, data.path().join("lists"));
    assert!(paths.lists_dir.join("list-general.txt").exists());
    assert!(!paths.data_dir.ends_with("Aeroway"));
    let mut engine_paths = AerowayPaths::from_install_dir(repo_root()).unwrap();
    engine_paths.preview = true;
    engine_paths.data_dir = data.path().to_path_buf();
    engine_paths.utils_dir = engine_paths.data_dir.clone();
    engine_paths.lists_dir = data.path().join("lists");
    engine_paths.settings_json = data.path().join("settings.json");
    engine_paths.test_results_json = data.path().join("test_results.json");
    engine_paths.user_strategies_json = data.path().join("user_strategies.json");
    let _guard = lock_winws_tests();
    let engine = Engine::load_from(engine_paths).unwrap();
    engine.set_run_as_service(true).unwrap();
    assert!(engine.snapshot().unwrap().settings.run_as_service);
    assert!(engine.snapshot().unwrap().preview);
    engine.stop().unwrap();
}

#[test]
fn test_runner_keeps_fast_switch_and_full_stop_cleanup() {
    let runner = std::fs::read_to_string(repo_root().join("crates/aeroway-core/src/test_runner.rs")).unwrap();
    let bypass = std::fs::read_to_string(repo_root().join("crates/aeroway-core/src/bypass.rs")).unwrap();
    assert!(runner.contains("start_for_test"));
    assert!(runner.contains("stop_process_only"));
    assert!(runner.contains("TestHttpClients::new"));
    assert!(runner.contains("tokio::join!"));
    assert!(!runner.contains("Duration::from_millis(700)"));
    assert!(bypass.contains("fn stop_inner(&self, unload_windivert: bool)"));
    assert!(bypass.contains("if unload_windivert"));
}

#[test]
fn preview_runtime_matches_production_cleanup() {
    let source = std::fs::read_to_string(repo_root().join("crates/aeroway-core/src/bypass.rs")).unwrap();
    assert!(!source.contains("preview_started_service"));
    assert!(!source.contains("в режиме Preview служба Windows недоступна"));
    assert!(source.contains("kill_winws2()"));
    assert!(source.contains("windivert::stop_driver_services()"));
    let windivert = std::fs::read_to_string(repo_root().join("crates/aeroway-core/src/windivert.rs")).unwrap();
    assert!(!windivert.contains("if !paths.preview"));
    let engine = std::fs::read_to_string(repo_root().join("crates/aeroway-core/src/engine.rs")).unwrap();
    assert!(!engine.contains("в режиме Preview служба Windows недоступна"));
}

#[test]
fn immediate_process_exit_is_reported_in_russian() {
    use aeroway_core::bypass::{ensure_spawned_process_alive, immediate_exit_message, WinwsLogLine};
    use std::process::{Command, Stdio};
    use std::thread;
    use std::time::Duration;

    let mut command = if cfg!(windows) {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "echo boom 1>&2 & exit 7"]);
        cmd
    } else {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "echo boom >&2; exit 7"]);
        cmd
    };
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn failing process");
    thread::sleep(Duration::from_millis(250));
    let logs = vec![WinwsLogLine {
        ts_ms: 0,
        stream: "stderr".into(),
        text: "boom".into(),
    }];
    let err = ensure_spawned_process_alive(&mut child, &logs)
        .unwrap_err()
        .to_string();
    assert!(err.contains("winws2.exe завершился сразу после запуска"));
    assert!(err.contains("boom"));
    assert!(immediate_exit_message(Some(7), &[]).contains("код выхода 7"));

    let mut alive = if cfg!(windows) {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "ping -n 3 127.0.0.1 >NUL"]);
        cmd
    } else {
        let mut cmd = Command::new("sleep");
        cmd.arg("2");
        cmd
    };
    let mut running = alive
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn live process");
    ensure_spawned_process_alive(&mut running, &[]).unwrap();
    let _ = running.kill();
    let _ = running.wait();
}

fn fs_write_preview_install(root: &std::path::Path) {
    std::fs::create_dir_all(root.join("lists")).unwrap();
    std::fs::write(root.join("strategies.json"), "{\"version\":\"3\",\"engine\":\"winws2\",\"strategies\":[]}").unwrap();
    std::fs::write(root.join("lists").join("list-general.txt"), "example.com\n").unwrap();
    std::fs::write(root.join(".preview"), "preview").unwrap();
}
