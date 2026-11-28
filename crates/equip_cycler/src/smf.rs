//! SKSE Menu Framework integration: the editor as a section of the
//! framework's menu, so this mod adds no window of its own.

use core::{ffi::c_void, sync::atomic::Ordering};
use std::sync::Mutex;

use ech_core::settings::UiBackend;
use ech_imgui::SmfGui;
use libskyrim::{re::InputEvent, skse_error, skse_message};
use skse_menu_framework::{self as smf, EventType, Registration};

use crate::{
    render::GameHost,
    state::{self, EditorMode},
};

const SECTION: &str = "Equipment Cycle Hotkeys";
const ITEM: &str = "Hotkeys";

static REGISTRATIONS: Mutex<Vec<Registration>> = Mutex::new(Vec::new());

/// Registers the section when the framework is installed and wanted.
pub fn init() {
    let backend = state::lock().settings.ui_backend;
    let loaded = smf::is_loaded();
    match (backend, loaded) {
        (UiBackend::Own, _) => return,
        (UiBackend::Auto, false) => return,
        (UiBackend::MenuFramework, false) => {
            skse_error!(
                "ui_backend is menu_framework but SKSEMenuFramework.dll is not loaded; using the own window"
            );
            return;
        }
        _ => {}
    }

    smf::set_section(SECTION);
    smf::add_section_item(ITEM, render);
    let mut regs = REGISTRATIONS.lock().unwrap_or_else(|e| e.into_inner());
    regs.extend(smf::add_event(on_event, 0.0));
    regs.extend(smf::add_input_event(on_input));
    state::lock().editor_mode = EditorMode::MenuFramework;
    skse_message!(
        "editor registered in SKSE Menu Framework {} (API {})",
        smf::version(),
        smf::api_version()
    );
}

/// Opens or closes the framework menu (the toggle keys).
pub fn toggle_menu() {
    if let Some(w) = smf::main_window() {
        let open = w.is_open.load(Ordering::Acquire);
        w.is_open.store(!open, Ordering::Release);
    }
}

unsafe extern "system" fn render() {
    let mut st = state::lock();
    st.ensure_editor();
    let st = &mut *st;
    if let Some(editor) = st.editor.as_mut() {
        editor.draw_contents(&SmfGui, &st.texts, &mut GameHost);
    }
    st.apply_editor_settings();
}

/// Saves and applies the edits when the framework menu closes.
unsafe extern "system" fn on_event(event: EventType) {
    if event == EventType::CloseMenu {
        state::lock().close_editor();
    }
}

/// Feeds key presses to the recorder while a key combo is being recorded.
unsafe extern "system" fn on_input(events: *mut c_void) -> bool {
    let mut st = state::lock();
    let Some(editor) = st.editor.as_mut().filter(|e| e.is_recording()) else {
        return false;
    };
    for (code, down) in unsafe { crate::input::key_edges(events.cast::<InputEvent>()) } {
        editor.on_record_key(code, down);
    }
    true // keep recorded keys away from the menu
}
