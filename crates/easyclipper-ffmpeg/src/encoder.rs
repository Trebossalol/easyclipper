//! Hardware / software H.264 encoder selection for the Accurate path.

use std::process::Stdio;

use tokio::process::Command;
use tracing::info;

use crate::{FfmpegError, FfmpegTools};

/// Preferred video encoder for Accurate cuts / downscales.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoEncoder {
    Nvenc,
    Amf,
    Qsv,
    Libx264,
}

impl VideoEncoder {
    pub fn ffmpeg_name(self) -> &'static str {
        match self {
            Self::Nvenc => "h264_nvenc",
            Self::Amf => "h264_amf",
            Self::Qsv => "h264_qsv",
            Self::Libx264 => "libx264",
        }
    }

    pub fn is_hardware(self) -> bool {
        !matches!(self, Self::Libx264)
    }
}

/// Detect best available encoder via `ffmpeg -encoders` (cached per call site).
pub async fn detect_video_encoder(tools: &FfmpegTools) -> Result<VideoEncoder, FfmpegError> {
    let output = Command::new(&tools.ffmpeg)
        .args(["-hide_banner", "-encoders"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|source| FfmpegError::Spawn {
            program: tools.ffmpeg.display().to_string(),
            source,
        })?;

    // ffmpeg prints encoder list to stdout; some builds mix stderr.
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let encoder = if text.contains("h264_nvenc") {
        VideoEncoder::Nvenc
    } else if text.contains("h264_amf") {
        VideoEncoder::Amf
    } else if text.contains("h264_qsv") {
        VideoEncoder::Qsv
    } else {
        VideoEncoder::Libx264
    };

    info!(encoder = encoder.ffmpeg_name(), "selected Accurate video encoder");
    Ok(encoder)
}

/// Build `-c:v …` (+ quality) args for Accurate re-encode.
pub fn video_encode_args(encoder: VideoEncoder, crf: u8) -> Vec<String> {
    match encoder {
        VideoEncoder::Libx264 => vec![
            "-c:v".into(),
            "libx264".into(),
            "-crf".into(),
            crf.to_string(),
            "-preset".into(),
            "veryfast".into(),
            "-pix_fmt".into(),
            "yuv420p".into(),
        ],
        VideoEncoder::Nvenc => vec![
            "-c:v".into(),
            "h264_nvenc".into(),
            "-rc".into(),
            "constqp".into(),
            "-qp".into(),
            crf.to_string(),
            "-pix_fmt".into(),
            "yuv420p".into(),
        ],
        VideoEncoder::Amf => vec![
            "-c:v".into(),
            "h264_amf".into(),
            "-rc".into(),
            "cqp".into(),
            "-qp_i".into(),
            crf.to_string(),
            "-qp_p".into(),
            crf.to_string(),
            "-pix_fmt".into(),
            "yuv420p".into(),
        ],
        VideoEncoder::Qsv => vec![
            "-c:v".into(),
            "h264_qsv".into(),
            "-global_quality".into(),
            crf.to_string(),
            "-pix_fmt".into(),
            "nv12".into(),
        ],
    }
}

pub fn audio_encode_args() -> Vec<String> {
    vec![
        "-c:a".into(),
        "aac".into(),
        "-b:a".into(),
        "192k".into(),
    ]
}
