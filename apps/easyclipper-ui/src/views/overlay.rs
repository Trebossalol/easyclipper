//! Quick-action overlay: title, tags, length pick (German-first).

use easyclipper_core::{ClipPreset, TagRecord};
use iced::{
    Background, Color, Element, Length,
    widget::{button, column, container, row, space, text, text_input},
};

use crate::{app::Message, theme};

pub struct OverlayProps<'a> {
    pub title: &'a str,
    pub presets: &'a [ClipPreset],
    pub selected_seconds: u64,
    pub tags: &'a [TagRecord],
    pub selected_tag_ids: &'a [String],
    pub status: &'a str,
}

pub fn view(props: OverlayProps<'_>) -> Element<'_, Message> {
    let mut preset_row = row![].spacing(6);
    for preset in props.presets {
        let selected = preset.seconds == props.selected_seconds;
        let label = format_length(preset.seconds);
        let btn = button(text(if selected {
            format!("{label} ✓")
        } else {
            label
        }))
        .on_press(Message::OverlayPickSeconds(preset.seconds))
        .style(if selected {
            theme::teal_button
        } else {
            theme::outline_button
        });
        preset_row = preset_row.push(btn);
    }

    let mut tag_row = row![].spacing(6);
    if props.tags.is_empty() {
        tag_row = tag_row.push(text("Keine Tags").size(12));
    } else {
        for tag in props.tags {
            let on = props.selected_tag_ids.iter().any(|id| id == &tag.id);
            let label = if on {
                format!("[x] {}", tag.name)
            } else {
                format!("[ ] {}", tag.name)
            };
            tag_row = tag_row.push(
                button(text(label)).on_press(Message::OverlayToggleTag(tag.id.clone())),
            );
        }
    }

    container(
        column![
            text("Schnellaktion").size(20),
            text("Titel · Tags · Länge — Enter speichert, Esc schließt").size(12),
            text_input("Titel (optional)", props.title)
                .on_input(Message::OverlayTitle)
                .on_submit(Message::OverlayClip)
                .padding(8),
            text("Länge").size(13),
            preset_row,
            text("Tags").size(13),
            tag_row,
            text(props.status).size(12),
            row![
                button(text("Clip speichern"))
                    .on_press(Message::OverlayClip)
                    .style(theme::teal_button),
                button(text("Schließen"))
                    .on_press(Message::CloseOverlay)
                    .style(theme::outline_button),
                space().width(Length::Fill),
            ]
            .spacing(8),
        ]
        .spacing(10)
        .padding(16),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(theme::colors::BG)),
        border: iced::Border {
            color: theme::colors::TEAL,
            width: 2.0,
            radius: 10.0.into(),
        },
        text_color: Some(Color::WHITE),
        ..container::Style::default()
    })
    .into()
}

fn format_length(seconds: u64) -> String {
    if seconds >= 60 && seconds % 60 == 0 {
        format!("{} Min.", seconds / 60)
    } else {
        format!("{seconds}s")
    }
}
