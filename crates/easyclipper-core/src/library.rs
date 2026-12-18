//! Clip library index (`clips.json`) + import / rename / delete helpers.

use std::{
    fs,
    path::{Path, PathBuf},
};

use easyclipper_ffmpeg::FfmpegTools;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tracing::{info, warn};
use uuid::Uuid;

use crate::{
    paths::{app_data_dir, clips_path, thumbnails_dir},
    tags::{delete_tag as delete_tag_record, sanitize_tag_ids},
};

const VIDEO_EXTS: &[&str] = &["mp4", "mkv", "mov", "m4v", "webm", "avi"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipRecord {
    pub id: String,
    pub file_path: String,
    pub name: String,
    pub created_at: String,
    #[serde(default)]
    pub duration_seconds: Option<f64>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub fps: Option<f64>,
    #[serde(default)]
    pub thumbnail_path: Option<String>,
    #[serde(default)]
    pub missing: bool,
    #[serde(default)]
    pub named_by_user: bool,
    #[serde(default)]
    pub tag_ids: Vec<String>,
    #[serde(default)]
    pub file_size_bytes: Option<u64>,
}

#[derive(Debug, Error)]
pub enum LibraryError {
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
    #[error("{0}")]
    Message(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryPaths {
    pub app_data: PathBuf,
    pub output_dir: PathBuf,
}

impl LibraryPaths {
    pub fn new(output_dir: impl Into<PathBuf>) -> Self {
        Self {
            app_data: app_data_dir(),
            output_dir: output_dir.into(),
        }
    }

    pub fn clips_file(&self) -> PathBuf {
        self.app_data.join("clips.json")
    }

    pub fn thumbs_dir(&self) -> PathBuf {
        self.app_data.join("thumbnails")
    }
}

pub fn is_video_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| VIDEO_EXTS.iter().any(|v| ext.eq_ignore_ascii_case(v)))
        .unwrap_or(false)
}

/// Skip raw OBS replay dumps that are not yet trimmed (`Replay…` without `_Ns`).
pub fn should_skip_watcher_path(path: &Path) -> bool {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if stem.starts_with("Replay") && !stem.contains('_') {
        return true;
    }
    // Untrimmed OBS names often look like `Replay 2026-01-01 …`
    stem.starts_with("Replay ") && !regex_like_trimmed(stem)
}

fn regex_like_trimmed(stem: &str) -> bool {
    // Ends with _30s / _60s etc.
    if let Some(idx) = stem.rfind('_') {
        let suffix = &stem[idx + 1..];
        return suffix.ends_with('s')
            && suffix[..suffix.len().saturating_sub(1)]
                .chars()
                .all(|c| c.is_ascii_digit());
    }
    false
}

pub fn looks_auto_named(name: &str) -> bool {
    regex_like_trimmed(name) || name.starts_with("Replay")
}

pub fn read_store_at(path: &Path) -> Result<Vec<ClipRecord>, LibraryError> {
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(path).map_err(|source| LibraryError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let clips: Vec<ClipRecord> =
        serde_json::from_str(&raw).map_err(|source| LibraryError::Json {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(clips)
}

pub fn write_store_at(path: &Path, clips: &[ClipRecord]) -> Result<(), LibraryError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| LibraryError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let body = serde_json::to_string_pretty(clips).map_err(|source| LibraryError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    fs::write(path, body).map_err(|source| LibraryError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(())
}

pub fn list_clips(paths: &LibraryPaths) -> Result<Vec<ClipRecord>, LibraryError> {
    let mut clips = read_store_at(&paths.clips_file())?;
    for clip in &mut clips {
        refresh_live_meta(clip);
    }
    clips.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(clips)
}

fn refresh_live_meta(clip: &mut ClipRecord) {
    match fs::metadata(&clip.file_path) {
        Ok(meta) => {
            clip.missing = false;
            clip.file_size_bytes = Some(meta.len());
        }
        Err(_) => {
            clip.missing = true;
            clip.file_size_bytes = None;
        }
    }
}

#[allow(dead_code)]
pub fn find_clip<'a>(clips: &'a [ClipRecord], id: &str) -> Option<&'a ClipRecord> {
    clips.iter().find(|c| c.id == id)
}

pub fn sanitize_file_stem(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .to_string();
    cleaned
}

pub fn unique_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let ext = if ext.starts_with('.') {
        ext.to_string()
    } else if ext.is_empty() {
        String::new()
    } else {
        format!(".{ext}")
    };
    let mut candidate = dir.join(format!("{stem}{ext}"));
    let mut n = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    candidate
}

pub fn year_month_dir(root: &Path, created_at: &str) -> PathBuf {
    // Expect ISO prefix YYYY-MM-…
    let year = created_at.get(0..4).unwrap_or("0000");
    let month = created_at.get(5..7).unwrap_or("01");
    root.join(year).join(month)
}

fn unlink_thumbnail(paths: &LibraryPaths, id: &str) {
    let thumb = paths.thumbs_dir().join(format!("{id}.jpg"));
    let _ = fs::remove_file(thumb);
}

/// Import a finished clip file into the library (probe + optional async thumb later).
pub async fn import_clip_from_file(
    paths: &LibraryPaths,
    file_path: &Path,
    opts: ImportOptions,
) -> Result<Option<ClipRecord>, LibraryError> {
    if !file_path.is_file() || !is_video_file(file_path) {
        return Ok(None);
    }

    let store_path = paths.clips_file();
    let clips = read_store_at(&store_path)?;
    let normalized = normalize_key(file_path);
    if clips
        .iter()
        .any(|c| normalize_key(Path::new(&c.file_path)) == normalized)
    {
        return Ok(None);
    }

    let created_at = opts
        .created_at
        .unwrap_or_else(|| iso_from_mtime(file_path));
    let month_dir = year_month_dir(&paths.output_dir, &created_at);
    fs::create_dir_all(&month_dir).map_err(|source| LibraryError::Io {
        path: month_dir.clone(),
        source,
    })?;

    let mut dest = if file_path.starts_with(&paths.output_dir) {
        file_path.to_path_buf()
    } else {
        let ext = file_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("mp4");
        let stem = file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("clip");
        let dest = unique_path(&month_dir, stem, ext);
        fs::copy(file_path, &dest).map_err(|source| LibraryError::Io {
            path: dest.clone(),
            source,
        })?;
        dest
    };

    // Optionally relocate into YYYY/MM if still flat under output root.
    if dest.parent() != Some(month_dir.as_path()) && dest.starts_with(&paths.output_dir) {
        let ext = dest.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
        let stem = dest.file_stem().and_then(|s| s.to_str()).unwrap_or("clip");
        let relocated = unique_path(&month_dir, stem, ext);
        if relocated != dest {
            if let Err(err) = fs::rename(&dest, &relocated) {
                warn!(error = %err, "could not move clip into year/month folder");
            } else {
                dest = relocated;
            }
        }
    }

    let tools = opts.ffmpeg.unwrap_or_default();
    let info = tools.probe_video_info(&dest).await.ok();
    let id = Uuid::new_v4().to_string();

    let thumb_path = if opts.skip_thumbnail {
        None
    } else {
        let out = paths.thumbs_dir().join(format!("{id}.jpg"));
        match tools.generate_thumbnail(&dest, &out).await {
            Ok(p) => Some(p.to_string_lossy().into_owned()),
            Err(err) => {
                warn!(error = %err, "thumbnail generation failed");
                None
            }
        }
    };

    let name = dest
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("clip")
        .to_string();

    let record = ClipRecord {
        id,
        file_path: dest.to_string_lossy().into_owned(),
        name,
        created_at,
        duration_seconds: opts
            .duration_seconds
            .or_else(|| info.as_ref().and_then(|i| i.duration_secs)),
        width: info.as_ref().and_then(|i| i.width),
        height: info.as_ref().and_then(|i| i.height),
        fps: info.as_ref().and_then(|i| i.fps),
        thumbnail_path: thumb_path,
        missing: false,
        named_by_user: opts.named_by_user,
        tag_ids: sanitize_tag_ids(&opts.tag_ids),
        file_size_bytes: fs::metadata(&dest).ok().map(|m| m.len()),
    };

    // Re-read to avoid races.
    let mut latest = read_store_at(&store_path)?;
    let key = normalize_key(Path::new(&record.file_path));
    if latest
        .iter()
        .any(|c| normalize_key(Path::new(&c.file_path)) == key)
    {
        return Ok(None);
    }
    latest.insert(0, record.clone());
    write_store_at(&store_path, &latest)?;
    info!(path = %record.file_path, id = %record.id, "imported clip");
    Ok(Some(record))
}

#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    pub created_at: Option<String>,
    pub duration_seconds: Option<f64>,
    pub named_by_user: bool,
    pub tag_ids: Vec<String>,
    pub ffmpeg: Option<FfmpegTools>,
    /// When true, skip blocking thumbnail generation (caller refreshes async).
    pub skip_thumbnail: bool,
}

/// Scan output folder and import unknown videos.
pub async fn scan_and_import(paths: &LibraryPaths) -> Result<Vec<ClipRecord>, LibraryError> {
    fs::create_dir_all(&paths.output_dir).map_err(|source| LibraryError::Io {
        path: paths.output_dir.clone(),
        source,
    })?;
    let existing = read_store_at(&paths.clips_file())?;
    let mut known: std::collections::HashSet<String> = existing
        .iter()
        .map(|c| normalize_key(Path::new(&c.file_path)))
        .collect();

    for file in walk_videos(&paths.output_dir) {
        if should_skip_watcher_path(&file) {
            continue;
        }
        let key = normalize_key(&file);
        if known.contains(&key) {
            continue;
        }
        if let Ok(Some(record)) = import_clip_from_file(paths, &file, ImportOptions::default()).await
        {
            known.insert(normalize_key(Path::new(&record.file_path)));
        }
    }
    list_clips(paths)
}

pub fn walk_videos(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if is_video_file(&path) {
                out.push(path);
            }
        }
    }
    out
}

