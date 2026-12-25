use crate::error::{AerowayError, Result};
use crate::game_filter::GameFilterState;
use crate::youtube_ws::{YoutubeWsExpansion, YoutubeWsMode};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Каталог стратегий из strategies.json.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyCatalog {
    pub version: String,
    pub engine: String,
    #[serde(default)]
    pub flowseal: String,
    pub strategies: Vec<Strategy>,
}

/// Одна стратегия запуска winws2.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Strategy {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub recommended: bool,
    #[serde(default)]
    pub personal: bool,
    #[serde(default = "default_engine")]
    pub engine: String,
    #[serde(default)]
    pub source: String,
    pub args: Vec<String>,
}

fn default_engine() -> String {
    "winws2".into()
}

fn natural_key(name: &str) -> String {
    let mut out = String::new();
    let mut digits = String::new();
    for ch in name.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else {
            if !digits.is_empty() {
                out.push_str(&format!("{digits:0>4}"));
                digits.clear();
            }
            out.extend(ch.to_lowercase());
        }
    }
    if !digits.is_empty() {
        out.push_str(&format!("{digits:0>4}"));
    }
    out
}

impl StrategyCatalog {
    pub fn load(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)
            .map_err(|_| AerowayError::MissingFile(path.display().to_string()))?;
        let catalog: Self = serde_json::from_str(&text)?;
        if catalog.strategies.is_empty() {
            return Err(AerowayError::msg("strategies.json не содержит стратегий"));
        }
        if catalog.engine != "winws2" {
            return Err(AerowayError::msg("каталог стратегий должен использовать winws2"));
        }
        for strategy in &catalog.strategies {
            if strategy.args.iter().any(|a| a.to_ascii_lowercase().contains("winws.exe")) {
                return Err(AerowayError::msg(format!(
                    "стратегия {} всё ещё ссылается на winws.exe",
                    strategy.id
                )));
            }
            if strategy.args.iter().any(|a| a.contains("--dpi-desync")) {
                return Err(AerowayError::msg(format!(
                    "стратегия {} использует устаревший синтаксис winws",
                    strategy.id
                )));
            }
        }
        let mut catalog = catalog;
        catalog.strategies.sort_by(|a, b| {
            b.personal
                .cmp(&a.personal)
                .then_with(|| b.recommended.cmp(&a.recommended))
                .then_with(|| natural_key(&a.name).cmp(&natural_key(&b.name)))
        });
        Ok(catalog)
    }

    pub fn get(&self, id: &str) -> Result<&Strategy> {
        self.strategies
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| AerowayError::UnknownStrategy(id.to_string()))
    }
}

/// Контекст подстановки путей и фильтров.
#[derive(Debug, Clone)]
pub struct LaunchContext {
    pub bin_dir: PathBuf,
    pub lists_dir: PathBuf,
    pub lua_dir: PathBuf,
    pub game_filter: GameFilterState,
    pub youtube_ws: YoutubeWsMode,
}

/// Собирает аргументы winws2 для выбранной стратегии.
pub fn expand_args(strategy: &Strategy, ctx: &LaunchContext) -> Vec<String> {
    let youtube = YoutubeWsExpansion::expand(ctx.youtube_ws, &ctx.lua_dir);
    let mut out = Vec::new();
    for raw in &strategy.args {
        match raw.as_str() {
            "{youtube_ws_options}" => out.extend(youtube.options.clone()),
            "{youtube_ws_profile}" => out.extend(youtube.profile.clone()),
            other => out.push(substitute(other, ctx)),
        }
    }
    out
}

fn substitute(value: &str, ctx: &LaunchContext) -> String {
    value
        .replace("{bin}", &ctx.bin_dir.display().to_string())
        .replace("{lists}", &ctx.lists_dir.display().to_string())
        .replace("{lua}", &ctx.lua_dir.display().to_string())
        .replace("{game_filter_tcp}", ctx.game_filter.resolved_tcp())
        .replace("{game_filter_udp}", ctx.game_filter.resolved_udp())
        .replace(
            "{game_filter}",
            if ctx.game_filter.mode == "all" || ctx.game_filter.mode == "tcp" {
                ctx.game_filter.resolved_tcp()
            } else {
                ctx.game_filter.resolved_udp()
            },
        )
}
