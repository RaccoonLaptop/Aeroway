//! Общее ядро Aeroway: стратегии winws2, списки, обход, тесты и обновления.

pub mod admin;
pub mod autostart;
pub mod backup;
pub mod bandwidth_scale;
pub mod bypass;
pub mod diagnostics;
pub mod dpi;
pub mod engine;
pub mod error;
pub mod flow_trace;
pub mod game_filter;
pub mod hidden_command;
pub mod legacy;
pub mod lists;
pub mod net_flow;
pub mod wave_math;
pub mod paths;
pub mod winws_probe;
pub mod winws_syntax;
pub mod service_tools;
pub mod settings;
pub mod single_instance;
pub mod strategies;
pub mod targets;
pub mod test_runner;
pub mod update;
pub mod windivert;
pub mod youtube_ws;

pub use engine::{AppSnapshot, Engine};
pub use hidden_command::hidden_command;
pub use net_flow::NetSpeed;
pub use error::{AerowayError, Result};
pub use strategies::{Strategy, StrategyCatalog, StrategyValidation, UserStrategyFile, FLOWSEAL_VERSION};
pub use test_runner::{sort_results, TestMode, TestProgress, TestRequest, TestResultsStore};
pub use update::UpdateManifest;
pub use youtube_ws::YoutubeWsMode;
