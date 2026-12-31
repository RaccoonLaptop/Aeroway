use crate::error::{AerowayError, Result};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Путь для аргументов `winws2.exe`.
///
/// Cygwin-сборка считает `\` escape-символом, а `canonicalize()` на Windows
/// добавляет префикс `\\?\`. Оба варианта ломают путь вида
/// `\\?\D:\...\lua\wssize-compensate.lua`.
pub fn winws_path(path: &Path) -> String {
    let text = path.display().to_string();
    let text = text.strip_prefix(r"\\?\").unwrap_or(text.as_str());
    text.replace('\\', "/")
}

/// Раскладка файлов Aeroway на диске.
#[derive(Debug, Clone)]
pub struct AerowayPaths {
    pub install_dir: PathBuf,
    pub data_dir: PathBuf,
    pub engine_dir: PathBuf,
    pub bin_dir: PathBuf,
    pub lists_dir: PathBuf,
    pub lua_dir: PathBuf,
    pub utils_dir: PathBuf,
    pub windivert_dir: PathBuf,
    pub strategies_json: PathBuf,
    pub user_strategies_json: PathBuf,
    pub settings_json: PathBuf,
    pub test_results_json: PathBuf,
    /// Тестовая side-by-side сборка: данные не пишутся в `%LOCALAPPDATA%\Aeroway`.
    pub preview: bool,
}

/// Куда писать пользовательские данные.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataLayout {
    pub data_dir: PathBuf,
    pub preview: bool,
}

impl AerowayPaths {
    pub fn discover() -> Result<Self> {
        let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
        let exe_dir = exe.parent().unwrap_or(Path::new(".")).to_path_buf();
        if exe_dir.join("strategies.json").exists() {
            return Self::from_install_dir(exe_dir);
        }
        Self::from_install_dir(find_install_dir(&exe_dir)?)
    }

    pub fn from_install_dir(install_dir: PathBuf) -> Result<Self> {
        Self::from_install_dir_with_override(
            install_dir,
            env::var("AEROWAY_DATA_DIR").ok().as_deref(),
        )
    }

    /// Собирает пути с явной папкой данных и не читает `AEROWAY_DATA_DIR`.
    pub fn from_install_dir_with_data_dir(
        install_dir: PathBuf,
        data_dir: impl AsRef<Path>,
    ) -> Result<Self> {
        let data_dir = data_dir.as_ref().to_string_lossy().into_owned();
        Self::from_install_dir_with_override(install_dir, Some(data_dir.as_str()))
    }

    fn from_install_dir_with_override(
        install_dir: PathBuf,
        data_dir_override: Option<&str>,
    ) -> Result<Self> {
        let local = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        let layout = resolve_data_layout(
            &install_dir,
            &local,
            preview_marker_present(&install_dir),
            data_dir_override,
        );
        fs::create_dir_all(&layout.data_dir)?;

        let engine_dir = first_existing(&[
            install_dir.join("zapret"),
            install_dir.join("engine"),
            install_dir.join("packaging").join("zapret"),
        ])
        .unwrap_or_else(|| install_dir.join("zapret"));

        let windivert_dir = first_existing(&[
            install_dir.join("windivert"),
            install_dir.join("packaging").join("windivert"),
        ])
        .unwrap_or_else(|| install_dir.join("windivert"));

        let strategies_json = first_existing(&[
            install_dir.join("strategies.json"),
            install_dir.join("packaging").join("strategies.json"),
        ])
        .unwrap_or_else(|| install_dir.join("strategies.json"));

        let packaged_lists = first_existing(&[
            install_dir.join("lists"),
            install_dir.join("packaging").join("lists"),
        ])
        .unwrap_or_else(|| install_dir.join("lists"));

        let lists_dir = if layout.preview {
            layout.data_dir.join("lists")
        } else {
            packaged_lists.clone()
        };

        if layout.preview {
            seed_preview_lists(&packaged_lists, &lists_dir)?;
        }

        Ok(Self {
            bin_dir: engine_dir.join("bin"),
            lists_dir,
            lua_dir: engine_dir.join("lua"),
            utils_dir: layout.data_dir.clone(),
            user_strategies_json: layout.data_dir.join("user_strategies.json"),
            settings_json: layout.data_dir.join("settings.json"),
            test_results_json: layout.data_dir.join("test_results.json"),
            install_dir,
            data_dir: layout.data_dir,
            engine_dir,
            windivert_dir,
            strategies_json,
            preview: layout.preview,
        })
    }

    pub fn winws2(&self) -> PathBuf {
        self.bin_dir.join(if cfg!(windows) { "winws2.exe" } else { "winws2" })
    }

