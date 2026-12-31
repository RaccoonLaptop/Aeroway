//! Экспорт и импорт пользовательских настроек, стратегий и списков.

use crate::error::{AerowayError, Result};
use crate::game_filter::{self, GameFilterState};
use crate::lists;
use crate::paths::AerowayPaths;
use crate::settings::AppSettings;
use crate::strategies::{load_user_strategies, save_user_strategies, Strategy};
use crate::youtube_ws;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;

const BACKUP_VERSION: u32 = 1;

/// Версионированный файл резервной копии Aeroway.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AerowayBackup {
    pub version: u32,
    pub settings: AppSettings,
    #[serde(default)]
    pub game_filter: GameFilterState,
    #[serde(default)]
    pub user_strategies: Vec<Strategy>,
    #[serde(default)]
    pub user_lists: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupExport {
    pub path: String,
    pub json: String,
}

pub fn export_backup(paths: &AerowayPaths) -> Result<BackupExport> {
    let backup = AerowayBackup {
        version: BACKUP_VERSION,
        settings: AppSettings::load(&paths.settings_json),
        game_filter: game_filter::read(&paths.utils_dir),
        user_strategies: load_user_strategies(&paths.user_strategies_json)?,
        user_lists: collect_user_lists(paths)?,
    };
    let json = serde_json::to_string_pretty(&backup)?;
    fs::create_dir_all(&paths.data_dir)?;
    let local = paths.data_dir.join("aeroway-backup.json");
    fs::write(&local, &json)?;
    let path = local;
    Ok(BackupExport {
        path: path.display().to_string(),
        json,
    })
}

pub fn parse_backup(json: &str) -> Result<AerowayBackup> {
    let backup: AerowayBackup = serde_json::from_str(json)
        .map_err(|err| AerowayError::msg(format!("файл резервной копии повреждён: {err}")))?;
    if backup.version != BACKUP_VERSION {
        return Err(AerowayError::msg(format!(
            "неподдерживаемая версия резервной копии: {}",
            backup.version
        )));
    }
    for name in backup.user_lists.keys() {
        if !name.ends_with("-user.txt") || name.contains(['/', '\\']) || name.contains("..") {
            return Err(AerowayError::msg(format!("недопустимый список в копии: {name}")));
        }
    }
    Ok(backup)
}

pub fn apply_backup(paths: &AerowayPaths, backup: &AerowayBackup) -> Result<String> {
    let mut settings = backup.settings.clone();
    if paths.preview {
        settings.run_as_service = false;
    }
    settings.save(&paths.settings_json)?;
    youtube_ws::write_mode(&paths.utils_dir, settings.youtube_ws)?;
    game_filter::write(&paths.utils_dir, &backup.game_filter)?;
    save_user_strategies(&paths.user_strategies_json, &backup.user_strategies)?;
    for (name, contents) in &backup.user_lists {
        lists::write_list(&paths.lists_dir, name, contents)?;
    }
    Ok(format!(
        "Импортировано: настройки, {} стратегий, {} списков",
        backup.user_strategies.len(),
        backup.user_lists.len()
    ))
}

fn collect_user_lists(paths: &AerowayPaths) -> Result<BTreeMap<String, String>> {
    let mut lists = BTreeMap::new();
    if !paths.lists_dir.exists() {
        return Ok(lists);
    }
    for entry in fs::read_dir(&paths.lists_dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.ends_with("-user.txt") {
            lists.insert(name.clone(), fs::read_to_string(entry.path()).unwrap_or_default());
        }
    }
    Ok(lists)
}

#[cfg(test)]
mod tests {
    use super::{apply_backup, export_backup, parse_backup};
    use crate::paths::AerowayPaths;
    use std::fs;

    #[test]
    fn backup_roundtrip_keeps_user_list_and_settings() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AerowayPaths::from_install_dir_with_data_dir(dir.path().to_path_buf(), dir.path().join("data")).unwrap();
        paths.ensure_layout().unwrap();
        fs::write(paths.lists_dir.join("list-general-user.txt"), "example.com\n").unwrap();
        let exported = export_backup(&paths).unwrap();
        let parsed = parse_backup(&exported.json).unwrap();
        assert_eq!(parsed.version, 1);
        assert_eq!(
            parsed.user_lists.get("list-general-user.txt").map(String::as_str),
            Some("example.com\n")
        );
        fs::write(paths.lists_dir.join("list-general-user.txt"), "changed\n").unwrap();
        apply_backup(&paths, &parsed).unwrap();
        assert_eq!(
            fs::read_to_string(paths.lists_dir.join("list-general-user.txt")).unwrap(),
            "example.com\n"
        );
    }

    #[test]
    fn backup_rejects_unknown_version() {
        let err = parse_backup(r#"{"version":9,"settings":{}}"#).unwrap_err();
        assert!(err.to_string().contains("неподдерживаемая версия") || err.to_string().contains("повреждён"));
    }
}
