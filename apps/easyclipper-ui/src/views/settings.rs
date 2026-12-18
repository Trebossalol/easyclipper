//! Einstellungen panels (OBS, Speicher, Presets, Tags, Autostart, Über).

use easyclipper_core::{AppConfig, ClipPreset, TagRecord};
use iced::{
    Alignment, Element, Length,
    widget::{button, checkbox, column, container, row, scrollable, space, text, text_input},
};

use crate::{
    app::{Message, SettingsSection},
    theme::{self, colors},
};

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
    let body: Element<'_, Message> = match props.section {
        SettingsSection::Obs => obs_panel(props.draft, props.replay_seconds_text),
        SettingsSection::Storage => storage_panel(props.draft),
        SettingsSection::Presets => {
            presets_panel(props.preset_edits, props.draft, props.quick_action_hotkey)
        }
        SettingsSection::Tags => tags_panel(props.tags, props.new_tag),
        SettingsSection::Autostart => autostart_panel(props.draft),
        SettingsSection::About => about_panel(props.app_version, props.update_note),
    };

    let actions = match props.section {
        SettingsSection::Obs => row![
            button(text("Speichern").size(13))
                .padding([8, 14])
                .style(theme::teal_button)
                .on_press(Message::SaveSettings),
            button(text("OBS starten").size(13))
                .padding([8, 14])
                .style(theme::outline_button)
                .on_press(Message::LaunchObs),
            button(text("OBS-Hooks anwenden").size(13))
                .padding([8, 14])
                .style(theme::outline_button)
                .on_press(Message::ApplyObsHooks),
        ]
        .spacing(8),
        SettingsSection::About => row![
            button(text("Updates prüfen").size(13))
                .padding([8, 14])
                .style(theme::outline_button)
                .on_press(Message::CheckUpdates),
        ]
        .spacing(8),
        _ => row![
            button(text("Speichern").size(13))
                .padding([8, 14])
                .style(theme::teal_button)
                .on_press(Message::SaveSettings),
        ]
        .spacing(8),
    };

    column![
        text(props.status).size(12).color(colors::MUTED),
        scrollable(
            container(body)
                .padding(20)
                .width(Length::Fill)
                .style(theme::panel)
        )
        .height(Length::Fill),
        actions,
    ]
    .spacing(14)
    .padding(20)
    .width(Length::Fill)
    .height(Length::Fill)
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
            text("Replay-Max (Sek., leer = unverändert)")
                .size(12)
                .color(colors::MUTED),
            text_input("Replay-Max", replay_seconds_text)
                .on_input(Message::DraftObsReplaySeconds)
                .padding(8)
                .style(theme::field),
        ]
        .spacing(4),
        text("„OBS-Hooks anwenden“ setzt Szene + RecRBTime über WebSocket.")
            .size(11)
            .color(colors::MUTED),
    ]
    .spacing(12)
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
        text("Clips werden unter YYYY/MM abgelegt. Der Ordner wird überwacht.")
            .size(11)
            .color(colors::MUTED),
    ]
    .spacing(12)
    .into()
}

fn presets_panel<'a>(
    edits: &'a [PresetEdit],
    draft: &'a AppConfig,
    quick_action_hotkey: &'a str,
) -> Element<'a, Message> {
    let mut col = column![
        text("Clip-Presets / Hotkeys").size(16),
        text("Hotkey-Syntax: Ctrl+Shift+Digit1 (global-hotkey). Leer = keine Hotkey.")
            .size(11)
            .color(colors::MUTED),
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
        .size(11)
        .color(colors::MUTED),
    ]
    .spacing(10);

    for (i, edit) in edits.iter().enumerate() {
        col = col.push(
            row![
                text(format!("#{}", i + 1)).width(30).color(colors::MUTED),
                text_input("Sekunden", &edit.seconds)
                    .on_input(move |v| Message::DraftPresetSeconds(i, v))
                    .padding(6)
                    .width(100)
                    .style(theme::field),
                text_input("Hotkey", &edit.hotkey)
                    .on_input(move |v| Message::DraftPresetHotkey(i, v))
                    .padding(6)
                    .width(Length::Fill)
                    .style(theme::field),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    col.push(
        row![
            button(text("Preset +").size(12))
                .padding([6, 10])
                .style(theme::outline_button)
                .on_press(Message::AddPresetRow),
            button(text("Letztes entfernen").size(12))
                .padding([6, 10])
                .style(theme::ghost_button)
                .on_press(Message::RemoveLastPreset),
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
                button(text("Löschen").size(12))
                    .padding([4, 10])
                    .style(theme::danger_button)
                    .on_press(Message::DeleteTag(tag.id.clone())),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    if tags.is_empty() {
        list = list.push(text("Noch keine Tags.").size(12).color(colors::MUTED));
    }

    column![
        text("Tags").size(16),
        row![
            text_input("Neuer Tag", new_tag)
                .on_input(Message::NewTagDraft)
                .on_submit(Message::CreateTag)
                .padding(8)
                .width(Length::Fill)
                .style(theme::field),
            button(text("Anlegen").size(12))
                .padding([8, 12])
                .style(theme::teal_button)
                .on_press(Message::CreateTag),
        ]
        .spacing(8),
        list,
    ]
    .spacing(12)
    .into()
}

fn autostart_panel(draft: &AppConfig) -> Element<'_, Message> {
    column![
        text("Autostart & Updates").size(16),
        checkbox(draft.autostart)
            .label("Mit Windows starten (HKCU Run)")
            .on_toggle(Message::DraftAutostart),
        text(
            "Schreibt/löscht den Wert „Easyclipper“ unter \
             HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run (nur Windows)."
        )
        .size(11)
        .color(colors::MUTED),
        space().height(8),
        checkbox(draft.check_for_updates)
            .label("Beim Start auf GitHub Releases prüfen")
            .on_toggle(Message::DraftCheckUpdates),
    ]
    .spacing(10)
    .into()
}

fn about_panel<'a>(app_version: &'a str, update_note: &'a str) -> Element<'a, Message> {
    column![
        text("Über Easy Clip").size(16),
        text(format!("Version {app_version}")).size(13),
        text(update_note).size(12).color(colors::MUTED),
        text("Schnelles OBS Replay-Buffer Clipping — Rust + iced.")
            .size(12)
            .color(colors::MUTED),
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
        text(label).size(12).color(colors::MUTED),
        text_input(label, value)
            .on_input(on_change)
            .padding(8)
            .style(theme::field),
    ]
    .spacing(4)
    .into()
}
