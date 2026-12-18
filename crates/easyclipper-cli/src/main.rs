//! Easyclipper headless CLI — Milestone 1 Fast clip path.

use std::{path::PathBuf, process::ExitCode, time::Duration};

use clap::{Parser, Subcommand};
use easyclipper_core::{
    ClipOptions, DEFAULT_OBS_HOST, DEFAULT_OBS_PORT, MIN_CLIP_SECONDS, ObsEndpoint, ObsSession,
    WaitConfig, save_and_trim,
};
use easyclipper_ffmpeg::FfmpegTools;
use tracing::{error, info};

#[derive(Debug, Parser)]
#[command(
    name = "easyclipper",
    about = "Easyclipper — fast OBS replay clips (stream-copy trim)",
    version,
    propagate_version = true
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Save the OBS Replay Buffer and keep the last N seconds (Fast stream-copy).
    Clip {
        /// Seconds to keep from the end of the replay (≥ 5).
        #[arg(short, long, default_value_t = 30)]
        seconds: u64,

        /// OBS WebSocket host.
        #[arg(long, default_value = DEFAULT_OBS_HOST, env = "EASYCLIPPER_OBS_HOST")]
        host: String,

        /// OBS WebSocket port.
        #[arg(long, default_value_t = DEFAULT_OBS_PORT, env = "EASYCLIPPER_OBS_PORT")]
        port: u16,

        /// OBS WebSocket password (omit if auth is disabled).
        #[arg(long, env = "EASYCLIPPER_OBS_PASSWORD")]
        password: Option<String>,

        /// Output directory (clips land in `YYYY/MM/` underneath).
        /// Default: `C:\Clips` on Windows, `$HOME/Clips` elsewhere.
        #[arg(long, env = "EASYCLIPPER_OUTPUT_DIR")]
        output_dir: Option<PathBuf>,

        /// Leave the full OBS replay dump on disk after trimming.
        #[arg(long, default_value_t = false)]
        keep_replay: bool,

        /// Path to ffmpeg (default: look up `ffmpeg` on PATH).
        #[arg(long, env = "EASYCLIPPER_FFMPEG")]
        ffmpeg: Option<PathBuf>,

        /// Path to ffprobe (default: look up `ffprobe` on PATH).
        #[arg(long, env = "EASYCLIPPER_FFPROBE")]
        ffprobe: Option<PathBuf>,

        /// Max seconds to wait for the replay file to appear and stabilize.
        #[arg(long, default_value_t = 15)]
        wait_timeout_secs: u64,
    },
}

fn default_output_dir() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\Clips")
    } else {
        dirs_fallback_clips()
    }
}

fn dirs_fallback_clips() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Clips")
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    let cli = Cli::parse();
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            error!("{err:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        Commands::Clip {
            seconds,
            host,
            port,
            password,
            output_dir,
            keep_replay,
            ffmpeg,
            ffprobe,
            wait_timeout_secs,
        } => {
            if seconds < MIN_CLIP_SECONDS {
                anyhow::bail!(
                    "clip length must be at least {MIN_CLIP_SECONDS}s (got {seconds}s)"
                );
            }

            let endpoint = ObsEndpoint {
                host: host.clone(),
                port,
                password,
                connect_timeout: Duration::from_secs(3),
            };

            info!("connecting to OBS WebSocket at {host}:{port} …");
            let session = ObsSession::connect(endpoint).await.map_err(|err| {
                anyhow::anyhow!("{err}")
            })?;

            let mut tools = FfmpegTools::default();
            if let Some(ffmpeg) = ffmpeg {
                tools.ffmpeg = ffmpeg;
            }
            if let Some(ffprobe) = ffprobe {
                tools.ffprobe = ffprobe;
            }

            let output_dir = output_dir.unwrap_or_else(default_output_dir);

            let options = ClipOptions {
                seconds,
                output_dir,
                keep_replay,
                ffmpeg: tools,
                wait: WaitConfig {
                    timeout: Duration::from_secs(wait_timeout_secs),
                    ..WaitConfig::default()
                },
            };

            let result = save_and_trim(&session, options).await?;

            println!("clip saved: {}", result.output_path.display());
            println!(
                "timings: T_poll={:.0}ms  T_trim={:.0}ms  T_total={:.0}ms",
                result.timings.t_poll.as_secs_f64() * 1000.0,
                result.timings.t_trim.as_secs_f64() * 1000.0,
                result.timings.t_total.as_secs_f64() * 1000.0,
            );
            println!(
                "duration: requested={}s  source={:.2}s  output≈{:.2}s  deleted_source={}",
                result.requested_seconds,
                result.source_duration_secs,
                result.trimmed_duration_secs,
                result.deleted_source,
            );
            Ok(())
        }
    }
}
