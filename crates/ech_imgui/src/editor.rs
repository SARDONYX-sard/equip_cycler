//! The hotkey editor window (port of the C++ `ui_drawing.h`), with presets,
//! key recording, multi-tap selection and translated text.

use ech_core::combo::KeyCombo;
use ech_core::editor::{EditorModel, EquipsetUi, SlotChoice, swap_rows};
use ech_core::equipset::Equipset;
use ech_core::gear::{Gear, GearSlot};
use ech_core::hotkeys::Hotkeys;
use ech_core::i18n::Texts;
use ech_core::keys::{KEYCODE_NAMES, KeyCode};
use ech_core::presets::{PresetStore, normalize_name};
use ech_core::recorder::{RecordResult, Recorder};
use ech_core::settings::{NotifyStyle, Settings};
use crate::gui::Gui;

/// Game callbacks used by the editor.
pub trait EditorHost {
    /// What the player has equipped now.
    fn equipped(&mut self) -> Option<Equipset>;
    /// Display name of `gear` in the current game, `None` when its form
    /// cannot be found (missing plugin, another save's dynamic form).
    fn gear_name(&mut self, gear: &Gear) -> Option<String>;
    /// Gear the player owns or knows that fits `slot` (equipset choices).
    fn candidates(&mut self, slot: GearSlot) -> Vec<Gear>;
    /// Languages with a translation file (lowercase, without `.json`).
    fn languages(&mut self) -> Vec<String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Confirm {
    Switch(String),
    New(String),
    SaveAs(String),
    Rename(String),
    Delete(String),
    Reload,
}

#[derive(Debug, Clone)]
struct Recording {
    hotkey: usize,
    keyset: usize,
    recorder: Recorder,
}

#[derive(Debug, Clone, Copy)]
enum RowOp {
    Up(usize),
    Down(usize),
    Remove(usize),
}

pub struct Editor {
    store: PresetStore,
    preset: String,
    /// The preset as last loaded/saved, to detect unsaved changes.
    saved: Hotkeys,
    model: EditorModel,
    name_input: String,
    status: Option<String>,
    open_status_popup: bool,
    confirm: Option<Confirm>,
    open_confirm_popup: bool,
    recording: Option<Recording>,
    presets_cache: Option<Vec<String>>,
    /// Equipset choices per slot index with labels, built when first needed.
    candidates: [Option<Vec<(Gear, String)>>; 4],
    /// Search text of the equipset choice lists.
    filter: String,
    languages: Option<Vec<String>>,
    /// Live-editable settings (Settings tab).
    settings: Settings,
    settings_changed: bool,
    open: bool,
}

/// Result of closing the editor.
pub struct Finished {
    pub preset: String,
    pub hotkeys: Hotkeys,
    /// Saving the preset failed with this message.
    pub error: Option<String>,
}

impl Editor {
    /// `hotkeys` is the runtime state of `preset`.
    pub fn new(store: PresetStore, preset: String, hotkeys: &Hotkeys, settings: Settings) -> Self {
        Self {
            store,
            name_input: preset.clone(),
            preset,
            saved: hotkeys.clone(),
            model: EditorModel::from_hotkeys(hotkeys),
            status: None,
            open_status_popup: false,
            confirm: None,
            open_confirm_popup: false,
            recording: None,
            presets_cache: None,
            candidates: Default::default(),
            filter: String::new(),
            languages: None,
            settings,
            settings_changed: false,
            open: true,
        }
    }

    /// Settings changed in the Settings tab since the last call.
    pub fn take_changed_settings(&mut self) -> Option<Settings> {
        std::mem::take(&mut self.settings_changed).then(|| self.settings.clone())
    }

