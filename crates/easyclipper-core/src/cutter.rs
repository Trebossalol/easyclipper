//! Accurate cutter / GIF helpers on top of the library index.

use std::path::{Path, PathBuf};

use easyclipper_ffmpeg::{
    AccurateCutResult, CutRange, DEFAULT_ACCURATE_CRF, FfmpegTools, ScaleTarget, VideoEncoder,
};
use thiserror::Error;
use tracing::info;
use uuid::Uuid;

use crate::library::{
    ClipRecord, ImportOptions, LibraryError, LibraryPaths, import_clip_from_file, list_clips,
    read_store_at, rename_clip, sanitize_file_stem, unique_path, write_store_at,
};
use crate::paths::thumbnails_dir;
use crate::tags::sanitize_tag_ids;

#[derive(Debug, Error)]
pub enum CutterError {
    #[error(transparent)]
    Library(#[from] LibraryError),
    #[error(transparent)]
    Ffmpeg(#[from] easyclipper_ffmpeg::FfmpegError),
    #[error("{0}")]
    Message(String),
}

#[derive(Debug, Clone)]
pub struct CutJobResult {
    pub clip: ClipRecord,
    pub encoder: VideoEncoder,
    pub duration_secs: f64,
}

/// Cut keep-ranges into a **new** library file (Accurate re-encode).
/// Thumbnail is skipped so save can return quickly; call [`refresh_clip_thumbnail`].
pub async fn cut_to_new_file(
    paths: &LibraryPaths,
    clip_id: &str,
    ranges: &[CutRange],
    scale: Option<ScaleTarget>,
    name: Option<&str>,
) -> Result<CutJobResult, CutterError> {
    let clips = list_clips(paths)?;
    let clip = clips
        .iter()
        .find(|c| c.id == clip_id)
        .ok_or_else(|| CutterError::Message("Clip nicht gefunden.".into()))?
        .clone();
    let src = PathBuf::from(&clip.file_path);
    if !src.is_file() {
        return Err(CutterError::Message("Die Clip-Datei fehlt.".into()));
    }

    let dir = src.parent().unwrap_or_else(|| Path::new("."));
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let stem = name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(sanitize_file_stem)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{} (cut)", sanitize_file_stem(&clip.name)));
    let dest = unique_path(dir, &stem, ext);

    let tools = FfmpegTools::default();
    let result = tools
        .accurate_cut(&src, &dest, ranges, scale, DEFAULT_ACCURATE_CRF)
        .await?;

    let record = import_clip_from_file(
        paths,
        &dest,
        ImportOptions {
            duration_seconds: Some(result.duration_secs),
            named_by_user: name.map(str::trim).is_some_and(|s| !s.is_empty()),
            tag_ids: sanitize_tag_ids(&clip.tag_ids),
            skip_thumbnail: true,
            ..ImportOptions::default()
        },
    )
    .await?
    .ok_or_else(|| {
        CutterError::Message(
            "Der neue Clip konnte nicht in die Bibliothek übernommen werden.".into(),
        )
    })?;

    info!(
        encoder = result.encoder.ffmpeg_name(),
        path = %record.file_path,
        "accurate cut → new file"
    );

    Ok(CutJobResult {
        clip: record,
        encoder: result.encoder,
        duration_secs: result.duration_secs,
    })
}

/// Overwrite the existing clip file with an Accurate re-encode of keep-ranges.
/// Thumbnail is not regenerated here — call [`refresh_clip_thumbnail`] after success.
pub async fn cut_overwrite(
    paths: &LibraryPaths,
    clip_id: &str,
    ranges: &[CutRange],
    scale: Option<ScaleTarget>,
    name: Option<&str>,
) -> Result<CutJobResult, CutterError> {
    let store_path = paths.clips_file();
    let mut clips = read_store_at(&store_path)?;
    let index = clips
        .iter()
        .position(|c| c.id == clip_id)
        .ok_or_else(|| CutterError::Message("Clip nicht gefunden.".into()))?;
    let clip = clips[index].clone();
    let src = PathBuf::from(&clip.file_path);
    if !src.is_file() {
        return Err(CutterError::Message("Die Clip-Datei fehlt.".into()));
    }

    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4")
        .to_string();
    let dotted = if ext.starts_with('.') {
        ext
    } else {
        format!(".{ext}")
    };
    let temp = std::env::temp_dir().join(format!(
        "easyclipper-overwrite-{}{}",
        Uuid::new_v4(),
        dotted
    ));

    let tools = FfmpegTools::default();
    let result = tools
        .accurate_cut(&src, &temp, ranges, scale, DEFAULT_ACCURATE_CRF)
        .await?;

    tokio::fs::copy(&temp, &src)
        .await
        .map_err(|source| LibraryError::Io {
            path: src.clone(),
            source,
        })?;
    let _ = tokio::fs::remove_file(&temp).await;

    clips[index].duration_seconds = Some(result.duration_secs);
    clips[index].width = result.width.or(clip.width);
    clips[index].height = result.height.or(clip.height);
    clips[index].fps = result.fps.or(clip.fps);
    clips[index].missing = false;
    // Stale thumb until async refresh.
    clips[index].thumbnail_path = None;
    write_store_at(&store_path, &clips)?;

    let mut updated = clips[index].clone();
    if let Some(n) = name.map(str::trim).filter(|s| !s.is_empty()) {
        updated = rename_clip(paths, clip_id, n)?;
    }

    info!(
        encoder = result.encoder.ffmpeg_name(),
        path = %updated.file_path,
        "accurate cut → overwrite"
    );

    Ok(CutJobResult {
        clip: updated,
        encoder: result.encoder,
        duration_secs: result.duration_secs,
    })
}

/// Export GIF next to the source clip (not imported as a video row).
pub async fn export_gif_for_clip(
    paths: &LibraryPaths,
    clip_id: &str,
    ranges: &[CutRange],
) -> Result<PathBuf, CutterError> {
    let clips = list_clips(paths)?;
    let clip = clips
        .iter()
        .find(|c| c.id == clip_id)
        .ok_or_else(|| CutterError::Message("Clip nicht gefunden.".into()))?;
    let src = PathBuf::from(&clip.file_path);
    if !src.is_file() {
        return Err(CutterError::Message("Die Clip-Datei fehlt.".into()));
    }
    let dir = src.parent().unwrap_or_else(|| Path::new("."));
    let dest = unique_path(dir, &format!("{}-gif", sanitize_file_stem(&clip.name)), "gif");
    let tools = FfmpegTools::default();
    let keep = tools.export_gif(&src, &dest, ranges).await?;
    info!(path = %dest.display(), keep_secs = keep, "GIF export complete");
    Ok(dest)
}

/// Accurate cut of a free path (tests / scripting).
pub async fn accurate_cut_file(
    src: &Path,
    dst: &Path,
    ranges: &[CutRange],
    scale: Option<ScaleTarget>,
) -> Result<AccurateCutResult, CutterError> {
    let tools = FfmpegTools::default();
    Ok(tools
        .accurate_cut(src, dst, ranges, scale, DEFAULT_ACCURATE_CRF)
        .await?)
}

/// Regenerate JPEG thumbnail for a clip (async after Accurate save).
pub async fn refresh_clip_thumbnail(
    paths: &LibraryPaths,
    clip_id: &str,
) -> Result<Option<PathBuf>, CutterError> {
    let store_path = paths.clips_file();
    let mut clips = read_store_at(&store_path)?;
    let index = clips
        .iter()
        .position(|c| c.id == clip_id)
        .ok_or_else(|| CutterError::Message("Clip nicht gefunden.".into()))?;
    let src = PathBuf::from(&clips[index].file_path);
    if !src.is_file() {
        return Ok(None);
    }
    let out = thumbnails_dir().join(format!("{clip_id}.jpg"));
    let tools = FfmpegTools::default();
    match tools.generate_thumbnail(&src, &out).await {
        Ok(p) => {
            clips[index].thumbnail_path = Some(p.to_string_lossy().into_owned());
            write_store_at(&store_path, &clips)?;
            Ok(Some(p))
        }
        Err(_) => Ok(None),
    }
}
