//! `config.json` load/save (serde) under the EasyClipper app data directory.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    DEFAULT_OBS_HOST, DEFAULT_OBS_PORT, MIN_CLIP_SECONDS,
    obs::ObsEndpoint,
    paths::{app_data_dir, config_path},
};

/// Maximum number of clip presets (parity with legacy Easy Clip).
pub const MAX_CLIP_PRESETS: usize = 6;

/// Default preset lengths in seconds.
pub const DEFAULT_PRESET_SECONDS: [u64; 4] = [30, 60, 300, 600];

/// One hotkey-bound clip length.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipPreset {
    pub seconds: u64,
    /// `global-hotkey` parse string, e.g. `Ctrl+Shift+Digit1`. `None` = unbound.
    #[serde(default)]
    pub hotkey: Option<String>,
}

/// User settings persisted as `%APPDATA%\EasyClipper\config.json`.
///
/// Field names match legacy Easy Clip (`SCREAMING_SNAKE_CASE`) for easier migration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub struct AppConfig {
    pub obs_url: String,
    pub obs_password: String,
    #[serde(default)]
    pub obs_scene: String,
    #[serde(default)]
    pub obs_exe_path: String,
    #[serde(default)]
    pub obs_replay_seconds: Option<u32>,
    pub clip_output_dir: String,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "default_true")]
    pub check_for_updates: bool,
    #[serde(default)]
    pub quick_action_hotkey: Option<String>,
    pub clip_presets: Vec<ClipPreset>,
}

fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            obs_url: format!("ws://{DEFAULT_OBS_HOST}:{DEFAULT_OBS_PORT}"),
            obs_password: String::new(),
            obs_scene: String::new(),
            obs_exe_path: String::new(),
            obs_replay_seconds: None,
            clip_output_dir: default_output_dir_string(),
            autostart: false,
            check_for_updates: true,
            quick_action_hotkey: Some("Ctrl+Shift+Space".into()),
            clip_presets: default_presets(),
        }
    }
}

fn default_output_dir_string() -> String {
    if cfg!(windows) {
        r"C:\Clips".to_string()
    } else {
        std::env::var("HOME")
            .map(|h| format!("{h}/Clips"))
            .unwrap_or_else(|_| "./Clips".to_string())
    }
}