    /// False once the window's close button was clicked.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// While recording, key edges go to [`Editor::on_record_key`] instead of
    /// ImGui and the toggle keys.
    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    pub fn on_record_key(&mut self, key: KeyCode, down: bool) {
        let Some(rec) = &mut self.recording else {
            return;
        };
        let taps = self
            .model
            .hotkeys
            .get(rec.hotkey)
            .and_then(|hk| hk.keysets.get(rec.keyset))
            .map_or(1, KeyCombo::taps);
        match rec.recorder.on_key(key, down, taps) {
            RecordResult::Pending => {}
            RecordResult::Cancelled => self.recording = None,
            RecordResult::Done(combo) => {
                let (hotkey, keyset) = (rec.hotkey, rec.keyset);
                if let Some(slot) = self.model.hotkeys.get_mut(hotkey).and_then(|hk| hk.keysets.get_mut(keyset)) {
                    *slot = combo;
                }
                self.recording = None;
            }
        }
    }

    fn is_dirty(&self) -> bool {
        self.model.to_hotkeys() != self.saved
    }

    fn save_current(&mut self, texts: &Texts) -> bool {
        if !self.is_dirty() && self.store.path(&self.preset).exists() {
            return true;
        }
        let hotkeys = self.model.to_hotkeys();
        match self.store.save(&self.preset, &hotkeys) {
            Ok(()) => {
                self.saved = hotkeys;
                self.presets_cache = None;
                true
            }
            Err(_) => {
                self.set_status(texts.fmt("error_write", &[("path", &self.store.path(&self.preset).display().to_string())]));
                false
            }
        }
    }

    /// Saves unsaved changes and returns the final state.
    pub fn finish(mut self, texts: &Texts) -> Finished {
        self.recording = None;
        let error = if self.is_dirty() && !self.save_current(texts) { self.status.take() } else { None };
        Finished { preset: self.preset, hotkeys: self.model.to_hotkeys(), error }
    }

    fn set_status(&mut self, msg: String) {
        self.status = Some(msg);
        self.open_status_popup = true;
    }

    fn presets(&mut self) -> &[String] {
        if self.presets_cache.is_none() {
            self.presets_cache = Some(self.store.list().unwrap_or_default());
        }
        self.presets_cache.as_deref().unwrap_or_default()
    }

    fn load_preset(&mut self, name: &str, texts: &Texts) -> bool {
        match self.store.load(name) {
            Ok(hotkeys) => {
                self.preset = name.to_owned();
                self.model = EditorModel::from_hotkeys(&hotkeys);
                self.saved = hotkeys;
                self.name_input = name.to_owned();
                true
            }
            Err(_) => {
                self.set_status(texts.fmt("error_read", &[("path", &self.store.path(name).display().to_string())]));
                false
            }
        }
    }

    fn apply_confirm(&mut self, confirm: Confirm, texts: &Texts) {
        self.recording = None;
        self.presets_cache = None;
        match confirm {
            Confirm::Switch(name) => {
                if self.save_current(texts) {
                    self.load_preset(&name, texts);
                }
            }
            Confirm::New(name) => {
                if self.save_current(texts) {
                    self.preset = name;
                    self.model = EditorModel::default();
                    self.saved = Hotkeys::default();
                    // Write the empty file so the preset shows up in the list.
                    if self.store.save(&self.preset, &self.saved).is_err() {
                        self.set_status(texts.fmt("error_write", &[("path", &self.store.path(&self.preset).display().to_string())]));
                    }
                }
            }
            Confirm::SaveAs(name) => {
                let hotkeys = self.model.to_hotkeys();
                match self.store.save(&name, &hotkeys) {
                    Ok(()) => {
                        self.preset = name;
                        self.saved = hotkeys;
                    }
                    Err(_) => self.set_status(texts.fmt("error_write", &[("path", &self.store.path(&name).display().to_string())])),
                }
            }
            Confirm::Rename(name) => {
                let result = if self.store.path(&self.preset).exists() {
                    self.store.rename(&self.preset, &name)
                } else {
                    Ok(())
                };
                match result {
                    Ok(()) => {
                        self.preset = name;
                        self.save_current(texts);
                    }
                    Err(_) => self.set_status(texts.fmt("error_write", &[("path", &self.store.path(&name).display().to_string())])),
                }
            }
            Confirm::Delete(name) => {
                if self.store.delete(&name).is_err() {
                    self.set_status(texts.fmt("error_remove", &[("path", &self.store.path(&name).display().to_string())]));
                    return;
                }
                if name == self.preset {
                    let next = self.presets().first().cloned();
                    match next {
                        Some(next) => {
                            self.load_preset(&next, texts);
                        }
                        None => {
                            self.model = EditorModel::default();
                            self.saved = Hotkeys::default();
                        }
                    }
                }
            }
            Confirm::Reload => {
                self.model = EditorModel::from_hotkeys(&self.saved);
            }
        }
        self.presets_cache = None;
    }

