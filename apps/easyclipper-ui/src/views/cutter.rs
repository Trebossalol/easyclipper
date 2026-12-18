//! Accurate cutter window: multi-range keep, overwrite/new, downscale, GIF.

use iced::{
    Element, Length,
    widget::{button, checkbox, column, container, row, scrollable, space, text, text_input},
};

use crate::{
    app::{Message, ScaleChoice},
    theme,
};

pub struct CutterProps<'a> {
    pub clip_name: &'a str,
    pub duration: f64,
    pub name: &'a str,
    pub ranges: &'a [(String, String)],
    pub overwrite: bool,
    pub scale: ScaleChoice,
    pub busy: bool,
    pub status: &'a str,
    pub encoder_hint: &'a str,
}

pub fn view(props: CutterProps<'_>) -> Element<'_, Message> {
    let mut ranges_col = column![
        text("Behalte-Bereiche (Start – Ende in Sekunden)").size(14),
    ]
    .spacing(6);

    for (i, (start, end)) in props.ranges.iter().enumerate() {
        ranges_col = ranges_col.push(
            row![
                text(format!("#{}", i + 1)).width(28),
                text_input("Start", start)
                    .on_input(move |v| Message::CutterRangeStart(i, v))
                    .padding(6)
                    .width(100)
                    .style(theme::field),
                text("–"),
                text_input("Ende", end)
                    .on_input(move |v| Message::CutterRangeEnd(i, v))
                    .padding(6)
                    .width(100)
                    .style(theme::field),
                button(text("Entfernen"))
                    .on_press(Message::CutterRemoveRange(i))
                    .style(theme::ghost_button),
            ]
            .spacing(8),
        );
    }

    let scale_row = row![
        scale_btn("Original", ScaleChoice::Original, props.scale),
        scale_btn("1080p", ScaleChoice::P1080, props.scale),
        scale_btn("720p", ScaleChoice::P720, props.scale),
        scale_btn("480p", ScaleChoice::P480, props.scale),
    ]
    .spacing(6);

    let actions = if props.busy {
        row![text("Encodiere… bitte warten.").size(14)].spacing(8)
    } else {
        row![
            button(text("Speichern"))
                .on_press(Message::CutterSave)
                .style(theme::teal_button),
            button(text("GIF exportieren"))
                .on_press(Message::CutterExportGif)
                .style(theme::outline_button),
            button(text("Schließen"))
                .on_press(Message::CloseCutter)
                .style(theme::ghost_button),
            space().width(Length::Fill),
        ]
        .spacing(8)
    };

    container(
        column![
            text("Zuschneiden (Accurate)").size(22),
            text(format!(
                "{} · {:.1}s · Encoder: {}",
                props.clip_name, props.duration, props.encoder_hint
            ))
            .size(13),
            text_input("Name (optional)", props.name)
                .on_input(Message::CutterName)
                .padding(8)
                .style(theme::field),
            checkbox(props.overwrite)
                .label("Datei überschreiben (sonst neue Datei)")
                .on_toggle(Message::CutterOverwrite),
            text("Downscale").size(13),
            scale_row,
            scrollable(ranges_col).height(Length::FillPortion(2)),
            row![
                button(text("Bereich +"))
                    .on_press(Message::CutterAddRange)
                    .style(theme::outline_button),
                text("GIF max. 12 s Gesamtlänge · Fast-Presets bleiben stream-copy.")
                    .size(12),
            ]
            .spacing(10),
            text(props.status).size(13),
            actions,
        ]
        .spacing(10)
        .padding(16),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::main_bg)
    .into()
}

fn scale_btn(label: &str, choice: ScaleChoice, current: ScaleChoice) -> Element<'_, Message> {
    let marked = if choice == current {
        format!("{label} ✓")
    } else {
        label.to_string()
    };
    button(text(marked))
        .on_press(Message::CutterScale(choice))
        .style(if choice == current {
            theme::teal_button
        } else {
            theme::outline_button
        })
        .into()
}