pub fn rename_clip(
    paths: &LibraryPaths,
    id: &str,
    new_name: &str,
) -> Result<ClipRecord, LibraryError> {
    let store_path = paths.clips_file();
    let mut clips = read_store_at(&store_path)?;
    let index = clips
        .iter()
        .position(|c| c.id == id)
        .ok_or_else(|| LibraryError::Message("Clip nicht gefunden.".into()))?;

    let stem = sanitize_file_stem(new_name);
    if stem.is_empty() {
        return Err(LibraryError::Message(
            "Der Name ist nach dem Entfernen ungültiger Zeichen leer.".into(),
        ));
    }

    let clip = &mut clips[index];
    let path = PathBuf::from(&clip.file_path);
    if !path.is_file() {
        clip.name = stem;
        clip.named_by_user = true;
        clip.missing = true;
        let updated = clip.clone();
        write_store_at(&store_path, &clips)?;
        return Ok(updated);
    }

    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let current_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    if stem == current_stem {
        clip.name = stem;
        clip.named_by_user = true;
        let updated = clip.clone();
        write_store_at(&store_path, &clips)?;
        return Ok(updated);
    }

    let dest = unique_path(dir, &stem, ext);
    fs::rename(&path, &dest).map_err(|source| LibraryError::Io {
        path: dest.clone(),
        source,
    })?;
    clip.file_path = dest.to_string_lossy().into_owned();
    clip.name = dest
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&stem)
        .to_string();
    clip.named_by_user = true;
    clip.missing = false;
    let updated = clip.clone();
    write_store_at(&store_path, &clips)?;
    Ok(updated)
}

