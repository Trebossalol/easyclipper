//! iced daemon: tray + hotkeys + library/settings + Fast clip.

use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use easyclipper_core::{
    AppConfig, ClipLock, ClipOptions, ClipPreset, ClipRecord, FolderWatcher, ImportOptions,
    LibraryPaths, ObsSession, TagRecord, WaitConfig, WatchEvent, app_data_dir, config_path,
    create_tag, delete_clip, delete_tag_and_detach, import_clip_from_file, launch_obs, list_clips,
    list_tags, open_path, remove_clip_by_file_path, rename_clip, reveal_path, save_and_trim,
    scan_and_import, set_clip_tags,
};
use easyclipper_ffmpeg::FfmpegTools;
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use iced::{
    Background, Color, Element, Length, Subscription, Task, Theme, alignment, time, window,
    widget::{column, container, space, text},
};
use tracing::{error, info, warn};

use crate::{
    hotkeys::HotkeyHub,
    tray::{TrayAction, TrayHub},
    views::{
        library::{self, LibraryProps},
        settings::{self, PresetEdit, SettingsProps},
    },
};

const TOAST_SECS: u64 = 3;

pub fn run() -> iced::Result {
    iced::daemon(Easyclipper::boot, Easyclipper::update, Easyclipper::view)
        .title(Easyclipper::title)
        .theme(Easyclipper::theme)
        .subscription(Easyclipper::subscription)
        .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainTab {
    Library,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    Obs,
    Storage,
    Presets,
    Tags,
    Autostart,
}

struct Easyclipper {
    config: AppConfig,
    draft: AppConfig,
    preset_edits: Vec<PresetEdit>,
    replay_seconds_text: String,
    lock: Arc<ClipLock>,
    hotkeys: Option<HotkeyHub>,
    tray: Option<TrayHub>,
    watcher: Option<FolderWatcher>,
    clips: Vec<ClipRecord>,
    tags: Vec<TagRecord>,
    query: String,
    tag_filter: Option<String>,
    selected: Option<String>,
    rename_draft: String,
    new_tag: String,
    tab: MainTab,
    settings_section: SettingsSection,
    main_id: Option<window::Id>,
    toast_id: Option<window::Id>,
    toast: Option<ToastState>,
    status: String,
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
pub enum Message {
    PollOs,
    Clip(u64),
    ClipFinished(Result<ClipOutcome, String>),
    ImportFinished(Result<Option<ClipRecord>, String>),
    ScanFinished(Result<Vec<ClipRecord>, String>),
    WatchImport(PathBuf),
    ShowLibrary,
    ShowSettings,
    MainOpened(window::Id),
    ToastOpened(window::Id),
    WindowClosed(window::Id),
    DismissToast,
    Quit,
    SwitchTab(MainTab),
    SettingsSection(SettingsSection),
    SearchChanged(String),
    TagFilter(Option<String>),
    SelectClip(String),
    RenameDraft(String),
    RenameSelected,
    PlaySelected,
    RevealSelected,
    DeleteSelected,
    ToggleClipTag(String),
    RefreshLibrary,
    // Settings drafts
    DraftObsUrl(String),
    DraftObsPassword(String),
    DraftObsScene(String),
    DraftObsExe(String),
    DraftObsReplaySeconds(String),
    DraftOutputDir(String),
    DraftCheckUpdates(bool),
    DraftAutostart(bool),
    DraftPresetSeconds(usize, String),
    DraftPresetHotkey(usize, String),
    AddPresetRow,
    RemoveLastPreset,
    NewTagDraft(String),
    CreateTag,
    DeleteTag(String),
    SaveSettings,
    LaunchObs,
    ApplyObsHooks,
    ObsHooksDone(Result<(), String>),
}

#[derive(Debug, Clone)]
pub struct ClipOutcome {
    pub path: PathBuf,
    pub seconds: u64,
    pub t_poll_ms: u128,
    pub t_trim_ms: u128,
    pub duration_seconds: Option<f64>,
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

        let watcher = match FolderWatcher::start(PathBuf::from(&config.clip_output_dir).as_path()) {
            Ok(w) => Some(w),
            Err(err) => {
                warn!(error = %err, "folder watcher unavailable");
                boot_errors.push(format!("watcher: {err}"));
                None
            }
        };

        let paths = LibraryPaths::new(config.output_dir());
        let clips = list_clips(&paths).unwrap_or_default();
        let tags = list_tags().unwrap_or_default();

        let status = if boot_errors.is_empty() {
            format!(
                "{} Clips · AppData {}",
                clips.len(),
                app_data_dir().display()
            )
        } else {
            format!(
                "{} Clips · Warnungen: {}",
                clips.len(),
                boot_errors.join("; ")
            )
        };

        let preset_edits = config
            .clip_presets
            .iter()
            .map(PresetEdit::from_preset)
            .collect();
        let replay_seconds_text = config
            .obs_replay_seconds
            .map(|s| s.to_string())
            .unwrap_or_default();

        let (main_id, open) = window::open(main_settings());
        let paths_for_scan = paths.clone();

        (
            Self {
                draft: config.clone(),
                config,
                preset_edits,
                replay_seconds_text,
                lock: Arc::new(ClipLock::new()),
                hotkeys,
                tray,
                watcher,
                clips,
                tags,
                query: String::new(),
                tag_filter: None,
                selected: None,
                rename_draft: String::new(),
                new_tag: String::new(),
                tab: MainTab::Library,
                settings_section: SettingsSection::Obs,
                main_id: Some(main_id),
                toast_id: None,
                toast: None,
                status,
            },
            Task::batch([
                open.map(Message::MainOpened),
                Task::perform(
                    async move {
                        scan_and_import(&paths_for_scan)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::ScanFinished,
                ),
            ]),
        )
    }

    fn library_paths(&self) -> LibraryPaths {
        LibraryPaths::new(self.config.output_dir())
    }

    fn title(&self, id: window::Id) -> String {
        if Some(id) == self.toast_id {
            "Easyclipper".into()
        } else {
            "Easyclipper".into()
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
            Message::ImportFinished(result) => {
                match result {
                    Ok(Some(clip)) => {
                        self.status = format!("Importiert: {}", clip.name);
                        self.reload_library();
                    }
                    Ok(None) => {}
                    Err(err) => {
                        self.status = format!("Import-Fehler: {err}");
                        warn!("{err}");
                    }
                }
                Task::none()
            }
            Message::ScanFinished(result) => {
                match result {
                    Ok(clips) => {
                        self.clips = clips;
                        self.status = format!("{} Clips geladen", self.clips.len());
                    }
                    Err(err) => {
                        self.status = format!("Scan-Fehler: {err}");
                    }
                }
                Task::none()
            }
            Message::WatchImport(path) => {
                let paths = self.library_paths();
                Task::perform(
                    async move {
                        import_clip_from_file(&paths, &path, ImportOptions::default())
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::ImportFinished,
                )
            }
            Message::ShowLibrary => {
                self.tab = MainTab::Library;
                self.open_main()
            }
            Message::ShowSettings => {
                self.tab = MainTab::Settings;
                self.open_main()
            }
            Message::MainOpened(id) => {
                self.main_id = Some(id);
                Task::none()
            }
            Message::ToastOpened(id) => {
                self.toast_id = Some(id);
                Task::none()
            }
            Message::WindowClosed(id) => {
                if Some(id) == self.main_id {
                    self.main_id = None;
                }
                if Some(id) == self.toast_id {
                    self.toast_id = None;
                    self.toast = None;
                }
                Task::none()
            }
            Message::DismissToast => self.close_toast(),
            Message::Quit => iced::exit(),
            Message::SwitchTab(tab) => {
                self.tab = tab;
                Task::none()
            }
            Message::SettingsSection(section) => {
                self.settings_section = section;
                Task::none()
            }
            Message::SearchChanged(q) => {
                self.query = q;
                Task::none()
            }
            Message::TagFilter(tag) => {
                self.tag_filter = tag;
                Task::none()
            }
            Message::SelectClip(id) => {
                self.selected = Some(id.clone());
                if let Some(clip) = self.clips.iter().find(|c| c.id == id) {
                    self.rename_draft = clip.name.clone();
                }
                Task::none()
            }
            Message::RenameDraft(v) => {
                self.rename_draft = v;
                Task::none()
            }
            Message::RenameSelected => self.rename_selected(),
            Message::PlaySelected => self.play_selected(),
            Message::RevealSelected => self.reveal_selected(),
            Message::DeleteSelected => self.delete_selected(),
            Message::ToggleClipTag(tag_id) => self.toggle_tag(tag_id),
            Message::RefreshLibrary => {
                let paths = self.library_paths();
                Task::perform(
                    async move {
                        scan_and_import(&paths)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::ScanFinished,
                )
            }
            Message::DraftObsUrl(v) => {
                self.draft.obs_url = v;
                Task::none()
            }
            Message::DraftObsPassword(v) => {
                self.draft.obs_password = v;
                Task::none()
            }
            Message::DraftObsScene(v) => {
                self.draft.obs_scene = v;
                Task::none()
            }
            Message::DraftObsExe(v) => {
                self.draft.obs_exe_path = v;
                Task::none()
            }
            Message::DraftObsReplaySeconds(v) => {
                self.replay_seconds_text = v;
                let trimmed = self.replay_seconds_text.trim();
                self.draft.obs_replay_seconds = if trimmed.is_empty() {
                    None
                } else {
                    trimmed.parse().ok()
                };
                Task::none()
            }
            Message::DraftOutputDir(v) => {
                self.draft.clip_output_dir = v;
                Task::none()
            }
            Message::DraftCheckUpdates(v) => {
                self.draft.check_for_updates = v;
                Task::none()
            }
            Message::DraftAutostart(v) => {
                self.draft.autostart = v;
                Task::none()
            }
            Message::DraftPresetSeconds(i, v) => {
                if let Some(p) = self.preset_edits.get_mut(i) {
                    p.seconds = v;
                }
                Task::none()
            }
            Message::DraftPresetHotkey(i, v) => {
                if let Some(p) = self.preset_edits.get_mut(i) {
                    p.hotkey = v;
                }
                Task::none()
            }
            Message::AddPresetRow => {
                if self.preset_edits.len() < 6 {
                    self.preset_edits.push(PresetEdit {
                        seconds: "30".into(),
                        hotkey: String::new(),
                    });
                }
                Task::none()
            }
            Message::RemoveLastPreset => {
                if self.preset_edits.len() > 1 {
                    self.preset_edits.pop();
                }
                Task::none()
            }
            Message::NewTagDraft(v) => {
                self.new_tag = v;
                Task::none()
            }
            Message::CreateTag => {
                match create_tag(&self.new_tag) {
                    Ok(_) => {
                        self.new_tag.clear();
                        self.tags = list_tags().unwrap_or_default();
                        self.status = "Tag angelegt".into();
                    }
                    Err(err) => self.status = err.to_string(),
                }
                Task::none()
            }
            Message::DeleteTag(id) => {
                match delete_tag_and_detach(&id) {
                    Ok(()) => {
                        self.tags = list_tags().unwrap_or_default();
                        self.reload_library();
                        self.status = "Tag gelöscht".into();
                    }
                    Err(err) => self.status = err.to_string(),
                }
                Task::none()
            }
            Message::SaveSettings => self.save_settings(),
            Message::LaunchObs => {
                match launch_obs(&self.draft.obs_exe_path) {
                    Ok(()) => self.status = "OBS gestartet".into(),
                    Err(err) => self.status = err,
                }
                Task::none()
            }
            Message::ApplyObsHooks => {
                let draft = self.draft.clone();
                Task::perform(
                    async move {
                        let endpoint = draft.obs_endpoint().map_err(|e| e.to_string())?;
                        let session = ObsSession::connect(endpoint)
                            .await
                            .map_err(|e| e.to_string())?;
                        session
                            .apply_config_hooks(&draft.obs_scene, draft.obs_replay_seconds)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::ObsHooksDone,
                )
            }
            Message::ObsHooksDone(result) => {
                match result {
                    Ok(()) => self.status = "OBS-Hooks angewendet".into(),
                    Err(err) => self.status = format!("OBS-Hooks fehlgeschlagen: {err}"),
                }
                Task::none()
            }
        }
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        if Some(id) == self.toast_id {
            return self.view_toast();
        }
        match self.tab {
            MainTab::Library => library::view(LibraryProps {
                clips: &self.clips,
                tags: &self.tags,
                query: &self.query,
                tag_filter: self.tag_filter.as_deref(),
                selected: self.selected.as_deref(),
                rename_draft: &self.rename_draft,
                status: &self.status,
            }),
            MainTab::Settings => settings::view(SettingsProps {
                draft: &self.draft,
                section: self.settings_section,
                tags: &self.tags,
                new_tag: &self.new_tag,
                status: &self.status,
                preset_edits: &self.preset_edits,
                replay_seconds_text: &self.replay_seconds_text,
            }),
        }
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
        if let Some(toast) = &self.toast {
            if toast.shown_at.elapsed() >= Duration::from_secs(TOAST_SECS) {
                return Task::done(Message::DismissToast);
            }
        }

        if let Some(tray) = &self.tray {
            if let Some(action) = tray.try_recv_action() {
                return match action {
                    TrayAction::Clip(seconds) => Task::done(Message::Clip(seconds)),
                    TrayAction::ShowLibrary => Task::done(Message::ShowLibrary),
                    TrayAction::ShowSettings => Task::done(Message::ShowSettings),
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

        if let Some(watcher) = &mut self.watcher {
            if let Some(ev) = watcher.try_poll() {
                match ev {
                    WatchEvent::CreatedOrModified(path) => {
                        return Task::done(Message::WatchImport(path));
                    }
                    WatchEvent::Removed(path) => {
                        let paths = self.library_paths();
                        if remove_clip_by_file_path(&paths, &path).is_some() {
                            self.reload_library();
                            self.status = format!("Entfernt: {}", path.display());
                        }
                    }
                }
            }
        }

        Task::none()
    }

    fn reload_library(&mut self) {
        let paths = self.library_paths();
        self.clips = list_clips(&paths).unwrap_or_default();
        self.tags = list_tags().unwrap_or_default();
    }

    fn start_clip(&mut self, seconds: u64) -> Task<Message> {
        if !self.lock.try_acquire() {
            return self.show_toast(
                "Clip läuft bereits".into(),
                "Bitte warten…".into(),
                ToastKind::Info,
            );
        }
        self.status = format!("Clip {seconds}s gestartet…");
        let config = self.config.clone();
        Task::perform(run_clip_job(config, seconds), Message::ClipFinished)
    }

    fn on_clip_finished(&mut self, result: Result<ClipOutcome, String>) -> Task<Message> {
        self.lock.release();
        match result {
            Ok(outcome) => {
                self.status = format!(
                    "OK {}s → {} (T_poll={}ms T_trim={}ms)",
                    outcome.seconds,
                    outcome.path.display(),
                    outcome.t_poll_ms,
                    outcome.t_trim_ms
                );
                info!("{}", self.status);
                let paths = self.library_paths();
                let path = outcome.path.clone();
                let duration = outcome.duration_seconds;
                let toast = self.show_toast(
                    "Clip gespeichert".into(),
                    format!(
                        "{}s · {} · {}/{} ms",
                        outcome.seconds,
                        file_name(&outcome.path),
                        outcome.t_poll_ms,
                        outcome.t_trim_ms
                    ),
                    ToastKind::Ok,
                );
                let import = Task::perform(
                    async move {
                        import_clip_from_file(
                            &paths,
                            &path,
                            ImportOptions {
                                duration_seconds: duration,
                                named_by_user: false,
                                ..ImportOptions::default()
                            },
                        )
                        .await
                        .map_err(|e| e.to_string())
                    },
                    Message::ImportFinished,
                );
                Task::batch([toast, import])
            }
            Err(err) => {
                self.status = format!("Fehler: {err}");
                error!("{err}");
                self.show_toast("Clip fehlgeschlagen".into(), err, ToastKind::Error)
            }
        }
    }

    fn open_main(&mut self) -> Task<Message> {
        if self.main_id.is_some() {
            return Task::none();
        }
        let (id, open) = window::open(main_settings());
        self.main_id = Some(id);
        open.map(Message::MainOpened)
    }

    fn show_toast(&mut self, title: String, body: String, kind: ToastKind) -> Task<Message> {
        self.toast = Some(ToastState {
            title,
            body,
            kind,
            shown_at: Instant::now(),
        });
        if self.toast_id.is_some() {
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

    fn rename_selected(&mut self) -> Task<Message> {
        let Some(id) = self.selected.clone() else {
            return Task::none();
        };
        let paths = self.library_paths();
        match rename_clip(&paths, &id, &self.rename_draft) {
            Ok(clip) => {
                self.status = format!("Umbenannt: {}", clip.name);
                self.reload_library();
            }
            Err(err) => self.status = err.to_string(),
        }
        Task::none()
    }

    fn play_selected(&mut self) -> Task<Message> {
        if let Some(clip) = self.selected_clip() {
            if let Err(err) = open_path(PathBuf::from(&clip.file_path).as_path()) {
                self.status = err;
            }
        }
        Task::none()
    }

    fn reveal_selected(&mut self) -> Task<Message> {
        if let Some(clip) = self.selected_clip() {
            if let Err(err) = reveal_path(PathBuf::from(&clip.file_path).as_path()) {
                self.status = err;
            }
        }
        Task::none()
    }

    fn delete_selected(&mut self) -> Task<Message> {
        let Some(id) = self.selected.clone() else {
            return Task::none();
        };
        let paths = self.library_paths();
        match delete_clip(&paths, &id, true) {
            Ok(()) => {
                self.selected = None;
                self.reload_library();
                self.status = "Clip in den Papierkorb verschoben".into();
            }
            Err(err) => self.status = err.to_string(),
        }
        Task::none()
    }

    fn toggle_tag(&mut self, tag_id: String) -> Task<Message> {
        let Some(id) = self.selected.clone() else {
            return Task::none();
        };
        let Some(clip) = self.clips.iter().find(|c| c.id == id).cloned() else {
            return Task::none();
        };
        let mut tags = clip.tag_ids.clone();
        if let Some(pos) = tags.iter().position(|t| t == &tag_id) {
            tags.remove(pos);
        } else {
            tags.push(tag_id);
        }
        let paths = self.library_paths();
        match set_clip_tags(&paths, &id, &tags) {
            Ok(_) => self.reload_library(),
            Err(err) => self.status = err.to_string(),
        }
        Task::none()
    }

    fn selected_clip(&self) -> Option<&ClipRecord> {
        let id = self.selected.as_deref()?;
        self.clips.iter().find(|c| c.id == id)
    }

    fn save_settings(&mut self) -> Task<Message> {
        let mut presets = Vec::new();
        for edit in &self.preset_edits {
            let Ok(seconds) = edit.seconds.trim().parse::<u64>() else {
                self.status = format!("Ungültige Preset-Sekunden: {}", edit.seconds);
                return Task::none();
            };
            let hotkey = {
                let h = edit.hotkey.trim();
                if h.is_empty() {
                    None
                } else {
                    Some(h.to_string())
                }
            };
            presets.push(ClipPreset { seconds, hotkey });
        }
        self.draft.clip_presets = presets;
        match self.draft.save() {
            Ok(()) => {
                let output_changed =
                    self.config.clip_output_dir != self.draft.clip_output_dir;
                self.config = self.draft.clone();
                self.hotkeys = HotkeyHub::register(&self.config).ok();
                if output_changed {
                    self.watcher =
                        FolderWatcher::start(self.config.output_dir().as_path()).ok();
                }
                // Recreate tray with new presets.
                self.tray = TrayHub::create(&self.config).ok();
                self.status = "Einstellungen gespeichert".into();
            }
            Err(err) => self.status = format!("Speichern fehlgeschlagen: {err}"),
        }
        Task::none()
    }
}

fn main_settings() -> window::Settings {
    window::Settings {
        size: iced::Size::new(960.0, 640.0),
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
    let _ = session
        .apply_config_hooks(&config.obs_scene, config.obs_replay_seconds)
        .await;

    let options = ClipOptions {
        seconds,
        output_dir: config.output_dir(),
        keep_replay: false,
        ffmpeg: FfmpegTools::default(),
        wait: WaitConfig::default(),
    };

    let result = save_and_trim(&session, options)
        .await
        .map_err(|e| e.to_string())?;

    Ok(ClipOutcome {
        path: result.output_path,
        seconds: result.requested_seconds,
        t_poll_ms: result.timings.t_poll.as_millis(),
        t_trim_ms: result.timings.t_trim.as_millis(),
        duration_seconds: Some(result.trimmed_duration_secs),
    })
}
