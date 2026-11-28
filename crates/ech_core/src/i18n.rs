//! UI text translations.
//!
//! `translations/<language>.json` is a flat object of `"key": "text"`. Keys
//! become [`Text`] when the file is read (unknown keys are reported, not
//! fatal); missing ones fall back to the built-in English. `{name}`-style
//! placeholders are filled by [`Texts::fmt`].

use std::collections::HashMap;

/// Every key with its English text.
macro_rules! texts {
    ($($variant:ident $key:literal => $english:literal,)*) => {
        /// A UI text. Code names texts with this enum, so typos are compile
        /// errors; translation files use [`Text::key`].
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Text {
            $($variant,)*
        }

        impl Text {
            pub const ALL: &'static [Text] = &[$(Text::$variant,)*];

            /// Key in translation files.
            pub const fn key(self) -> &'static str {
                match self {
                    $(Text::$variant => $key,)*
                }
            }

            /// Built-in English.
            pub const fn english(self) -> &'static str {
                match self {
                    $(Text::$variant => $english,)*
                }
            }

            pub fn from_key(key: &str) -> Option<Text> {
                match key {
                    $($key => Some(Text::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

texts! {
    WindowTitle "window_title" => "Equipment Cycle Hotkeys",
    // Preset menu
    MenuPreset "menu_preset" => "Preset",
    PresetCurrent "preset_current" => "Current preset: {name}",
    PresetSwitch "preset_switch" => "Switch",
    PresetNameHint "preset_name_hint" => "Preset Name",
    PresetNew "preset_new" => "New",
    PresetSaveAs "preset_save_as" => "Save As",
    PresetRename "preset_rename" => "Rename",
    PresetDelete "preset_delete" => "Delete",
    PresetReload "preset_reload" => "Discard Changes",
    PresetOpenFolderHint "preset_open_folder_hint" => "Presets are shared by every save: {dir}",
    ConfirmSwitch "confirm_switch" => "Switch to preset '{name}'? Changes to the current preset are saved.",
    ConfirmNew "confirm_new" => "Create empty preset '{name}' and switch to it?",
    ConfirmSaveAs "confirm_save_as" => "Save the current hotkeys as new preset '{name}' and switch to it?",
    ConfirmOverwrite "confirm_overwrite" => "Preset '{name}' already exists. Overwrite it?",
    ConfirmRename "confirm_rename" => "Rename preset '{old}' to '{name}'?",
    ConfirmDelete "confirm_delete" => "Delete preset '{name}'? This cannot be undone.",
    ConfirmReload "confirm_reload" => "Discard unsaved changes to '{name}'?",
    Yes "yes" => "Yes",
    No "no" => "No",
    // Hotkey list
    NewHotkey "new_hotkey" => "New Hotkey",
    HotkeyNameHint "hotkey_name_hint" => "Hotkey Name",
    // Keysets
    Keysets "keysets" => "Keysets",
    KeysetsNew "keysets_new" => "New",
    Unbound "unbound" => "(Unbound)",
    Taps1 "taps_1" => "Press",
    Taps2 "taps_2" => "Double Tap",
    Taps3 "taps_3" => "Triple Tap",
    Record "record" => "Record",
    RecordHint "record_hint" => "Click, then press the keys (Esc alone: cancel)",
    EditKeys "edit_keys" => "Pick the keys from lists",
    Recording "recording" => "Press the keys... (Esc alone: cancel)",
    HoldHint "hold_hint" => "Hold a hotkey for {secs}s to go back to its first equipset.",
    // Equipsets
    Equipsets "equipsets" => "Equipsets",
    SlotLeft "slot_left" => "Left",
    SlotRight "slot_right" => "Right",
    SlotAmmo "slot_ammo" => "Ammo",
    SlotShout "slot_shout" => "Voice",
    Ignore "ignore" => "(Ignore)",
    Unequip "unequip" => "(Unequip)",
    AddEquipped "add_equipped" => "Add Currently Equipped",
    MissingGear "missing_gear" => "{name} (not found)",
    SearchHint "search_hint" => "Search...",
    NoCandidates "no_candidates" => "(nothing owned for this slot)",
    // Equipset choice categories
    CatWeapon "cat_weapon" => "Weapons",
    CatShield "cat_shield" => "Shields",
    CatTorch "cat_torch" => "Torches",
    CatScroll "cat_scroll" => "Scrolls",
    CatAmmo "cat_ammo" => "Ammo",
    CatAlteration "cat_alteration" => "Alteration",
    CatConjuration "cat_conjuration" => "Conjuration",
    CatDestruction "cat_destruction" => "Destruction",
    CatIllusion "cat_illusion" => "Illusion",
    CatRestoration "cat_restoration" => "Restoration",
    CatSpell "cat_spell" => "Other Spells",
    CatPower "cat_power" => "Powers",
    CatShout "cat_shout" => "Shouts",
    // Tabs
    TabHotkeys "tab_hotkeys" => "Hotkeys",
    TabSettings "tab_settings" => "Settings",
    // Settings tab
    SettingsLanguageSection "settings_language_section" => "Language",
    SettingsLanguage "settings_language" => "Language",
    LanguageAuto "language_auto" => "(game language)",
    SettingsLanguageHint "settings_language_hint" => "Text changes immediately. The font of the own window changes after restarting the game.",
    SettingsNotifySection "settings_notify_section" => "Notification",
    SettingsNotify "settings_notify" => "Show the equipped gear when a hotkey is used",
    SettingsNotifyStyle "settings_notify_style" => "Style",
    NotifyStyleSubtitle "notify_style_subtitle" => "Subtitle",
    NotifyStyleNotification "notify_style_notification" => "Notification (top left)",
    SettingsNotifyDuration "settings_notify_duration" => "Subtitle duration",
    SettingsInputSection "settings_input_section" => "Input",
    SettingsTapWindow "settings_tap_window" => "Double/triple tap window",
    SettingsHold "settings_hold" => "Hold time (back to the first equipset)",
    SettingsFileHint "settings_file_hint" => "Applied immediately and saved to EquipCycler.json.",
    // Errors
    ErrorWrite "error_write" => "FILESYSTEM ERROR: Failed to write '{path}'",
    ErrorRead "error_read" => "FILESYSTEM ERROR: Failed to read '{path}'",
    ErrorRemove "error_remove" => "FILESYSTEM ERROR: Failed to remove '{path}'",
    ErrorInvalidName "error_invalid_name" => "Invalid preset name.",
    ErrorPlayer "error_player" => "INTERNAL ERROR: Failed to get the player.",
    // HUD notification prefixes
    NotifyLeft "notify_left" => "[L]",
    NotifyRight "notify_right" => "[R]",
    NotifyAmmo "notify_ammo" => "[A]",
    NotifyShout "notify_shout" => "[S]",
}

#[derive(Debug, Clone, Default)]
pub struct Texts {
    map: HashMap<Text, String>,
    /// Language name the texts were loaded for (lowercase).
    pub language: String,
    /// Keys of the translation file that are not a [`Text`] (typos, or
    /// texts removed in this version).
    pub unknown_keys: Vec<String>,
}

impl Texts {
    /// English only.
    pub fn english() -> Self {
        Self { language: "english".into(), ..Self::default() }
    }

    /// English texts for a language without a translation file (the language
    /// still picks fonts and glyph ranges).
    pub fn english_for(language: &str) -> Self {
        Self { language: language.to_ascii_lowercase(), ..Self::default() }
    }

    /// Parses a translation file (JSONC). Non-string values are ignored.
    pub fn from_jsonc(language: &str, src: &str) -> Result<Self, serde_json::Error> {
        let raw: HashMap<String, serde_json::Value> = crate::jsonc::from_str(src)?;
        let mut map = HashMap::new();
        let mut unknown_keys = Vec::new();
        for (key, value) in raw {
            match (Text::from_key(&key), value.as_str()) {
                (Some(text), Some(s)) => {
                    map.insert(text, s.to_owned());
                }
                _ => unknown_keys.push(key),
            }
        }
        unknown_keys.sort();
        Ok(Self { map, language: language.to_ascii_lowercase(), unknown_keys })
    }

    /// The translation, or the built-in English.
    pub fn get(&self, text: Text) -> &str {
        self.map.get(&text).map_or(text.english(), String::as_str)
    }

    /// [`Texts::get`] with `{name}` placeholders replaced.
    pub fn fmt(&self, text: Text, args: &[(&str, &str)]) -> String {
        let mut s = self.get(text).to_owned();
        for (name, value) in args {
            s = s.replace(&format!("{{{name}}}"), value);
        }
        s
    }

    /// The English file, as a template for translators.
    pub fn english_template() -> String {
        let map: serde_json::Map<String, serde_json::Value> =
            Text::ALL.iter().map(|t| (t.key().to_owned(), t.english().into())).collect();
        serde_json::to_string_pretty(&map).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_and_formats() {
        let t = Texts::from_jsonc(
            "Japanese",
            r#"{"yes": "はい", "n": 1, "typo_key": "x", // c
        }"#,
        )
        .unwrap();
        assert_eq!(t.language, "japanese");
        assert_eq!(t.get(Text::Yes), "はい");
        assert_eq!(t.get(Text::No), "No");
        assert_eq!(t.unknown_keys, vec!["n".to_owned(), "typo_key".to_owned()]);
        assert_eq!(
            t.fmt(Text::ConfirmDelete, &[("name", "A")]),
            "Delete preset 'A'? This cannot be undone."
        );
    }

    #[test]
    fn keys_round_trip() {
        for &t in Text::ALL {
            assert_eq!(Text::from_key(t.key()), Some(t));
        }
        let template = Texts::from_jsonc("english", &Texts::english_template()).unwrap();
        assert!(template.unknown_keys.is_empty());
    }
}
