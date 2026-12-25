use crate::error::{AerowayError, Result};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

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
        let data_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Aeroway");
        fs::create_dir_all(&data_dir)?;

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

        let lists_dir = first_existing(&[
            install_dir.join("lists"),
            install_dir.join("packaging").join("lists"),
        ])
        .unwrap_or_else(|| install_dir.join("lists"));

        Ok(Self {
            bin_dir: engine_dir.join("bin"),
            lists_dir,
            lua_dir: engine_dir.join("lua"),
            utils_dir: data_dir.clone(),
            user_strategies_json: data_dir.join("user_strategies.json"),
            settings_json: data_dir.join("settings.json"),
            test_results_json: data_dir.join("test_results.json"),
            install_dir,
            data_dir,
            engine_dir,
            windivert_dir,
            strategies_json,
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
