//! Optional EasyClip → EasyClipper AppData migration.

use std::{
    fs,
    path::{Path, PathBuf},
};

use thiserror::Error;
use tracing::{info, warn};

use crate::paths::app_data_dir;

#[derive(Debug, Error)]
pub enum MigrateError {
    #[error("I/O error for `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MigrationReport {
    pub migrated: bool,
    pub copied_files: Vec<String>,
    pub skipped_reason: Option<String>,
}

/// Legacy Electron Easy Clip AppData folder name.
pub fn legacy_easyclip_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("EasyClip");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("EasyClip");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config").join("EasyClip");
    }
    PathBuf::from(".").join("EasyClip")
}

/// Copy `config.json` / `clips.json` / `tags.json` / `thumbnails/` from EasyClip
/// into EasyClipper when the destination has no `config.json` yet.
///
/// Idempotent: if EasyClipper already has config, returns `migrated: false`.
pub fn migrate_from_easyclip_if_needed() -> Result<MigrationReport, MigrateError> {
    migrate_from_to(legacy_easyclip_dir(), app_data_dir())
}

pub fn migrate_from_to(src_root: PathBuf, dst_root: PathBuf) -> Result<MigrationReport, MigrateError> {
    let dst_config = dst_root.join("config.json");
    if dst_config.is_file() {
        return Ok(MigrationReport {
            migrated: false,
            copied_files: Vec::new(),
            skipped_reason: Some("EasyClipper config.json existiert bereits".into()),
        });
    }
    if !src_root.is_dir() {
        return Ok(MigrationReport {
            migrated: false,
            copied_files: Vec::new(),
            skipped_reason: Some(format!("Kein EasyClip-Ordner unter {}", src_root.display())),
        });
    }

    fs::create_dir_all(&dst_root).map_err(|source| MigrateError::Io {
        path: dst_root.clone(),
        source,
    })?;

    let mut copied = Vec::new();
    for name in ["config.json", "clips.json", "tags.json"] {
        let src = src_root.join(name);
        if src.is_file() {
            let dst = dst_root.join(name);
            fs::copy(&src, &dst).map_err(|source| MigrateError::Io {
                path: dst.clone(),
                source,
            })?;
            copied.push(name.to_string());
        }
    }

    let src_thumbs = src_root.join("thumbnails");
    let dst_thumbs = dst_root.join("thumbnails");
    if src_thumbs.is_dir() {
        copy_dir_recursive(&src_thumbs, &dst_thumbs, &mut copied)?;
    }

    if copied.is_empty() {
        return Ok(MigrationReport {
            migrated: false,
            copied_files: Vec::new(),
            skipped_reason: Some("EasyClip-Ordner leer / ohne bekannte Dateien".into()),
        });
    }

    info!(
        from = %src_root.display(),
        to = %dst_root.display(),
        files = ?copied,
        "migrated EasyClip → EasyClipper AppData"
    );
    Ok(MigrationReport {
        migrated: true,
        copied_files: copied,
        skipped_reason: None,
    })
}

fn copy_dir_recursive(
    src: &Path,
    dst: &Path,
    copied: &mut Vec<String>,
) -> Result<(), MigrateError> {
    fs::create_dir_all(dst).map_err(|source| MigrateError::Io {
        path: dst.to_path_buf(),
        source,
    })?;
    for entry in fs::read_dir(src).map_err(|source| MigrateError::Io {
        path: src.to_path_buf(),
        source,
    })? {
        let entry = entry.map_err(|source| MigrateError::Io {
            path: src.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let name = entry.file_name();
        let dest = dst.join(&name);
        if path.is_dir() {
            copy_dir_recursive(&path, &dest, copied)?;
        } else if path.is_file() {
            fs::copy(&path, &dest).map_err(|source| MigrateError::Io {
                path: dest.clone(),
                source,
            })?;
            copied.push(format!(
                "thumbnails/{}",
                name.to_string_lossy()
            ));
        } else {
            warn!(path = %path.display(), "skip non-file during migration");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn migrates_when_destination_empty() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("EasyClip");
        let dst = dir.path().join("EasyClipper");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("config.json"), r#"{"OBS_URL":"ws://127.0.0.1:4455","OBS_PASSWORD":"","CLIP_OUTPUT_DIR":"C:\\Clips","CLIP_PRESETS":[{"seconds":30}]}"#).unwrap();
        fs::write(src.join("clips.json"), "[]").unwrap();
        fs::create_dir_all(src.join("thumbnails")).unwrap();
        fs::write(src.join("thumbnails").join("a.jpg"), b"jpg").unwrap();

        let report = migrate_from_to(src, dst.clone()).unwrap();
        assert!(report.migrated);
        assert!(dst.join("config.json").is_file());
        assert!(dst.join("clips.json").is_file());
        assert!(dst.join("thumbnails").join("a.jpg").is_file());
    }

    #[test]
    fn skips_when_destination_has_config() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("EasyClip");
        let dst = dir.path().join("EasyClipper");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&dst).unwrap();
        fs::write(src.join("config.json"), "{}").unwrap();
        fs::write(dst.join("config.json"), "{}").unwrap();
        let report = migrate_from_to(src, dst).unwrap();
        assert!(!report.migrated);
    }
}
