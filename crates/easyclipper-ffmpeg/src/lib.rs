//! ffmpeg / ffprobe helpers for Easyclipper.
//!
//! Fast path: stream-copy trim. Accurate path: re-encode cuts / GIF / downscale.

mod accurate;
mod encoder;

pub use accurate::{
    AccurateCutResult, CutRange, DEFAULT_ACCURATE_CRF, MAX_GIF_KEEP_SECONDS, MIN_CUT_RANGE_SECONDS,
    ScaleTarget, normalize_ranges,
};
pub use encoder::{VideoEncoder, detect_video_encoder};

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use serde::Deserialize;
use thiserror::Error;
use tokio::process::Command;
use tracing::debug;

/// Errors from probing or trimming media.
#[derive(Debug, Error)]
pub enum FfmpegError {
    #[error("ffmpeg binary not found at `{0}`")]
    FfmpegNotFound(PathBuf),
    #[error("ffprobe binary not found at `{0}`")]
    FfprobeNotFound(PathBuf),
    #[error("failed to spawn `{program}`: {source}")]
    Spawn {
        program: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{program} exited with status {status}: {stderr}")]
    CommandFailed {
        program: String,
        status: String,
        stderr: String,
    },
    #[error("could not parse ffprobe JSON: {0}")]
    ProbeParse(#[from] serde_json::Error),
    #[error("media duration unavailable for `{0}`")]
    DurationUnavailable(PathBuf),
    #[error("invalid trim window: start={start:?} duration={duration:?}")]
    InvalidWindow { start: f64, duration: f64 },
}

/// Locations of `ffmpeg` / `ffprobe` binaries (PATH names or absolute paths).
#[derive(Debug, Clone)]
pub struct FfmpegTools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

impl Default for FfmpegTools {
    fn default() -> Self {
        Self::discover()
    }
}

impl FfmpegTools {
    /// Resolve ffmpeg/ffprobe: env → next to the executable → PATH names.
    ///
    /// Packaged Windows layouts look for `{exe_dir}/ffmpeg/ffmpeg.exe` (and
    /// `ffprobe.exe`), matching `scripts/fetch-ffmpeg-windows.*`.
    pub fn discover() -> Self {
        if let (Ok(ffmpeg), Ok(ffprobe)) = (
            std::env::var("EASYCLIPPER_FFMPEG"),
            std::env::var("EASYCLIPPER_FFPROBE"),
        ) {
            if !ffmpeg.is_empty() && !ffprobe.is_empty() {
                return Self {
                    ffmpeg: PathBuf::from(ffmpeg),
                    ffprobe: PathBuf::from(ffprobe),
                };
            }
        }
        if let Some(tools) = Self::bundled_next_to_exe() {
            return tools;
        }
        Self {
            ffmpeg: PathBuf::from(if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" }),
            ffprobe: PathBuf::from(if cfg!(windows) {
                "ffprobe.exe"
            } else {
                "ffprobe"
            }),
        }
    }

    fn bundled_next_to_exe() -> Option<Self> {
        let exe = std::env::current_exe().ok()?;
        let dir = exe.parent()?;
        let candidates = [
            (
                dir.join("ffmpeg").join(if cfg!(windows) {
                    "ffmpeg.exe"
                } else {
                    "ffmpeg"
                }),
                dir.join("ffmpeg").join(if cfg!(windows) {
                    "ffprobe.exe"
                } else {
                    "ffprobe"
                }),
            ),
            (
                dir.join(if cfg!(windows) {
                    "ffmpeg.exe"
                } else {
                    "ffmpeg"
                }),
                dir.join(if cfg!(windows) {
                    "ffprobe.exe"
                } else {
                    "ffprobe"
                }),
            ),
        ];
        for (ffmpeg, ffprobe) in candidates {
            if ffmpeg.is_file() && ffprobe.is_file() {
                return Some(Self { ffmpeg, ffprobe });
            }
        }
        None
    }

    /// Probe container duration in seconds via ffprobe.
    pub async fn probe_duration(&self, path: &Path) -> Result<f64, FfmpegError> {
        Ok(self.probe_video_info(path).await?.duration_secs.ok_or_else(|| {
            FfmpegError::DurationUnavailable(path.to_path_buf())
        })?)
    }

    /// Probe duration + first video stream geometry/fps.
    pub async fn probe_video_info(&self, path: &Path) -> Result<VideoInfo, FfmpegError> {
        ensure_exists(&self.ffprobe, |p| FfmpegError::FfprobeNotFound(p))?;

        let output = Command::new(&self.ffprobe)
            .args([
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=width,height,r_frame_rate,avg_frame_rate:format=duration",
                "-of",
                "json",
            ])
            .arg(path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|source| FfmpegError::Spawn {
                program: self.ffprobe.display().to_string(),
                source,
            })?;

        if !output.status.success() {
            return Err(command_failed("ffprobe", &output));
        }

        let parsed: ProbePayload = serde_json::from_slice(&output.stdout)?;
        let duration_secs = parsed
            .format
            .and_then(|f| f.duration)
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|d| d.is_finite() && *d > 0.0);
        let stream = parsed.streams.and_then(|mut s| s.pop());
        let width = stream.as_ref().and_then(|s| s.width).filter(|w| *w > 0);
        let height = stream.as_ref().and_then(|s| s.height).filter(|h| *h > 0);
        let fps = stream
            .as_ref()
            .and_then(|s| parse_frame_rate(s.avg_frame_rate.as_deref()))
            .or_else(|| {
                stream
                    .as_ref()
                    .and_then(|s| parse_frame_rate(s.r_frame_rate.as_deref()))
            });

        Ok(VideoInfo {
            duration_secs,
            width,
            height,
            fps,
        })
    }

    /// Extract a JPEG thumbnail (`-ss 1`, fallback frame 0).
    pub async fn generate_thumbnail(
        &self,
        video: &Path,
        out_jpg: &Path,
    ) -> Result<PathBuf, FfmpegError> {
        ensure_exists(&self.ffmpeg, |p| FfmpegError::FfmpegNotFound(p))?;
        if let Some(parent) = out_jpg.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|source| FfmpegError::Spawn {
                    program: "mkdir".into(),
                    source,
                })?;
        }

        if self
            .run_thumbnail(video, out_jpg, Some("1"))
            .await
            .is_ok()
            && out_jpg.is_file()
        {
            return Ok(out_jpg.to_path_buf());
        }

        self.run_thumbnail(video, out_jpg, None).await?;
        if out_jpg.is_file() {
            Ok(out_jpg.to_path_buf())
        } else {
            Err(FfmpegError::CommandFailed {
                program: "ffmpeg".into(),
                status: "0".into(),
                stderr: "thumbnail file missing after ffmpeg".into(),
            })
        }
    }

