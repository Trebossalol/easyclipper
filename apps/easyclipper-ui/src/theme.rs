//! Easy Clip–parity dark teal theme + shared widget styles.

use iced::{
    Background, Border, Color, Shadow, Theme, color,
    theme::Palette,
    widget::{button, container, text_input},
};

/// Background / chrome colors matching Electron Easy Clip dark mode.
pub mod colors {
    use iced::Color;

    pub const BG: Color = Color::from_rgb(
        0x0f as f32 / 255.0,
        0x17 as f32 / 255.0,
        0x2a as f32 / 255.0,
    );
    pub const SIDEBAR: Color = Color::from_rgb(
        0x0b as f32 / 255.0,
        0x12 as f32 / 255.0,
        0x20 as f32 / 255.0,
    );
    pub const CARD: Color = Color::from_rgb(
        0x1e as f32 / 255.0,
        0x29 as f32 / 255.0,
        0x3b as f32 / 255.0,
    );
    pub const CARD_HOVER: Color = Color::from_rgb(
        0x25 as f32 / 255.0,
        0x32 as f32 / 255.0,
        0x48 as f32 / 255.0,
    );
    pub const BORDER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.10);
    pub const MUTED: Color = Color::from_rgb(
        0x94 as f32 / 255.0,
        0xa3 as f32 / 255.0,
        0xb8 as f32 / 255.0,
    );
    pub const TEXT: Color = Color::from_rgb(
        0xf8 as f32 / 255.0,
        0xfa as f32 / 255.0,
        0xfc as f32 / 255.0,
    );
    /// Teal accent (~tailwind teal-600 / Easy Clip primary).
    pub const TEAL: Color = Color::from_rgb(
        0x0d as f32 / 255.0,
        0x94 as f32 / 255.0,
        0x88 as f32 / 255.0,
    );
    pub const TEAL_BRIGHT: Color = Color::from_rgb(
        0x2d as f32 / 255.0,
        0xd4 as f32 / 255.0,
        0xbf as f32 / 255.0,
    );
    pub const TEAL_SOFT: Color = Color::from_rgba(
        0x2d as f32 / 255.0,
        0xd4 as f32 / 255.0,
        0xbf as f32 / 255.0,
        0.16,
    );
    pub const DANGER: Color = Color::from_rgb(
        0xef as f32 / 255.0,
        0x44 as f32 / 255.0,
        0x44 as f32 / 255.0,
    );
    pub const DANGER_SOFT: Color = Color::from_rgba(
        0xef as f32 / 255.0,
        0x44 as f32 / 255.0,
        0x44 as f32 / 255.0,
        0.18,
    );
    pub const AMBER: Color = Color::from_rgb(
        0xf5 as f32 / 255.0,
        0x9e as f32 / 255.0,
        0x0b as f32 / 255.0,
    );
    pub const THUMB_PLACEHOLDER: Color = Color::from_rgb(
        0x15 as f32 / 255.0,
        0x1f as f32 / 255.0,
        0x33 as f32 / 255.0,
    );
}

pub fn app_theme() -> Theme {
    Theme::custom(
        "EasyClip",
        Palette {
            background: colors::BG,
            text: colors::TEXT,
            primary: colors::TEAL,
            success: colors::TEAL_BRIGHT,
            warning: colors::AMBER,
            danger: colors::DANGER,
        },
    )
}

pub fn sidebar_bg(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(colors::SIDEBAR)),
        border: Border {
            color: colors::BORDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        text_color: Some(colors::TEXT),
        ..container::Style::default()
    }
}

pub fn main_bg(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(colors::BG)),
        text_color: Some(colors::TEXT),
        ..container::Style::default()
    }
}

pub fn header_bg(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(
            colors::CARD.r,
            colors::CARD.g,
            colors::CARD.b,
            0.55,
        ))),
        border: Border {
            color: colors::BORDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        text_color: Some(colors::TEXT),
        ..container::Style::default()
    }
}

pub fn card(selected: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(colors::CARD)),
        border: Border {
            color: if selected {
                colors::TEAL_BRIGHT
            } else {
                colors::BORDER
            },
            width: if selected { 2.0 } else { 1.0 },
            radius: 12.0.into(),
        },
        text_color: Some(colors::TEXT),
        shadow: if selected {
            Shadow {
                color: Color::from_rgba(
                    colors::TEAL.r,
                    colors::TEAL.g,
                    colors::TEAL.b,
                    0.28,
                ),
                offset: iced::Vector::new(0.0, 0.0),
                blur_radius: 18.0,
            }
        } else {
            Shadow::default()
        },
        ..container::Style::default()
    }
}

