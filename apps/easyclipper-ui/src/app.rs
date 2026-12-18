//! iced daemon: tray + hotkeys + library/settings + overlay + Accurate cutter.

use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use easyclipper_core::{
    APP_VERSION, AppConfig, ClipLock, ClipOptions, ClipPreset, ClipRecord, DEFAULT_RELEASES_REPO,
    FolderWatcher, ImportOptions, LibraryPaths, ObsLiveStatus, ObsSession, TagRecord,
    UpdateCheckResult, WaitConfig, WatchEvent, app_data_dir, apply_autostart,
    check_github_releases, config_path, create_tag, cut_overwrite, cut_to_new_file, delete_clip,
    delete_tag_and_detach, export_gif_for_clip, import_clip_from_file, launch_obs, list_clips,
    list_tags, migrate_from_easyclip_if_needed, open_path, probe_obs_status,
    refresh_clip_thumbnail, remove_clip_by_file_path, rename_clip, reveal_path, save_and_trim,
    scan_and_import, set_clip_tags,
};
use easyclipper_ffmpeg::{CutRange, FfmpegTools, ScaleTarget, detect_video_encoder};
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use iced::{
    Background, Color, Element, Event, Length, Subscription, Task, Theme, alignment, event,
    keyboard, time, window,
    widget::{column, container, space, text},
};
use tracing::{error, info, warn};

