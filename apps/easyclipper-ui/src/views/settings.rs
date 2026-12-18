//! Einstellungen panels (OBS, Speicher, Presets, Tags, Autostart).

use easyclipper_core::{AppConfig, ClipPreset, TagRecord};
use iced::{
    Element, Length,
    widget::{button, checkbox, column, container, row, scrollable, space, text, text_input},
};

use crate::app::{MainTab, Message, SettingsSection};

pub struct SettingsProps<'a> {
    pub draft: &'a AppConfig,
    pub section: SettingsSection,
    pub tags: &'a [TagRecord],
    pub new_tag: &'a str,
    pub status: &'a str,
    pub preset_edits: &'a [PresetEdit],
    pub replay_seconds_text: &'a str,
    pub quick_action_hotkey: &'a str,
    pub update_note: &'a str,
    pub app_version: &'a str,
}

#[derive(Debug, Clone)]
pub struct PresetEdit {
    pub seconds: String,
    pub hotkey: String,
}

impl PresetEdit {
    pub fn from_preset(p: &ClipPreset) -> Self {
        Self {
            seconds: p.seconds.to_string(),
            hotkey: p.hotkey.clone().unwrap_or_default(),
        }
    }
}

pub fn view(props: SettingsProps<'_>) -> Element<'_, Message> {
    let nav = row![
        button(text("Bibliothek")).on_press(Message::SwitchTab(MainTab::Library)),
        button(text("Einstellungen")).on_press(Message::SwitchTab(MainTab::Settings)),
    ]
    .spacing(8);

    let sections = row![
        section_btn("OBS", SettingsSection::Obs, props.section),
        section_btn("Speicher", SettingsSection::Storage, props.section),
        section_btn("Presets", SettingsSection::Presets, props.section),
        section_btn("Tags", SettingsSection::Tags, props.section),
        section_btn("Autostart", SettingsSection::Autostart, props.section),
    ]
    .spacing(6);

    let body: Element<'_, Message> = match props.section {
        SettingsSection::Obs => obs_panel(props.draft, props.replay_seconds_text),
        SettingsSection::Storage => storage_panel(props.draft),
        SettingsSection::Presets => {
            presets_panel(props.preset_edits, props.draft, props.quick_action_hotkey)
        }
        SettingsSection::Tags => tags_panel(props.tags, props.new_tag),
        SettingsSection::Autostart => {
            autostart_panel(props.draft, props.app_version, props.update_note)
        }
    };

    container(
        column![
            nav,
            text("Einstellungen").size(22),
            text(props.status).size(13),
            sections,
            scrollable(body).height(Length::Fill),
            row![
                button(text("Speichern")).on_press(Message::SaveSettings),
                button(text("OBS starten")).on_press(Message::LaunchObs),
                button(text("OBS-Hooks anwenden")).on_press(Message::ApplyObsHooks),
            ]
            .spacing(8),
        ]
        .spacing(10)
        .padding(16),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn section_btn(label: &str, section: SettingsSection, current: SettingsSection) -> Element<'_, Message> {
    let text_label = if section == current {
        format!("{label} ✓")
    } else {
        label.to_string()
    };
    button(text(text_label))
        .on_press(Message::SettingsSection(section))
        .into()
}

fn obs_panel<'a>(draft: &'a AppConfig, replay_seconds_text: &'a str) -> Element<'a, Message> {
    column![
        text("OBS WebSocket").size(16),
        labeled_input("URL", draft.obs_url.as_str(), Message::DraftObsUrl),
        labeled_input("Passwort", draft.obs_password.as_str(), Message::DraftObsPassword),
        labeled_input("Szene", draft.obs_scene.as_str(), Message::DraftObsScene),
        labeled_input(
            "OBS exe (obs64.exe)",
            draft.obs_exe_path.as_str(),
            Message::DraftObsExe,
        ),
        column![
            text("Replay-Max (Sek., leer = unverändert)").size(13),
            text_input("Replay-Max", replay_seconds_text)
                .on_input(Message::DraftObsReplaySeconds)
                .padding(8),
        ]
        .spacing(4),
        text("„OBS-Hooks anwenden“ setzt Szene + RecRBTime über WebSocket.").size(12),
    ]
    .spacing(10)
    .into()
}

fn storage_panel(draft: &AppConfig) -> Element<'_, Message> {
    column![
        text("Speicher").size(16),
        labeled_input(
            "Ausgabeordner",
            &draft.clip_output_dir,
            Message::DraftOutputDir,
        ),
        text("Clips werden unter YYYY/MM abgelegt. Der Ordner wird überwacht.").size(12),
        text("Update-Prüfung und Autostart: siehe Abschnitt „Autostart“.").size(12),
    ]
    .spacing(10)
    .into()
}

