//! Bibliothek — thumbnail grid with filters (Electron Easy Clip parity).

use easyclipper_core::{ClipRecord, TagRecord};
use iced::{
    Alignment, ContentFit, Element, Length,
    widget::{
        button, column, container, image, mouse_area, row, scrollable, space, stack, text,
        text_input,
    },
};

use crate::{
    app::{ClipFilter, Message},
    format_ui::{format_bytes, format_date, format_duration, format_resolution},
    theme::{self, colors},
};

const PAGE_SIZE: usize = 12;

pub struct LibraryProps<'a> {
    pub clips: &'a [ClipRecord],
    pub tags: &'a [TagRecord],
    pub query: &'a str,
    pub tag_filter: Option<&'a str>,
    pub clip_filter: ClipFilter,
    pub selected: Option<&'a str>,
    pub rename_draft: &'a str,
    pub status: &'a str,
    pub page: usize,
}

pub fn view(props: LibraryProps<'_>) -> Element<'_, Message> {
    let filtered = filter_library(
        props.clips,
        props.query,
        props.tag_filter,
        props.clip_filter,
        props.tags,
    );
    let page_count = filtered.len().div_ceil(PAGE_SIZE).max(1);
    let page = props.page.min(page_count.saturating_sub(1));
    let start = page * PAGE_SIZE;
    let page_clips = filtered
        .get(start..filtered.len().min(start + PAGE_SIZE))
        .unwrap_or(&[]);

    let toolbar = library_toolbar(&props, filtered.len());

    let grid_body: Element<'_, Message> = if page_clips.is_empty() {
        empty_state(props.clips.is_empty(), props.query, props.clip_filter).into()
    } else {
        scrollable(clip_rows(
            page_clips,
            props.tags,
            props.selected,
            props.rename_draft,
        ))
        .height(Length::Fill)
        .into()
    };

    let mut footer = row![
        text(props.status).size(11).color(colors::MUTED),
        space().width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if page_count > 1 {
        footer = footer.push(
            text(format!(
                "{}–{} von {}",
                start + 1,
                start + page_clips.len(),
                filtered.len()
            ))
            .size(11)
            .color(colors::MUTED),
        );
        let mut prev = button(text("Zurück").size(12))
            .padding([4, 10])
            .style(theme::outline_button);
        if page > 0 {
            prev = prev.on_press(Message::LibraryPage(page - 1));
        }
        let mut next = button(text("Weiter").size(12))
            .padding([4, 10])
            .style(theme::outline_button);
        if page + 1 < page_count {
            next = next.on_press(Message::LibraryPage(page + 1));
        }
        footer = footer.push(prev).push(next);
    }

    column![toolbar, grid_body, footer]
        .spacing(14)
        .padding(20)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn library_toolbar<'a>(props: &LibraryProps<'a>, visible: usize) -> Element<'a, Message> {
    let count_label = if props.query.trim().is_empty()
        && props.tag_filter.is_none()
        && props.clip_filter == ClipFilter::All
    {
        format!("{} in der Bibliothek", props.clips.len())
    } else {
        format!("{visible} von {} Clips", props.clips.len())
    };

    let filters = row![
        filter_btn("Alle", ClipFilter::All, props.clip_filter),
        filter_btn("Unbenannt", ClipFilter::Untitled, props.clip_filter),
        filter_btn("24 Std.", ClipFilter::Last24h, props.clip_filter),
    ]
    .spacing(0);

    let mut tag_row = row![
        button(
            text(if props.tag_filter.is_none() {
                "Tags"
            } else {
                "Tags ✓"
            })
            .size(12)
        )
        .padding([6, 10])
        .style(theme::filter_chip(props.tag_filter.is_some()))
        .on_press(Message::TagFilter(None)),
    ]
    .spacing(6);

    for tag in props.tags.iter().take(8) {
        let selected = props.tag_filter == Some(tag.id.as_str());
        tag_row = tag_row.push(
            button(text(&tag.name).size(12))
                .padding([6, 10])
                .style(theme::filter_chip(selected))
                .on_press(Message::TagFilter(Some(tag.id.clone()))),
        );
    }

    let search = text_input("Clips suchen…", props.query)
        .on_input(Message::SearchChanged)
        .padding(8)
        .width(260)
        .style(theme::field);

    row![
        column![
            text("Aktuelle Clips").size(14),
            text(count_label).size(11).color(colors::MUTED),
        ]
        .spacing(2)
        .width(160),
        filters,
        space().width(8),
        tag_row,
        space().width(Length::Fill),
        search,
        button(text("Aktualisieren").size(12))
            .padding([6, 10])
            .style(theme::ghost_button)
            .on_press(Message::RefreshLibrary),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn filter_btn(label: &str, filter: ClipFilter, current: ClipFilter) -> Element<'_, Message> {
    button(text(label).size(12))
        .padding([6, 12])
        .style(theme::filter_chip(filter == current))
        .on_press(Message::ClipFilterChanged(filter))
        .into()
}

fn empty_state<'a>(
    no_clips: bool,
    query: &str,
    filter: ClipFilter,
) -> container::Container<'a, Message> {
    let (title, body) = if no_clips {
        (
            "Noch keine Clips",
            "Speichere einen Replay aus OBS oder drücke eine Clip-Schaltfläche.",
        )
    } else if !query.trim().is_empty() {
        (
            "Keine Treffer",
            "Kein Clip-Titel stimmt mit der Suche überein.",
        )
    } else {
        match filter {
            ClipFilter::Untitled => (
                "Keine unbenannten Clips",
                "Jeder Clip in der Bibliothek hat einen Titel.",
            ),
            ClipFilter::Last24h => (
                "Keine Clips der letzten 24 Stunden",
                "Es gibt keine Clips aus den letzten 24 Stunden.",
            ),
            ClipFilter::All => (
                "Keine Clips mit diesen Filtern",
                "Filter zurücksetzen, um alle Clips zu sehen.",
            ),
        }
    };
    container(
        column![
            text(title).size(16),
            text(body).size(12).color(colors::MUTED),
        ]
        .spacing(8)
        .align_x(Alignment::Center),
    )
    .padding(48)
    .center_x(Length::Fill)
    .style(theme::panel)
}

