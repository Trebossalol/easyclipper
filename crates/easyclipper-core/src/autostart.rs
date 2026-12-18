//! Windows Run-key autostart (packaged / Windows-only).

use thiserror::Error;
use tracing::warn;

#[cfg(windows)]
const RUN_VALUE_NAME: &str = "Easyclipper";

#[derive(Debug, Error)]
pub enum AutostartError {
    #[error("{0}")]
    Message(String),
}

/// Enable or disable “start with Windows” via `HKCU\...\Run`.
///
/// No-op on non-Windows targets (returns Ok and logs).
pub fn apply_autostart(enabled: bool) -> Result<(), AutostartError> {
    #[cfg(windows)]
    {
        apply_windows(enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        warn!("autostart is only supported on Windows");
        Ok(())
    }
}

/// Whether the Run value currently points at our executable (best-effort).
pub fn is_autostart_enabled() -> bool {
    #[cfg(windows)]
    {
        read_windows().unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
fn apply_windows(enabled: bool) -> Result<(), AutostartError> {
    use winreg::enums::*;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .map_err(|e| AutostartError::Message(format!("Registry Run-Schlüssel: {e}")))?;

    if enabled {
        let exe = current_exe_quoted()?;
        key.set_value(RUN_VALUE_NAME, &exe)
            .map_err(|e| AutostartError::Message(format!("Autostart setzen: {e}")))?;
        tracing::info!(exe = %exe, "Windows autostart enabled");
    } else {
        match key.delete_value(RUN_VALUE_NAME) {
            Ok(()) => tracing::info!("Windows autostart disabled"),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(AutostartError::Message(format!(
                    "Autostart entfernen: {err}"
                )));
            }
        }
    }
    Ok(())
}

#[cfg(windows)]
fn read_windows() -> Result<bool, AutostartError> {
    use winreg::enums::*;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .map_err(|e| AutostartError::Message(format!("Registry lesen: {e}")))?;
    let value: Result<String, _> = key.get_value(RUN_VALUE_NAME);
    Ok(value.is_ok())
}

#[cfg(windows)]
fn current_exe_quoted() -> Result<String, AutostartError> {
    let path = std::env::current_exe().map_err(|e| {
        AutostartError::Message(format!("Aktuelle EXE nicht ermittelbar: {e}"))
    })?;
    Ok(quote_path(&path))
}

#[cfg(any(windows, test))]
fn quote_path(path: &std::path::PathBuf) -> String {
    let s = path.to_string_lossy();
    if s.contains(' ') {
        format!("\"{s}\"")
    } else {
        s.into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn quote_adds_quotes_when_needed() {
        assert_eq!(
            quote_path(&PathBuf::from(r"C:\Program Files\Easyclipper\easyclipper-ui.exe")),
            r#""C:\Program Files\Easyclipper\easyclipper-ui.exe""#
        );
        assert_eq!(
            quote_path(&PathBuf::from(r"C:\Easyclipper\easyclipper-ui.exe")),
            r"C:\Easyclipper\easyclipper-ui.exe"
        );
    }
}
