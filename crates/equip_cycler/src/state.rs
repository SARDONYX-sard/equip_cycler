//! Global plugin state: settings, the active preset and its hotkeys, the
//! gesture detector and the editor.

use std::{
    sync::{LazyLock, Mutex, MutexGuard},
    time::Instant,
};

use ech_core::{
    detector::{ComboDetector, Gesture},
    hotkeys::Hotkeys,
    i18n::Texts,
    keys::Key,
    presets::{AppState, PresetStore},
    settings::{NotifyStyle, Settings},
};
use ech_imgui::Editor;
use libskyrim::{skse_debug, skse_error, skse_message, skse_warning};

use crate::{gear, notify, paths};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ToggleEditor,
    Hotkey(usize),
}

/// Input collected by the input hook for ImGui, drained by the renderer.
#[derive(Debug, Default)]
pub struct UiInput {
    pub keys: Vec<(Key, bool)>,
    pub chars: Vec<char>,
    pub mouse_delta: [f32; 2],
    /// The editor was just opened: reset ImGui's input state.
    pub reset: bool,
}

/// Where the editor lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    /// Own ImGui window; the input hook feeds it and hides input from the game.
    Own,
    /// A SKSE Menu Framework section; the framework owns input and rendering.
    MenuFramework,
}

pub struct State {
    pub settings: Settings,
    pub editor_mode: EditorMode,
    pub texts: Texts,
    pub store: PresetStore,
    /// Active preset (shared by every save, see `state.json`).
    pub preset: String,
    pub hotkeys: Hotkeys,
    pub detector: ComboDetector<Action>,
    pub editor: Option<Editor>,
    pub ui_input: UiInput,
    pub clear_notification_at: Option<Instant>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| {
    Mutex::new(State {
        settings: Settings::default(),
        editor_mode: EditorMode::Own,
        texts: Texts::english(),
        store: PresetStore::new(paths::PRESET_DIR),
        preset: Settings::default().default_preset,
        hotkeys: Hotkeys::default(),
        detector: ComboDetector::default(),
        editor: None,
        ui_input: UiInput::default(),
        clear_notification_at: None,
    })
});

pub fn lock() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

static EPOCH: LazyLock<Instant> = LazyLock::new(Instant::now);

/// Seconds since the plugin started.
pub fn now() -> f64 {
    EPOCH.elapsed().as_secs_f64()
}

impl State {
    pub fn rebuild_detector(&mut self) {
        let d = &mut self.detector;
        d.clear_bindings();
        d.tap_window = self.settings.multi_tap_window_secs;
        d.hold_threshold = self.settings.hold_threshold_secs;
        for combo in &self.settings.menu_toggle_keysets {
            d.bind(*combo, Action::ToggleEditor);
        }
        for (i, hk) in self.hotkeys.entries().iter().enumerate() {
            for combo in &hk.keysets {
                d.bind(*combo, Action::Hotkey(i));
            }
        }
    }

    /// Switches to `preset`, loading it from disk.
    pub fn load_preset(&mut self, preset: &str) {
        let name = self.store.find(preset).unwrap_or_else(|| preset.to_owned());
        match self.store.load(&name) {
            Ok(hotkeys) => {
                self.hotkeys = hotkeys;
                skse_message!("preset '{name}' loaded ({} hotkeys)", self.hotkeys.entries().len());
            }
            Err(e) => {
                skse_error!("cannot load preset '{name}': {e}");
                self.hotkeys = Hotkeys::default();
            }
        }
        self.preset = name;
        self.rebuild_detector();
    }

    /// Creates the editor for the active preset (no-op when it exists).
    pub fn ensure_editor(&mut self) {
        if self.editor.is_some() {
            return;
        }
        self.editor = Some(Editor::new(
            self.store.clone(),
            self.preset.clone(),
            &self.hotkeys,
            self.settings.clone(),
        ));
        self.ui_input = UiInput { reset: true, ..UiInput::default() };
        self.detector.reset_keys();
        skse_debug!("editor opened");
    }