pub fn set_clip_tags(
    paths: &LibraryPaths,
    id: &str,
    tag_ids: &[String],
) -> Result<ClipRecord, LibraryError> {
    let store_path = paths.clips_file();
    let mut clips = read_store_at(&store_path)?;
    let index = clips
        .iter()
        .position(|c| c.id == id)
        .ok_or_else(|| LibraryError::Message("Clip nicht gefunden.".into()))?;
    clips[index].tag_ids = sanitize_tag_ids(tag_ids);
    let updated = clips[index].clone();
    write_store_at(&store_path, &clips)?;
    Ok(updated)
}

pub fn delete_clip(paths: &LibraryPaths, id: &str, to_trash: bool) -> Result<(), LibraryError> {
    let store_path = paths.clips_file();
    let mut clips = read_store_at(&store_path)?;
    let index = clips
        .iter()
        .position(|c| c.id == id)
        .ok_or_else(|| LibraryError::Message("Clip nicht gefunden.".into()))?;
    let clip = clips.remove(index);
    let file = PathBuf::from(&clip.file_path);
    if file.is_file() {
        if to_trash {
            trash::delete(&file).map_err(|err| {
                LibraryError::Message(format!(
                    "Datei konnte nicht in den Papierkorb verschoben werden: {err}"
                ))
            })?;
        } else {
            fs::remove_file(&file).map_err(|source| LibraryError::Io {
                path: file.clone(),
                source,
            })?;
        }
    }
    unlink_thumbnail(paths, &clip.id);
    write_store_at(&store_path, &clips)?;
    Ok(())
}

