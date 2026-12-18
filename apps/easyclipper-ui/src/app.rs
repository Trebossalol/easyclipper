//! iced daemon: tray + hotkeys → Fast clip + confirm toast.

use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use easyclipper_core::{
    AppConfig, ClipLock, ClipOptions, ClipResult, ObsSession, WaitConfig, app_data_dir,
    config_path, save_and_trim,
};
use easyclipper_ffmpeg::FfmpegTools;
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use iced::{
    Background, Color, Element, Length, Subscription, Task, Theme,
    alignment, time, window,
    widget::{column, container, space, text},
};
use tracing::{error, info, warn};

use crate::{
    hotkeys::HotkeyHub,
    tray::{TrayAction, TrayHub},
};

const TOAST_SECS: u64 = 3;

pub fn run() -> iced::Result {
    iced::daemon(Easyclipper::boot, Easyclipper::update, Easyclipper::view)
        .title(Easyclipper::title)
        .theme(Easyclipper::theme)
        .subscription(Easyclipper::subscription)
        .run()
}

struct Easyclipper {
    config: AppConfig,
    lock: Arc<ClipLock>,
    hotkeys: Option<HotkeyHub>,
    tray: Option<TrayHub>,
    status_id: Option<window::Id>,
    toast_id: Option<window::Id>,
    toast: Option<ToastState>,
    last_status: String,
    boot_errors: Vec<String>,
}

#[derive(Debug, Clone)]
struct ToastState {
    title: String,
    body: String,
    kind: ToastKind,
    shown_at: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToastKind {
    Ok,
    Error,
    Info,
}

#[derive(Debug, Clone)]
enum Message {
    PollOs,
    Clip(u64),
    ClipFinished(Result<ClipOutcome, String>),
    ShowStatus,
    StatusOpened(window::Id),
    ToastOpened(window::Id),
    WindowClosed(window::Id),
    DismissToast,
    Quit,
}

#[derive(Debug, Clone)]
struct ClipOutcome {
    path: PathBuf,
    seconds: u64,
    t_poll_ms: u128,
    t_trim_ms: u128,
}

impl Easyclipper {
    fn boot() -> (Self, Task<Message>) {
        let mut boot_errors = Vec::new();

        let config = match AppConfig::load_or_init() {
            Ok(cfg) => {
                info!(path = %config_path().display(), "config loaded");
                cfg
            }
            Err(err) => {
                let msg = format!("config: {err}");
                error!("{msg}");
                boot_errors.push(msg);
                AppConfig::default()
            }
        };

        let hotkeys = match HotkeyHub::register(&config) {
            Ok(hub) => Some(hub),
            Err(err) => {
                warn!(error = %err, "hotkeys unavailable");
                boot_errors.push(err);
                None
            }
        };

        let tray = match TrayHub::create(&config) {
            Ok(hub) => Some(hub),
            Err(err) => {
                warn!(error = %err, "tray unavailable");
                boot_errors.push(err);
                None
            }
        };

        let last_status = if boot_errors.is_empty() {
            format!(
                "Bereit — Config: {}",
                config_path().display()
            )
        } else {
            format!("Gestartet mit Warnungen: {}", boot_errors.join("; "))
        };

        // Open status window once so the user sees the app is alive (esp. on Linux without tray).
        let (status_id, open) = window::open(status_settings());

        (
            Self {
                config,
                lock: Arc::new(ClipLock::new()),
                hotkeys,
                tray,
                status_id: Some(status_id),
                toast_id: None,
                toast: None,
                last_status,
                boot_errors,
            },
            open.map(Message::StatusOpened),
        )
    }

    fn title(&self, id: window::Id) -> String {
        if Some(id) == self.toast_id {
            "Easyclipper".into()
        } else {
            "Easyclipper Status".into()
        }
    }

    fn theme(&self, _id: window::Id) -> Theme {
        Theme::Dark
    }

