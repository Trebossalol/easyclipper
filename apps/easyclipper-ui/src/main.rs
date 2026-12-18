//! Easyclipper tray + library UI.
//!
//! Release builds on Windows use the `windows` subsystem so tray/daemon mode
//! does not spawn a console window. Window-attribute dumps from iced/winit are
//! silenced by defaulting the log filter to `warn` (override with `RUST_LOG`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod format_ui;
mod hotkeys;
mod theme;
mod tray;
mod views;

fn main() -> iced::Result {
    init_tracing();
    app::run()
}

fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        // iced_winit logs full WindowAttributes at `info` — keep that off by default.
        tracing_subscriber::EnvFilter::new(
            "warn,easyclipper_ui=info,easyclipper_core=info,easyclipper_ffmpeg=info",
        )
    });

    if cfg!(debug_assertions) {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(false)
            .init();
        return;
    }

    let log_path = easyclipper_core::app_data_dir()
        .join("logs")
        .join("easyclipper.log");
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
    {
        Ok(file) => {
            let _ = tracing_subscriber::fmt()
                .with_env_filter(filter)
                .with_target(false)
                .with_writer(file)
                .try_init();
        }
        Err(_) => {
            // Release EXE has no console; skip logging if the file cannot be opened.
        }
    }
}
