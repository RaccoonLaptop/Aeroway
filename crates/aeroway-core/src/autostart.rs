use crate::error::{AerowayError, Result};
use std::env;
#[cfg(windows)]
use std::process::Command;

#[cfg(windows)]
const TASK_NAME: &str = "Aeroway_Autostart";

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
        Command::new("schtasks")
            .args(["/Query", "/TN", TASK_NAME])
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
        let status = Command::new("schtasks")
            .args([
                "/Create",
                "/F",
                "/TN",
                TASK_NAME,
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
        let _ = Command::new("schtasks")
            .args(["/Delete", "/F", "/TN", TASK_NAME])
            .status();
    }
    Ok(())
}
