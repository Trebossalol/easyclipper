//! UI-agnostic clip pipeline: OBS WebSocket v5 + Fast stream-copy trim + library.
//!
//! Hot path used by the CLI (M1) and the iced tray app (M2+).

mod autostart;
mod clip;
mod config;
mod cutter;
mod library;
mod lock;
mod migrate;
mod obs;
mod open_util;
mod paths;
mod tags;
mod updates;
mod wait;
mod watcher;

pub use autostart::{AutostartError, apply_autostart, is_autostart_enabled};
pub use clip::{ClipError, ClipOptions, ClipResult, ClipTimings, save_and_trim};
pub use config::{
    AppConfig, ClipPreset, ConfigError, DEFAULT_PRESET_SECONDS, MAX_CLIP_PRESETS,
};
pub use cutter::{
    CutJobResult, CutterError, accurate_cut_file, cut_overwrite, cut_to_new_file,
    export_gif_for_clip, refresh_clip_thumbnail,
};
pub use library::{
    ClipRecord, ImportOptions, LibraryError, LibraryPaths, delete_clip, delete_tag_and_detach,
    filter_clips, import_clip_from_file, is_video_file, list_clips, looks_auto_named,
    remove_clip_by_file_path, rename_clip, scan_and_import, set_clip_tags, should_skip_watcher_path,
    walk_videos,
};
pub use lock::{ClipLock, ClipLockGuard};
pub use migrate::{
    MigrateError, MigrationReport, legacy_easyclip_dir, migrate_from_easyclip_if_needed,
};
pub use obs::{
    ObsConnectError, ObsEndpoint, ObsLiveStatus, ObsSession, probe_obs_status,
};
pub use open_util::{launch_obs, open_path, reveal_path};
pub use paths::{app_data_dir, clips_path, config_path, tags_path, thumbnails_dir};
pub use tags::{
    MAX_TAG_NAME_LENGTH, TagError, TagRecord, create_tag, delete_tag, list_tags, rename_tag,
    sanitize_tag_ids,
};
pub use updates::{
    APP_VERSION, DEFAULT_RELEASES_REPO, UpdateCheckResult, UpdateError, check_github_releases,
};
pub use wait::{WaitConfig, WaitError, wait_for_stable_file};
pub use watcher::{FolderWatcher, WatchEvent};

/// Default OBS WebSocket host / port (legacy Easy Clip defaults).
pub const DEFAULT_OBS_HOST: &str = "127.0.0.1";
pub const DEFAULT_OBS_PORT: u16 = 4455;

/// Minimum clip length accepted by the Fast path (seconds).
pub const MIN_CLIP_SECONDS: u64 = 5;
