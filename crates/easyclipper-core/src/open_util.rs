//! Open / reveal helpers (OS default handlers).

use std::{path::Path, process::Command};

/// Play / open a file with the OS default application.
pub fn open_path(path: &Path) -> Result<(), String> {
    open::that(path).map_err(|e| format!("Konnte nicht öffnen: {e}"))
}

/// Reveal a file in the file manager (Explorer / file browser).
pub fn reveal_path(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .map_err(|e| format!("Explorer: {e}"))?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-R"])
            .arg(path)
            .spawn()
            .map_err(|e| format!("open: {e}"))?;
        return Ok(());
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let parent = path.parent().unwrap_or(path);
        Command::new("xdg-open")
            .arg(parent)
            .spawn()
            .map_err(|e| format!("xdg-open: {e}"))?;
        Ok(())
    }
}

/// Launch OBS if an executable path is configured.
pub fn launch_obs(exe_path: &str) -> Result<(), String> {
    let path = exe_path.trim();
    if path.is_empty() {
        return Err("OBS_EXE_PATH ist leer — bitte unter Einstellungen setzen.".into());
    }
    Command::new(path)
        .spawn()
        .map_err(|e| format!("OBS konnte nicht gestartet werden: {e}"))?;
    Ok(())
}