    pub fn open_editor(&mut self) {
        if self.editor_mode == EditorMode::Own && !crate::render::is_initialized() {
            return;
        }
        self.ensure_editor();
    }

    /// The own window is open (input goes to it).
    pub fn own_editor_open(&self) -> bool {
        self.editor_mode == EditorMode::Own && self.editor.is_some()
    }

    /// Closes the editor, saving its preset and applying it.
    pub fn close_editor(&mut self) {
        let Some(editor) = self.editor.take() else {
            return;
        };
        let finished = editor.finish(&self.texts);
        if let Some(err) = finished.error {
            skse_error!("{err}");
        }
        if finished.preset != self.preset {
            save_app_state(&AppState { active_preset: finished.preset.clone() });
        }
        if finished.preset != self.preset || finished.hotkeys != self.hotkeys {
            // This also resets the selection state, like the C++ version.
            self.preset = finished.preset;
            self.hotkeys = finished.hotkeys;
            skse_message!("hotkeys of preset '{}' modified", self.preset);
        }
        self.rebuild_detector();
        self.detector.reset_keys();
        skse_debug!("editor closed");
    }

    /// Applies settings edited in the editor and saves `EquipCycler.json`.
    pub fn apply_editor_settings(&mut self) {
        let Some(settings) = self.editor.as_mut().and_then(Editor::take_changed_settings) else {
            return;
        };
        let language_changed = settings.language != self.settings.language;
        self.settings = settings;
        if language_changed {
            self.texts = load_texts(&resolve_language(&self.settings));
        }
        self.rebuild_detector();
        if !self.settings.notify_equipset_change && self.clear_notification_at.take().is_some() {
            notify::hide_subtitle();
        }
        match std::fs::write(paths::SETTINGS_PATH, self.settings.to_jsonc()) {
            Ok(()) => skse_debug!("'{}' saved", paths::SETTINGS_PATH),
            Err(e) => skse_error!("cannot save '{}': {e}", paths::SETTINGS_PATH),
        }
    }

    pub fn toggle_editor(&mut self) {
        #[cfg(feature = "menu-framework")]
        if self.editor_mode == EditorMode::MenuFramework {
            crate::smf::toggle_menu();
            return;
        }
        if self.editor.is_some() {
            self.close_editor();
        } else {
            self.open_editor();
        }
    }

    /// Runs a hotkey gesture: picks the equipset, equips it, notifies.
    pub fn run_hotkey(&mut self, index: usize, gesture: Gesture) {
        if !crate::input::accepting_input() {
            return;
        }
        let Some(equipset) = self.hotkeys.activate(index, gesture).cloned() else {
            return;
        };
        let equipped = gear::apply(&equipset);
        let hk = &self.hotkeys.entries()[index];
        skse_debug!(
            "hotkey {} ({}) {gesture:?}: equipset {}",
            index + 1,
            hk.name,
            hk.equipsets.selected_index() + 1
        );
        if !self.settings.notify_equipset_change || self.settings.notify_style == NotifyStyle::None
        {
            return;
        }
        let text = notify::equipset_text(&equipped, &self.texts);
        if text.is_empty() {
            return;
        }
        if notify::show(&text, self.settings.notify_style)
            && self.settings.notify_style == NotifyStyle::Subtitle
        {
            self.clear_notification_at = Some(
                Instant::now()
                    + std::time::Duration::from_secs_f32(
                        self.settings.notify_duration_secs.max(0.1),
                    ),
            );
        }
    }

    pub fn poll_notification(&mut self) {
        if self.clear_notification_at.is_some_and(|t| Instant::now() >= t) {
            self.clear_notification_at = None;
            notify::hide_subtitle();
        }
    }
}

/// Reads `state.json`.
pub fn load_app_state() -> Option<AppState> {
    let src = std::fs::read_to_string(paths::APP_STATE_PATH).ok()?;
    AppState::from_json(&src)
        .inspect_err(|e| skse_warning!("'{}' cannot be parsed: {e}", paths::APP_STATE_PATH))
        .ok()
}

