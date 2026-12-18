//! UI-agnostic clip pipeline: OBS WebSocket v5 + Fast stream-copy trim.
//!
//! Hot path used by the CLI (M1) and later by the iced tray app (M2+).

mod clip;
mod obs;
mod wait;

pub use clip::{ClipError, ClipOptions, ClipResult, ClipTimings, save_and_trim};
pub use obs::{ObsConnectError, ObsEndpoint, ObsSession};
pub use wait::{WaitConfig, WaitError, wait_for_stable_file};

/// Default OBS WebSocket host / port (legacy Easy Clip defaults).
pub const DEFAULT_OBS_HOST: &str = "127.0.0.1";
pub const DEFAULT_OBS_PORT: u16 = 4455;

/// Minimum clip length accepted by the Fast path (seconds).
pub const MIN_CLIP_SECONDS: u64 = 5;