    fn subscription(&self) -> Subscription<Message> {
        let poll = time::every(Duration::from_millis(50)).map(|_| Message::PollOs);
        let closed = window::close_events().map(Message::WindowClosed);
        Subscription::batch([poll, closed])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::PollOs => self.poll_os(),
            Message::Clip(seconds) => self.start_clip(seconds),
            Message::ClipFinished(result) => self.on_clip_finished(result),
            Message::ShowStatus => self.open_status(),
            Message::StatusOpened(id) => {
                self.status_id = Some(id);
                Task::none()
            }
            Message::ToastOpened(id) => {
                self.toast_id = Some(id);
                Task::none()
            }
            Message::WindowClosed(id) => {
                if Some(id) == self.status_id {
                    self.status_id = None;
                }
                if Some(id) == self.toast_id {
                    self.toast_id = None;
                    self.toast = None;
                }
                Task::none()
            }
            Message::DismissToast => self.close_toast(),
            Message::Quit => iced::exit(),
        }
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        if Some(id) == self.toast_id {
            return self.view_toast();
        }
        self.view_status()
    }

    fn view_status(&self) -> Element<'_, Message> {
        let presets = self
            .config
            .clip_presets
            .iter()
            .map(|p| {
                let hk = p.hotkey.as_deref().unwrap_or("(keine Hotkey)");
                format!("• {}s — {hk}", p.seconds)
            })
            .collect::<Vec<_>>()
            .join("\n");

        let busy = if self.lock.is_busy() {
            "Clip läuft…"
        } else {
            "Idle"
        };

        let warnings = if self.boot_errors.is_empty() {
            String::new()
        } else {
            format!("\nWarnungen:\n- {}", self.boot_errors.join("\n- "))
        };

        let body = format!(
            "Easyclipper (M2 Tray-MVP)\n\nStatus: {busy}\n{}\n\nAppData: {}\nOutput: {}\n\nHotkeys:\n{presets}{warnings}\n\nTray: Beenden / Clip-Presets\nFenster schließen lässt die App im Hintergrund weiterlaufen.",
            self.last_status,
            app_data_dir().display(),
            self.config.clip_output_dir,
        );