    async fn run_thumbnail(
        &self,
        video: &Path,
        out_jpg: &Path,
        seek: Option<&str>,
    ) -> Result<(), FfmpegError> {
        let mut cmd = Command::new(&self.ffmpeg);
        cmd.args(["-y", "-hide_banner", "-loglevel", "error"]);
        if let Some(ss) = seek {
            cmd.args(["-ss", ss]);
        }
        cmd.arg("-i").arg(video).args([
            "-frames:v",
            "1",
            "-q:v",
            "4",
        ]);
        cmd.arg(out_jpg);
        let output = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|source| FfmpegError::Spawn {
                program: self.ffmpeg.display().to_string(),
                source,
            })?;
        if !output.status.success() {
            return Err(command_failed("ffmpeg", &output));
        }
        Ok(())
    }

    /// Fast path: stream-copy trim from `start` for `duration` seconds.
    ///
    /// Uses input seeking (`-ss` before `-i`) for speed. Cuts are keyframe-
    /// aligned; length may differ from the request by roughly one GOP.
    pub async fn stream_copy_trim(
        &self,
        src: &Path,
        dst: &Path,
        start: Duration,
        duration: Duration,
    ) -> Result<(), FfmpegError> {
        ensure_exists(&self.ffmpeg, |p| FfmpegError::FfmpegNotFound(p))?;

        let start_s = start.as_secs_f64();
        let dur_s = duration.as_secs_f64();
        if !(start_s.is_finite() && start_s >= 0.0 && dur_s.is_finite() && dur_s > 0.0) {
            return Err(FfmpegError::InvalidWindow {
                start: start_s,
                duration: dur_s,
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

        let start_arg = format!("{start_s:.3}");
        let dur_arg = format!("{dur_s:.3}");

        debug!(
            src = %src.display(),
            dst = %dst.display(),
            start = %start_arg,
            duration = %dur_arg,
            "ffmpeg stream-copy trim"
        );

        let output = Command::new(&self.ffmpeg)
            .args([
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-ss",
                &start_arg,
                "-i",
            ])
            .arg(src)
            .args([
                "-t",
                &dur_arg,
                "-c",
                "copy",
                "-avoid_negative_ts",
                "make_zero",
                "-map",
                "0",
            ])
            .arg(dst)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|source| FfmpegError::Spawn {
                program: self.ffmpeg.display().to_string(),
                source,
            })?;

        if !output.status.success() {
            return Err(command_failed("ffmpeg", &output));
        }

        Ok(())
    }

    /// Keep the last `keep` seconds of `src` via stream-copy into `dst`.
    pub async fn trim_last_seconds(
        &self,
        src: &Path,
        dst: &Path,
        keep: Duration,
    ) -> Result<TrimResult, FfmpegError> {
        let total = self.probe_duration(src).await?;
        let keep_s = keep.as_secs_f64().min(total);
        let start = Duration::from_secs_f64((total - keep_s).max(0.0));
        let duration = Duration::from_secs_f64(keep_s);
        self.stream_copy_trim(src, dst, start, duration).await?;
        Ok(TrimResult {
            source_duration_secs: total,
            start_secs: start.as_secs_f64(),
            requested_keep_secs: keep.as_secs_f64(),
            trimmed_duration_secs: keep_s,
        })
    }
}

/// Result metadata from a Fast trim.
#[derive(Debug, Clone, PartialEq)]
pub struct TrimResult {
    pub source_duration_secs: f64,
    pub start_secs: f64,
    pub requested_keep_secs: f64,
    pub trimmed_duration_secs: f64,
}

/// ffprobe summary for library import.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoInfo {
    pub duration_secs: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct ProbePayload {
    format: Option<FormatDuration>,
    streams: Option<Vec<ProbeStream>>,
}

#[derive(Debug, Deserialize)]
struct FormatDuration {
    duration: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ProbeStream {
    width: Option<u32>,
    height: Option<u32>,
    r_frame_rate: Option<String>,
    avg_frame_rate: Option<String>,
}

fn parse_frame_rate(raw: Option<&str>) -> Option<f64> {
    let raw = raw?.trim();
    if raw.is_empty() || raw == "0/0" {
        return None;
    }
    let fps = if let Some((n, d)) = raw.split_once('/') {
        let n: f64 = n.parse().ok()?;
        let d: f64 = d.parse().ok()?;
        if d <= 0.0 {
            return None;
        }
        n / d
    } else {
        raw.parse().ok()?
    };
    (fps.is_finite() && (1.0..=240.0).contains(&fps)).then_some(fps)
}

fn ensure_exists(path: &Path, err: impl FnOnce(PathBuf) -> FfmpegError) -> Result<(), FfmpegError> {
    // Absolute / relative path that exists as a file.
    if path.is_file() {
        return Ok(());
    }
    // Bare name: rely on PATH at spawn time (skip existence check).
    if path.components().count() == 1 {
        return Ok(());
    }
    Err(err(path.to_path_buf()))
}

fn command_failed(program: &str, output: &std::process::Output) -> FfmpegError {
    command_failed_pub(program, output)
}

pub(crate) fn command_failed_pub(program: &str, output: &std::process::Output) -> FfmpegError {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    FfmpegError::CommandFailed {
        program: program.to_string(),
        status: output
            .status
            .code()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "signal".into()),
        stderr: if stderr.is_empty() {
            "(no stderr)".into()
        } else {
            stderr
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    async fn make_test_video(tools: &FfmpegTools, path: &Path, seconds: u64) -> Result<(), FfmpegError> {
        let dur = seconds.to_string();
        let output = Command::new(&tools.ffmpeg)
            .args([
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=320x240:rate=30",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=44100",
                "-t",
                &dur,
                "-c:v",
                "libx264",
                "-g",
                "30",
                "-keyint_min",
                "30",
                "-sc_threshold",
                "0",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|source| FfmpegError::Spawn {
                program: "ffmpeg".into(),
                source,
            })?;
        if !output.status.success() {
            return Err(command_failed("ffmpeg", &output));
        }
        Ok(())
    }

    #[tokio::test]
    async fn probe_and_stream_copy_trim_last_seconds() {
        let tools = FfmpegTools::default();
        let dir = tempdir().expect("tempdir");
        let src = dir.path().join("source.mp4");
        let dst = dir.path().join("clip.mp4");

        make_test_video(&tools, &src, 5)
            .await
            .expect("generate test video");

        let total = tools.probe_duration(&src).await.expect("probe");
        assert!((4.5..5.5).contains(&total), "unexpected duration {total}");

        let result = tools
            .trim_last_seconds(&src, &dst, Duration::from_secs(2))
            .await
            .expect("trim");

        assert!(dst.is_file());
        assert!(result.trimmed_duration_secs <= result.source_duration_secs);
        assert!((result.start_secs - (total - 2.0)).abs() < 0.25);

        let out_dur = tools.probe_duration(&dst).await.expect("probe out");
        // Stream-copy is keyframe-aligned; allow a generous window.
        assert!(
            out_dur > 0.5 && out_dur < 4.0,
            "unexpected trimmed duration {out_dur}"
        );
    }

    #[tokio::test]
    async fn missing_binary_path_errors() {
        let tools = FfmpegTools {
            ffmpeg: PathBuf::from("/nonexistent/ffmpeg-easyclipper"),
            ffprobe: PathBuf::from("/nonexistent/ffprobe-easyclipper"),
        };
        let err = tools
            .probe_duration(Path::new("/tmp/nope.mp4"))
            .await
            .unwrap_err();
        assert!(matches!(err, FfmpegError::FfprobeNotFound(_)));
    }
}
