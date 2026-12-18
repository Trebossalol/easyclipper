//! Folder watcher for foreign video imports into the clip library.

use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tracing::{debug, warn};

use crate::library::{is_video_file, should_skip_watcher_path};

/// Events surfaced to the UI after debouncing.
#[derive(Debug, Clone)]
pub enum WatchEvent {
    CreatedOrModified(PathBuf),
    Removed(PathBuf),
}

/// Watches `output_dir` recursively for video create/modify/remove.
pub struct FolderWatcher {
    _watcher: RecommendedWatcher,
    rx: mpsc::Receiver<notify::Result<notify::Event>>,
    pending: Option<(PathBuf, Instant)>,
    debounce: Duration,
}

impl FolderWatcher {
    pub fn start(output_dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(output_dir).map_err(|e| e.to_string())?;
        let (tx, rx) = mpsc::channel();
        let mut watcher = RecommendedWatcher::new(
            move |res| {
                let _ = tx.send(res);
            },
            notify::Config::default(),
        )
        .map_err(|e| e.to_string())?;
        watcher
            .watch(output_dir, RecursiveMode::Recursive)
            .map_err(|e| e.to_string())?;
        debug!(path = %output_dir.display(), "watching clip output directory");
        Ok(Self {
            _watcher: watcher,
            rx,
            pending: None,
            debounce: Duration::from_millis(800),
        })
    }

    /// Non-blocking poll; returns a ready event after debounce when applicable.
    pub fn try_poll(&mut self) -> Option<WatchEvent> {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Ok(event) => {
                    for path in event.paths {
                        if !is_video_file(&path) || should_skip_watcher_path(&path) {
                            continue;
                        }
                        match event.kind {
                            EventKind::Remove(_) => {
                                return Some(WatchEvent::Removed(path));
                            }
                            EventKind::Create(_) | EventKind::Modify(_) | EventKind::Any => {
                                self.pending = Some((path, Instant::now()));
                            }
                            _ => {}
                        }
                    }
                }
                Err(err) => warn!(error = %err, "folder watcher error"),
            }
        }

        if let Some((path, at)) = self.pending.clone() {
            if at.elapsed() >= self.debounce {
                self.pending = None;
                if path.is_file() {
                    return Some(WatchEvent::CreatedOrModified(path));
                }
            }
        }
        None
    }
}