fn presets_panel<'a>(
    edits: &'a [PresetEdit],
    draft: &'a AppConfig,
    quick_action_hotkey: &'a str,
) -> Element<'a, Message> {
    let mut col = column![
        text("Clip-Presets / Hotkeys").size(16),
        text("Hotkey-Syntax: Ctrl+Shift+Digit1 (global-hotkey). Leer = keine Hotkey.").size(12),
        labeled_input(
            "Schnellaktion-Overlay-Hotkey",
            quick_action_hotkey,
            Message::DraftQuickActionHotkey,
        ),
        text(format!(
            "Aktuell in config: {}",
            draft
                .quick_action_hotkey
                .as_deref()
                .unwrap_or("(keine)")
        ))
        .size(12),
    ]
    .spacing(8);

    for (i, edit) in edits.iter().enumerate() {
        col = col.push(
            row![
                text(format!("#{}", i + 1)).width(30),
                text_input("Sekunden", &edit.seconds)
                    .on_input(move |v| Message::DraftPresetSeconds(i, v))
                    .padding(6)
                    .width(100),
                text_input("Hotkey", &edit.hotkey)
                    .on_input(move |v| Message::DraftPresetHotkey(i, v))
                    .padding(6)
                    .width(Length::Fill),
            ]
            .spacing(8),
        );
    }

    col.push(
        row![
            button(text("Preset +")).on_press(Message::AddPresetRow),
            button(text("Letztes entfernen")).on_press(Message::RemoveLastPreset),
        ]
        .spacing(8),
    )
    .into()
}

fn tags_panel<'a>(tags: &'a [TagRecord], new_tag: &'a str) -> Element<'a, Message> {
    let mut list = column![].spacing(6);
    for tag in tags {
        list = list.push(
            row![
                text(&tag.name).width(Length::Fill),
                button(text("Löschen")).on_press(Message::DeleteTag(tag.id.clone())),
            ]
            .spacing(8),
        );
    }
    if tags.is_empty() {
        list = list.push(text("Noch keine Tags."));
    }

    column![
        text("Tags").size(16),
        row![
            text_input("Neuer Tag", new_tag)
                .on_input(Message::NewTagDraft)
                .on_submit(Message::CreateTag)
                .padding(8)
                .width(Length::Fill),
            button(text("Anlegen")).on_press(Message::CreateTag),
        ]
        .spacing(8),
        list,
    ]
    .spacing(10)
    .into()
}

fn autostart_panel<'a>(
    draft: &'a AppConfig,
    app_version: &'a str,
    update_note: &'a str,
) -> Element<'a, Message> {
    column![
        text("Autostart & Updates").size(16),
        checkbox(draft.autostart)
            .label("Mit Windows starten (HKCU Run)")
            .on_toggle(Message::DraftAutostart),
        text(
            "Schreibt/löscht den Wert „Easyclipper“ unter \
             HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run (nur Windows)."
        )
        .size(12),
        space().height(8),
        checkbox(draft.check_for_updates)
            .label("Beim Start auf GitHub Releases prüfen")
            .on_toggle(Message::DraftCheckUpdates),
        text(format!("Version {app_version}")).size(13),
        text(update_note).size(12),
        button(text("Jetzt prüfen")).on_press(Message::CheckUpdates),
        space().height(8),
    ]
    .spacing(10)
    .into()
}

fn labeled_input<'a>(
    label: &'a str,
    value: &'a str,
    on_change: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    column![
        text(label).size(13),
        text_input(label, value).on_input(on_change).padding(8),
    ]
    .spacing(4)
    .into()
}
