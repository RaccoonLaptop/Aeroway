use crate::error::{AerowayError, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const FILE_NAME: &str = "game_filter.enabled";
pub const DEFAULT_RANGE: &str = "1024-65535";
pub const DISABLED_PORT: &str = "12";

/// Состояние игрового фильтра Flowseal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameFilterState {
    pub mode: String,
    pub tcp_range: String,
    pub udp_range: String,
}

impl Default for GameFilterState {
    fn default() -> Self {
        Self {
            mode: "disabled".into(),
            tcp_range: DEFAULT_RANGE.into(),
            udp_range: DEFAULT_RANGE.into(),
        }
    }
}

/// Запрос смены режима Game Filter. Пустые диапазоны сохраняют текущие порты.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameFilterUpdate {
    pub mode: String,
    #[serde(default)]
    pub tcp_range: Option<String>,
    #[serde(default)]
    pub udp_range: Option<String>,
}

/// Собирает новое состояние: режим из запроса, порты из запроса или из текущего файла.
pub fn apply_update(current: &GameFilterState, update: GameFilterUpdate) -> GameFilterState {
    GameFilterState {
        mode: normalize_mode(&update.mode),
        tcp_range: kept_range(update.tcp_range.as_deref(), &current.tcp_range),
        udp_range: kept_range(update.udp_range.as_deref(), &current.udp_range),
    }
}

fn kept_range(requested: Option<&str>, current: &str) -> String {
    if let Some(value) = requested.map(str::trim).filter(|value| !value.is_empty()) {
        return value.to_string();
    }
    let current = current.trim();
    if current.is_empty() {
        DEFAULT_RANGE.into()
    } else {
        current.to_string()
    }
}

impl GameFilterState {
    pub fn resolved_tcp(&self) -> &str {
        if self.mode == "all" || self.mode == "tcp" {
            &self.tcp_range
        } else {
            DISABLED_PORT
        }
    }

    pub fn resolved_udp(&self) -> &str {
        if self.mode == "all" || self.mode == "udp" {
            &self.udp_range
        } else {
            DISABLED_PORT
        }
    }
}

pub fn read(utils_dir: &Path) -> GameFilterState {
    let path = utils_dir.join(FILE_NAME);
    let Ok(text) = fs::read_to_string(path) else {
        return GameFilterState::default();
    };
    let mut state = GameFilterState::default();
    for line in text.lines() {
        let line = line.trim();
        if let Some(mode) = line.strip_prefix("mode=") {
            state.mode = normalize_mode(mode);
        } else if let Some(tcp) = line.strip_prefix("tcp=") {
            if is_valid_range(tcp) {
                state.tcp_range = tcp.trim().to_string();
            }
        } else if let Some(udp) = line.strip_prefix("udp=") {
            if is_valid_range(udp) {
                state.udp_range = udp.trim().to_string();
            }
        }
    }
    state
}

pub fn write(utils_dir: &Path, state: &GameFilterState) -> Result<()> {
    if !is_valid_range(&state.tcp_range) || !is_valid_range(&state.udp_range) {
        return Err(AerowayError::msg("некорректный диапазон портов Game Filter"));
    }
    fs::create_dir_all(utils_dir)?;
    fs::write(
        utils_dir.join(FILE_NAME),
        format!(
            "mode={}\ntcp={}\nudp={}\n",
            normalize_mode(&state.mode),
            state.tcp_range.trim(),
            state.udp_range.trim()
        ),
    )?;
    Ok(())
}

fn normalize_mode(mode: &str) -> String {
    match mode.trim().to_ascii_lowercase().as_str() {
        "all" | "tcp" | "udp" => mode.trim().to_ascii_lowercase(),
        _ => "disabled".into(),
    }
}

fn is_valid_range(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() {
        return false;
    }
    value.split(',').all(|item| {
        let item = item.trim();
        if let Some((a, b)) = item.split_once('-') {
            parse_port(a) && parse_port(b)
        } else {
            parse_port(item)
        }
    })
}

fn parse_port(value: &str) -> bool {
    value
        .parse::<u16>()
        .ok()
        .filter(|p| *p >= 1)
        .is_some()
}
