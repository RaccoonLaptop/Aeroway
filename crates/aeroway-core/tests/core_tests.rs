use aeroway_core::bypass::BypassController;
use aeroway_core::game_filter::{self, GameFilterState};
use aeroway_core::paths::AerowayPaths;
use aeroway_core::test_runner::{TestController, TestMode, TestRequest};
use aeroway_core::strategies::{expand_args, LaunchContext, StrategyCatalog};
use aeroway_core::targets::parse_targets;
use aeroway_core::test_runner::{score_result, sort_results, StrategyTestResult, TargetCheck};
use aeroway_core::update::{is_newer, UpdateManifest};
use aeroway_core::youtube_ws::{self, YoutubeWsExpansion, YoutubeWsMode};
use pretty_assertions::assert_eq;
use std::path::{Path, PathBuf};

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
    assert_eq!(catalog.flowseal, "2.0.0");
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
            checks: vec![],
        },
    ];
    sort_results(&mut results);
    assert_eq!(results[0].strategy_id, "c");
    assert_eq!(results[0].rank, Some(1));
    assert_eq!(results[1].strategy_id, "a");
    assert_eq!(results[1].pass_percent, 100);
    assert_eq!(results[2].rank, Some(3));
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
        checks: vec![],
    }];
    sort_results(&mut results);
    aeroway_core::test_runner::save_results(&path, &results).unwrap();
    let loaded = aeroway_core::test_runner::load_results(&path);
    assert_eq!(loaded[0].pass_percent, 95);
    assert_eq!(loaded[0].rank, Some(1));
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
    };
    assert!(check.ok);
    assert_eq!(score_result(0, 4, None) < 0, true);
}

#[tokio::test]
async fn test_controller_cancel_stops_run() {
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
                    aeroway_core::targets::quick_targets(),
                    None,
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
        )
        .await
        .unwrap();
    assert!(results.is_empty());
    assert!(controller.progress().finished);
}

#[test]
fn test_request_modes_deserialize() {
    let quick: TestRequest = serde_json::from_str(r#"{"mode":"quick","strategy_ids":[]}"#).unwrap();
    assert_eq!(quick.mode, TestMode::Quick);
    let full: TestRequest =
        serde_json::from_str(r#"{"mode":"full","strategy_ids":["general","niko-alt11"]}"#).unwrap();
    assert_eq!(full.strategy_ids.len(), 2);
    let custom: TestRequest =
        serde_json::from_str(r#"{"mode":"custom","strategy_ids":["niko-alt11"]}"#).unwrap();
    assert_eq!(custom.mode, TestMode::Custom);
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
