//! App chrome: left sidebar + header with OBS status (Electron Easy Clip parity).

use easyclipper_core::{ClipPreset, ObsLiveStatus};
use iced::{
    Alignment, Background, Border, Color, Element, Length,
    widget::{button, column, container, row, space, text},
};

use crate::{
    app::{MainTab, Message, SettingsSection},
    format_ui::format_preset_label,
    theme::{self, colors},
};

pub struct SidebarProps {
    pub tab: MainTab,
    pub settings_section: SettingsSection,
    pub untitled_count: usize,
}

pub struct HeaderProps<'a> {
    pub tab: MainTab,
    pub settings_section: SettingsSection,
    pub obs: &'a ObsLiveStatus,
    pub presets: &'a [ClipPreset],
    pub clipping: bool,
    pub last_seconds: Option<u64>,
}

pub fn shell<'a>(
    sidebar: SidebarProps,
    header: HeaderProps<'a>,
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    let body = column![header_bar(header), content]
        .spacing(0)
        .width(Length::Fill)
        .height(Length::Fill);

    row![
        sidebar_view(sidebar),
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::main_bg),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn sidebar_view(props: SidebarProps) -> Element<'static, Message> {
    let brand = row![
        container(text("EC").size(14))
            .padding([8, 10])
            .style(|_| container::Style {
                background: Some(Background::Color(colors::TEAL)),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 10.0.into(),
                },
                text_color: Some(iced::color!(0x042f2e)),
                ..container::Style::default()
            }),
        column![
            text("Easy Clip").size(15),
            text("OBS Clipping Software").size(11).color(colors::MUTED),
        ]
        .spacing(2),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let library_label = if props.untitled_count > 0 {
        format!("Bibliothek  {}", props.untitled_count)
    } else {
        "Bibliothek".into()
    };

    let nav = column![
        text("Navigation").size(11).color(colors::MUTED),
        nav_btn(
            &library_label,
            props.tab == MainTab::Library,
            Message::SwitchTab(MainTab::Library),
        ),
        nav_btn("Schneiden", false, Message::OpenCutter),
    ]
    .spacing(6);

    let settings = column![
        text("Einstellungen").size(11).color(colors::MUTED),
        settings_btn("OBS", SettingsSection::Obs, props.tab, props.settings_section),
        settings_btn(
            "Speicher",
            SettingsSection::Storage,
            props.tab,
            props.settings_section,
        ),
        settings_btn(
            "Tags",
            SettingsSection::Tags,
            props.tab,
            props.settings_section,
        ),
        settings_btn(
            "Presets",
            SettingsSection::Presets,
            props.tab,
            props.settings_section,
        ),
        settings_btn(
            "Autostart",
            SettingsSection::Autostart,
            props.tab,
            props.settings_section,
        ),
        settings_btn(
            "Über",
            SettingsSection::About,
            props.tab,
            props.settings_section,
        ),
    ]
    .spacing(6);

    container(
        column![brand, space().height(18), nav, space().height(18), settings]
            .spacing(4)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(220)
    .height(Length::Fill)
    .style(theme::sidebar_bg)
    .into()
}

fn nav_btn(label: impl Into<String>, active: bool, msg: Message) -> Element<'static, Message> {
    button(text(label.into()).size(13))
        .on_press(msg)
        .padding([8, 12])
        .width(Length::Fill)
        .style(theme::nav_item(active))
        .into()
}

fn settings_btn(
    label: impl Into<String>,
    section: SettingsSection,
    tab: MainTab,
    current: SettingsSection,
) -> Element<'static, Message> {
    let active = tab == MainTab::Settings && current == section;
    button(text(label.into()).size(13))
        .on_press(Message::OpenSettingsSection(section))
        .padding([8, 12])
        .width(Length::Fill)
        .style(theme::nav_item(active))
        .into()
}

fn header_bar(props: HeaderProps<'_>) -> Element<'_, Message> {
    let (title, subtitle) = match props.tab {
        MainTab::Library => (
            "Bibliothek",
            "Clips speichern, umbenennen und schneiden",
        ),
        MainTab::Settings => match props.settings_section {
            SettingsSection::Obs => ("OBS", "WebSocket, Szene und Wiederholungspuffer"),
            SettingsSection::Storage => ("Speicher", "Ausgabeordner und Speicherplatz"),
            SettingsSection::Tags => ("Tags", "Clips in der Bibliothek kennzeichnen"),
            SettingsSection::Presets => ("Presets", "Clip-Längen, Hotkeys und Schnellmenü"),
            SettingsSection::Autostart => ("Autostart", "Mit Windows und OBS starten"),
            SettingsSection::About => ("Über", "Version und Projekt"),
        },
    };

    let mut actions = row![].spacing(8).align_y(Alignment::Center);
    if props.obs.connected {
        for preset in props.presets {
            let active = props.last_seconds == Some(preset.seconds);
            let label = format_preset_label(preset.seconds);
            let style = if active {
                theme::teal_button
            } else {
                theme::outline_button
            };
            let mut btn = button(text(label).size(12))
                .padding([6, 10])
                .style(style);
            if !props.clipping {
                btn = btn.on_press(Message::Clip(preset.seconds));
            }
            actions = actions.push(btn);
        }
    }

    let replay_off = props.obs.connected && props.obs.replay_active == Some(false);
    let pill_label = props.obs.label();
    let mut pill = button(text(pill_label).size(12))
        .padding([6, 12])
        .style(theme::obs_pill(props.obs.connected, replay_off));
    if !props.obs.connected {
        pill = pill.on_press(Message::LaunchObs);
    } else {
        pill = pill.on_press(Message::OpenSettingsSection(SettingsSection::Obs));
    }
    actions = actions.push(pill);

    container(
        row![
            column![
                text(title).size(15),
                text(subtitle).size(11).color(colors::MUTED),
            ]
            .spacing(2),
            space().width(Length::Fill),
            actions,
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .padding([10, 16]),
    )
    .width(Length::Fill)
    .style(theme::header_bg)
    .into()
}