    fn ask(&mut self, confirm: Confirm) {
        self.confirm = Some(confirm);
        self.open_confirm_popup = true;
    }

    /// Draws the editor as its own window (own ImGui context). Call every
    /// frame while the editor is active.
    pub fn draw_window(&mut self, gui: &dyn Gui, texts: &Texts, host: &mut dyn EditorHost) {
        let display = gui.display_size();
        let title = format!("{} - {}###ech_editor", texts.get("window_title"), self.preset);
        let mut open = true;
        if gui.begin_window(
            &title,
            &mut open,
            [display[0] * 0.2, display[1] * 0.2],
            [display[0] * 0.6, display[1] * 0.6],
            [display[0] * 0.25, display[1] * 0.25],
        ) {
            self.draw_contents(gui, texts, host);
        }
        gui.end_window();
        self.open = open;
    }

    /// Draws the editor into the current window (e.g. a SKSE Menu Framework
    /// section).
    pub fn draw_contents(&mut self, gui: &dyn Gui, texts: &Texts, host: &mut dyn EditorHost) {
        // Tighter rows than the default style (SKSE Menu Framework's is roomy).
        gui.push_compact(COMPACT_FRAME_PADDING, COMPACT_ITEM_SPACING);
        if gui.begin_tab_bar("##tabs") {
            if gui.begin_tab_item(texts.get("tab_hotkeys")) {
                self.draw_preset_bar(gui, texts);
                gui.separator();

                let avail = gui.content_avail();
                if gui.begin_child("hotkey_list", [(avail[0] * 0.25).max(140.0), 0.0], true) {
                    self.draw_hotkey_list(gui, texts);
                }
                gui.end_child();
                gui.same_line();
                if gui.begin_child("hotkey_in_focus", [0.0, 0.0], false) && self.model.focus < self.model.hotkeys.len() {
                    self.draw_keysets(gui, texts);
                    gui.dummy([0.0, gui.text_line_height() * 0.5]);
                    self.draw_equipsets(gui, texts, host);
                }
                gui.end_child();
                gui.end_tab_item();
            }
            if gui.begin_tab_item(texts.get("tab_settings")) {
                self.draw_settings(gui, texts, host);
                gui.end_tab_item();
            }
            gui.end_tab_bar();
        }
        gui.pop_style_vars(2);

        self.draw_confirm_popup(gui, texts);
        self.draw_status_popup(gui);
    }