pub fn remove_clip_by_file_path(paths: &LibraryPaths, file_path: &Path) -> Option<ClipRecord> {
    let store_path = paths.clips_file();
    let Ok(mut clips) = read_store_at(&store_path) else {
        return None;
    };
    let key = normalize_key(file_path);
    let index = clips
        .iter()
        .position(|c| normalize_key(Path::new(&c.file_path)) == key)?;
    let clip = clips.remove(index);
    unlink_thumbnail(paths, &clip.id);
    let _ = write_store_at(&store_path, &clips);
    Some(clip)
}

/// Drop a tag and strip it from all clips.
pub fn delete_tag_and_detach(id: &str) -> Result<(), LibraryError> {
    delete_tag_record(id).map_err(|e| LibraryError::Message(e.to_string()))?;
    let path = clips_path();
    let Ok(mut clips) = read_store_at(&path) else {
        return Ok(());
    };
    let mut changed = false;
    for clip in &mut clips {
        let before = clip.tag_ids.len();
        clip.tag_ids.retain(|t| t != id);
        if clip.tag_ids.len() != before {
            changed = true;
        }
    }
    if changed {
        write_store_at(&path, &clips)?;
    }
    let _ = thumbnails_dir();
    Ok(())
}

pub fn filter_clips<'a>(
    clips: &'a [ClipRecord],
    query: &str,
    tag_id: Option<&str>,
) -> Vec<&'a ClipRecord> {
    let q = query.trim().to_lowercase();
    clips
        .iter()
        .filter(|c| {
            if let Some(tag) = tag_id {
                if !c.tag_ids.iter().any(|t| t == tag) {
                    return false;
                }
            }
            if q.is_empty() {
                return true;
            }
            c.name.to_lowercase().contains(&q)
                || c.file_path.to_lowercase().contains(&q)
        })
        .collect()
}

fn normalize_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase()
}

fn iso_from_mtime(path: &Path) -> String {
    use std::time::UNIX_EPOCH;
    let secs = fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    iso_from_secs(secs)
}

fn iso_from_secs(secs: u64) -> String {
    let days = secs / 86_400;
    let tod = secs % 86_400;
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + i64::from(m <= 2);
    let hh = tod / 3600;
    let mm = (tod % 3600) / 60;
    let ss = tod % 60;
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn sanitize_and_unique() {
        assert_eq!(sanitize_file_stem("a:b/c"), "a_b_c");
        let dir = tempdir().unwrap();
        let p1 = unique_path(dir.path(), "clip", "mp4");
        fs::write(&p1, b"x").unwrap();
        let p2 = unique_path(dir.path(), "clip", "mp4");
        assert_ne!(p1, p2);
    }

    #[test]
    fn filter_by_query_and_tag() {
        let clips = vec![ClipRecord {
            id: "1".into(),
            file_path: "/a/Foo.mp4".into(),
            name: "Foo".into(),
            created_at: "2026-01-01T00:00:00Z".into(),
            duration_seconds: Some(10.0),
            width: None,
            height: None,
            fps: None,
            thumbnail_path: None,
            missing: false,
            named_by_user: true,
            tag_ids: vec!["t1".into()],
            file_size_bytes: None,
        }];
        assert_eq!(filter_clips(&clips, "foo", None).len(), 1);
        assert_eq!(filter_clips(&clips, "foo", Some("t2")).len(), 0);
        assert_eq!(filter_clips(&clips, "", Some("t1")).len(), 1);
    }

    #[test]
    fn skip_raw_replay_names() {
        assert!(should_skip_watcher_path(Path::new("Replay 2026-01-01.mp4")));
        assert!(!should_skip_watcher_path(Path::new("Replay_30s.mp4")));
        assert!(!should_skip_watcher_path(Path::new("MyClip.mp4")));
    }
}
