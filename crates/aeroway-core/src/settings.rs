use crate::error::Result;
use crate::youtube_ws::YoutubeWsMode;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Пользовательские настройки Aeroway.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub last_strategy: String,
    pub youtube_ws: YoutubeWsMode,
    pub hide_windivert: bool,
    pub autostart: bool,
    pub run_as_service: bool,
    pub check_updates_on_startup: bool,
    pub update_manifest_url: Option<String>,
    pub game_filter_mode: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            last_strategy: "niko-alt11".into(),
            youtube_ws: YoutubeWsMode::WsDisorder,
            hide_windivert: false,
            autostart: false,
            run_as_service: false,
            check_updates_on_startup: true,
            update_manifest_url: None,
            game_filter_mode: "disabled".into(),
        }
    }
}

impl AppSettings {
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}