fn clip_rows<'a>(
    clips: &[&'a ClipRecord],
    tags: &'a [TagRecord],
    selected: Option<&'a str>,
    rename_draft: &'a str,
) -> Element<'a, Message> {
    let mut cols = column![].spacing(14).width(Length::Fill);
    let mut current = row![].spacing(14).width(Length::Fill);
    for (i, clip) in clips.iter().enumerate() {
        let is_selected = selected == Some(clip.id.as_str());
        let draft = if is_selected {
            rename_draft
        } else {
            clip.name.as_str()
        };
        current = current.push(
            clip_card(clip, tags, is_selected, draft).width(Length::FillPortion(1)),
        );
        if (i + 1) % 2 == 0 {
            cols = cols.push(current);
            current = row![].spacing(14).width(Length::Fill);
        }
    }
    if clips.len() % 2 == 1 {
        current = current.push(space().width(Length::FillPortion(1)));
        cols = cols.push(current);
    }
    cols.into()
}

fn clip_card<'a>(
    clip: &'a ClipRecord,
    tags: &'a [TagRecord],
    selected: bool,
    rename_draft: &'a str,
) -> container::Container<'a, Message> {
    let resolution = format_resolution(clip.width, clip.height);
    let duration = format_duration(clip.duration_seconds);
    let size = format_bytes(clip.file_size_bytes);
    let date = format_date(&clip.created_at);

    let thumb: Element<'a, Message> =
        if let Some(path) = clip
            .thumbnail_path
            .as_ref()
            .filter(|p| !clip.missing && std::path::Path::new(p).is_file())
        {
            image(image::Handle::from_path(path))
                .width(Length::Fill)
                .height(168)
                .content_fit(ContentFit::Cover)
                .into()
        } else {
            container(
                text(if clip.missing {
                    "Datei fehlt"
                } else {
                    "Vorschau wird geladen…"
                })
                .size(12)
                .color(colors::MUTED),
            )
            .width(Length::Fill)
            .height(168)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(theme::thumb_placeholder)
            .into()
        };

    let mut top = row![].spacing(6).width(Length::Fill);
    if !resolution.is_empty() {
        top = top.push(badge(resolution.clone(), false));
    }
    top = top.push(space().width(Length::Fill));
    if !clip.named_by_user && !clip.missing {
        top = top.push(badge("Unbenannt".into(), true));
    }

    let mut bottom = row![].spacing(6).width(Length::Fill);
    if !date.is_empty() {
        bottom = bottom.push(badge(date, false));
    }
    bottom = bottom.push(space().width(Length::Fill));
    if !duration.is_empty() {
        bottom = bottom.push(badge(duration, false));
    }
    if !size.is_empty() {
        bottom = bottom.push(badge(size, false));
    }
    if clip.missing {
        bottom = bottom.push(badge("Fehlt".into(), false));
    }

    let overlays = column![top, space().height(Length::Fill), bottom]
        .spacing(6)
        .padding(8)
        .width(Length::Fill)
        .height(168);

    let thumb_stack = mouse_area(stack![thumb, overlays].width(Length::Fill).height(168))
        .on_press(Message::SelectClip(clip.id.clone()));

    let name_field: Element<'a, Message> = if selected {
        text_input("Titel", rename_draft)
            .on_input(Message::RenameDraft)
            .on_submit(Message::RenameSelected)
            .padding(8)
            .style(theme::field)
            .into()
    } else {
        mouse_area(
            container(text(&clip.name).size(13))
                .padding(8)
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(iced::Background::Color(colors::CARD)),
                    border: iced::Border {
                        color: colors::BORDER,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    text_color: Some(colors::TEXT),
                    ..container::Style::default()
                }),
        )
        .on_press(Message::SelectClip(clip.id.clone()))
        .into()
    };

    let mut tag_names = Vec::new();
    for tag in tags {
        if clip.tag_ids.iter().any(|id| id == &tag.id) {
            tag_names.push(tag.name.as_str());
        }
    }
    let tags_line: Element<'a, Message> = if tag_names.is_empty() {
        space().height(0).into()
    } else {
        text(tag_names.join(" · "))
            .size(11)
            .color(colors::MUTED)
            .into()
    };

    let actions = row![
        button(text("Öffnen").size(11))
            .padding([4, 8])
            .style(theme::ghost_button)
            .on_press(Message::PlayClip(clip.id.clone())),
        button(text("Schneiden").size(11))
            .padding([4, 8])
            .style(theme::ghost_button)
            .on_press(Message::CutClip(clip.id.clone())),
        button(text("Ordner").size(11))
            .padding([4, 8])
            .style(theme::ghost_button)
            .on_press(Message::RevealClip(clip.id.clone())),
        space().width(Length::Fill),
        button(text("Löschen").size(11))
            .padding([4, 8])
            .style(theme::danger_button)
            .on_press(Message::DeleteClip(clip.id.clone())),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    let mut tag_toggles = row![].spacing(4);
    if selected {
        for tag in tags {
            let on = clip.tag_ids.iter().any(|id| id == &tag.id);
            tag_toggles = tag_toggles.push(
                button(text(&tag.name).size(11))
                    .padding([3, 8])
                    .style(theme::filter_chip(on))
                    .on_press(Message::ToggleClipTag(tag.id.clone())),
            );
        }
    }

    container(
        column![
            thumb_stack,
            mouse_area(
                column![name_field, tags_line, tag_toggles, actions]
                    .spacing(8)
                    .padding(10)
            )
            .on_press(Message::SelectClip(clip.id.clone())),
        ]
        .spacing(0),
    )
    .style(theme::card(selected))
}

