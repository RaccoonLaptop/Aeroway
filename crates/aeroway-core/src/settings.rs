use crate::error::Result;
use crate::legacy::legacy_strategy_id;
use crate::youtube_ws::YoutubeWsMode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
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
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        parse_settings(&text).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}

fn parse_settings(text: &str) -> Option<AppSettings> {
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    if looks_like_csharp_settings(&value) {
        return Some(migrate_csharp_settings(&value));
    }
    serde_json::from_value(value).ok()
}

fn looks_like_csharp_settings(value: &Value) -> bool {
    value.get("last_strategy").is_none()
        && (value.get("LastStrategy").is_some()
            || value.get("HideWinDivert").is_some()
            || value.get("StartUiOnLogin").is_some()
            || value.get("CheckUpdatesOnStartup").is_some())
}

fn migrate_csharp_settings(value: &Value) -> AppSettings {
    let mut settings = AppSettings::default();
    if let Some(strategy) = value.get("LastStrategy").and_then(Value::as_str) {
        settings.last_strategy = legacy_strategy_id(strategy);
    }
    if let Some(hide) = value.get("HideWinDivert").and_then(Value::as_bool) {
        settings.hide_windivert = hide;
    }
    let start_ui = value
        .get("StartUiOnLogin")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let start_bypass = value
        .get("StartBypassOnLogin")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    settings.autostart = start_ui || start_bypass;
    if let Some(check) = value.get("CheckUpdatesOnStartup").and_then(Value::as_bool) {
        settings.check_updates_on_startup = check;
    }
    if let Some(url) = value.get("UpdateManifestUrl").and_then(Value::as_str) {
        let url = url.trim();
        if !url.is_empty() {
            settings.update_manifest_url = Some(url.to_string());
        }
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::AppSettings;

    #[test]
    fn loads_v3_settings_without_rewriting_strategy_id() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"last_strategy":"general-alt","hide_windivert":true,"autostart":true}"#,
        )
        .unwrap();
        let settings = AppSettings::load(&path);
        assert_eq!(settings.last_strategy, "general-alt");
        assert!(settings.hide_windivert);
        assert!(settings.autostart);
    }

    #[test]
    fn migrates_csharp_v2120_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{
              "LastStrategy": "Niko_ALT11.bat",
              "HideWinDivert": true,
              "StartUiOnLogin": false,
              "StartBypassOnLogin": true,
              "CheckUpdatesOnStartup": false,
              "UpdateManifestUrl": "https://example.test/update.json",
              "Language": "ru"
            }"#,
        )
        .unwrap();
        let settings = AppSettings::load(&path);
        assert_eq!(settings.last_strategy, "niko-alt11");
        assert!(settings.hide_windivert);
        assert!(settings.autostart);
        assert!(!settings.check_updates_on_startup);
        assert_eq!(
            settings.update_manifest_url.as_deref(),
            Some("https://example.test/update.json")
        );
    }
}
