//! Feeding game key codes to ImGui (port of the C++ `InputHook` capture).

use ech_core::keys::{GAMEPAD_OFFSET, Key as GameKey, MOUSE_OFFSET};
use imgui::{Io, Key, MouseButton};

/// ImGui key of a keyboard or gamepad key (mouse keys give `None`).
pub fn imgui_key(key: GameKey) -> Option<Key> {
    use Key as K;
    let key = match key.code() {
        1 => K::Escape,
        2 => K::Alpha1,
        3 => K::Alpha2,
        4 => K::Alpha3,
        5 => K::Alpha4,
        6 => K::Alpha5,
        7 => K::Alpha6,
        8 => K::Alpha7,
        9 => K::Alpha8,
        10 => K::Alpha9,
        11 => K::Alpha0,
        12 => K::Minus,
        13 => K::Equal,
        14 => K::Backspace,
        15 => K::Tab,
        16 => K::Q,
        17 => K::W,
        18 => K::E,
        19 => K::R,
        20 => K::T,
        21 => K::Y,
        22 => K::U,
        23 => K::I,
        24 => K::O,
        25 => K::P,
        26 => K::LeftBracket,
        27 => K::RightBracket,
        28 => K::Enter,
        29 => K::LeftCtrl,
        30 => K::A,
        31 => K::S,
        32 => K::D,
        33 => K::F,
        34 => K::G,
        35 => K::H,
        36 => K::J,
        37 => K::K,
        38 => K::L,
        39 => K::Semicolon,
        40 => K::Apostrophe,
        41 => K::GraveAccent,
        42 => K::LeftShift,
        43 => K::Backslash,
        44 => K::Z,
        45 => K::X,
        46 => K::C,
        47 => K::V,
        48 => K::B,
        49 => K::N,
        50 => K::M,
        51 => K::Comma,
        52 => K::Period,
        53 => K::Slash,
        54 => K::RightShift,
        55 => K::KeypadMultiply,
        56 => K::LeftAlt,
        57 => K::Space,
        58 => K::CapsLock,
        59 => K::F1,
        60 => K::F2,
        61 => K::F3,
        62 => K::F4,
        63 => K::F5,
        64 => K::F6,
        65 => K::F7,
        66 => K::F8,
        67 => K::F9,
        68 => K::F10,
        69 => K::NumLock,
        70 => K::ScrollLock,
        71 => K::Keypad7,
        72 => K::Keypad8,
        73 => K::Keypad9,
        74 => K::KeypadSubtract,
        75 => K::Keypad4,
        76 => K::Keypad5,
        77 => K::Keypad6,
        78 => K::KeypadAdd,
        79 => K::Keypad1,
        80 => K::Keypad2,
        81 => K::Keypad3,
        82 => K::Keypad0,
        83 => K::KeypadDecimal,
        87 => K::F11,
        88 => K::F12,
        156 => K::KeypadEnter,
        157 => K::RightCtrl,
        181 => K::KeypadDivide,
        183 => K::PrintScreen,
        184 => K::RightAlt,
        197 => K::Pause,
        199 => K::Home,
        200 => K::UpArrow,
        201 => K::PageUp,
        203 => K::LeftArrow,
        205 => K::RightArrow,
        207 => K::End,
        208 => K::DownArrow,
        209 => K::PageDown,
        210 => K::Insert,
        211 => K::Delete,
        266 => K::GamepadDpadUp,
        267 => K::GamepadDpadDown,
        268 => K::GamepadDpadLeft,
        269 => K::GamepadDpadRight,
        270 => K::GamepadStart,
        271 => K::GamepadBack,
        272 => K::GamepadL3,
        273 => K::GamepadR3,
        274 => K::GamepadL1,
        275 => K::GamepadR1,
        276 => K::GamepadFaceDown,
        277 => K::GamepadFaceRight,
        278 => K::GamepadFaceLeft,
        279 => K::GamepadFaceUp,
        280 => K::GamepadL2,
        281 => K::GamepadR2,
        _ => return None,
    };
    Some(key)
}

/// Forwards one key edge (keyboard, mouse button/wheel or gamepad) to ImGui.
pub fn feed_key(io: &mut Io, game_key: GameKey, down: bool) {
    let code = game_key.code();
    if (MOUSE_OFFSET..GAMEPAD_OFFSET).contains(&code) {
        let button = match code - MOUSE_OFFSET {
            0 => Some(MouseButton::Left),
            1 => Some(MouseButton::Right),
            2 => Some(MouseButton::Middle),
            3 => Some(MouseButton::Extra1),
            4 => Some(MouseButton::Extra2),
            8 if down => {
                io.add_mouse_wheel_event([0.0, 1.0]);
                None
            }
            9 if down => {
                io.add_mouse_wheel_event([0.0, -1.0]);
                None
            }
            _ => None,
        };
        if let Some(button) = button {
            io.add_mouse_button_event(button, down);
        }
        return;
    }
    let Some(key) = imgui_key(game_key) else {
        return;
    };
    io.add_key_event(key, down);
    let modifier = match key {
        Key::LeftCtrl | Key::RightCtrl => Some(Key::ModCtrl),
        Key::LeftShift | Key::RightShift => Some(Key::ModShift),
        Key::LeftAlt | Key::RightAlt => Some(Key::ModAlt),
        _ => None,
    };
    if let Some(m) = modifier {
        io.add_key_event(m, down);
    }
}

/// Moves the software cursor by a relative mouse delta, clamped to the screen.
pub fn move_mouse(io: &mut Io, pos: &mut [f32; 2], delta: [f32; 2]) {
    let size = io.display_size;
    pos[0] = (pos[0] + delta[0]).clamp(0.0, size[0]);
    pos[1] = (pos[1] + delta[1]).clamp(0.0, size[1]);
    io.add_mouse_pos_event(*pos);
}
