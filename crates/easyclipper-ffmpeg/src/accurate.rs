//! Accurate (re-encode) cuts, downscale, and GIF export.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
};

use tokio::process::Command;
use tracing::debug;
use uuid::Uuid;

use crate::{
    FfmpegError, FfmpegTools, VideoInfo,
    encoder::{VideoEncoder, audio_encode_args, detect_video_encoder, video_encode_args},
};

/// Minimum keep-range length (seconds), parity with legacy Easy Clip.
pub const MIN_CUT_RANGE_SECONDS: f64 = 0.2;

/// GIF export keep-time cap (seconds).
pub const MAX_GIF_KEEP_SECONDS: f64 = 12.0;

pub const DEFAULT_ACCURATE_CRF: u8 = 18;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutRange {
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleTarget {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccurateCutResult {
    pub duration_secs: f64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub encoder: VideoEncoder,
}

impl FfmpegTools {
    /// Frame-accurate multi-range extract (re-encode). Single probe of source.
    pub async fn accurate_cut(
        &self,
        src: &Path,
        dst: &Path,
        ranges: &[CutRange],
        scale: Option<ScaleTarget>,
        crf: u8,
    ) -> Result<AccurateCutResult, FfmpegError> {
        let info = self.probe_video_info(src).await?;
        let total = info
            .duration_secs
            .ok_or_else(|| FfmpegError::DurationUnavailable(src.to_path_buf()))?;
        let normalized = normalize_ranges(ranges, total)?;
        let encoder = detect_video_encoder(self).await?;

        if let Some(parent) = dst.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|source| FfmpegError::Spawn {
                    program: "mkdir".into(),
                    source,
                })?;
        }

        let scale = resolve_scale(scale, &info)?;

        if normalized.len() == 1 {
            let r = &normalized[0];
            self.encode_range(src, dst, r.start, r.end - r.start, scale, encoder, crf)
                .await?;
        } else {
            let work = std::env::temp_dir().join(format!("easyclipper-cut-{}", Uuid::new_v4()));
            tokio::fs::create_dir_all(&work)
                .await
                .map_err(|source| FfmpegError::Spawn {
                    program: "mkdir".into(),
                    source,
                })?;
            let ext = src
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("mp4");
            let mut parts = Vec::new();
            let result = async {
                for (i, r) in normalized.iter().enumerate() {
                    let part = work.join(format!("seg-{i}.{ext}"));
                    self.encode_range(
                        src,
                        &part,
                        r.start,
                        r.end - r.start,
                        scale,
                        encoder,
                        crf,
                    )
                    .await?;
                    parts.push(part);
                }
                self.concat_copy(&parts, dst).await
            }
            .await;
            let _ = tokio::fs::remove_dir_all(&work).await;
            result?;
        }

        // One probe of output (leaner than legacy double-probe).
        let out = self.probe_video_info(dst).await.unwrap_or_default();
        let expected: f64 = normalized.iter().map(|r| r.end - r.start).sum();
        Ok(AccurateCutResult {
            duration_secs: out.duration_secs.unwrap_or(expected),
            width: out.width.or_else(|| scale.map(|s| s.width)).or(info.width),
            height: out
                .height
                .or_else(|| scale.map(|s| s.height))
                .or(info.height),
            fps: out.fps.or(info.fps),
            encoder,
        })
    }

    /// Palette GIF export; total keep time must be ≤ [`MAX_GIF_KEEP_SECONDS`].
    pub async fn export_gif(
        &self,
        src: &Path,
        dst: &Path,
        ranges: &[CutRange],
    ) -> Result<f64, FfmpegError> {
        let total = self.probe_duration(src).await?;
        let normalized = normalize_ranges(ranges, total)?;
        let keep: f64 = normalized.iter().map(|r| r.end - r.start).sum();
        if keep > MAX_GIF_KEEP_SECONDS + 0.05 {
            return Err(FfmpegError::CommandFailed {
                program: "gif".into(),
                status: "limit".into(),
                stderr: format!(
                    "GIF-Export ist auf höchstens {MAX_GIF_KEEP_SECONDS}s begrenzt (ist {keep:.1}s)."
                ),
            });
        }

        if let Some(parent) = dst.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|source| FfmpegError::Spawn {
                    program: "mkdir".into(),
                    source,
                })?;
        }

        let work = std::env::temp_dir().join(format!("easyclipper-gif-{}", Uuid::new_v4()));
        tokio::fs::create_dir_all(&work)
            .await
            .map_err(|source| FfmpegError::Spawn {
                program: "mkdir".into(),
                source,
            })?;
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
        let cut_path = work.join(format!("cut.{ext}"));
        let palette = work.join("palette.png");

        let result = async {
            if normalized.len() == 1 {
                let r = &normalized[0];
                // Encode a short intermediate for GIF (software, fast).
                self.encode_range(
                    src,
                    &cut_path,
                    r.start,
                    r.end - r.start,
                    None,
                    VideoEncoder::Libx264,
                    23,
                )
                .await?;
            } else {
                let mut parts = Vec::new();
                for (i, r) in normalized.iter().enumerate() {
                    let part = work.join(format!("seg-{i}.{ext}"));
                    self.encode_range(
                        src,
                        &part,
                        r.start,
                        r.end - r.start,
                        None,
                        VideoEncoder::Libx264,
                        23,
                    )
                    .await?;
                    parts.push(part);
                }
                self.concat_copy(&parts, &cut_path).await?;
            }

            let scale =
                "fps=12,scale=480:-1:flags=lanczos:force_original_aspect_ratio=decrease:force_divisible_by=2";
            self.run_ffmpeg(&[
                "-y".into(),
                "-hide_banner".into(),
                "-loglevel".into(),
                "error".into(),
                "-i".into(),
                cut_path.display().to_string(),
                "-vf".into(),
                format!("{scale},palettegen=stats_mode=diff"),
                palette.display().to_string(),
            ])
            .await?;
            self.run_ffmpeg(&[
                "-y".into(),
                "-hide_banner".into(),
                "-loglevel".into(),
                "error".into(),
                "-i".into(),
                cut_path.display().to_string(),
                "-i".into(),
                palette.display().to_string(),
                "-lavfi".into(),
                format!("{scale}[x];[x][1:v]paletteuse=dither=bayer:bayer_scale=5"),
                "-loop".into(),
                "0".into(),
                dst.display().to_string(),
            ])
            .await?;
            Ok::<_, FfmpegError>(keep)
        }
        .await;

        let _ = tokio::fs::remove_dir_all(&work).await;
        result
    }

    async fn encode_range(
        &self,
        src: &Path,
        dst: &Path,
        start: f64,
        duration: f64,
        scale: Option<ScaleTarget>,
        encoder: VideoEncoder,
        crf: u8,
    ) -> Result<(), FfmpegError> {
        if !(start.is_finite() && start >= 0.0 && duration.is_finite() && duration > 0.0) {
            return Err(FfmpegError::InvalidWindow { start, duration });
        }

        let mut args = vec![
            "-y".into(),
            "-hide_banner".into(),
            "-loglevel".into(),
            "error".into(),
            "-ss".into(),
            format!("{start:.3}"),
            "-i".into(),
            src.display().to_string(),
            "-t".into(),
            format!("{duration:.3}"),
            "-map".into(),
            "0:v:0".into(),
            "-map".into(),
            "0:a?".into(),
        ];
        if let Some(s) = scale {
            args.push("-vf".into());
            args.push(scale_filter(s));
        }
        args.extend(video_encode_args(encoder, crf));
        args.extend(audio_encode_args());
        args.push("-avoid_negative_ts".into());
        args.push("make_zero".into());
        let ext = dst
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(ext.as_str(), "mp4" | "m4v" | "mov") {
            args.push("-movflags".into());
            args.push("+faststart".into());
        }
        args.push(dst.display().to_string());

        debug!(encoder = encoder.ffmpeg_name(), dst = %dst.display(), "accurate encode range");
        self.run_ffmpeg(&args).await
    }

    async fn concat_copy(&self, parts: &[PathBuf], dst: &Path) -> Result<(), FfmpegError> {
        let list_path = dst.with_extension("concat.txt");
        let mut body = String::new();
        for p in parts {
            let posix = p.display().to_string().replace('\\', "/").replace('\'', "'\\''");
            body.push_str(&format!("file '{posix}'\n"));
        }
        tokio::fs::write(&list_path, body)
            .await
            .map_err(|source| FfmpegError::Spawn {
                program: "write".into(),
                source,
            })?;
        let result = self
            .run_ffmpeg(&[
                "-y".into(),
                "-hide_banner".into(),
                "-loglevel".into(),
                "error".into(),
                "-f".into(),
                "concat".into(),
                "-safe".into(),
                "0".into(),
                "-i".into(),
                list_path.display().to_string(),
                "-c".into(),
                "copy".into(),
                "-avoid_negative_ts".into(),
                "make_zero".into(),
                dst.display().to_string(),
            ])
            .await;
        let _ = tokio::fs::remove_file(&list_path).await;
        result
    }

    async fn run_ffmpeg(&self, args: &[String]) -> Result<(), FfmpegError> {
        ensure_ffmpeg(self)?;
        let output = Command::new(&self.ffmpeg)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|source| FfmpegError::Spawn {
                program: self.ffmpeg.display().to_string(),
                source,
            })?;
        if !output.status.success() {
            return Err(crate::command_failed_pub("ffmpeg", &output));
        }
        Ok(())
    }
}

