//! Bibliothek view (list, search, tags filter, actions).

use easyclipper_core::{ClipRecord, TagRecord, filter_clips};
use iced::{
    Element, Length,
    widget::{button, column, container, row, scrollable, space, text, text_input},
};

use crate::app::{MainTab, Message};

pub struct LibraryProps<'a> {
    pub clips: &'a [ClipRecord],
    pub tags: &'a [TagRecord],
    pub query: &'a str,
    pub tag_filter: Option<&'a str>,
    pub selected: Option<&'a str>,
    pub rename_draft: &'a str,
    pub status: &'a str,
}

pub fn view(props: LibraryProps<'_>) -> Element<'_, Message> {
    let filtered = filter_clips(props.clips, props.query, props.tag_filter);

    let search = text_input("Suchen…", props.query)
        .on_input(Message::SearchChanged)
        .padding(8);

    let mut tag_row = row![
        button(text(if props.tag_filter.is_none() {
            "Alle Tags ✓"
        } else {
            "Alle Tags"
        }))
        .on_press(Message::TagFilter(None)),
    ]
    .spacing(6);

    for tag in props.tags {
        let selected = props.tag_filter == Some(tag.id.as_str());
        let label = if selected {
            format!("{} ✓", tag.name)
        } else {
            tag.name.clone()
        };
        tag_row = tag_row.push(
            button(text(label)).on_press(Message::TagFilter(Some(tag.id.clone()))),
        );
    }

    let mut list = column![].spacing(6).width(Length::Fill);
    if filtered.is_empty() {
        list = list.push(text("Keine Clips — speichere einen Clip oder lege Videos in den Ausgabeordner.").size(14));
    } else {
        for clip in filtered {
            let selected = props.selected == Some(clip.id.as_str());
            let dur = clip
                .duration_seconds
                .map(|d| format!("{d:.1}s"))
                .unwrap_or_else(|| "–".into());
            let missing = if clip.missing { " [fehlt]" } else { "" };
            let tags = if clip.tag_ids.is_empty() {
                String::new()
            } else {
                let names: Vec<&str> = props
                    .tags
                    .iter()
                    .filter(|t| clip.tag_ids.iter().any(|id| id == &t.id))
                    .map(|t| t.name.as_str())
                    .collect();
                if names.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", names.join(", "))
                }
            };
            let label = format!("{}{} · {dur}{tags}", clip.name, missing);
            let btn = if selected {
                button(text(label))
                    .on_press(Message::SelectClip(clip.id.clone()))
                    .style(button::primary)
            } else {
                button(text(label)).on_press(Message::SelectClip(clip.id.clone()))
            };
            list = list.push(btn);
        }
    }

    let actions = if let Some(id) = props.selected {
        column![
            text("Ausgewählt").size(16),
            text_input("Umbenennen…", props.rename_draft)
                .on_input(Message::RenameDraft)
                .on_submit(Message::RenameSelected)
                .padding(8),
            row![
                button(text("Umbenennen")).on_press(Message::RenameSelected),
                button(text("Abspielen")).on_press(Message::PlaySelected),
                button(text("Im Ordner zeigen")).on_press(Message::RevealSelected),
            ]
            .spacing(8),
            row![
                button(text("Zuschneiden")).on_press(Message::OpenCutter),
                button(text("Papierkorb")).on_press(Message::DeleteSelected),
            ]
            .spacing(8),
            text(format!("ID: {id}")).size(12),
            space().height(8),
            text("Tags zuweisen (klicken zum Umschalten):").size(13),
            tag_toggle_row(props.tags, props.selected, props.clips),
        ]
        .spacing(8)
    } else {
        column![text("Wähle einen Clip in der Liste.").size(14)].spacing(8)
    };

    container(
        column![
            row![
                button(text("Bibliothek")).on_press(Message::SwitchTab(MainTab::Library)),
                button(text("Einstellungen")).on_press(Message::SwitchTab(MainTab::Settings)),
                space().width(Length::Fill),
                button(text("Aktualisieren")).on_press(Message::RefreshLibrary),
            ]
            .spacing(8),
            text("Bibliothek").size(22),
            text(props.status).size(13),
            search,
            scrollable(tag_row).height(40),
            row![
                scrollable(list).height(Length::FillPortion(2)).width(Length::FillPortion(3)),
                container(actions)
                    .padding(12)
                    .width(Length::FillPortion(2)),
            ]
            .spacing(12)
            .height(Length::Fill),
        ]
        .spacing(10)
        .padding(16),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn tag_toggle_row<'a>(
    tags: &'a [TagRecord],
    selected_id: Option<&'a str>,
    clips: &'a [ClipRecord],
) -> Element<'a, Message> {
    let Some(sel) = selected_id else {
        return space().into();
    };
    let Some(clip) = clips.iter().find(|c| c.id == sel) else {
        return space().into();
    };
    let mut row_w = row![].spacing(6);
    for tag in tags {
        let on = clip.tag_ids.iter().any(|id| id == &tag.id);
        let label = if on {
            format!("[x] {}", tag.name)
        } else {
            format!("[ ] {}", tag.name)
        };
        row_w = row_w.push(
            button(text(label)).on_press(Message::ToggleClipTag(tag.id.clone())),
        );
    }
    if tags.is_empty() {
        row_w = row_w.push(text("Keine Tags — unter Einstellungen anlegen."));
    }
    row_w.into()
}