fn default_presets() -> Vec<ClipPreset> {
    // Usable out of the box for the tray MVP; users can clear/edit in config.json.
    vec![
        ClipPreset {
            seconds: 30,
            hotkey: Some("Ctrl+Shift+Digit1".into()),
        },
        ClipPreset {
            seconds: 60,
            hotkey: Some("Ctrl+Shift+Digit2".into()),
        },
        ClipPreset {
            seconds: 300,
            hotkey: Some("Ctrl+Shift+Digit3".into()),
        },
        ClipPreset {
            seconds: 600,
            hotkey: Some("Ctrl+Shift+Digit4".into()),
        },
    ]
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("I/O error for `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid JSON in `{path}`: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("config validation failed: {0}")]
    Validation(String),
}

impl AppConfig {
    /// Load from disk, or create defaults if missing.
    pub fn load_or_init() -> Result<Self, ConfigError> {
        Self::load_or_init_at(&config_path())
    }

    pub fn load_or_init_at(path: &Path) -> Result<Self, ConfigError> {
        if path.is_file() {
            Self::load_from(path)
        } else {
            let config = Self::default();
            config.save_to(path)?;
            Ok(config)
        }
    }

    pub fn load_from(path: &Path) -> Result<Self, ConfigError> {
        let raw = fs::read_to_string(path).map_err(|source| ConfigError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let mut config: AppConfig =
            serde_json::from_str(&raw).map_err(|source| ConfigError::Json {
                path: path.to_path_buf(),
                source,
            })?;
        config.validate_and_normalize()?;
        Ok(config)
    }

    pub fn save(&self) -> Result<(), ConfigError> {
        self.save_to(&config_path())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), ConfigError> {
        let mut validated = self.clone();
        validated.validate_and_normalize()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| ConfigError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let body = serde_json::to_string_pretty(&validated).map_err(|source| ConfigError::Json {
            path: path.to_path_buf(),
            source,
        })?;
        fs::write(path, body).map_err(|source| ConfigError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(())
    }

    fn validate_and_normalize(&mut self) -> Result<(), ConfigError> {
        if self.obs_url.trim().is_empty() {
            return Err(ConfigError::Validation("OBS_URL must not be empty".into()));
        }
        if self.clip_output_dir.trim().is_empty() {
            return Err(ConfigError::Validation(
                "CLIP_OUTPUT_DIR must not be empty".into(),
            ));
        }
        if self.clip_presets.is_empty() {
            self.clip_presets = default_presets();
        }
        if self.clip_presets.len() > MAX_CLIP_PRESETS {
            return Err(ConfigError::Validation(format!(
                "at most {MAX_CLIP_PRESETS} CLIP_PRESETS allowed"
            )));
        }
        for preset in &self.clip_presets {
            if preset.seconds < MIN_CLIP_SECONDS {
                return Err(ConfigError::Validation(format!(
                    "preset {}s is below minimum {MIN_CLIP_SECONDS}s",
                    preset.seconds
                )));
            }
        }
        // Ensure app data dir exists when loading defaults.
        let _ = fs::create_dir_all(app_data_dir());
        Ok(())
    }

    /// Parse `OBS_URL` into an [`ObsEndpoint`].
    pub fn obs_endpoint(&self) -> Result<ObsEndpoint, ConfigError> {
        parse_obs_url(&self.obs_url, &self.obs_password)
    }

    pub fn output_dir(&self) -> PathBuf {
        PathBuf::from(&self.clip_output_dir)
    }
}

fn parse_obs_url(url: &str, password: &str) -> Result<ObsEndpoint, ConfigError> {
    let trimmed = url.trim();
    let without_scheme = trimmed
        .strip_prefix("ws://")
        .or_else(|| trimmed.strip_prefix("wss://"))
        .unwrap_or(trimmed);

    let (host, port) = if let Some((h, p)) = without_scheme.rsplit_once(':') {
        let port: u16 = p.parse().map_err(|_| {
            ConfigError::Validation(format!("invalid OBS_URL port in `{url}`"))
        })?;
        (h.to_string(), port)
    } else {
        (without_scheme.to_string(), DEFAULT_OBS_PORT)
    };

    let host = if host.is_empty() || host == "localhost" {
        DEFAULT_OBS_HOST.to_string()
    } else {
        host
    };

    let password = {
        let p = password.trim();
        if p.is_empty() {
            None
        } else {
            Some(p.to_string())
        }
    };

    Ok(ObsEndpoint {
        host,
        port,
        password,
        connect_timeout: std::time::Duration::from_secs(3),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn round_trip_config_json() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut cfg = AppConfig::default();
        cfg.obs_password = "secret".into();
        cfg.save_to(&path).unwrap();

        let loaded = AppConfig::load_from(&path).unwrap();
        assert_eq!(loaded.obs_password, "secret");
        assert_eq!(loaded.clip_presets.len(), 4);
        assert!(loaded.clip_presets[0].hotkey.is_some());
    }

    #[test]
    fn rejects_short_preset() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(
            &path,
            r#"{
  "OBS_URL": "ws://127.0.0.1:4455",
  "OBS_PASSWORD": "",
  "CLIP_OUTPUT_DIR": "/tmp/clips",
  "CLIP_PRESETS": [{"seconds": 2, "hotkey": null}]
}"#,
        )
        .unwrap();
        let err = AppConfig::load_from(&path).unwrap_err();
        assert!(matches!(err, ConfigError::Validation(_)));
    }

    #[test]
    fn parse_obs_url_variants() {
        let ep = parse_obs_url("ws://localhost:4455", "pw").unwrap();
        assert_eq!(ep.host, DEFAULT_OBS_HOST);
        assert_eq!(ep.port, 4455);
        assert_eq!(ep.password.as_deref(), Some("pw"));

        let ep = parse_obs_url("127.0.0.1:4456", "").unwrap();
        assert_eq!(ep.port, 4456);
        assert!(ep.password.is_none());
    }
}