    fn draw_preset_bar(&mut self, gui: &dyn Gui, texts: &Texts) {
        // Preset selector.
        gui.text(texts.get("menu_preset"));
        gui.same_line();
        gui.set_next_item_width(gui.text_width("M") * 16.0);
        if gui.begin_combo("##preset", &self.preset, true) {
            let presets = self.presets().to_vec();
            for name in &presets {
                let current = *name == self.preset;
                if gui.selectable(name, current) && !current {
                    self.ask(Confirm::Switch(name.clone()));
                }
                if current {
                    gui.set_item_default_focus();
                }
            }
            gui.end_combo();
        }
        if self.is_dirty() {
            gui.same_line();
            gui.text_colored([1.0, 0.8, 0.2, 1.0], "*");
        }

        // Name + actions.
        gui.same_line();
        gui.set_next_item_width(gui.text_width("M") * 14.0);
        gui.input_text("##preset_name", texts.get("preset_name_hint"), &mut self.name_input);
        let name = normalize_name(&self.name_input);
        let exists = name.as_deref().and_then(|n| self.store.find(n));
        let valid_new = name.is_some() && exists.is_none();

        gui.same_line();
        gui.begin_disabled(!valid_new);
        if gui.button(texts.get("preset_new"), 0.0) {
            self.ask(Confirm::New(name.clone().unwrap_or_default()));
        }
        gui.same_line();
        if gui.button(texts.get("preset_rename"), 0.0) {
            self.ask(Confirm::Rename(name.clone().unwrap_or_default()));
        }
        gui.end_disabled();

        gui.same_line();
        gui.begin_disabled(name.is_none() || exists.as_deref() == Some(self.preset.as_str()));
        if gui.button(texts.get("preset_save_as"), 0.0) {
            self.ask(Confirm::SaveAs(exists.clone().or(name.clone()).unwrap_or_default()));
        }
        gui.end_disabled();

        gui.same_line();
        gui.begin_disabled(!self.store.path(&self.preset).exists());
        if gui.button(texts.get("preset_delete"), 0.0) {
            self.ask(Confirm::Delete(self.preset.clone()));
        }
        gui.end_disabled();

        gui.same_line();
        gui.begin_disabled(!self.is_dirty());
        if gui.button(texts.get("preset_reload"), 0.0) {
            self.ask(Confirm::Reload);
        }
        gui.end_disabled();

        gui.text_disabled(&texts.fmt("preset_open_folder_hint", &[("dir", &self.store.dir().display().to_string())]));
    }

    fn confirm_prompt(&self, confirm: &Confirm, texts: &Texts) -> String {
        match confirm {
            Confirm::Switch(n) => texts.fmt("confirm_switch", &[("name", n)]),
            Confirm::New(n) => texts.fmt("confirm_new", &[("name", n)]),
            Confirm::SaveAs(n) if self.store.find(n).is_some() => texts.fmt("confirm_overwrite", &[("name", n)]),
            Confirm::SaveAs(n) => texts.fmt("confirm_save_as", &[("name", n)]),
            Confirm::Rename(n) => texts.fmt("confirm_rename", &[("old", &self.preset), ("name", n)]),
            Confirm::Delete(n) => texts.fmt("confirm_delete", &[("name", n)]),
            Confirm::Reload => texts.fmt("confirm_reload", &[("name", &self.preset)]),
        }
    }

    fn draw_confirm_popup(&mut self, gui: &dyn Gui, texts: &Texts) {
        if std::mem::take(&mut self.open_confirm_popup) {
            gui.open_popup("##confirm");
        }
        if !gui.begin_popup("##confirm") {
            return;
        }
        match self.confirm.clone() {
            None => gui.close_current_popup(),
            Some(confirm) => {
                gui.text(&self.confirm_prompt(&confirm, texts));
                if gui.button(texts.get("yes"), 0.0) {
                    self.confirm = None;
                    gui.close_current_popup();
                    self.apply_confirm(confirm, texts);
                }
                gui.same_line();
                if gui.button(texts.get("no"), 0.0) {
                    self.confirm = None;
                    gui.close_current_popup();
                }
            }
        }
        gui.end_popup();
    }

    fn draw_status_popup(&mut self, gui: &dyn Gui) {
        if std::mem::take(&mut self.open_status_popup) {
            gui.open_popup("##status");
        }
        if gui.begin_popup("##status") {
            gui.text(self.status.as_deref().unwrap_or_default());
            gui.end_popup();
        }
    }

