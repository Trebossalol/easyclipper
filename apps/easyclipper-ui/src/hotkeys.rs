//! OS global hotkey registration via `global-hotkey`.

use std::collections::HashMap;

use easyclipper_core::AppConfig;
use global_hotkey::{
    GlobalHotKeyManager,
    hotkey::HotKey,
};
use tracing::{info, warn};

/// Keeps the hotkey manager alive and maps registered ids → actions.
pub struct HotkeyHub {
    /// Must stay alive for the process lifetime.
    _manager: GlobalHotKeyManager,
    /// `HotKey::id()` → preset seconds.
    pub by_id: HashMap<u32, u64>,
    /// Quick-action overlay hotkey id.
    pub overlay_id: Option<u32>,
}

impl HotkeyHub {
    pub fn register(config: &AppConfig) -> Result<Self, String> {
        let manager = GlobalHotKeyManager::new()
            .map_err(|err| format!("global hotkey manager failed: {err}"))?;

        let mut by_id = HashMap::new();
        for preset in &config.clip_presets {
            let Some(raw) = preset.hotkey.as_deref() else {
                continue;
            };
            let hotkey: HotKey = raw.parse().map_err(|err| {
                format!("invalid hotkey `{raw}` for {}s preset: {err}", preset.seconds)
            })?;
            manager.register(hotkey).map_err(|err| {
                format!("failed to register hotkey `{raw}`: {err}")
            })?;
            info!(seconds = preset.seconds, hotkey = raw, "registered global hotkey");
            by_id.insert(hotkey.id(), preset.seconds);
        }

        let mut overlay_id = None;
        if let Some(raw) = config.quick_action_hotkey.as_deref() {
            let hotkey: HotKey = raw
                .parse()
                .map_err(|err| format!("invalid quick-action hotkey `{raw}`: {err}"))?;
            manager
                .register(hotkey)
                .map_err(|err| format!("failed to register quick-action hotkey `{raw}`: {err}"))?;
            info!(hotkey = raw, "registered quick-action overlay hotkey");
            overlay_id = Some(hotkey.id());
        }

        if by_id.is_empty() && overlay_id.is_none() {
            warn!("no clip hotkeys registered — set CLIP_PRESETS[].hotkey / QUICK_ACTION_HOTKEY");
        }

        Ok(Self {
            _manager: manager,
            by_id,
            overlay_id,
        })
    }

    pub fn seconds_for(&self, hotkey_id: u32) -> Option<u64> {
        self.by_id.get(&hotkey_id).copied()
    }

    pub fn is_overlay(&self, hotkey_id: u32) -> bool {
        self.overlay_id == Some(hotkey_id)
    }
}