fn ensure_ffmpeg(tools: &FfmpegTools) -> Result<(), FfmpegError> {
    let path = &tools.ffmpeg;
    if path.is_file() || path.components().count() == 1 {
        Ok(())
    } else {
        Err(FfmpegError::FfmpegNotFound(path.clone()))
    }
}

pub fn normalize_ranges(ranges: &[CutRange], duration: f64) -> Result<Vec<CutRange>, FfmpegError> {
    if !(duration.is_finite() && duration > 0.0) {
        return Err(FfmpegError::InvalidWindow {
            start: 0.0,
            duration,
        });
    }
    if ranges.is_empty() {
        return Err(FfmpegError::InvalidWindow {
            start: 0.0,
            duration: 0.0,
        });
    }
    let mut cleaned = Vec::new();
    for (i, r) in ranges.iter().enumerate() {
        if !(r.start.is_finite() && r.end.is_finite()) {
            return Err(FfmpegError::InvalidWindow {
                start: r.start,
                duration: r.end - r.start,
            });
        }
        if r.start < 0.0 || r.end > duration + 0.05 {
            return Err(FfmpegError::InvalidWindow {
                start: r.start,
                duration: r.end - r.start,
            });
        }
        if r.end - r.start < MIN_CUT_RANGE_SECONDS {
            return Err(FfmpegError::InvalidWindow {
                start: r.start,
                duration: r.end - r.start,
            });
        }
        let _ = i;
        cleaned.push(CutRange {
            start: r.start.max(0.0),
            end: r.end.min(duration),
        });
    }
    cleaned.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap());
    for w in cleaned.windows(2) {
        if w[1].start < w[0].end - 0.01 {
            return Err(FfmpegError::InvalidWindow {
                start: w[1].start,
                duration: w[0].end - w[1].start,
            });
        }
    }
    Ok(cleaned)
}