    pub fn ensure_layout(&self) -> Result<()> {
        fs::create_dir_all(&self.lists_dir)?;
        fs::create_dir_all(&self.utils_dir)?;
        fs::create_dir_all(&self.data_dir)?;
        ensure_user_lists(&self.lists_dir)?;
        Ok(())
    }
}

/// Выбирает каталог данных: продакшн `%LOCALAPPDATA%\Aeroway` или изолированный Preview.
pub fn resolve_data_layout(
    install_dir: &Path,
    local_app_data: &Path,
    preview_marker: bool,
    data_dir_override: Option<&str>,
) -> DataLayout {
    if let Some(custom) = data_dir_override.map(str::trim).filter(|value| !value.is_empty()) {
        return DataLayout {
            data_dir: PathBuf::from(custom),
            preview: true,
        };
    }
    if preview_marker || install_dir.join(".preview").exists() {
        return DataLayout {
            data_dir: local_app_data.join("Aeroway-Preview").join("data"),
            preview: true,
        };
    }
    DataLayout {
        data_dir: local_app_data.join("Aeroway"),
        preview: false,
    }
}

/// Маркер `.preview` рядом с exe или в каталоге установки.
pub fn preview_marker_present(install_dir: &Path) -> bool {
    if install_dir.join(".preview").exists() {
        return true;
    }
    env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(".preview").exists()))
        .unwrap_or(false)
}

fn find_install_dir(start: &Path) -> Result<PathBuf> {
    let mut dir = start.to_path_buf();
    for _ in 0..8 {
        if dir.join("strategies.json").exists()
            || dir.join("packaging").join("strategies.json").exists()
            || dir.join("lists").exists()
            || dir.join("packaging").join("lists").exists()
            || dir.join("zapret").join("bin").exists()
        {
            return Ok(dir);
        }
        if !dir.pop() {
            break;
        }
    }
    env::current_dir().map_err(AerowayError::from)
}

fn first_existing(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.exists()).cloned()
}

fn seed_preview_lists(source: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    if !source.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(source)? {
        let path = entry?.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("txt") {
            continue;
        }
        let Some(name) = path.file_name() else {
            continue;
        };
        let target = dest.join(name);
        if !target.exists() {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

/// Создаёт пользовательские списки, если их ещё нет.
pub fn ensure_user_lists(lists_dir: &Path) -> Result<()> {
    fs::create_dir_all(lists_dir)?;
    write_if_missing(
        &lists_dir.join("ipset-exclude-user.txt"),
        "203.0.113.113/32\n",
    )?;
    write_if_missing(
        &lists_dir.join("list-general-user.txt"),
        "# Never leave this file empty\ndomain.example.abc\n",
    )?;
    write_if_missing(
        &lists_dir.join("list-exclude-user.txt"),
        "domain.example.abc\n",
    )?;
    Ok(())
}

fn write_if_missing(path: &Path, contents: &str) -> Result<()> {
    if !path.exists() {
        fs::write(path, contents)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{resolve_data_layout, winws_path};
    use std::path::Path;

    #[test]
    fn winws_path_strips_verbatim_prefix_and_backslashes() {
        let path = Path::new(r"\\?\D:\a\Aeroway\Aeroway\packaging\zapret\lua\wssize-compensate.lua");
        assert_eq!(
            winws_path(path),
            "D:/a/Aeroway/Aeroway/packaging/zapret/lua/wssize-compensate.lua"
        );
    }

    #[test]
    fn production_keeps_global_aeroway_data_dir() {
        let layout = resolve_data_layout(
            Path::new("/opt/Aeroway"),
            Path::new("/tmp/local"),
            false,
            None,
        );
        assert!(!layout.preview);
        assert_eq!(layout.data_dir, Path::new("/tmp/local/Aeroway"));
    }

    #[test]
    fn preview_marker_uses_isolated_data_dir() {
        let layout = resolve_data_layout(
            Path::new("/opt/Aeroway-Preview"),
            Path::new("/tmp/local"),
            true,
            None,
        );
        assert!(layout.preview);
        assert_eq!(
            layout.data_dir,
            Path::new("/tmp/local/Aeroway-Preview/data")
        );
        assert_ne!(layout.data_dir, Path::new("/tmp/local/Aeroway"));
    }

    #[test]
    fn data_dir_override_isolates_preview_storage() {
        let layout = resolve_data_layout(
            Path::new("/opt/Aeroway"),
            Path::new("/tmp/local"),
            false,
            Some("/tmp/custom-preview"),
        );
        assert!(layout.preview);
        assert_eq!(layout.data_dir, Path::new("/tmp/custom-preview"));
    }
}
