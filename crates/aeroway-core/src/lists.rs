use crate::error::{AerowayError, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const PROTECTED: &[&str] = &[
    "list-general.txt",
    "list-google.txt",
    "list-exclude.txt",
    "ipset-all.txt",
    "ipset-exclude.txt",
];

/// Описание файла списка доменов или IP.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListFileInfo {
    pub name: String,
    pub user_editable: bool,
    pub protected: bool,
}

pub fn list_files(lists_dir: &Path) -> Result<Vec<ListFileInfo>> {
    let mut items = Vec::new();
    if !lists_dir.exists() {
        return Ok(items);
    }
    for entry in fs::read_dir(lists_dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.ends_with(".txt") || name.ends_with(".backup") || name.ends_with(".test-backup.txt") {
            continue;
        }
        items.push(ListFileInfo {
            user_editable: name.contains("-user.") || PROTECTED.contains(&name.as_str()),
            protected: PROTECTED.contains(&name.as_str()),
            name,
        });
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(items)
}

pub fn read_list(lists_dir: &Path, name: &str) -> Result<String> {
    let path = safe_list_path(lists_dir, name)?;
    Ok(fs::read_to_string(path)?)
}

pub fn write_list(lists_dir: &Path, name: &str, contents: &str) -> Result<()> {
    let path = safe_list_path(lists_dir, name)?;
    fs::write(path, contents)?;
    Ok(())
}

fn safe_list_path(lists_dir: &Path, name: &str) -> Result<PathBuf> {
    if name.contains(['/', '\\']) || name.contains("..") || !name.ends_with(".txt") {
        return Err(AerowayError::msg("недопустимое имя списка"));
    }
    Ok(lists_dir.join(name))
}
