//! Перенос данных Aeroway 2.1.20 в раскладку v3.

use crate::error::Result;
use crate::paths::AerowayPaths;
use std::fs;
use std::path::Path;

const USER_LIST_DEFAULTS: &[(&str, &str)] = &[
    ("ipset-exclude-user.txt", "203.0.113.113/32"),
    (
        "list-general-user.txt",
        "# Never leave this file empty\ndomain.example.abc",
    ),
    ("list-exclude-user.txt", "domain.example.abc"),
];

/// Копирует пользовательские списки и служебные файлы из установки 2.1.20.
///
/// Старая версия держала списки в `zapret\lists`, а Game Filter и YouTube WS —
/// в `zapret\utils`. v3 читает списки из `lists` и служебные файлы из папки данных.
pub fn migrate_legacy_install(paths: &AerowayPaths) -> Result<()> {
    let legacy_lists = paths.install_dir.join("zapret").join("lists");
    migrate_user_lists(&legacy_lists, &paths.lists_dir)?;
    migrate_ipset(&legacy_lists, &paths.lists_dir)?;
    let legacy_utils = paths.install_dir.join("zapret").join("utils");
    copy_if_missing(
        &legacy_utils.join("youtube_ws.enabled"),
        &paths.utils_dir.join("youtube_ws.enabled"),
    )?;
    copy_if_missing(
        &legacy_utils.join("game_filter.enabled"),
        &paths.utils_dir.join("game_filter.enabled"),
    )?;
    Ok(())
}

fn migrate_user_lists(source_dir: &Path, dest_dir: &Path) -> Result<()> {
    if !source_dir.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(dest_dir)?;
    for entry in fs::read_dir(source_dir)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !name.ends_with("-user.txt") || !path.is_file() {
            continue;
        }
        let dest = dest_dir.join(name);
        if dest.exists() && !is_placeholder_user_list(name, &dest) {
            continue;
        }
        fs::copy(&path, &dest)?;
    }
    Ok(())
}

fn migrate_ipset(source_dir: &Path, dest_dir: &Path) -> Result<()> {
    let source = source_dir.join("ipset-all.txt");
    if !source.is_file() {
        return Ok(());
    }
    fs::create_dir_all(dest_dir)?;
    fs::copy(&source, dest_dir.join("ipset-all.txt"))?;
    copy_if_missing(
        &source_dir.join("ipset-all.txt.backup"),
        &dest_dir.join("ipset-all.txt.backup"),
    )?;
    Ok(())
}

fn copy_if_missing(source: &Path, dest: &Path) -> Result<()> {
    if source.is_file() && !dest.exists() {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source, dest)?;
    }
    Ok(())
}

fn is_placeholder_user_list(name: &str, path: &Path) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let normalized = text.replace("\r\n", "\n");
    let trimmed = normalized.trim();
    if USER_LIST_DEFAULTS
        .iter()
        .any(|(file, placeholder)| *file == name && trimmed == placeholder.trim())
    {
        return true;
    }
    // C# создавал list-general-user.txt без комментария.
    name == "list-general-user.txt" && trimmed == "domain.example.abc"
}

/// Переводит имя `.bat` из настроек 2.1.20 в идентификатор стратегии v3.
pub fn legacy_strategy_id(raw: &str) -> String {
    let stem = raw
        .trim()
        .trim_end_matches(".bat")
        .trim_end_matches(".BAT")
        .trim();
    if stem.eq_ignore_ascii_case("Niko_ALT11") || stem.eq_ignore_ascii_case("niko-alt11") {
        return "niko-alt11".into();
    }
    if stem.eq_ignore_ascii_case("general") {
        return "general".into();
    }
    let lower = stem.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("general (") {
        let inner = rest.trim_end_matches(')').replace(' ', "-");
        if !inner.is_empty() {
            return format!("general-{inner}");
        }
    }
    if stem.is_empty() {
        "niko-alt11".into()
    } else {
        stem.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{legacy_strategy_id, migrate_legacy_install};
    use crate::paths::AerowayPaths;
    use std::fs;

    #[test]
    fn maps_csharp_strategy_file_names() {
        assert_eq!(legacy_strategy_id("Niko_ALT11.bat"), "niko-alt11");
        assert_eq!(legacy_strategy_id("general.bat"), "general");
        assert_eq!(legacy_strategy_id("general (ALT).bat"), "general-alt");
        assert_eq!(
            legacy_strategy_id("general (FAKE TLS AUTO ALT2).bat"),
            "general-fake-tls-auto-alt2"
        );
        assert_eq!(legacy_strategy_id("niko-alt11"), "niko-alt11");
    }

    #[test]
    fn copies_user_lists_and_service_flags_from_v2120_layout() {
        let root = tempfile::tempdir().unwrap();
        let install = root.path().join("Aeroway");
        fs::create_dir_all(install.join("zapret/lists")).unwrap();
        fs::create_dir_all(install.join("zapret/utils")).unwrap();
        fs::create_dir_all(install.join("lists")).unwrap();
        fs::write(
            install.join("zapret/lists/list-general-user.txt"),
            "saved.example\n",
        )
        .unwrap();
        fs::write(install.join("zapret/lists/ipset-all.txt"), "1.1.1.1\n").unwrap();
        fs::write(
            install.join("zapret/utils/youtube_ws.enabled"),
            "mode=ws-fake\n",
        )
        .unwrap();
        fs::write(
            install.join("zapret/utils/game_filter.enabled"),
            "mode=all\ntcp=1024-65535\nudp=1024-65535\n",
        )
        .unwrap();
        fs::write(
            install.join("lists/list-general-user.txt"),
            "# Never leave this file empty\ndomain.example.abc\n",
        )
        .unwrap();
        fs::write(install.join("strategies.json"), "{}").unwrap();

        let paths = AerowayPaths::from_install_dir_with_data_dir(install.clone(), &install).unwrap();
        migrate_legacy_install(&paths).unwrap();

        assert_eq!(
            fs::read_to_string(install.join("lists/list-general-user.txt")).unwrap(),
            "saved.example\n"
        );
        assert_eq!(
            fs::read_to_string(install.join("lists/ipset-all.txt")).unwrap(),
            "1.1.1.1\n"
        );
        assert_eq!(
            fs::read_to_string(install.join("youtube_ws.enabled")).unwrap(),
            "mode=ws-fake\n"
        );
        assert!(install.join("game_filter.enabled").exists());
        assert!(install.join("zapret/lists/list-general-user.txt").exists());
    }
}
