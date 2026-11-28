//! Global settings (`EquipCycler.json`). Every field is optional in the file.
//!
//! The file is not shipped: the plugin writes it on first start with
//! [`Settings::to_jsonc`] (comments included), taking the values of the C++
//! `EquipmentCycleHotkeys.json` when there is one. The C++ keys are a subset
//! of these, so that file also parses as [`Settings`].

use serde::{Deserialize, Serialize};

use crate::{combo::KeyCombo, keys::Key};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
            menu_toggle_keysets: vec![
                KeyCombo::new(&[Key::LShift, Key::Backslash], 1),
                KeyCombo::new(&[Key::RShift, Key::Backslash], 1),
            ],
            notify_equipset_change: true,
            notify_style: NotifyStyle::Subtitle,
            notify_duration_secs: 2.5,
            multi_tap_window_secs: 0.25,
            hold_threshold_secs: 0.5,
            default_preset: "Default".into(),
        }
    }
}

fn json<T: Serialize + ?Sized>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

impl Settings {
    /// Parses JSONC (also the C++ `EquipmentCycleHotkeys.json`). Out-of-range
    /// values are clamped; a malformed file is an error.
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

    /// The settings file with an explanation of every field.
    pub fn to_jsonc(&self) -> String {
        let defaults = Self::default();
        let keysets = if self.menu_toggle_keysets.is_empty() {
            "[]".to_owned()
        } else {
            let rows: Vec<String> = self
                .menu_toggle_keysets
                .iter()
                .map(|k| format!("        {},\n", json(k)))
                .collect();
            format!("[\n{}    ]", rows.concat())
        };
        let d_keysets: Vec<String> =
            defaults.menu_toggle_keysets.iter().map(KeyCombo::display).collect();
        format!(
            r#"{{
    // trace, debug, info (default), warning, error, off
    "log_level": {log_level},

    // Where the hotkey editor is shown.
    // auto (default): inside SKSE Menu Framework when it is installed, otherwise an own window
    // own: always an own window
    // menu_framework: SKSE Menu Framework only
    "ui_backend": {ui_backend},

    // Translation file: Data/SKSE/Plugins/EquipCycler/translations/<language>.json
    // Empty (default): the game's language (sLanguage), e.g. "japanese".
    "language": {language},

    // Pixel size of the editor text. Default: {d_font_size}
    "menu_font_size": {font_size},

    // Font file, e.g. "C:/Windows/Fonts/meiryo.ttc".
    // Empty (default): a Windows font that covers the language (Japanese, Chinese, Korean, ...),
    // or Dear ImGui's built-in Latin font.
    "menu_font_file": {font_file},

    // dark (default), light, classic
    "menu_color_style": {color_style},

    // Keys that open/close the editor (with SKSE Menu Framework: its menu). Default: {d_keysets}
    // A key set is up to 4 keys pressed together: ["LShift", "\\"]
    // Double/triple tap: {{"keys": ["GamepadBack"], "taps": 2}}
    // Key names: LShift, RCtrl, A, 1, F1, Numpad0, LMouse, MWheelUp, DpadUp, GamepadA, GamepadLT, ...
    "menu_toggle_keysets": {keysets},

    // Show what a hotkey equipped. Default: true
    "notify_equipset_change": {notify},
    // subtitle (default), notification, none
    "notify_style": {notify_style},
    // Seconds the subtitle stays. Default: {d_notify_secs}
    "notify_duration_secs": {notify_secs},

    // Max seconds between the taps of a double/triple tap. Default: {d_tap}
    // Single-tap bindings of a key that also has a double-tap binding wait this long before firing.
    "multi_tap_window_secs": {tap},
    // Hold a hotkey this long to go back to its first equipset. Default: {d_hold}
    "hold_threshold_secs": {hold},

    // Preset used until one is picked in the editor. Presets are shared by every save:
    // Data/SKSE/Plugins/EquipCycler/presets/<name>.json
    "default_preset": {default_preset},
}}
"#,
            log_level = json(&self.log_level),
            ui_backend = json(&self.ui_backend),
            language = json(&self.language),
            d_font_size = defaults.menu_font_size,
            font_size = json(&self.menu_font_size),
            font_file = json(&self.menu_font_file),
            color_style = json(&self.menu_color_style),
            d_keysets = d_keysets.join(", "),
            notify = json(&self.notify_equipset_change),
            notify_style = json(&self.notify_style),
            d_notify_secs = defaults.notify_duration_secs,
            notify_secs = json(&self.notify_duration_secs),
            d_tap = defaults.multi_tap_window_secs,
            tap = json(&self.multi_tap_window_secs),
            d_hold = defaults.hold_threshold_secs,
            hold = json(&self.hold_threshold_secs),
            default_preset = json(&self.default_preset),
        )
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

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

    #[test]
    fn template_round_trips() {
        assert_eq!(
            Settings::from_jsonc(&Settings::default().to_jsonc()).unwrap(),
            Settings::default()
        );
        let custom = Settings {
            menu_font_file: "C:\\Windows\\Fonts\\a \"b\".ttc".into(),
            menu_toggle_keysets: vec![
                KeyCombo::new(&[Key::GamepadY, Key::GamepadA], 1),
                KeyCombo::new(&[Key::GamepadBack], 2),
            ],
            notify_style: NotifyStyle::None,
            ui_backend: UiBackend::MenuFramework,
            ..Settings::default()
        };
        assert_eq!(Settings::from_jsonc(&custom.to_jsonc()).unwrap(), custom);
        let empty = Settings { menu_toggle_keysets: Vec::new(), ..Settings::default() };
        assert_eq!(Settings::from_jsonc(&empty.to_jsonc()).unwrap(), empty);
    }

    #[test]
    fn reads_cpp_settings() {
        // The C++ EquipmentCycleHotkeys.json (comments trimmed).
        let src = r#"{
            // trace
            "log_level": "critical",
            "menu_font_size": 13,
            // Path to a font file, for example "C:/Windows/Fonts/arial.ttf" or "C:\\Windows\\Fonts\\arial.ttf".
            "menu_font_file": "C:/Windows/Fonts/BIZ-UDMinchoM.ttc",
            "menu_color_style": "dark",
            // Default: Shift+\
            "menu_toggle_keysets": [
                ["GamepadY", "GamepadA"]
            ],
            "notify_equipset_change": false,
        }"#;
        let s = Settings::from_jsonc(src).unwrap();
        assert_eq!(s.log_level, "critical");
        assert_eq!(s.menu_font_file, "C:/Windows/Fonts/BIZ-UDMinchoM.ttc");
        assert_eq!(s.menu_toggle_keysets, vec![KeyCombo::new(&[Key::GamepadY, Key::GamepadA], 1)]);
        assert!(!s.notify_equipset_change);
        assert_eq!(s.ui_backend, UiBackend::Auto);
    }
}