        container(
            column![
                text("Easyclipper").size(22),
                space().height(12),
                text(body).size(14),
            ]
            .spacing(4),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_toast(&self) -> Element<'_, Message> {
        let Some(toast) = &self.toast else {
            return space().into();
        };

        let accent = match toast.kind {
            ToastKind::Ok => Color::from_rgb(0.12, 0.72, 0.55),
            ToastKind::Error => Color::from_rgb(0.86, 0.28, 0.28),
            ToastKind::Info => Color::from_rgb(0.35, 0.55, 0.95),
        };

        container(
            column![
                text(&toast.title).size(18),
                text(&toast.body).size(13),
            ]
            .spacing(6)
            .align_x(alignment::Horizontal::Left),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.10, 0.11, 0.13))),
            border: iced::Border {
                color: accent,
                width: 2.0,
                radius: 8.0.into(),
            },
            text_color: Some(Color::WHITE),
            ..container::Style::default()
        })
        .into()
    }

    fn poll_os(&mut self) -> Task<Message> {
        // Auto-dismiss toast.
        if let Some(toast) = &self.toast {
            if toast.shown_at.elapsed() >= Duration::from_secs(TOAST_SECS) {
                return Task::done(Message::DismissToast);
            }
        }

        if let Some(tray) = &self.tray {
            if let Some(action) = tray.try_recv_action() {
                return match action {
                    TrayAction::Clip(seconds) => Task::done(Message::Clip(seconds)),
                    TrayAction::ShowStatus => Task::done(Message::ShowStatus),
                    TrayAction::Quit => Task::done(Message::Quit),
                };
            }
        }

        if let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.state == HotKeyState::Pressed {
                if let Some(hub) = &self.hotkeys {
                    if let Some(seconds) = hub.seconds_for(event.id) {
                        return Task::done(Message::Clip(seconds));
                    }
                }
            }
        }

        Task::none()
    }

    fn start_clip(&mut self, seconds: u64) -> Task<Message> {
        if !self.lock.try_acquire() {
            return self.show_toast(
                "Clip läuft bereits".into(),
                "Bitte warten…".into(),
                ToastKind::Info,
            );
        }

        self.last_status = format!("Clip {seconds}s gestartet…");
        let config = self.config.clone();
        Task::perform(run_clip_job(config, seconds), Message::ClipFinished)
    }

    fn on_clip_finished(&mut self, result: Result<ClipOutcome, String>) -> Task<Message> {
        self.lock.release();
        match result {
            Ok(outcome) => {
                self.last_status = format!(
                    "OK {}s → {} (T_poll={}ms T_trim={}ms)",
                    outcome.seconds,
                    outcome.path.display(),
                    outcome.t_poll_ms,
                    outcome.t_trim_ms
                );
                info!("{}", self.last_status);
                self.show_toast(
                    "Clip gespeichert".into(),
                    format!(
                        "{}s · {} · {}/{} ms",
                        outcome.seconds,
                        file_name(&outcome.path),
                        outcome.t_poll_ms,
                        outcome.t_trim_ms
                    ),
                    ToastKind::Ok,
                )
            }
            Err(err) => {
                self.last_status = format!("Fehler: {err}");
                error!("{err}");
                self.show_toast("Clip fehlgeschlagen".into(), err, ToastKind::Error)
            }
        }
    }

    fn open_status(&mut self) -> Task<Message> {
        if self.status_id.is_some() {
            return Task::none();
        }
        let (id, open) = window::open(status_settings());
        self.status_id = Some(id);
        open.map(Message::StatusOpened)
    }

    fn show_toast(&mut self, title: String, body: String, kind: ToastKind) -> Task<Message> {
        self.toast = Some(ToastState {
            title,
            body,
            kind,
            shown_at: Instant::now(),
        });

        if let Some(id) = self.toast_id {
            // Reuse existing toast window — iced will re-view.
            let _ = id;
            return Task::none();
        }

        let (id, open) = window::open(toast_settings());
        self.toast_id = Some(id);
        open.map(Message::ToastOpened)
    }

    fn close_toast(&mut self) -> Task<Message> {
        self.toast = None;
        if let Some(id) = self.toast_id.take() {
            window::close(id)
        } else {
            Task::none()
        }
    }
}

fn status_settings() -> window::Settings {
    window::Settings {
        size: iced::Size::new(460.0, 420.0),
        resizable: true,
        decorations: true,
        level: window::Level::Normal,
        exit_on_close_request: true,
        ..window::Settings::default()
    }
}

fn toast_settings() -> window::Settings {
    window::Settings {
        size: iced::Size::new(340.0, 96.0),
        position: window::Position::Centered,
        resizable: false,
        decorations: false,
        level: window::Level::AlwaysOnTop,
        exit_on_close_request: true,
        ..window::Settings::default()
    }
}

fn file_name(path: &PathBuf) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

async fn run_clip_job(config: AppConfig, seconds: u64) -> Result<ClipOutcome, String> {
    let endpoint = config.obs_endpoint().map_err(|e| e.to_string())?;
    let session = ObsSession::connect(endpoint)
        .await
        .map_err(|e| e.to_string())?;

    let options = ClipOptions {
        seconds,
        output_dir: config.output_dir(),
        keep_replay: false,
        ffmpeg: FfmpegTools::default(),
        wait: WaitConfig::default(),
    };

    let result: ClipResult = save_and_trim(&session, options)
        .await
        .map_err(|e| e.to_string())?;

    Ok(ClipOutcome {
        path: result.output_path,
        seconds: result.requested_seconds,
        t_poll_ms: result.timings.t_poll.as_millis(),
        t_trim_ms: result.timings.t_trim.as_millis(),
    })
}