fn badge<'a>(label: String, teal: bool) -> Element<'a, Message> {
    container(text(label).size(10))
        .padding([3, 8])
        .style(if teal {
            theme::badge_teal
        } else {
            theme::badge_glass
        })
        .into()
}

fn filter_library<'a>(
    clips: &'a [ClipRecord],
    query: &str,
    tag_id: Option<&str>,
    filter: ClipFilter,
    tags: &[TagRecord],
) -> Vec<&'a ClipRecord> {
    let q = query.trim().to_lowercase();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    clips
        .iter()
        .filter(|c| {
            match filter {
                ClipFilter::All => {}
                ClipFilter::Untitled => {
                    if c.named_by_user || c.missing {
                        return false;
                    }
                }
                ClipFilter::Last24h => {
                    if !is_last_24h(&c.created_at, now) {
                        return false;
                    }
                }
            }
            if let Some(tag) = tag_id {
                if !c.tag_ids.iter().any(|t| t == tag) {
                    return false;
                }
            }
            if q.is_empty() {
                return true;
            }
            if c.name.to_lowercase().contains(&q) || c.file_path.to_lowercase().contains(&q) {
                return true;
            }
            tags.iter().any(|tag| {
                c.tag_ids.iter().any(|id| id == &tag.id) && tag.name.to_lowercase().contains(&q)
            })
        })
        .collect()
}

fn is_last_24h(iso: &str, now_secs: u64) -> bool {
    if iso.len() < 10 {
        return false;
    }
    let today = utc_ymd(now_secs);
    let yesterday = utc_ymd(now_secs.saturating_sub(86_400));
    let date = &iso[..10];
    date == today
        || date == yesterday
        || parse_iso_approx_secs(iso).is_some_and(|t| now_secs.saturating_sub(t) <= 86_400)
}

fn utc_ymd(secs: u64) -> String {
    let z = (secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

fn parse_iso_approx_secs(iso: &str) -> Option<u64> {
    if iso.len() < 16 {
        return None;
    }
    let y: i64 = iso.get(0..4)?.parse().ok()?;
    let m: u64 = iso.get(5..7)?.parse().ok()?;
    let d: u64 = iso.get(8..10)?.parse().ok()?;
    let hh: u64 = iso.get(11..13)?.parse().ok()?;
    let mm: u64 = iso.get(14..16)?.parse().ok()?;
    let ss: u64 = iso.get(17..19).and_then(|s| s.parse().ok()).unwrap_or(0);
    let days = days_from_civil(y, m, d)?;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

fn days_from_civil(y: i64, m: u64, d: u64) -> Option<u64> {
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let z = era * 146_097 + doe as i64 - 719_468;
    if z < 0 {
        None
    } else {
        Some(z as u64)
    }
}