pub fn badge_glass(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.06, 0.09, 0.14, 0.72))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.15),
            width: 1.0,
            radius: 999.0.into(),
        },
        text_color: Some(colors::TEXT),
        ..container::Style::default()
    }
}

pub fn badge_teal(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(
            colors::TEAL.r,
            colors::TEAL.g,
            colors::TEAL.b,
            0.85,
        ))),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 999.0.into(),
        },
        text_color: Some(color!(0x042f2e)),
        ..container::Style::default()
    }
}

pub fn thumb_placeholder(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(colors::THUMB_PLACEHOLDER)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 12.0.into(),
        },
        text_color: Some(colors::MUTED),
        ..container::Style::default()
    }
}

pub fn nav_item(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let (bg, fg) = match (active, status) {
            (true, _) => (colors::TEAL_SOFT, colors::TEAL_BRIGHT),
            (false, button::Status::Hovered | button::Status::Pressed) => {
                (Color::from_rgba(1.0, 1.0, 1.0, 0.06), colors::TEXT)
            }
            (false, _) => (Color::TRANSPARENT, colors::MUTED),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            ..button::Style::default()
        }
    }
}

pub fn filter_chip(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let (bg, border, fg) = if active {
            (
                colors::TEAL_SOFT,
                colors::TEAL,
                colors::TEAL_BRIGHT,
            )
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => (
                    colors::CARD_HOVER,
                    colors::BORDER,
                    colors::TEXT,
                ),
                _ => (Color::TRANSPARENT, colors::BORDER, colors::MUTED),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..button::Style::default()
        }
    }
}

pub fn teal_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => colors::TEAL_BRIGHT,
        button::Status::Disabled => Color::from_rgba(
            colors::TEAL.r,
            colors::TEAL.g,
            colors::TEAL.b,
            0.35,
        ),
        button::Status::Active => colors::TEAL,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: color!(0x042f2e),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..button::Style::default()
    }
}

pub fn outline_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => colors::CARD_HOVER,
        button::Status::Disabled => Color::from_rgba(1.0, 1.0, 1.0, 0.03),
        button::Status::Active => Color::TRANSPARENT,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: colors::TEXT,
        border: Border {
            color: colors::BORDER,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..button::Style::default()
    }
}

pub fn danger_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, fg) = match status {
        button::Status::Hovered | button::Status::Pressed => (colors::DANGER, colors::TEXT),
        button::Status::Disabled => (colors::DANGER_SOFT, colors::MUTED),
        button::Status::Active => (colors::DANGER_SOFT, colors::DANGER),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: Border {
            color: Color::from_rgba(colors::DANGER.r, colors::DANGER.g, colors::DANGER.b, 0.45),
            width: 1.0,
            radius: 8.0.into(),
        },
        ..button::Style::default()
    }
}

pub fn ghost_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => Color::from_rgba(1.0, 1.0, 1.0, 0.06),
        _ => Color::TRANSPARENT,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: colors::MUTED,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..button::Style::default()
    }
}

pub fn obs_pill(connected: bool, replay_off: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let (bg, border, fg) = if connected && !replay_off {
            (
                Color::from_rgba(1.0, 1.0, 1.0, 0.04),
                colors::BORDER,
                colors::TEXT,
            )
        } else if connected && replay_off {
            (
                Color::from_rgba(colors::AMBER.r, colors::AMBER.g, colors::AMBER.b, 0.12),
                Color::from_rgba(colors::AMBER.r, colors::AMBER.g, colors::AMBER.b, 0.45),
                colors::AMBER,
            )
        } else {
            (
                colors::DANGER_SOFT,
                Color::from_rgba(colors::DANGER.r, colors::DANGER.g, colors::DANGER.b, 0.55),
                colors::DANGER,
            )
        };
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => {
                Color::from_rgba(bg.r, bg.g, bg.b, (bg.a + 0.08).min(1.0))
            }
            _ => bg,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border,
                width: 1.0,
                radius: 999.0.into(),
            },
            ..button::Style::default()
        }
    }
}

pub fn field(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => colors::TEAL,
        text_input::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.18),
        text_input::Status::Disabled => colors::BORDER,
        text_input::Status::Active => colors::BORDER,
    };
    text_input::Style {
        background: Background::Color(colors::CARD),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 8.0.into(),
        },
        icon: colors::MUTED,
        placeholder: colors::MUTED,
        value: colors::TEXT,
        selection: colors::TEAL_SOFT,
    }
}

pub fn panel(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(colors::CARD)),
        border: Border {
            color: colors::BORDER,
            width: 1.0,
            radius: 12.0.into(),
        },
        text_color: Some(colors::TEXT),
        ..container::Style::default()
    }
}
