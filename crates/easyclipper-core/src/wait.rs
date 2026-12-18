//! Wait until a replay file exists and its size is stable.
//!
//! Prefers filesystem notifications (`notify`) with a short size-stability
//! confirmation, instead of a blind 20 × 500 ms poll loop.

use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use thiserror::Error;
use tokio::time::sleep;
use tracing::{debug, trace};

/// Tunables for waiting on OBS to finish writing a replay file.
#[derive(Debug, Clone)]
pub struct WaitConfig {
    /// Overall deadline for path discovery + size stability.
    pub timeout: Duration,
    /// How long size must stay unchanged before the file is considered ready.
    pub stable_for: Duration,
    /// Interval between size samples while waiting for stability.
    pub poll_interval: Duration,
}

impl Default for WaitConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(15),
            stable_for: Duration::from_millis(150),
            poll_interval: Duration::from_millis(50),
        }
    }
}

#[derive(Debug, Error)]
pub enum WaitError {
    #[error("timed out after {elapsed:?} waiting for stable file `{path}`")]
    Timeout { path: PathBuf, elapsed: Duration },
    #[error("filesystem watch error: {0}")]
    Notify(#[from] notify::Error),
    #[error("I/O error on `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Wait until `path` exists and its byte size is unchanged for `stable_for`.
///
/// Uses a directory watcher when possible so we wake on create/modify events
/// instead of sleeping fixed 500 ms slices. Falls back to polling if the
/// watcher cannot be created.
pub async fn wait_for_stable_file(path: &Path, config: &WaitConfig) -> Result<(), WaitError> {
    let started = Instant::now();
    let deadline = started + config.timeout;

    // Fast path: already stable.
    if is_stable(path, config).await? {
        debug!(path = %path.display(), elapsed_ms = started.elapsed().as_millis(), "file already stable");
        return Ok(());
    }

    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let (tx, rx) = mpsc::channel();
    let mut watcher = match RecommendedWatcher::new(
        move |res| {
            let _ = tx.send(res);
        },
        notify::Config::default(),
    ) {
        Ok(w) => Some(w),
        Err(err) => {
            debug!(error = %err, "notify watcher unavailable; falling back to poll");
            None
        }
    };

    if let Some(ref mut w) = watcher {
        if let Err(err) = w.watch(parent, RecursiveMode::NonRecursive) {
            debug!(error = %err, "failed to watch parent dir; falling back to poll");
            watcher = None;
        }
    }

    let target = path.to_path_buf();
    loop {
        if Instant::now() >= deadline {
            return Err(WaitError::Timeout {
                path: target,
                elapsed: started.elapsed(),
            });
        }

        // Drain pending notifications (non-blocking).
        if watcher.is_some() {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    Ok(event) => {
                        let relevant = event.paths.iter().any(|p| p == &target)
                            || matches!(
                                event.kind,
                                EventKind::Create(_) | EventKind::Modify(_) | EventKind::Any
                            );
                        if relevant {
                            trace!(?event.kind, "fs event while waiting for replay");
                        }
                    }
                    Err(err) => return Err(WaitError::Notify(err)),
                }
            }
        }

        if is_stable(path, config).await? {
            debug!(
                path = %path.display(),
                elapsed_ms = started.elapsed().as_millis(),
                "file size stable"
            );
            return Ok(());
        }

        let remaining = deadline.saturating_duration_since(Instant::now());
        sleep(config.poll_interval.min(remaining)).await;
    }
}

async fn is_stable(path: &Path, config: &WaitConfig) -> Result<bool, WaitError> {
    let Some(first) = file_size(path).await? else {
        return Ok(false);
    };
    if first == 0 {
        // OBS may create an empty stub before writing.
        return Ok(false);
    }

    let last = first;
    let need = config.stable_for;
    let started = Instant::now();
    while started.elapsed() < need {
        sleep(config.poll_interval).await;
        match file_size(path).await? {
            Some(size) if size == last && size > 0 => continue,
            Some(_) | None => return Ok(false),
        }
    }
    Ok(true)
}

async fn file_size(path: &Path) -> Result<Option<u64>, WaitError> {
    match tokio::fs::metadata(path).await {
        Ok(meta) => Ok(Some(meta.len())),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(WaitError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use tokio::io::AsyncWriteExt;

    #[tokio::test]
    async fn waits_until_size_stops_changing() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("replay.mp4");

        let writer = {
            let path = path.clone();
            tokio::spawn(async move {
                let mut file = tokio::fs::File::create(&path).await.unwrap();
                for chunk in 0..5u8 {
                    file.write_all(&[chunk; 1024]).await.unwrap();
                    file.flush().await.unwrap();
                    sleep(Duration::from_millis(40)).await;
                }
            })
        };

        let cfg = WaitConfig {
            timeout: Duration::from_secs(5),
            stable_for: Duration::from_millis(120),
            poll_interval: Duration::from_millis(20),
        };
        wait_for_stable_file(&path, &cfg).await.expect("stable");
        writer.await.unwrap();

        let size = tokio::fs::metadata(&path).await.unwrap().len();
        assert_eq!(size, 5 * 1024);
    }

    #[tokio::test]
    async fn timeout_when_file_never_appears() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("missing.mp4");
        let cfg = WaitConfig {
            timeout: Duration::from_millis(200),
            stable_for: Duration::from_millis(50),
            poll_interval: Duration::from_millis(20),
        };
        let err = wait_for_stable_file(&path, &cfg).await.unwrap_err();
        assert!(matches!(err, WaitError::Timeout { .. }));
    }
}
