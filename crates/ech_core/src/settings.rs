//! Global settings (`EquipCycler.json`). Every field is optional in the file.

use serde::Deserialize;

use crate::combo::KeyCombo;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NotifyStyle {
    /// Subtitle above the crosshair (C++ behavior).
    #[default]
    Subtitle,
    /// Top-left HUD notification.
    Notification,
    None,
}

/// Where the editor is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UiBackend {
    /// SKSE Menu Framework when installed, otherwise the own window.
    #[default]
    Auto,
    /// Always the plugin's own window.
    Own,
    /// SKSE Menu Framework only.
    MenuFramework,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// trace, debug, info, warning, error, off
    pub log_level: String,

    pub ui_backend: UiBackend,

    /// Translation file to use (`translations/<language>.json`). Empty: the
    /// game's `sLanguage`.
    pub language: String,

    pub menu_font_size: f32,
    /// TTF/TTC file. Empty: ImGui's built-in font, or a Windows font when the
    /// language needs other glyphs.
    pub menu_font_file: String,
    /// dark, light, classic
    pub menu_color_style: String,
    pub menu_toggle_keysets: Vec<KeyCombo>,

    pub notify_equipset_change: bool,
    pub notify_style: NotifyStyle,
    /// Seconds the subtitle stays visible.
    pub notify_duration_secs: f32,

    /// Seconds allowed between the taps of a double/triple tap.
    pub multi_tap_window_secs: f64,
    /// Seconds to hold a hotkey to reset it to its first equipset.
    pub hold_threshold_secs: f64,

    /// Preset used when `state.json` names none.
    pub default_preset: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            log_level: "info".into(),
            ui_backend: UiBackend::Auto,
            language: String::new(),
            menu_font_size: 13.0,
            menu_font_file: String::new(),
            menu_color_style: "dark".into(),
            menu_toggle_keysets: vec![KeyCombo::new(&[42, 43], 1), KeyCombo::new(&[54, 43], 1)],
            notify_equipset_change: true,
            notify_style: NotifyStyle::Subtitle,
            notify_duration_secs: 2.5,
            multi_tap_window_secs: 0.25,
            hold_threshold_secs: 0.5,
            default_preset: "Default".into(),
        }
    }
}

impl Settings {
    /// Parses JSONC; invalid fields make the whole file fall back to defaults
    /// (reported through the error).
    pub fn from_jsonc(src: &str) -> Result<Self, serde_json::Error> {
        let mut s: Self = crate::jsonc::from_str(src)?;
        s.menu_toggle_keysets.retain(|k| !k.is_empty());
        if !s.menu_font_size.is_finite() || s.menu_font_size <= 0.0 {
            s.menu_font_size = 13.0;
        }
        s.multi_tap_window_secs = s.multi_tap_window_secs.clamp(0.05, 2.0);
        s.hold_threshold_secs = s.hold_threshold_secs.clamp(0.1, 10.0);
        if s.default_preset.trim().is_empty() {
            s.default_preset = "Default".into();
        }
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_file() {
        let s = Settings::from_jsonc(
            r#"{
            // comment
            "menu_toggle_keysets": [["F1"], {"keys": ["GamepadBack"], "taps": 2}],
            "notify_style": "notification",
        }"#,
        )
        .unwrap();
        assert_eq!(s.menu_toggle_keysets.len(), 2);
        assert_eq!(s.notify_style, NotifyStyle::Notification);
        assert_eq!(s.menu_font_size, 13.0);
    }
}