fn resolve_scale(
    requested: Option<ScaleTarget>,
    source: &VideoInfo,
) -> Result<Option<ScaleTarget>, FfmpegError> {
    let Some(scale) = requested else {
        return Ok(None);
    };
    if scale.width == 0 || scale.height == 0 || scale.width % 2 != 0 || scale.height % 2 != 0 {
        return Err(FfmpegError::InvalidWindow {
            start: 0.0,
            duration: 0.0,
        });
    }
    if let (Some(sw), Some(sh)) = (source.width, source.height) {
        if scale.width > sw || scale.height > sh {
            return Err(FfmpegError::InvalidWindow {
                start: scale.width as f64,
                duration: scale.height as f64,
            });
        }
        if scale.width == sw && scale.height == sh {
            return Ok(None);
        }
    }
    Ok(Some(scale))
}

fn scale_filter(scale: ScaleTarget) -> String {
    format!(
        "scale={}:{}:flags=lanczos:force_original_aspect_ratio=decrease:force_divisible_by=2,\
         pad={}:{}:(ow-iw)/2:(oh-ih)/2",
        scale.width, scale.height, scale.width, scale.height
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_sorts_and_rejects_overlap() {
        let ranges = [
            CutRange {
                start: 2.0,
                end: 4.0,
            },
            CutRange {
                start: 0.5,
                end: 1.5,
            },
        ];
        let n = normalize_ranges(&ranges, 10.0).unwrap();
        assert_eq!(n[0].start, 0.5);
        assert!(normalize_ranges(
            &[
                CutRange {
                    start: 0.0,
                    end: 2.0
                },
                CutRange {
                    start: 1.5,
                    end: 3.0
                }
            ],
            10.0
        )
        .is_err());
    }
}