    fn draw_hotkey_list(&mut self, gui: &dyn Gui, texts: &Texts) {
        let mut op = None;
        let len = self.model.hotkeys.len();
        if begin_table(gui, "hotkeys_list", &[""]) {
            for row in 0..len {
                gui.push_id(row);
                gui.table_next_row();
                gui.table_set_column(0);
                if gui.radio("##focus", row == self.model.focus) {
                    self.model.focus = row;
                    self.recording = None;
                }
                gui.same_line();
                gui.set_next_item_width(gui.content_avail()[0]);
                gui.input_text("##name", texts.get("hotkey_name_hint"), &mut self.model.hotkeys[row].name);
                gui.table_set_column(1);
                op = row_controls(gui, row, len).or(op);
                gui.pop_id();
            }
            end_table(gui);
        }
        match op {
            Some(RowOp::Up(r)) if r > 0 => self.model.swap_hotkeys(r, r - 1),
            Some(RowOp::Down(r)) => self.model.swap_hotkeys(r, r + 1),
            Some(RowOp::Remove(r)) => self.model.remove_hotkey(r),
            _ => {}
        }
        if op.is_some() {
            self.recording = None;
        }
        if gui.button(texts.get("new_hotkey"), gui.content_avail()[0]) {
            self.model.add_hotkey();
            self.recording = None;
        }
    }

    fn draw_keysets(&mut self, gui: &dyn Gui, texts: &Texts) {
        let focus = self.model.focus;
        gui.text(texts.get("keysets"));
        gui.separator();

        let unbound = texts.get("unbound");
        let tap_labels = [texts.get("taps_1"), texts.get("taps_2"), texts.get("taps_3")];
        let taps_width = tap_labels.iter().map(|l| gui.text_width(l)).fold(0.0, f32::max) + 16.0;
        let len = self.model.hotkeys[focus].keysets.len();
        let mut op = None;
        let mut start_recording = None;

        // One row per combo: [keys (click to record)] [taps] [edit keys] [controls]
        if begin_table(gui, "keyset_table", &["", "", ""]) {
            for row in 0..len {
                gui.push_id(row);
                gui.table_next_row();

                gui.table_set_column(0);
                let recording_row = self.recording.as_ref().filter(|r| r.hotkey == focus && r.keyset == row);
                if let Some(rec) = recording_row {
                    let peak = rec.recorder.peak().display();
                    let label = if peak.is_empty() { texts.get("recording").to_owned() } else { peak };
                    gui.text_colored([1.0, 0.8, 0.2, 1.0], &label);
                } else {
                    let display = self.model.hotkeys[focus].keysets[row].display();
                    let label = if display.is_empty() { unbound.to_owned() } else { display };
                    if gui.button(&format!("{label}##record"), gui.content_avail()[0]) {
                        start_recording = Some(row);
                    }
                    if gui.is_item_hovered() {
                        gui.tooltip(texts.get("record_hint"));
                    }
                }

                // Tap count.
                gui.table_set_column(1);
                gui.set_next_item_width(taps_width);
                let combo = &mut self.model.hotkeys[focus].keysets[row];
                let taps = combo.taps() as usize;
                if gui.begin_combo("##taps", tap_labels[taps - 1], false) {
                    for (i, label) in tap_labels.iter().enumerate() {
                        if gui.selectable(label, i + 1 == taps) {
                            *combo = combo.with_taps(i as u8 + 1);
                        }
                    }
                    gui.end_combo();
                }

                // Pick keys from lists (for keys that are hard to press).
                gui.table_set_column(2);
                if gui.small_button("...") {
                    gui.open_popup("##edit_keys");
                }
                if gui.is_item_hovered() {
                    gui.tooltip(texts.get("edit_keys"));
                }
                if gui.begin_popup("##edit_keys") {
                    for col in 0..4 {
                        gui.push_id(col);
                        gui.set_next_item_width(gui.text_width("M") * 12.0);
                        let current = combo.keys().get(col).copied();
                        let preview = current.map_or(unbound, |k| KEYCODE_NAMES[k as usize]);
                        if gui.begin_combo("##key", preview, true) {
                            if gui.selectable(unbound, current.is_none()) {
                                *combo = combo.with_key_at(col, None);
                            }
                            for (code, name) in KEYCODE_NAMES.iter().enumerate() {
                                if name.is_empty() {
                                    continue;
                                }
                                let selected = current == Some(code as KeyCode);
                                if gui.selectable(name, selected) {
                                    *combo = combo.with_key_at(col, Some(code as KeyCode));
                                }
                                if selected {
                                    gui.set_item_default_focus();
                                }
                            }
                            gui.end_combo();
                        }
                        gui.pop_id();
                        if col < 3 {
                            gui.same_line();
                        }
                    }
                    gui.end_popup();
                }

                gui.table_set_column(3);
                op = row_controls(gui, row, len).or(op);
                gui.pop_id();
            }
            end_table(gui);
        }

        let keysets = &mut self.model.hotkeys[focus].keysets;
        match op {
            Some(RowOp::Up(r)) if r > 0 => swap_rows(keysets, r, r - 1),
            Some(RowOp::Down(r)) => swap_rows(keysets, r, r + 1),
            Some(RowOp::Remove(r)) if r < keysets.len() => {
                keysets.remove(r);
            }
            _ => {}
        }
        if op.is_some() {
            self.recording = None;
        }
        if let Some(row) = start_recording {
            self.recording = Some(Recording { hotkey: focus, keyset: row, recorder: Recorder::new() });
        }
        if gui.button(texts.get("keysets_new"), gui.content_avail()[0]) {
            self.model.hotkeys[focus].keysets.push(KeyCombo::NONE);
            let row = self.model.hotkeys[focus].keysets.len() - 1;
            self.recording = Some(Recording { hotkey: focus, keyset: row, recorder: Recorder::new() });
        }
        gui.text_disabled(&texts.fmt("hold_hint", &[("secs", &format!("{:.2}", self.settings.hold_threshold_secs))]));
    }

