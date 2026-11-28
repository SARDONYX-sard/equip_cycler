//! Key codes in the SKSE/Papyrus numbering (<https://ck.uesp.net/wiki/Input_Script>):
//! keyboard scan codes as-is, mouse buttons from 256, gamepad buttons from 266.
//!
//! Names match the C++ Equipment Cycle Hotkeys so that its profiles keep working.

/// A key in the unified keyboard/mouse/gamepad numbering.
pub type KeyCode = u32;

pub const MOUSE_OFFSET: KeyCode = 256;
pub const GAMEPAD_OFFSET: KeyCode = 266;
/// One past the last valid key code.
pub const KEYCODE_COUNT: usize = 282;

/// Escape. Used to cancel recording in the UI.
pub const ESCAPE: KeyCode = 1;

const fn build_names() -> [&'static str; KEYCODE_COUNT] {
    const PAIRS: &[(usize, &str)] = &[
        (1, "Esc"),
        (2, "1"),
        (3, "2"),
        (4, "3"),
        (5, "4"),
        (6, "5"),
        (7, "6"),
        (8, "7"),
        (9, "8"),
        (10, "9"),
        (11, "0"),
        (12, "-"),
        (13, "="),
        (14, "Backspace"),
        (15, "Tab"),
        (16, "Q"),
        (17, "W"),
        (18, "E"),
        (19, "R"),
        (20, "T"),
        (21, "Y"),
        (22, "U"),
        (23, "I"),
        (24, "O"),
        (25, "P"),
        (26, "["),
        (27, "]"),
        (28, "Enter"),
        (29, "LCtrl"),
        (30, "A"),
        (31, "S"),
        (32, "D"),
        (33, "F"),
        (34, "G"),
        (35, "H"),
        (36, "J"),
        (37, "K"),
        (38, "L"),
        (39, ";"),
        (40, "'"),
        (41, "`"),
        (42, "LShift"),
        (43, "\\"),
        (44, "Z"),
        (45, "X"),
        (46, "C"),
        (47, "V"),
        (48, "B"),
        (49, "N"),
        (50, "M"),
        (51, ","),
        (52, "."),
        (53, "/"),
        (54, "RShift"),
        (55, "Numpad*"),
        (56, "LAlt"),
        (57, "Space"),
        (58, "CapsLock"),
        (59, "F1"),
        (60, "F2"),
        (61, "F3"),
        (62, "F4"),
        (63, "F5"),
        (64, "F6"),
        (65, "F7"),
        (66, "F8"),
        (67, "F9"),
        (68, "F10"),
        (69, "NumLock"),
        (70, "ScrollLock"),
        (71, "Numpad7"),
        (72, "Numpad8"),
        (73, "Numpad9"),
        (74, "Numpad-"),
        (75, "Numpad4"),
        (76, "Numpad5"),
        (77, "Numpad6"),
        (78, "Numpad+"),
        (79, "Numpad1"),
        (80, "Numpad2"),
        (81, "Numpad3"),
        (82, "Numpad0"),
        (83, "Numpad."),
        (87, "F11"),
        (88, "F12"),
        (156, "NumpadEnter"),
        (157, "RCtrl"),
        (181, "Numpad/"),
        (183, "PrtScr"),
        (184, "RAlt"),
        (197, "Pause"),
        (199, "Home"),
        (200, "Up"),
        (201, "PageUp"),
        (203, "Left"),
        (205, "Right"),
        (207, "End"),
        (208, "Down"),
        (209, "PageDown"),
        (210, "Insert"),
        (211, "Delete"),
        (256, "LMouse"),
        (257, "RMouse"),
        (258, "MMouse"),
        (259, "Mouse3"),
        (260, "Mouse4"),
        (261, "Mouse5"),
        (262, "Mouse6"),
        (263, "Mouse7"),
        (264, "MWheelUp"),
        (265, "MWheelDown"),
        (266, "DpadUp"),
        (267, "DpadDown"),
        (268, "DpadLeft"),
        (269, "DpadRight"),
        (270, "GamepadStart"),
        (271, "GamepadBack"),
        (272, "GamepadLS"),
        (273, "GamepadRS"),
        (274, "GamepadLB"),
        (275, "GamepadRB"),
        (276, "GamepadA"),
        (277, "GamepadB"),
        (278, "GamepadX"),
        (279, "GamepadY"),
        (280, "GamepadLT"),
        (281, "GamepadRT"),
    ];
    let mut names = [""; KEYCODE_COUNT];
    let mut i = 0;
    while i < PAIRS.len() {
        names[PAIRS[i].0] = PAIRS[i].1;
        i += 1;
    }
    names
}

