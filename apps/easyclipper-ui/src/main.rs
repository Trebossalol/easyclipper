//! Easyclipper tray MVP (Milestone 2): iced daemon + OS hotkeys + Fast clip.

mod app;
mod hotkeys;
mod tray;

use tracing_subscriber::EnvFilter;

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    app::run()
}
