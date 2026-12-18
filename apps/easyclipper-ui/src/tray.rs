//! System tray icon + menu (Windows native / Linux StatusNotifier via ksni).

use easyclipper_core::AppConfig;
use tray_icon::{
    TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
use tracing::{info, warn};

/// Menu actions we care about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Clip(u64),
    ShowOverlay,
    ShowLibrary,
    ShowSettings,
    Quit,
}

/// Holds the tray icon (must stay alive) and maps menu ids → actions.
pub struct TrayHub {
    _icon: TrayIcon,
    actions: Vec<(tray_icon::menu::MenuId, TrayAction)>,
}

impl TrayHub {
    pub fn create(config: &AppConfig) -> Result<Self, String> {
        let menu = Menu::new();
        let mut actions = Vec::new();

        for preset in &config.clip_presets {
            let label = format_preset_label(preset.seconds);
            let item = MenuItem::new(&label, true, None);
            actions.push((item.id().clone(), TrayAction::Clip(preset.seconds)));
            menu.append(&item)
                .map_err(|err| format!("tray menu append failed: {err}"))?;
        }

        menu.append(&PredefinedMenuItem::separator())
            .map_err(|err| format!("tray menu separator failed: {err}"))?;

        let overlay = MenuItem::new("Schnellaktion", true, None);
        actions.push((overlay.id().clone(), TrayAction::ShowOverlay));
        menu.append(&overlay)
            .map_err(|err| format!("tray menu append failed: {err}"))?;

        let lib = MenuItem::new("Bibliothek", true, None);
        actions.push((lib.id().clone(), TrayAction::ShowLibrary));
        menu.append(&lib)
            .map_err(|err| format!("tray menu append failed: {err}"))?;

        let settings = MenuItem::new("Einstellungen", true, None);
        actions.push((settings.id().clone(), TrayAction::ShowSettings));
        menu.append(&settings)
            .map_err(|err| format!("tray menu append failed: {err}"))?;

        let quit = MenuItem::new("Beenden", true, None);
        actions.push((quit.id().clone(), TrayAction::Quit));
        menu.append(&quit)
            .map_err(|err| format!("tray menu append failed: {err}"))?;

        let icon = make_icon()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Easyclipper")
            .with_icon(icon)
            .build()
            .map_err(|err| format!("tray icon failed: {err}"))?;

        info!("system tray icon ready");
        Ok(Self {
            _icon: tray,
            actions,
        })
    }

    pub fn action_for(&self, id: &tray_icon::menu::MenuId) -> Option<TrayAction> {
        self.actions
            .iter()
            .find(|(menu_id, _)| menu_id == id)
            .map(|(_, action)| *action)
    }

    /// Non-blocking poll of tray menu clicks.
    pub fn try_recv_action(&self) -> Option<TrayAction> {
        match MenuEvent::receiver().try_recv() {
            Ok(event) => self.action_for(event.id()),
            Err(_) => None,
        }
    }
}

fn format_preset_label(seconds: u64) -> String {
    if seconds >= 60 && seconds % 60 == 0 {
        let minutes = seconds / 60;
        format!("Clip {minutes} Min.")
    } else {
        format!("Clip {seconds} Sek.")
    }
}

fn make_icon() -> Result<tray_icon::Icon, String> {
    const SIZE: u32 = 32;
    let mut rgba = vec![0_u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let i = ((y * SIZE + x) * 4) as usize;
            let cx = x as i32 - 16;
            let cy = y as i32 - 16;
            let inside = cx * cx + cy * cy <= 14 * 14;
            if inside {
                rgba[i] = 0x1a;
                rgba[i + 1] = 0xc9;
                rgba[i + 2] = 0xa0;
                rgba[i + 3] = 0xff;
            } else {
                rgba[i + 3] = 0x00;
            }
        }
    }
    tray_icon::Icon::from_rgba(rgba, SIZE, SIZE).map_err(|err| {
        warn!(error = %err, "tray icon rgba failed");
        err.to_string()
    })
}
