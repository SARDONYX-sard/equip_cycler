//! Input: hooks the engine's input dispatch, turns button events into key
//! edges for the gesture detector, and routes everything to the editor while
//! it is open (port of the C++ `InputHook` + `InputHandler`).

use core::sync::atomic::{AtomicUsize, Ordering};

use ech_core::detector::Fired;
use ech_core::keys::{KeyCode, MOUSE_OFFSET, keycode_from_gamepad_mask};
use libskyrim::re::{
    BSTEventSource, ButtonEvent, CharEvent, ControlMap, INPUT_DEVICE, INPUT_EVENT_TYPE, InputEvent, MouseMoveEvent, UI,
};
use libskyrim::relocation::RelocationID;
use libskyrim::sdk::gameplay::input::top_context_is_gameplay;

use crate::hooks::write_thunk_call;
use crate::state::{self, Action};

/// Whether hotkeys may equip now: unpaused gameplay with fighting controls.
pub fn accepting_input() -> bool {
    let Some(ui) = (unsafe { UI::get_singleton().as_ref() }) else {
        return false;
    };
    if ui.game_is_paused() || ui.is_menu_open("LootMenu") {
        return false;
    }
    let Some(control_map) = (unsafe { ControlMap::get_singleton().as_ref() }) else {
        return false;
    };
    control_map.is_fighting_controls_enabled() && top_context_is_gameplay()
}

fn keycode(button: &ButtonEvent, device: INPUT_DEVICE) -> Option<KeyCode> {
    let id = button.get_id_code();
    match device {
        INPUT_DEVICE::kKeyboard => Some(id),
        INPUT_DEVICE::kMouse => Some(id + MOUSE_OFFSET),
        INPUT_DEVICE::kGamepad => keycode_from_gamepad_mask(id),
        _ => None,
    }
}

type DispatchInputEvent = extern "C" fn(*mut BSTEventSource<*mut InputEvent>, *mut *mut InputEvent);
static DISPATCH_INPUT_EVENT: AtomicUsize = AtomicUsize::new(0);

pub fn install() {
    let caller = RelocationID::new(67315, 68617).address();
    if caller != 0 {
        write_thunk_call("InputDispatch", caller + 0x7B, dispatch_input_event as *const () as usize, &DISPATCH_INPUT_EVENT);
    }
}

extern "C" fn dispatch_input_event(dispatcher: *mut BSTEventSource<*mut InputEvent>, events: *mut *mut InputEvent) {
    let original: DispatchInputEvent =
        unsafe { core::mem::transmute::<usize, DispatchInputEvent>(DISPATCH_INPUT_EVENT.load(Ordering::Acquire)) };
    if !events.is_null() && unsafe { process(events) } {
        // Swallow everything while the editor is open.
        let mut empty: *mut InputEvent = core::ptr::null_mut();
        return original(dispatcher, &mut empty);
    }
    original(dispatcher, events);
}

/// Key edges (presses and releases) of an event list.
///
/// # Safety
/// `first` must be null or the head of a valid engine input-event list.
pub unsafe fn key_edges(first: *const InputEvent) -> Vec<(KeyCode, bool)> {
    let mut edges = Vec::new();
    let mut event = first;
    while let Some(e) = unsafe { event.as_ref() } {
        if e.try_get_event_type() == Some(INPUT_EVENT_TYPE::kButton) {
            let button = unsafe { &*(core::ptr::from_ref(e).cast::<ButtonEvent>()) };
            if (button.is_down() || button.is_up())
                && let Some(code) = keycode(button, e.get_device())
            {
                edges.push((code, button.is_down()));
            }
        }
        event = e.next;
    }
    edges
}

/// Processes one batch. Returns true when the game must not see it.
unsafe fn process(head: *mut *mut InputEvent) -> bool {
    let mut edges: Vec<(KeyCode, bool)> = Vec::new();
    let mut chars: Vec<char> = Vec::new();
    let mut mouse = [0.0f32; 2];

    let mut event = unsafe { *head };
    while let Some(e) = unsafe { event.as_ref() } {
        match e.try_get_event_type() {
            Some(INPUT_EVENT_TYPE::kButton) => {
                let button = unsafe { &*(core::ptr::from_ref(e).cast::<ButtonEvent>()) };
                if (button.is_down() || button.is_up())
                    && let Some(code) = keycode(button, e.get_device())
                {
                    edges.push((code, button.is_down()));
                }
            }
            Some(INPUT_EVENT_TYPE::kMouseMove) => {
                let m = unsafe { &*(core::ptr::from_ref(e).cast::<MouseMoveEvent>()) };
                mouse[0] += m.mouse_input_x as f32;
                mouse[1] += m.mouse_input_y as f32;
            }
            Some(INPUT_EVENT_TYPE::kChar) => {
                let c = unsafe { &*(core::ptr::from_ref(e).cast::<CharEvent>()) };
                if let Some(ch) = char::from_u32(c.key_code) {
                    chars.push(ch);
                }
            }
            _ => {}
        }
        event = e.next;
    }

    let mut st = state::lock();
    let now = state::now();
    let mut fired: Vec<Fired<Action>> = Vec::new();

    // With SKSE Menu Framework, recording keys arrive through its input
    // callback instead (see `smf`).
    let recording = st.own_editor_open() && st.editor.as_ref().is_some_and(|e| e.is_recording());
    if recording {
        // Keys go to the recorder only (so the toggle combo can be recorded).
        st.detector.reset_keys();
        if let Some(editor) = st.editor.as_mut() {
            for &(code, down) in &edges {
                editor.on_record_key(code, down);
            }
        }
    } else {
        for &(code, down) in &edges {
            fired.extend(st.detector.on_key(code, down, now));
        }
    }
    fired.extend(st.detector.tick(now));

    for f in fired {
        match (f.action, f.gesture) {
            (Action::ToggleEditor, ech_core::detector::Gesture::Press) => st.toggle_editor(),
            (Action::ToggleEditor, _) => {}
            (Action::Hotkey(i), gesture) => {
                if !st.own_editor_open() {
                    st.run_hotkey(i, gesture);
                }
            }
        }
    }
    st.poll_notification();

    if !st.own_editor_open() {
        return false;
    }
    if !recording {
        let input = &mut st.ui_input;
        input.keys.extend(edges);
        input.chars.extend(chars);
        input.mouse_delta[0] += mouse[0];
        input.mouse_delta[1] += mouse[1];
    }
    true
}
