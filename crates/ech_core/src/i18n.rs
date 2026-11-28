//! UI text translations.
//!
//! `translations/<language>.json` is a flat object of `"key": "text"`; missing
//! keys fall back to the built-in English in [`DEFAULTS`]. `{name}`-style
//! placeholders are filled by [`Texts::fmt`].

use std::collections::HashMap;

/// Every key with its English text.
pub const DEFAULTS: &[(&str, &str)] = &[
    ("window_title", "Equipment Cycle Hotkeys"),
    // Preset menu
    ("menu_preset", "Preset"),
    ("preset_current", "Current preset: {name}"),
    ("preset_switch", "Switch"),
    ("preset_name_hint", "Preset Name"),
    ("preset_new", "New"),
    ("preset_save_as", "Save As"),
    ("preset_rename", "Rename"),
    ("preset_delete", "Delete"),
    ("preset_reload", "Discard Changes"),
    ("preset_open_folder_hint", "Presets are shared by every save: {dir}"),
    ("confirm_switch", "Switch to preset '{name}'? Changes to the current preset are saved."),
    ("confirm_new", "Create empty preset '{name}' and switch to it?"),
    ("confirm_save_as", "Save the current hotkeys as new preset '{name}' and switch to it?"),
    ("confirm_overwrite", "Preset '{name}' already exists. Overwrite it?"),
    ("confirm_rename", "Rename preset '{old}' to '{name}'?"),
    ("confirm_delete", "Delete preset '{name}'? This cannot be undone."),
    ("confirm_reload", "Discard unsaved changes to '{name}'?"),
    ("yes", "Yes"),
    ("no", "No"),
    // Hotkey list
    ("new_hotkey", "New Hotkey"),
    ("hotkey_name_hint", "Hotkey Name"),
    // Keysets
    ("keysets", "Keysets"),
    ("keysets_new", "New"),
    ("unbound", "(Unbound)"),
    ("taps_1", "Press"),
    ("taps_2", "Double Tap"),
    ("taps_3", "Triple Tap"),
    ("record", "Record"),
    ("record_hint", "Click, then press the keys (Esc alone: cancel)"),
    ("edit_keys", "Pick the keys from lists"),
    ("recording", "Press the keys... (Esc alone: cancel)"),
    ("hold_hint", "Hold a hotkey for {secs}s to go back to its first equipset."),
    // Equipsets
    ("equipsets", "Equipsets"),
    ("slot_left", "Left"),
    ("slot_right", "Right"),
    ("slot_ammo", "Ammo"),
    ("slot_shout", "Voice"),
    ("ignore", "(Ignore)"),
    ("unequip", "(Unequip)"),
    ("add_equipped", "Add Currently Equipped"),
    ("missing_gear", "{name} (not found)"),
    ("search_hint", "Search..."),
    ("no_candidates", "(nothing owned for this slot)"),
    // Tabs
    ("tab_hotkeys", "Hotkeys"),
    ("tab_settings", "Settings"),
    // Settings tab
    ("settings_language_section", "Language"),
    ("settings_language", "Language"),
    ("language_auto", "(game language)"),
    ("settings_language_hint", "Text changes immediately. The font of the own window changes after restarting the game."),
    ("settings_notify_section", "Notification"),
    ("settings_notify", "Show the equipped gear when a hotkey is used"),
    ("settings_notify_style", "Style"),
    ("notify_style_subtitle", "Subtitle"),
    ("notify_style_notification", "Notification (top left)"),
    ("settings_notify_duration", "Subtitle duration"),
    ("settings_input_section", "Input"),
    ("settings_tap_window", "Double/triple tap window"),
    ("settings_hold", "Hold time (back to the first equipset)"),
    ("settings_file_hint", "Applied immediately and saved to EquipCycler.json."),
    // Errors
    ("error_write", "FILESYSTEM ERROR: Failed to write '{path}'"),
    ("error_read", "FILESYSTEM ERROR: Failed to read '{path}'"),
    ("error_remove", "FILESYSTEM ERROR: Failed to remove '{path}'"),
    ("error_invalid_name", "Invalid preset name."),
    ("error_player", "INTERNAL ERROR: Failed to get the player."),
    // HUD notification prefixes
    ("notify_left", "[L]"),
    ("notify_right", "[R]"),
    ("notify_ammo", "[A]"),
    ("notify_shout", "[S]"),
];

#[derive(Debug, Clone, Default)]
pub struct Texts {
    map: HashMap<String, String>,
    /// Language name the texts were loaded for (lowercase).
    pub language: String,
}

impl Texts {
    /// English only.
    pub fn english() -> Self {
        Self { map: HashMap::new(), language: "english".into() }
    }

    /// English texts for a language without a translation file (the language
    /// still picks fonts and glyph ranges).
    pub fn english_for(language: &str) -> Self {
        Self { map: HashMap::new(), language: language.to_ascii_lowercase() }
    }

    /// Parses a translation file (JSONC). Non-string values are ignored.
    pub fn from_jsonc(language: &str, src: &str) -> Result<Self, serde_json::Error> {
        let value: serde_json::Value = crate::jsonc::from_str(src)?;
        let map = value
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned())))
            .collect();
        Ok(Self { map, language: language.to_ascii_lowercase() })
    }

    /// Text for `key`: translation, English default, or the key itself.
    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        if let Some(s) = self.map.get(key) {
            return s;
        }
        DEFAULTS.iter().find(|(k, _)| *k == key).map_or(key, |(_, v)| v)
    }

    /// [`Texts::get`] with `{name}` placeholders replaced.
    pub fn fmt(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut s = self.get(key).to_owned();
        for (name, value) in args {
            s = s.replace(&format!("{{{name}}}"), value);
        }
        s
    }

    /// The English file, as a template for translators.
    pub fn english_template() -> String {
        let map: serde_json::Map<String, serde_json::Value> =
            DEFAULTS.iter().map(|(k, v)| ((*k).to_owned(), (*v).into())).collect();
        serde_json::to_string_pretty(&map).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_and_formats() {
        let t = Texts::from_jsonc("Japanese", r#"{"yes": "はい", "n": 1, // c
        }"#)
        .unwrap();
        assert_eq!(t.language, "japanese");
        assert_eq!(t.get("yes"), "はい");
        assert_eq!(t.get("no"), "No");
        assert_eq!(t.get("unknown_key"), "unknown_key");
        assert_eq!(t.fmt("confirm_delete", &[("name", "A")]), "Delete preset 'A'? This cannot be undone.");
    }

    #[test]
    fn keys_are_unique() {
        let mut keys: Vec<_> = DEFAULTS.iter().map(|(k, _)| k).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), DEFAULTS.len());
    }
}