use crate::{
    hotkeys::HotkeyHub,
    theme,
    tray::{TrayAction, TrayHub},
    views::{
        chrome::{self, HeaderProps, SidebarProps},
        cutter::{self, CutterProps},
        library::{self, LibraryProps},
        overlay::{self, OverlayProps},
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
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipFilter {
    All,
    Untitled,
    Last24h,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleChoice {
    Original,
    P1080,
    P720,
    P480,
}

impl ScaleChoice {
    fn to_target(self) -> Option<ScaleTarget> {
        match self {
            Self::Original => None,
            Self::P1080 => Some(ScaleTarget {
                width: 1920,
                height: 1080,
            }),
            Self::P720 => Some(ScaleTarget {
                width: 1280,
                height: 720,
            }),
            Self::P480 => Some(ScaleTarget {
                width: 854,
                height: 480,
            }),
        }
    }
}

struct OverlayUi {
    title: String,
    selected_tag_ids: Vec<String>,
    seconds: u64,
    status: String,
}

struct CutterUi {
    clip_id: String,
    clip_name: String,
    duration: f64,
    name: String,
    ranges: Vec<(String, String)>,
    overwrite: bool,
    scale: ScaleChoice,
    busy: bool,
    status: String,
    encoder_hint: String,
}

struct Easyclipper {
    config: AppConfig,
    draft: AppConfig,
    preset_edits: Vec<PresetEdit>,
    replay_seconds_text: String,
    quick_action_hotkey_text: String,
    lock: Arc<ClipLock>,
    hotkeys: Option<HotkeyHub>,
    tray: Option<TrayHub>,
    watcher: Option<FolderWatcher>,
    clips: Vec<ClipRecord>,
    tags: Vec<TagRecord>,
    query: String,
    tag_filter: Option<String>,
    clip_filter: ClipFilter,
    library_page: usize,
    selected: Option<String>,
    rename_draft: String,
    new_tag: String,
    tab: MainTab,
    settings_section: SettingsSection,
    main_id: Option<window::Id>,
    toast_id: Option<window::Id>,
    overlay_id: Option<window::Id>,
    cutter_id: Option<window::Id>,
    toast: Option<ToastState>,
    overlay: Option<OverlayUi>,
    cutter: Option<CutterUi>,
    status: String,
    update_note: String,
    obs_status: ObsLiveStatus,
    last_obs_poll: Instant,
    clipping: bool,
    last_seconds: Option<u64>,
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
    OverlayOpened(window::Id),
    CutterOpened(window::Id),
    WindowClosed(window::Id),
    DismissToast,
    Quit,
    SwitchTab(MainTab),
    OpenSettingsSection(SettingsSection),
    SearchChanged(String),
    TagFilter(Option<String>),
    ClipFilterChanged(ClipFilter),
    LibraryPage(usize),
    SelectClip(String),
    RenameDraft(String),
    RenameSelected,
    PlayClip(String),
    RevealClip(String),
    DeleteClip(String),
    CutClip(String),
    ToggleClipTag(String),
    RefreshLibrary,
    ObsStatus(ObsLiveStatus),
    PollObs,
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
    DraftQuickActionHotkey(String),
    AddPresetRow,
    RemoveLastPreset,
    NewTagDraft(String),
    CreateTag,
    DeleteTag(String),
    SaveSettings,
    LaunchObs,
    ApplyObsHooks,
    ObsHooksDone(Result<(), String>),
    // Overlay
    OpenOverlay,
    CloseOverlay,
    OverlayTitle(String),
    OverlayPickSeconds(u64),
    OverlayToggleTag(String),
    OverlayClip,
    OverlayClipFinished(Result<ClipOutcome, String>),
    WindowKey(window::Id, OverlayKey),
    // Cutter
    OpenCutter,
    CloseCutter,
    CutterName(String),
    CutterOverwrite(bool),
    CutterScale(ScaleChoice),
    CutterRangeStart(usize, String),
    CutterRangeEnd(usize, String),
    CutterAddRange,
    CutterRemoveRange(usize),
    CutterSave,
    CutterExportGif,
    CutterJobFinished(Result<CutterOutcome, String>),
    CutterGifFinished(Result<PathBuf, String>),
    ThumbRefreshFinished(Result<(), String>),
    EncoderHint(String),
    CheckUpdates,
    UpdateCheckFinished(UpdateCheckResult),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKey {
    Escape,
    Enter,
    Digit(u8),
}

#[derive(Debug, Clone)]
pub struct ClipOutcome {
    pub path: PathBuf,
    pub seconds: u64,
    pub t_poll_ms: u128,
    pub t_trim_ms: u128,
    pub duration_seconds: Option<f64>,
    pub title: Option<String>,
    pub tag_ids: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CutterOutcome {
    pub clip_id: String,
    pub encoder: String,
    pub duration_secs: f64,
    pub overwrite: bool,
}

impl Easyclipper {
    fn boot() -> (Self, Task<Message>) {
        let mut boot_errors = Vec::new();

        match migrate_from_easyclip_if_needed() {
            Ok(report) if report.migrated => {
                info!(files = ?report.copied_files, "EasyClip → EasyClipper migration done");
            }
            Ok(report) => {
                if let Some(reason) = report.skipped_reason {
                    info!(%reason, "migration skipped");
                }
            }
            Err(err) => {
                warn!(error = %err, "migration failed");
                boot_errors.push(format!("migration: {err}"));
            }
        }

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

        if let Err(err) = apply_autostart(config.autostart) {
            warn!(error = %err, "autostart sync failed");
            boot_errors.push(format!("autostart: {err}"));
        }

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
        let quick_action_hotkey_text = config
            .quick_action_hotkey
            .clone()
            .unwrap_or_default();

        let (main_id, open) = window::open(main_settings());
        let paths_for_scan = paths.clone();
        let check_updates = config.check_for_updates;

        let obs_endpoint = config.obs_endpoint().ok();
        let mut boot_tasks = vec![
            open.map(Message::MainOpened),
            Task::perform(
                async move {
                    scan_and_import(&paths_for_scan)
                        .await
                        .map_err(|e| e.to_string())
                },
                Message::ScanFinished,
            ),
            Task::perform(
                async move {
                    match obs_endpoint {
                        Some(endpoint) => probe_obs_status(endpoint).await,
                        None => ObsLiveStatus::disconnected("OBS_URL ungültig"),
                    }
                },
                Message::ObsStatus,
            ),
        ];
        if check_updates {
            boot_tasks.push(Task::perform(
                async { check_github_releases(DEFAULT_RELEASES_REPO).await },
                Message::UpdateCheckFinished,
            ));
        }

        (
            Self {
                draft: config.clone(),
                config,
                preset_edits,
                replay_seconds_text,
                quick_action_hotkey_text,
                lock: Arc::new(ClipLock::new()),
                hotkeys,
                tray,
                watcher,
                clips,
                tags,
                query: String::new(),
                tag_filter: None,
                clip_filter: ClipFilter::All,
                library_page: 0,
                selected: None,
                rename_draft: String::new(),
                new_tag: String::new(),
                tab: MainTab::Library,
                settings_section: SettingsSection::Obs,
                main_id: Some(main_id),
                toast_id: None,
                overlay_id: None,
                cutter_id: None,
                toast: None,
                overlay: None,
                cutter: None,
                status,
                update_note: format!("Version {APP_VERSION}"),
                obs_status: ObsLiveStatus::default(),
                last_obs_poll: Instant::now(),
                clipping: false,
                last_seconds: None,
            },
            Task::batch(boot_tasks),
        )
    }

    fn library_paths(&self) -> LibraryPaths {
        LibraryPaths::new(self.config.output_dir())
    }

    fn title(&self, id: window::Id) -> String {
        if Some(id) == self.toast_id {
            "Easy Clip".into()
        } else if Some(id) == self.overlay_id {
            "Schnellaktion".into()
        } else if Some(id) == self.cutter_id {
            "Zuschneiden".into()
        } else {
            "Easy Clip".into()
        }
    }

    fn theme(&self, _id: window::Id) -> Theme {
        theme::app_theme()
    }

    fn subscription(&self) -> Subscription<Message> {
        let poll = time::every(Duration::from_millis(50)).map(|_| Message::PollOs);
        let obs = time::every(Duration::from_secs(3)).map(|_| Message::PollObs);
        let closed = window::close_events().map(Message::WindowClosed);
        let keys = event::listen_with(|event, status, id| {
            if status == event::Status::Captured {
                return None;
            }
            let key = match event {
                Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => match key.as_ref() {
                    keyboard::Key::Named(keyboard::key::Named::Escape) => OverlayKey::Escape,
                    keyboard::Key::Named(keyboard::key::Named::Enter) => OverlayKey::Enter,
                    keyboard::Key::Character(c) => {
                        let d = c.chars().next()?;
                        if d.is_ascii_digit() {
                            OverlayKey::Digit(d as u8 - b'0')
                        } else {
                            return None;
                        }
                    }
                    _ => return None,
                },
                _ => return None,
            };
            Some(Message::WindowKey(id, key))
        });

        Subscription::batch([poll, obs, closed, keys])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::PollOs => self.poll_os(),
            Message::Clip(seconds) => self.start_clip(seconds, None, Vec::new()),
            Message::ClipFinished(result) => self.on_clip_finished(result, false),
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
            Message::OverlayOpened(id) => {
                self.overlay_id = Some(id);
                Task::none()
            }
            Message::CutterOpened(id) => {
                self.cutter_id = Some(id);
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
                if Some(id) == self.overlay_id {
                    self.overlay_id = None;
                    self.overlay = None;
                }
                if Some(id) == self.cutter_id {
                    self.cutter_id = None;
                    self.cutter = None;
                }
                Task::none()
            }
            Message::DismissToast => self.close_toast(),
            Message::Quit => iced::exit(),
            Message::SwitchTab(tab) => {
                self.tab = tab;
                Task::none()
            }
            Message::OpenSettingsSection(section) => {
                self.tab = MainTab::Settings;
                self.settings_section = section;
                self.open_main()
            }
            Message::SearchChanged(q) => {
                self.query = q;
                self.library_page = 0;
                Task::none()
            }
            Message::TagFilter(tag) => {
                self.tag_filter = tag;
                self.library_page = 0;
                Task::none()
            }
            Message::ClipFilterChanged(filter) => {
                self.clip_filter = filter;
                self.library_page = 0;
                Task::none()
            }
            Message::LibraryPage(page) => {
                self.library_page = page;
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
            Message::PlayClip(id) => {
                if let Some(clip) = self.clips.iter().find(|c| c.id == id) {
                    self.rename_draft = clip.name.clone();
                }
                self.selected = Some(id);
                self.play_selected()
            }
            Message::RevealClip(id) => {
                self.selected = Some(id);
                self.reveal_selected()
            }
            Message::DeleteClip(id) => {
                self.selected = Some(id);
                self.delete_selected()
            }
            Message::CutClip(id) => {
                self.selected = Some(id.clone());
                if let Some(clip) = self.clips.iter().find(|c| c.id == id) {
                    self.rename_draft = clip.name.clone();
                }
                self.open_cutter()
            }
            Message::ToggleClipTag(tag_id) => self.toggle_tag(tag_id),
            Message::ObsStatus(status) => {
                self.obs_status = status;
                self.last_obs_poll = Instant::now();
                Task::none()
            }
            Message::PollObs => self.poll_obs_status(),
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
            Message::DraftQuickActionHotkey(v) => {
                self.quick_action_hotkey_text = v;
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
                    Ok(()) => {
                        self.status = "OBS gestartet".into();
                        return self.poll_obs_status();
                    }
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
            Message::OpenOverlay => self.open_overlay(),
            Message::CloseOverlay => self.close_overlay(),
            Message::OverlayTitle(v) => {
                if let Some(o) = &mut self.overlay {
                    o.title = v;
                }
                Task::none()
            }
            Message::OverlayPickSeconds(s) => {
                if let Some(o) = &mut self.overlay {
                    o.seconds = s;
                }
                Task::none()
            }
            Message::OverlayToggleTag(tag_id) => {
                if let Some(o) = &mut self.overlay {
                    if let Some(pos) = o.selected_tag_ids.iter().position(|t| t == &tag_id) {
                        o.selected_tag_ids.remove(pos);
                    } else {
                        o.selected_tag_ids.push(tag_id);
                    }
                }
                Task::none()
            }
            Message::OverlayClip => self.start_overlay_clip(),
            Message::OverlayClipFinished(result) => self.on_clip_finished(result, true),
            Message::WindowKey(id, key) => {
                if Some(id) == self.overlay_id {
                    match key {
                        OverlayKey::Escape => return self.close_overlay(),
                        OverlayKey::Enter => return self.start_overlay_clip(),
                        OverlayKey::Digit(d) if (1..=9).contains(&d) => {
                            let idx = (d as usize).saturating_sub(1);
                            if let Some(preset) = self.config.clip_presets.get(idx) {
                                if let Some(o) = &mut self.overlay {
                                    o.seconds = preset.seconds;
                                }
                            }
                        }
                        _ => {}
                    }
                } else if Some(id) == self.cutter_id {
                    if matches!(key, OverlayKey::Escape) {
                        return self.close_cutter();
                    }
                }
                Task::none()
            }
            Message::OpenCutter => self.open_cutter(),
            Message::CloseCutter => self.close_cutter(),
            Message::CutterName(v) => {
                if let Some(c) = &mut self.cutter {
                    c.name = v;
                }
                Task::none()
            }
            Message::CutterOverwrite(v) => {
                if let Some(c) = &mut self.cutter {
                    c.overwrite = v;
                }
                Task::none()
            }
            Message::CutterScale(v) => {
                if let Some(c) = &mut self.cutter {
                    c.scale = v;
                }
                Task::none()
            }
            Message::CutterRangeStart(i, v) => {
                if let Some(c) = &mut self.cutter {
                    if let Some(r) = c.ranges.get_mut(i) {
                        r.0 = v;
                    }
                }
                Task::none()
            }
            Message::CutterRangeEnd(i, v) => {
                if let Some(c) = &mut self.cutter {
                    if let Some(r) = c.ranges.get_mut(i) {
                        r.1 = v;
                    }
                }
                Task::none()
            }
            Message::CutterAddRange => {
                if let Some(c) = &mut self.cutter {
                    let start = c
                        .ranges
                        .last()
                        .and_then(|(_, e)| e.parse::<f64>().ok())
                        .unwrap_or(0.0);
                    let end = (start + 5.0).min(c.duration);
                    c.ranges
                        .push((format!("{start:.1}"), format!("{end:.1}")));
                }
                Task::none()
            }
            Message::CutterRemoveRange(i) => {
                if let Some(c) = &mut self.cutter {
                    if c.ranges.len() > 1 && i < c.ranges.len() {
                        c.ranges.remove(i);
                    }
                }
                Task::none()
            }
            Message::CutterSave => self.start_cutter_save(),
            Message::CutterExportGif => self.start_cutter_gif(),
            Message::CutterJobFinished(result) => self.on_cutter_finished(result),
            Message::CutterGifFinished(result) => {
                if let Some(c) = &mut self.cutter {
                    c.busy = false;
                    match result {
                        Ok(path) => {
                            c.status = format!("GIF gespeichert: {}", path.display());
                            self.status = c.status.clone();
                        }
                        Err(err) => {
                            c.status = err.clone();
                            self.status = err;
                        }
                    }
                }
                Task::none()
            }
            Message::ThumbRefreshFinished(result) => {
                if let Err(err) = result {
                    warn!(error = %err, "thumbnail refresh failed");
                }
                self.reload_library();
                Task::none()
            }
            Message::EncoderHint(hint) => {
                if let Some(c) = &mut self.cutter {
                    c.encoder_hint = hint;
                }
                Task::none()
            }
            Message::CheckUpdates => Task::perform(
                async { check_github_releases(DEFAULT_RELEASES_REPO).await },
                Message::UpdateCheckFinished,
            ),
            Message::UpdateCheckFinished(result) => {
                self.update_note = result.note.clone();
                if result.update_available {
                    self.status = result.note.clone();
                    return self.show_toast(
                        "Update verfügbar".into(),
                        result
                            .latest
                            .unwrap_or_else(|| "neue Version".into()),
                        ToastKind::Info,
                    );
                }
                Task::none()
            }
        }
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        if Some(id) == self.toast_id {
            return self.view_toast();
        }
        if Some(id) == self.overlay_id {
            if let Some(o) = &self.overlay {
                return overlay::view(OverlayProps {
                    title: &o.title,
                    presets: &self.config.clip_presets,
                    selected_seconds: o.seconds,
                    tags: &self.tags,
                    selected_tag_ids: &o.selected_tag_ids,
                    status: &o.status,
                });
            }
        }
        if Some(id) == self.cutter_id {
            if let Some(c) = &self.cutter {
                return cutter::view(CutterProps {
                    clip_name: &c.clip_name,
                    duration: c.duration,
                    name: &c.name,
                    ranges: &c.ranges,
                    overwrite: c.overwrite,
                    scale: c.scale,
                    busy: c.busy,
                    status: &c.status,
                    encoder_hint: &c.encoder_hint,
                });
            }
        }
        let untitled = self
            .clips
            .iter()
            .filter(|c| !c.named_by_user && !c.missing)
            .count();
        let content = match self.tab {
            MainTab::Library => library::view(LibraryProps {
                clips: &self.clips,
                tags: &self.tags,
                query: &self.query,
                tag_filter: self.tag_filter.as_deref(),
                clip_filter: self.clip_filter,
                selected: self.selected.as_deref(),
                rename_draft: &self.rename_draft,
                status: &self.status,
                page: self.library_page,
            }),
            MainTab::Settings => settings::view(SettingsProps {
                draft: &self.draft,
                section: self.settings_section,
                tags: &self.tags,
                new_tag: &self.new_tag,
                status: &self.status,
                preset_edits: &self.preset_edits,
                replay_seconds_text: &self.replay_seconds_text,
                quick_action_hotkey: &self.quick_action_hotkey_text,
                update_note: &self.update_note,
                app_version: APP_VERSION,
            }),
        };
        chrome::shell(
            SidebarProps {
                tab: self.tab,
                settings_section: self.settings_section,
                untitled_count: untitled,
            },
            HeaderProps {
                tab: self.tab,
                settings_section: self.settings_section,
                obs: &self.obs_status,
                presets: &self.config.clip_presets,
                clipping: self.clipping,
                last_seconds: self.last_seconds,
            },
            content,
        )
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
                    TrayAction::ShowOverlay => Task::done(Message::OpenOverlay),
                    TrayAction::ShowLibrary => Task::done(Message::ShowLibrary),
                    TrayAction::ShowSettings => Task::done(Message::ShowSettings),
                    TrayAction::Quit => Task::done(Message::Quit),
                };
            }
        }

        if let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.state == HotKeyState::Pressed {
                if let Some(hub) = &self.hotkeys {
                    if hub.is_overlay(event.id) {
                        return Task::done(Message::OpenOverlay);
                    }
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

    fn start_clip(
        &mut self,
        seconds: u64,
        title: Option<String>,
        tag_ids: Vec<String>,
    ) -> Task<Message> {
        if !self.lock.try_acquire() {
            return self.show_toast(
                "Clip läuft bereits".into(),
                "Bitte warten…".into(),
                ToastKind::Info,
            );
        }
        self.clipping = true;
        self.last_seconds = Some(seconds);
        self.status = format!("Clip {seconds}s gestartet…");
        let config = self.config.clone();
        Task::perform(
            run_clip_job(config, seconds, title, tag_ids),
            Message::ClipFinished,
        )
    }

    fn poll_obs_status(&mut self) -> Task<Message> {
        // Avoid stacking probes if a previous one is still in flight longer than expected.
        if self.last_obs_poll.elapsed() < Duration::from_millis(500) {
            return Task::none();
        }
        self.last_obs_poll = Instant::now();
        let endpoint = match self.config.obs_endpoint() {
            Ok(endpoint) => endpoint,
            Err(err) => {
                return Task::done(Message::ObsStatus(ObsLiveStatus::disconnected(
                    err.to_string(),
                )));
            }
        };
        Task::perform(probe_obs_status(endpoint), Message::ObsStatus)
    }

    fn start_overlay_clip(&mut self) -> Task<Message> {
        let Some(o) = &self.overlay else {
            return Task::none();
        };
        let seconds = o.seconds;
        let title = {
            let t = o.title.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        };
        let tags = o.selected_tag_ids.clone();
        if let Some(o) = &mut self.overlay {
            o.status = format!("Speichere {seconds}s…");
        }
        if !self.lock.try_acquire() {
            if let Some(o) = &mut self.overlay {
                o.status = "Clip läuft bereits".into();
            }
            return self.show_toast(
                "Clip läuft bereits".into(),
                "Bitte warten…".into(),
                ToastKind::Info,
            );
        }
        let config = self.config.clone();
        Task::perform(
            run_clip_job(config, seconds, title, tags),
            Message::OverlayClipFinished,
        )
    }

    fn on_clip_finished(
        &mut self,
        result: Result<ClipOutcome, String>,
        from_overlay: bool,
    ) -> Task<Message> {
        self.lock.release();
        self.clipping = false;
        match result {
            Ok(outcome) => {
                self.last_seconds = Some(outcome.seconds);
                self.status = format!(
                    "OK {}s → {} (T_poll={}ms T_trim={}ms)",
                    outcome.seconds,
                    outcome.path.display(),
                    outcome.t_poll_ms,
                    outcome.t_trim_ms
                );
                info!("{}", self.status);
                if from_overlay {
                    if let Some(o) = &mut self.overlay {
                        o.status = "Gespeichert".into();
                    }
                }
                let paths = self.library_paths();
                let path = outcome.path.clone();
                let duration = outcome.duration_seconds;
                let title = outcome.title.clone();
                let tag_ids = outcome.tag_ids.clone();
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
                        let named = title.as_ref().is_some_and(|t| !t.trim().is_empty());
                        let record = import_clip_from_file(
                            &paths,
                            &path,
                            ImportOptions {
                                duration_seconds: duration,
                                named_by_user: named,
                                tag_ids: tag_ids.clone(),
                                ..ImportOptions::default()
                            },
                        )
                        .await
                        .map_err(|e| e.to_string())?;
                        if let (Some(mut rec), Some(t)) = (record.clone(), title) {
                            let t = t.trim();
                            if !t.is_empty() {
                                rec = rename_clip(&paths, &rec.id, t).map_err(|e| e.to_string())?;
                            }
                            if !tag_ids.is_empty() {
                                let _ = set_clip_tags(&paths, &rec.id, &tag_ids);
                            }
                            Ok(Some(rec))
                        } else {
                            Ok(record)
                        }
                    },
                    Message::ImportFinished,
                );
                let close = if from_overlay {
                    self.close_overlay()
                } else {
                    Task::none()
                };
                Task::batch([toast, import, close])
            }
            Err(err) => {
                self.status = format!("Fehler: {err}");
                error!("{err}");
                if from_overlay {
                    if let Some(o) = &mut self.overlay {
                        o.status = err.clone();
                    }
                }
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

    fn open_overlay(&mut self) -> Task<Message> {
        let seconds = self
            .config
            .clip_presets
            .first()
            .map(|p| p.seconds)
            .unwrap_or(30);
        self.overlay = Some(OverlayUi {
            title: String::new(),
            selected_tag_ids: Vec::new(),
            seconds,
            status: "Bereit".into(),
        });
        if self.overlay_id.is_some() {
            return Task::none();
        }
        let (id, open) = window::open(overlay_settings());
        self.overlay_id = Some(id);
        open.map(Message::OverlayOpened)
    }

    fn close_overlay(&mut self) -> Task<Message> {
        self.overlay = None;
        if let Some(id) = self.overlay_id.take() {
            window::close(id)
        } else {
            Task::none()
        }
    }

    fn open_cutter(&mut self) -> Task<Message> {
        let Some(clip) = self.selected_clip().cloned() else {
            self.status = "Bitte zuerst einen Clip auswählen.".into();
            return Task::none();
        };
        let duration = clip.duration_seconds.unwrap_or(0.0).max(0.0);
        let end = if duration > 0.2 {
            duration
        } else {
            5.0
        };
        self.cutter = Some(CutterUi {
            clip_id: clip.id.clone(),
            clip_name: clip.name.clone(),
            duration,
            name: clip.name.clone(),
            ranges: vec![("0.0".into(), format!("{end:.1}"))],
            overwrite: false,
            scale: ScaleChoice::Original,
            busy: false,
            status: "Bereiche festlegen, dann Speichern.".into(),
            encoder_hint: "…".into(),
        });
        let detect = Task::perform(
            async {
                let tools = FfmpegTools::default();
                detect_video_encoder(&tools)
                    .await
                    .map(|e| e.ffmpeg_name().to_string())
                    .unwrap_or_else(|_| "libx264".into())
            },
            Message::EncoderHint,
        );
        if self.cutter_id.is_some() {
            return detect;
        }
        let (id, open) = window::open(cutter_settings());
        self.cutter_id = Some(id);
        Task::batch([open.map(Message::CutterOpened), detect])
    }

    fn close_cutter(&mut self) -> Task<Message> {
        self.cutter = None;
        if let Some(id) = self.cutter_id.take() {
            window::close(id)
        } else {
            Task::none()
        }
    }

    fn parse_cutter_ranges(&self) -> Result<Vec<CutRange>, String> {
        let c = self
            .cutter
            .as_ref()
            .ok_or_else(|| "Cutter nicht geöffnet.".to_string())?;
        let mut ranges = Vec::new();
        for (i, (s, e)) in c.ranges.iter().enumerate() {
            let start: f64 = s
                .trim()
                .parse()
                .map_err(|_| format!("Ungültiger Start in Bereich {}", i + 1))?;
            let end: f64 = e
                .trim()
                .parse()
                .map_err(|_| format!("Ungültiges Ende in Bereich {}", i + 1))?;
            ranges.push(CutRange { start, end });
        }
        Ok(ranges)
    }

    fn start_cutter_save(&mut self) -> Task<Message> {
        let ranges = match self.parse_cutter_ranges() {
            Ok(r) => r,
            Err(err) => {
                if let Some(c) = &mut self.cutter {
                    c.status = err;
                }
                return Task::none();
            }
        };
        let Some(c) = &mut self.cutter else {
            return Task::none();
        };
        if c.busy {
            return Task::none();
        }
        c.busy = true;
        c.status = "Accurate-Encode läuft…".into();
        let clip_id = c.clip_id.clone();
        let overwrite = c.overwrite;
        let scale = c.scale.to_target();
        let name = {
            let n = c.name.trim();
            if n.is_empty() {
                None
            } else {
                Some(n.to_string())
            }
        };
        let paths = self.library_paths();
        Task::perform(
            async move {
                let result = if overwrite {
                    cut_overwrite(&paths, &clip_id, &ranges, scale, name.as_deref()).await
                } else {
                    cut_to_new_file(&paths, &clip_id, &ranges, scale, name.as_deref()).await
                }
                .map_err(|e| e.to_string())?;
                Ok(CutterOutcome {
                    clip_id: result.clip.id,
                    encoder: result.encoder.ffmpeg_name().to_string(),
                    duration_secs: result.duration_secs,
                    overwrite,
                })
            },
            Message::CutterJobFinished,
        )
    }

    fn start_cutter_gif(&mut self) -> Task<Message> {
        let ranges = match self.parse_cutter_ranges() {
            Ok(r) => r,
            Err(err) => {
                if let Some(c) = &mut self.cutter {
                    c.status = err;
                }
                return Task::none();
            }
        };
        let Some(c) = &mut self.cutter else {
            return Task::none();
        };
        if c.busy {
            return Task::none();
        }
        c.busy = true;
        c.status = "GIF wird erstellt…".into();
        let clip_id = c.clip_id.clone();
        let paths = self.library_paths();
        Task::perform(
            async move {
                export_gif_for_clip(&paths, &clip_id, &ranges)
                    .await
                    .map_err(|e| e.to_string())
            },
            Message::CutterGifFinished,
        )
    }

    fn on_cutter_finished(&mut self, result: Result<CutterOutcome, String>) -> Task<Message> {
        match result {
            Ok(outcome) => {
                if let Some(c) = &mut self.cutter {
                    c.busy = false;
                    c.status = format!(
                        "Fertig · {:.1}s · {} · {}",
                        outcome.duration_secs,
                        outcome.encoder,
                        if outcome.overwrite {
                            "überschrieben"
                        } else {
                            "neue Datei"
                        }
                    );
                    c.encoder_hint = outcome.encoder.clone();
                }
                self.reload_library();
                self.status = format!(
                    "Schnitt OK ({}) {:.1}s",
                    outcome.encoder, outcome.duration_secs
                );
                let toast = self.show_toast(
                    "Schnitt gespeichert".into(),
                    format!("{} · {:.1}s", outcome.encoder, outcome.duration_secs),
                    ToastKind::Ok,
                );
                let paths = self.library_paths();
                let clip_id = outcome.clip_id;
                let thumb = Task::perform(
                    async move {
                        refresh_clip_thumbnail(&paths, &clip_id)
                            .await
                            .map(|_| ())
                            .map_err(|e| e.to_string())
                    },
                    Message::ThumbRefreshFinished,
                );
                Task::batch([toast, thumb])
            }
            Err(err) => {
                if let Some(c) = &mut self.cutter {
                    c.busy = false;
                    c.status = err.clone();
                }
                self.status = err.clone();
                self.show_toast("Schnitt fehlgeschlagen".into(), err, ToastKind::Error)
            }
        }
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
        let qa = self.quick_action_hotkey_text.trim();
        self.draft.quick_action_hotkey = if qa.is_empty() {
            None
        } else {
            Some(qa.to_string())
        };
        match self.draft.save() {
            Ok(()) => {
                let output_changed = self.config.clip_output_dir != self.draft.clip_output_dir;
                let updates_on = self.draft.check_for_updates;
                self.config = self.draft.clone();
                self.hotkeys = HotkeyHub::register(&self.config).ok();
                if output_changed {
                    self.watcher = FolderWatcher::start(self.config.output_dir().as_path()).ok();
                }
                self.tray = TrayHub::create(&self.config).ok();
                match apply_autostart(self.config.autostart) {
                    Ok(()) => {
                        self.status = "Einstellungen gespeichert".into();
                    }
                    Err(err) => {
                        self.status = format!("Gespeichert, Autostart-Fehler: {err}");
                    }
                }
                if updates_on {
                    return Task::perform(
                        async { check_github_releases(DEFAULT_RELEASES_REPO).await },
                        Message::UpdateCheckFinished,
                    );
                }
            }
            Err(err) => self.status = format!("Speichern fehlgeschlagen: {err}"),
        }
        Task::none()
    }
}

fn main_settings() -> window::Settings {
    window::Settings {
        size: iced::Size::new(1280.0, 800.0),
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

fn overlay_settings() -> window::Settings {
    window::Settings {
        size: iced::Size::new(420.0, 360.0),
        position: window::Position::Centered,
        resizable: false,
        decorations: false,
        level: window::Level::AlwaysOnTop,
        exit_on_close_request: true,
        ..window::Settings::default()
    }
}

fn cutter_settings() -> window::Settings {
    window::Settings {
        size: iced::Size::new(720.0, 520.0),
        resizable: true,
        decorations: true,
        level: window::Level::Normal,
        exit_on_close_request: true,
        ..window::Settings::default()
    }
}

fn file_name(path: &PathBuf) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

async fn run_clip_job(
    config: AppConfig,
    seconds: u64,
    title: Option<String>,
    tag_ids: Vec<String>,
) -> Result<ClipOutcome, String> {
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
        title,
        tag_ids,
    })
}