pub fn save_app_state(app: &AppState) {
    if let Some(dir) = std::path::Path::new(paths::APP_STATE_PATH).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(paths::APP_STATE_PATH, app.to_json()) {
        skse_error!("cannot write '{}': {e}", paths::APP_STATE_PATH);
    }
}

/// Reads `EquipCycler.json`; defaults when missing or invalid.
///
/// The file is not shipped: when it is missing it is created, with the values
/// of the C++ `EquipmentCycleHotkeys.json` if present, and the C++ profiles
/// are imported as presets. A file that exists is never overwritten.
pub fn load_settings() -> Settings {
    match std::fs::read_to_string(paths::SETTINGS_PATH) {
        Ok(src) => Settings::from_jsonc(&src).unwrap_or_else(|e| {
            skse_warning!(
                "'{}' cannot be parsed ({e}), using default settings",
                paths::SETTINGS_PATH
            );
            Settings::default()
        }),
        Err(_) => {
            let settings = match std::fs::read_to_string(paths::LEGACY_SETTINGS_PATH) {
                Ok(src) => match Settings::from_jsonc(&src) {
                    Ok(s) => {
                        skse_message!("settings migrated from '{}'", paths::LEGACY_SETTINGS_PATH);
                        s
                    }
                    Err(e) => {
                        skse_warning!(
                            "'{}' cannot be parsed ({e}), using default settings",
                            paths::LEGACY_SETTINGS_PATH
                        );
                        Settings::default()
                    }
                },
                Err(_) => Settings::default(),
            };
            match std::fs::write(paths::SETTINGS_PATH, settings.to_jsonc()) {
                Ok(()) => skse_message!("'{}' created", paths::SETTINGS_PATH),
                Err(e) => skse_error!("cannot create '{}': {e}", paths::SETTINGS_PATH),
            }
            import_legacy_profiles();
            settings
        }
    }
}

/// Copies the C++ profiles (`EquipmentCycleHotkeys/*.json`, same format) into
/// the presets, skipping ones already present with the same hotkeys.
fn import_legacy_profiles() {
    let legacy = PresetStore::new(paths::LEGACY_PROFILE_DIR);
    let store = PresetStore::new(paths::PRESET_DIR);
    for name in legacy.list().unwrap_or_default() {
        let hotkeys = match legacy.load(&name) {
            Ok(h) if !h.is_empty() => h,
            Ok(_) => continue,
            Err(e) => {
                skse_warning!("cannot read C++ profile '{name}': {e}");
                continue;
            }
        };
        if store.find_equal(&hotkeys).is_some() {
            continue;
        }
        let target = store.unique_name(&name);
        match store.save(&target, &hotkeys) {
            Ok(()) => skse_message!("C++ profile '{name}' imported as preset '{target}'"),
            Err(e) => skse_error!("cannot import C++ profile '{name}': {e}"),
        }
    }
}

/// `settings.language`, or the game's `sLanguage` when empty.
pub fn resolve_language(settings: &Settings) -> String {
    if !settings.language.is_empty() {
        return settings.language.clone();
    }
    let setting = libskyrim::re::get_ini_setting(c"sLanguage:General".as_ptr());
    unsafe { setting.as_ref() }
        .map(|s| s.get_string_as_str().trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "english".into())
}

/// Loads `translations/<language>.json`. English when missing.
pub fn load_texts(language: &str) -> Texts {
    let language = language.trim().to_ascii_lowercase();
    if language.is_empty() || language == "english" {
        return Texts::english();
    }
    let path = format!("{}\\{language}.json", paths::TRANSLATION_DIR);
    match std::fs::read_to_string(&path) {
        Ok(src) => match Texts::from_jsonc(&language, &src) {
            Ok(texts) => {
                if !texts.unknown_keys.is_empty() {
                    skse_warning!(
                        "'{path}': unknown keys (ignored): {}",
                        texts.unknown_keys.join(", ")
                    );
                }
                texts
            }
            Err(e) => {
                skse_warning!("'{path}' cannot be parsed ({e}), using English");
                Texts::english_for(&language)
            }
        },
        Err(_) => {
            skse_message!("'{path}' not found, using English");
            Texts::english_for(&language)
        }
    }
}