    fn draw_settings(&mut self, gui: &dyn Gui, texts: &Texts, host: &mut dyn EditorHost) {
        let languages = self.languages.get_or_insert_with(|| host.languages()).clone();
        let s = &mut self.settings;
        let mut changed = false;

        gui.text(texts.get("settings_language_section"));
        gui.separator();
        let auto = texts.get("language_auto");
        let current = if s.language.is_empty() { auto } else { s.language.as_str() };
        gui.set_next_item_width(gui.text_width("M") * 12.0);
        if gui.begin_combo(texts.get("settings_language"), current, false) {
            if gui.selectable(auto, s.language.is_empty()) {
                s.language.clear();
                changed = true;
            }
            for lang in std::iter::once("english".to_owned()).chain(languages.into_iter().filter(|l| l != "english")) {
                if gui.selectable(&lang, s.language == lang) {
                    s.language = lang;
                    changed = true;
                }
            }
            gui.end_combo();
        }
        gui.text_disabled(texts.get("settings_language_hint"));

        gui.dummy([0.0, gui.text_line_height() * 0.5]);

        gui.text(texts.get("settings_notify_section"));
        gui.separator();
        changed |= gui.checkbox(texts.get("settings_notify"), &mut s.notify_equipset_change);
        gui.begin_disabled(!s.notify_equipset_change);
        let styles = [
            (NotifyStyle::Subtitle, texts.get("notify_style_subtitle")),
            (NotifyStyle::Notification, texts.get("notify_style_notification")),
        ];
        let current = styles.iter().find(|(st, _)| *st == s.notify_style).map_or(styles[0].1, |(_, l)| l);
        gui.set_next_item_width(gui.text_width("M") * 12.0);
        if gui.begin_combo(texts.get("settings_notify_style"), current, false) {
            for (style, label) in styles {
                if gui.selectable(label, style == s.notify_style) {
                    s.notify_style = style;
                    changed = true;
                }
            }
            gui.end_combo();
        }
        gui.set_next_item_width(gui.text_width("M") * 12.0);
        changed |= gui.slider_f32(texts.get("settings_notify_duration"), &mut s.notify_duration_secs, 0.5, 10.0, "%.1f s");
        gui.end_disabled();

        gui.dummy([0.0, gui.text_line_height() * 0.5]);
        gui.text(texts.get("settings_input_section"));
        gui.separator();
        let mut tap = s.multi_tap_window_secs as f32;
        gui.set_next_item_width(gui.text_width("M") * 12.0);
        if gui.slider_f32(texts.get("settings_tap_window"), &mut tap, 0.05, 1.0, "%.2f s") {
            s.multi_tap_window_secs = f64::from(tap);
            changed = true;
        }
        let mut hold = s.hold_threshold_secs as f32;
        gui.set_next_item_width(gui.text_width("M") * 12.0);
        if gui.slider_f32(texts.get("settings_hold"), &mut hold, 0.1, 3.0, "%.2f s") {
            s.hold_threshold_secs = f64::from(hold);
            changed = true;
        }

        gui.dummy([0.0, gui.text_line_height() * 0.5]);
        gui.text_disabled(texts.get("settings_file_hint"));
        self.settings_changed |= changed;
    }

