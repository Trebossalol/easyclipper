//! Fast save-and-trim pipeline (OBS replay → stream-copy last N seconds).

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use easyclipper_ffmpeg::{FfmpegError, FfmpegTools};
use thiserror::Error;
use tracing::{info, warn};

use crate::{
    MIN_CLIP_SECONDS,
    obs::{ObsConnectError, ObsSession},
    wait::{WaitConfig, WaitError, wait_for_stable_file},
};

/// Options for one Fast clip job.
#[derive(Debug, Clone)]
pub struct ClipOptions {
    /// How many seconds to keep from the end of the replay.
    pub seconds: u64,
    /// Root output directory (organized as `YYYY/MM/` under this path).
    pub output_dir: PathBuf,
    /// When true, leave the full OBS replay dump on disk after a successful trim.
    pub keep_replay: bool,
    /// ffmpeg / ffprobe locations.
    pub ffmpeg: FfmpegTools,
    /// File readiness wait tunables.
    pub wait: WaitConfig,
}

/// Wall-clock phases measured for every clip (see `docs/latency.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipTimings {
    /// `SaveReplayBuffer` → source file size stable.
    pub t_poll: Duration,
    /// Source ready → trimmed output closed.
    pub t_trim: Duration,
    /// End-to-end from save request through trim (+ optional delete).
    pub t_total: Duration,
}

/// Successful Fast clip.
#[derive(Debug, Clone)]
pub struct ClipResult {
    pub output_path: PathBuf,
    pub source_path: PathBuf,
    pub requested_seconds: u64,
    pub source_duration_secs: f64,
    pub trimmed_duration_secs: f64,
    pub timings: ClipTimings,
    pub deleted_source: bool,
}

#[derive(Debug, Error)]
pub enum ClipError {
    #[error(transparent)]
    Obs(#[from] ObsConnectError),
    #[error(transparent)]
    Wait(#[from] WaitError),
    #[error(transparent)]
    Ffmpeg(#[from] FfmpegError),
    #[error("clip length must be at least {MIN_CLIP_SECONDS}s (got {0}s)")]
    TooShort(u64),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Save the OBS replay buffer and Fast-trim the last `options.seconds`.
pub async fn save_and_trim(
    session: &ObsSession,
    options: ClipOptions,
) -> Result<ClipResult, ClipError> {
    if options.seconds < MIN_CLIP_SECONDS {
        return Err(ClipError::TooShort(options.seconds));
    }

    let total_start = Instant::now();
    let poll_budget = options.wait.timeout;

    let source_path = session.save_replay_and_get_path(poll_budget).await?;
    wait_for_stable_file(&source_path, &options.wait).await?;
    let t_poll = total_start.elapsed();

    info!(
        path = %source_path.display(),
        t_poll_ms = t_poll.as_millis(),
        "replay file ready"
    );

    let created_at = chrono_like_now();
    let month_dir = year_month_dir(&options.output_dir, created_at);
    tokio::fs::create_dir_all(&month_dir).await?;

    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4");
    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Replay");
    let output_path = month_dir.join(format!("{stem}_{}s.{ext}", options.seconds));

    let trim_start = Instant::now();
    let trim = options
        .ffmpeg
        .trim_last_seconds(
            &source_path,
            &output_path,
            Duration::from_secs(options.seconds),
        )
        .await?;
    let t_trim = trim_start.elapsed();

    info!(
        output = %output_path.display(),
        t_trim_ms = t_trim.as_millis(),
        keep_secs = trim.trimmed_duration_secs,
        "fast trim complete"
    );

    let deleted_source = if options.keep_replay {
        false
    } else if paths_equal(&source_path, &output_path) {
        false
    } else {
        delete_replay_best_effort(&source_path).await
    };

    let t_total = total_start.elapsed();
    info!(
        t_poll_ms = t_poll.as_millis(),
        t_trim_ms = t_trim.as_millis(),
        t_total_ms = t_total.as_millis(),
        "clip timings"
    );

    Ok(ClipResult {
        output_path,
        source_path,
        requested_seconds: options.seconds,
        source_duration_secs: trim.source_duration_secs,
        trimmed_duration_secs: trim.trimmed_duration_secs,
        timings: ClipTimings {
            t_poll,
            t_trim,
            t_total,
        },
        deleted_source,
    })
}

fn year_month_dir(root: &Path, (year, month): (i32, u32)) -> PathBuf {
    root.join(format!("{year:04}")).join(format!("{month:02}"))
}

fn chrono_like_now() -> (i32, u32) {
    // Avoid a chrono dependency for M1: use local civil date via `time` crate? Keep simple —
    // parse from formatted local time via system.
    use std::time::SystemTime;
    let secs = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    // Approximate UTC Y/M; good enough for folder layout until app-data lands.
    // Algorithm: civil_from_days (Howard Hinnant).
    let days = secs.div_euclid(86_400) + 719_468; // days since civil 0000-03-01
    let era = days.div_euclid(146_097);
    let doe = days - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + i64::from(m <= 2);
    (y as i32, m as u32)
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    // Case-insensitive compare helps on Windows without pulling in extra crates.
    let a = a.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    let b = b.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    a == b
}

async fn delete_replay_best_effort(path: &Path) -> bool {
    for attempt in 0..3 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(250 * (1 << (attempt - 1)))).await;
        }
        match tokio::fs::remove_file(path).await {
            Ok(()) => {
                info!(path = %path.display(), "deleted source replay");
                return true;
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                info!(path = %path.display(), "source replay already gone");
                return true;
            }
            Err(err) => {
                warn!(
                    path = %path.display(),
                    attempt = attempt + 1,
                    error = %err,
                    "could not delete source replay"
                );
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn year_month_dir_layout() {
        let p = year_month_dir(Path::new("/clips"), (2026, 3));
        assert_eq!(p, PathBuf::from("/clips/2026/03"));
    }

    #[test]
    fn rejects_too_short_in_error_display() {
        let err = ClipError::TooShort(3);
        assert!(err.to_string().contains("5"));
    }
}