/// `KEYCODE_NAMES[code]` is the name of `code`, or `""` when it is not a valid key.
pub const KEYCODE_NAMES: [&str; KEYCODE_COUNT] = build_names();

/// Name of `code`; `""` for an invalid code.
pub fn keycode_name(code: KeyCode) -> &'static str {
    KEYCODE_NAMES.get(code as usize).copied().unwrap_or("")
}

pub fn keycode_is_valid(code: KeyCode) -> bool {
    !keycode_name(code).is_empty()
}

/// Case-sensitive lookup like the C++ original. `None` for an unknown name.
pub fn keycode_from_name(name: &str) -> Option<KeyCode> {
    if name.is_empty() {
        return None;
    }
    KEYCODE_NAMES.iter().position(|n| *n == name).map(|i| i as KeyCode)
}

/// XInput button masks (`BSWin32GamepadDevice::Key`) in key-code order from
/// [`GAMEPAD_OFFSET`].
const GAMEPAD_MASKS: [u32; 16] = [
    0x0001, // DpadUp
    0x0002, // DpadDown
    0x0004, // DpadLeft
    0x0008, // DpadRight
    0x0010, // Start
    0x0020, // Back
    0x0040, // LS
    0x0080, // RS
    0x0100, // LB
    0x0200, // RB
    0x1000, // A
    0x2000, // B
    0x4000, // X
    0x8000, // Y
    0x0009, // LT
    0x000A, // RT
];

/// `SKSE::InputMap::GamepadMaskToKeycode`. `None` for an unknown mask.
pub fn keycode_from_gamepad_mask(mask: u32) -> Option<KeyCode> {
    GAMEPAD_MASKS.iter().position(|&m| m == mask).map(|i| i as KeyCode + GAMEPAD_OFFSET)
}

pub fn is_gamepad(code: KeyCode) -> bool {
    (GAMEPAD_OFFSET as usize..KEYCODE_COUNT).contains(&(code as usize))
}

pub fn is_mouse(code: KeyCode) -> bool {
    (MOUSE_OFFSET..GAMEPAD_OFFSET).contains(&code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        assert_eq!(keycode_name(42), "LShift");
        assert_eq!(keycode_name(43), "\\");
        assert_eq!(keycode_name(84), "");
        assert_eq!(keycode_name(9999), "");
        assert_eq!(keycode_from_name("GamepadRT"), Some(281));
        assert_eq!(keycode_from_name("lshift"), None);
        assert_eq!(keycode_from_name(""), None);
        for (i, name) in KEYCODE_NAMES.iter().enumerate() {
            if !name.is_empty() {
                assert_eq!(keycode_from_name(name), Some(i as KeyCode));
            }
        }
    }

    #[test]
    fn gamepad_masks() {
        assert_eq!(keycode_from_gamepad_mask(0x0001), Some(266));
        assert_eq!(keycode_from_gamepad_mask(0x0009), Some(280));
        assert_eq!(keycode_from_gamepad_mask(0x000A), Some(281));
        assert_eq!(keycode_from_gamepad_mask(0x1000), Some(276));
        assert_eq!(keycode_from_gamepad_mask(0x0B), None);
    }
}