    #[allow(clippy::needless_range_loop)] // rows are edited in place
    fn draw_equipsets(&mut self, gui: &dyn Gui, texts: &Texts, host: &mut dyn EditorHost) {
        let focus = self.model.focus;
        gui.text(texts.get("equipsets"));
        gui.separator();

        let headers = ["slot_left", "slot_right", "slot_ammo", "slot_shout"].map(|k| texts.get(k));
        let len = self.model.hotkeys[focus].equipsets.len();
        let mut op = None;

        if begin_table(gui, "equipset_table", &headers) {
            if len > 0 {
                gui.table_headers_row();
            }
            for row in 0..len {
                gui.push_id(row);
                gui.table_next_row();
                for col in 0..4 {
                    gui.table_set_column(col);
                    gui.set_next_item_width(gui.content_avail()[0]);
                    gui.push_id(col);
                    let slot_ui = &mut self.model.hotkeys[focus].equipsets[row].slots[col];
                    let gear_label = slot_ui.gear.as_ref().map(|g| gear_label(g, texts, host));
                    let choice = slot_ui.canonical_choice();
                    let preview = match choice {
                        SlotChoice::Gear => gear_label.clone().unwrap_or_default(),
                        SlotChoice::Ignore => texts.get("ignore").to_owned(),
                        SlotChoice::Unequip => texts.get("unequip").to_owned(),
                    };
                    if gui.begin_combo("##slot", &preview, true) {
                        let mut options = Vec::new();
                        if let Some(label) = &gear_label {
                            options.push((SlotChoice::Gear, label.clone()));
                        }
                        options.push((SlotChoice::Ignore, texts.get("ignore").to_owned()));
                        options.push((SlotChoice::Unequip, texts.get("unequip").to_owned()));
                        for (opt, label) in options {
                            if gui.selectable(&label, opt == choice) {
                                slot_ui.choice = opt;
                            }
                            if opt == choice {
                                gui.set_item_default_focus();
                            }
                        }

                        // Owned / known gear, searchable.
                        gui.separator();
                        gui.set_next_item_width(gui.content_avail()[0].max(gui.text_width("M") * 14.0));
                        gui.input_text("##filter", texts.get("search_hint"), &mut self.filter);
                        let cands = self.candidates[col].get_or_insert_with(|| {
                            host.candidates(GearSlot::ALL[col])
                                .into_iter()
                                .map(|g| {
                                    let label = g.display_name();
                                    (g, label)
                                })
                                .collect()
                        });
                        let needle = self.filter.to_lowercase();
                        let mut shown = 0;
                        for (i, (gear, label)) in cands.iter().enumerate() {
                            if !needle.is_empty() && !label.to_lowercase().contains(&needle) {
                                continue;
                            }
                            shown += 1;
                            if shown > MAX_CANDIDATES {
                                gui.text_disabled("...");
                                break;
                            }
                            let selected = choice == SlotChoice::Gear && slot_ui.gear.as_ref() == Some(gear);
                            if gui.selectable(&format!("{label}##cand{i}"), selected) {
                                slot_ui.gear = Some(gear.clone());
                                slot_ui.choice = SlotChoice::Gear;
                                self.filter.clear();
                            }
                        }
                        if cands.is_empty() {
                            gui.text_disabled(texts.get("no_candidates"));
                        }
                        gui.end_combo();
                    }
                    // Columns are narrow: the full name is in the tooltip.
                    if gui.is_item_hovered()
                        && let Some(g) = &slot_ui.gear
                    {
                        gui.tooltip(&format!("{}\n{}", gear_label.as_deref().unwrap_or_default(), g.form));
                    }
                    gui.pop_id();
                }
                gui.table_set_column(4);
                op = row_controls(gui, row, len).or(op);
                gui.pop_id();
            }
            end_table(gui);
        }

        let equipsets = &mut self.model.hotkeys[focus].equipsets;
        match op {
            Some(RowOp::Up(r)) if r > 0 => swap_rows(equipsets, r, r - 1),
            Some(RowOp::Down(r)) => swap_rows(equipsets, r, r + 1),
            Some(RowOp::Remove(r)) if r < equipsets.len() => {
                equipsets.remove(r);
            }
            _ => {}
        }

        if gui.button(texts.get("add_equipped"), gui.content_avail()[0]) {
            match host.equipped() {
                Some(es) => self.model.hotkeys[focus].equipsets.push(EquipsetUi::from_equipset(&es)),
                None => self.set_status(texts.get("error_player").to_owned()),
            }
        }
    }
}

fn gear_label(gear: &Gear, texts: &Texts, host: &mut dyn EditorHost) -> String {
    match host.gear_name(gear) {
        Some(_) if !gear.extra_name.is_empty() => gear.extra_name.clone(),
        Some(name) => name,
        None => texts.fmt("missing_gear", &[("name", &gear.display_name())]),
    }
}

const CELL_PADDING: [f32; 2] = [2.0, 2.0];
/// Rows shown in an equipset choice list (narrow it down with the search).
const MAX_CANDIDATES: usize = 200;
const COMPACT_FRAME_PADDING: [f32; 2] = [4.0, 2.0];
const COMPACT_ITEM_SPACING: [f32; 2] = [4.0, 3.0];

/// A table with `headers.len()` data columns plus a fixed controls column.
/// Pair with [`end_table`] when it returns true.
fn begin_table(gui: &dyn Gui, id: &str, headers: &[&str]) -> bool {
    gui.push_cell_padding(CELL_PADDING);
    if !gui.begin_table(id, headers.len() + 1) {
        gui.pop_style_var();
        return false;
    }
    for (i, h) in headers.iter().enumerate() {
        let label = if h.is_empty() { format!("##c{i}") } else { (*h).to_owned() };
        gui.table_setup_column(&label, false);
    }
    gui.table_setup_column("##controls", true);
    true
}

fn end_table(gui: &dyn Gui) {
    gui.end_table();
    gui.pop_style_var();
}

/// Up / down / remove buttons of a table row.
fn row_controls(gui: &dyn Gui, row: usize, len: usize) -> Option<RowOp> {
    gui.push_transparent_buttons();
    let mut op = None;
    if gui.arrow_button("up", true) && row > 0 {
        op = Some(RowOp::Up(row));
    }
    gui.same_line_tight();
    if gui.arrow_button("down", false) && row + 1 < len {
        op = Some(RowOp::Down(row));
    }
    gui.same_line_tight();
    if gui.small_button("X") {
        op = Some(RowOp::Remove(row));
    }
    gui.pop_style_color();
    op
}
