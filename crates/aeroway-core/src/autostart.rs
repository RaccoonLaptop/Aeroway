use crate::error::{AerowayError, Result};
use std::env;
#[cfg(windows)]
use crate::hidden_command::hidden_command;

#[cfg(windows)]
const TASK_NAME: &str = "Aeroway_Autostart";
#[cfg(windows)]
const PREVIEW_TASK_NAME: &str = "Aeroway_Preview_Autostart";

#[cfg(windows)]
fn task_name() -> &'static str {
    let preview_exe = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()))
        .map(|dir| crate::paths::preview_marker_present(&dir))
        .unwrap_or(false);
    let preview_env = env::var("AEROWAY_DATA_DIR")
        .ok()
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false);
    if preview_exe || preview_env {
        PREVIEW_TASK_NAME
    } else {
        TASK_NAME
    }
}

/// Включает или выключает автозапуск Aeroway при входе в Windows.
pub fn set_enabled(enabled: bool) -> Result<()> {
    if enabled {
        enable()
    } else {
        disable()
    }
}

pub fn is_enabled() -> bool {
    #[cfg(windows)]
    {
        hidden_command("schtasks")
            .args(["/Query", "/TN", task_name()])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn enable() -> Result<()> {
    let exe = env::current_exe().map_err(|e| AerowayError::msg(e.to_string()))?;
    #[cfg(windows)]
    {
        let status = hidden_command("schtasks")
            .args([
                "/Create",
                "/F",
                "/TN",
                task_name(),
                "/SC",
                "ONLOGON",
                "/RL",
                "HIGHEST",
                "/TR",
                &format!("\"{}\" --tray", exe.display()),
            ])
            .status()?;
        if !status.success() {
            return Err(AerowayError::msg("не удалось создать задачу автозапуска"));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        Ok(())
    }
}

fn disable() -> Result<()> {
    #[cfg(windows)]
    {
        let _ = hidden_command("schtasks")
            .args(["/Delete", "/F", "/TN", task_name()])
            .status();
    }
    Ok(())
}
