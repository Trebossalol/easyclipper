//! Application data paths (`%APPDATA%\EasyClipper` on Windows).

use std::path::PathBuf;

/// Directory for `config.json`, `clips.json`, `tags.json`, and thumbnails.
///
/// - Windows: `%APPDATA%\EasyClipper`
/// - Other: `$XDG_CONFIG_HOME/EasyClipper` or `~/.config/EasyClipper`
pub fn app_data_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("EasyClipper");
        }
    }

    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("EasyClipper");
        }
    }

    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config").join("EasyClipper");
    }

    PathBuf::from(".").join("EasyClipper")
}

/// Path to `config.json` under the app data directory.
pub fn config_path() -> PathBuf {
    app_data_dir().join("config.json")
}

/// Path to `clips.json` library index.
pub fn clips_path() -> PathBuf {
    app_data_dir().join("clips.json")
}

/// Path to `tags.json`.
pub fn tags_path() -> PathBuf {
    app_data_dir().join("tags.json")
}

/// Directory for JPEG thumbnails (`{id}.jpg`).
pub fn thumbnails_dir() -> PathBuf {
    app_data_dir().join("thumbnails")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_path_ends_with_config_json() {
        let p = config_path();
        assert_eq!(p.file_name().and_then(|s| s.to_str()), Some("config.json"));
        assert!(p
            .components()
            .any(|c| c.as_os_str() == "EasyClipper"));
    }

    #[test]
    fn library_paths_share_app_data_root() {
        let root = app_data_dir();
        assert_eq!(clips_path().parent(), Some(root.as_path()));
        assert_eq!(tags_path().parent(), Some(root.as_path()));
        assert_eq!(thumbnails_dir().parent(), Some(root.as_path()));
    }
}
