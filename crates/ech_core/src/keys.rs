//! Keys in the SKSE/Papyrus numbering (<https://ck.uesp.net/wiki/Input_Script>):
//! keyboard scan codes as-is, mouse buttons from 256, gamepad buttons from 266.
//!
//! [`Key`] is an enum so code names keys (`Key::LShift`) instead of numbers.
//! Names in JSON match the C++ Equipment Cycle Hotkeys, so its profiles keep
//! working.

/// Raw key code (`Key as u32`).
pub type KeyCode = u32;

pub const MOUSE_OFFSET: KeyCode = 256;
pub const GAMEPAD_OFFSET: KeyCode = 266;

macro_rules! keys {
    ($($code:literal => $variant:ident $name:literal,)*) => {
        /// A bindable key.
        #[repr(u32)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Key {
            $($variant = $code,)*
        }

        impl Key {
            /// Every key in code order.
            pub const ALL: &'static [Key] = &[$(Key::$variant,)*];

            /// JSON / display name (C++ names, case-sensitive).
            pub const fn name(self) -> &'static str {
                match self {
                    $(Key::$variant => $name,)*
                }
            }

            pub const fn from_code(code: KeyCode) -> Option<Key> {
                match code {
                    $($code => Some(Key::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

keys! {
    1 => Esc "Esc",
    2 => Digit1 "1",
    3 => Digit2 "2",
    4 => Digit3 "3",
    5 => Digit4 "4",
    6 => Digit5 "5",
    7 => Digit6 "6",
    8 => Digit7 "7",
    9 => Digit8 "8",
    10 => Digit9 "9",
    11 => Digit0 "0",
    12 => Minus "-",
    13 => Equals "=",
    14 => Backspace "Backspace",
    15 => Tab "Tab",
    16 => Q "Q",
    17 => W "W",
    18 => E "E",
    19 => R "R",
    20 => T "T",
    21 => Y "Y",
    22 => U "U",
    23 => I "I",
    24 => O "O",
    25 => P "P",
    26 => LBracket "[",
    27 => RBracket "]",
    28 => Enter "Enter",
    29 => LCtrl "LCtrl",
    30 => A "A",
    31 => S "S",
    32 => D "D",
    33 => F "F",
    34 => G "G",
    35 => H "H",
    36 => J "J",
    37 => K "K",
    38 => L "L",
    39 => Semicolon ";",
    40 => Apostrophe "'",
    41 => Grave "`",
    42 => LShift "LShift",
    43 => Backslash "\\",
    44 => Z "Z",
    45 => X "X",
    46 => C "C",
    47 => V "V",
    48 => B "B",
    49 => N "N",
    50 => M "M",
    51 => Comma ",",
    52 => Period ".",
    53 => Slash "/",
    54 => RShift "RShift",
    55 => NumpadMultiply "Numpad*",
    56 => LAlt "LAlt",
    57 => Space "Space",
    58 => CapsLock "CapsLock",
    59 => F1 "F1",
    60 => F2 "F2",
    61 => F3 "F3",
    62 => F4 "F4",
    63 => F5 "F5",
    64 => F6 "F6",
    65 => F7 "F7",
    66 => F8 "F8",
    67 => F9 "F9",
    68 => F10 "F10",
    69 => NumLock "NumLock",
    70 => ScrollLock "ScrollLock",
    71 => Numpad7 "Numpad7",
    72 => Numpad8 "Numpad8",
    73 => Numpad9 "Numpad9",
    74 => NumpadMinus "Numpad-",
    75 => Numpad4 "Numpad4",
    76 => Numpad5 "Numpad5",
    77 => Numpad6 "Numpad6",
    78 => NumpadPlus "Numpad+",
    79 => Numpad1 "Numpad1",
    80 => Numpad2 "Numpad2",
    81 => Numpad3 "Numpad3",
    82 => Numpad0 "Numpad0",
    83 => NumpadDecimal "Numpad.",
    87 => F11 "F11",
    88 => F12 "F12",
    156 => NumpadEnter "NumpadEnter",
    157 => RCtrl "RCtrl",
    181 => NumpadDivide "Numpad/",
    183 => PrtScr "PrtScr",
    184 => RAlt "RAlt",
    197 => Pause "Pause",
    199 => Home "Home",
    200 => Up "Up",
    201 => PageUp "PageUp",
    203 => Left "Left",
    205 => Right "Right",
    207 => End "End",
    208 => Down "Down",
    209 => PageDown "PageDown",
    210 => Insert "Insert",
    211 => Delete "Delete",
    256 => LMouse "LMouse",
    257 => RMouse "RMouse",
    258 => MMouse "MMouse",
    259 => Mouse3 "Mouse3",
    260 => Mouse4 "Mouse4",
    261 => Mouse5 "Mouse5",
    262 => Mouse6 "Mouse6",
    263 => Mouse7 "Mouse7",
    264 => MWheelUp "MWheelUp",
    265 => MWheelDown "MWheelDown",
    266 => DpadUp "DpadUp",
    267 => DpadDown "DpadDown",
    268 => DpadLeft "DpadLeft",
    269 => DpadRight "DpadRight",
    270 => GamepadStart "GamepadStart",
    271 => GamepadBack "GamepadBack",
    272 => GamepadLS "GamepadLS",
    273 => GamepadRS "GamepadRS",
    274 => GamepadLB "GamepadLB",
    275 => GamepadRB "GamepadRB",
    276 => GamepadA "GamepadA",
    277 => GamepadB "GamepadB",
    278 => GamepadX "GamepadX",
    279 => GamepadY "GamepadY",
    280 => GamepadLT "GamepadLT",
    281 => GamepadRT "GamepadRT",
}

/// XInput button masks (`BSWin32GamepadDevice::Key`) in key order from
/// [`Key::DpadUp`].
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

impl Key {
    pub const fn code(self) -> KeyCode {
        self as KeyCode
    }

    /// Case-sensitive like the C++ original.
    pub fn from_name(name: &str) -> Option<Key> {
        Key::ALL.iter().copied().find(|k| k.name() == name)
    }

    /// `SKSE::InputMap::GamepadMaskToKeycode`.
    pub fn from_gamepad_mask(mask: u32) -> Option<Key> {
        let i = GAMEPAD_MASKS.iter().position(|&m| m == mask)?;
        Key::from_code(GAMEPAD_OFFSET + i as KeyCode)
    }

    /// A mouse button id (0 = left) from the engine's mouse device.
    pub fn from_mouse_button(id: u32) -> Option<Key> {
        Key::from_code(MOUSE_OFFSET.checked_add(id)?).filter(|k| k.is_mouse())
    }

    pub const fn is_gamepad(self) -> bool {
        self.code() >= GAMEPAD_OFFSET
    }

    pub const fn is_mouse(self) -> bool {
        self.code() >= MOUSE_OFFSET && self.code() < GAMEPAD_OFFSET
    }

    /// Ctrl, Shift and Alt.
    pub const fn is_modifier(self) -> bool {
        matches!(self, Key::LCtrl | Key::RCtrl | Key::LShift | Key::RShift | Key::LAlt | Key::RAlt)
    }
}

impl core::fmt::Display for Key {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        assert_eq!(Key::LShift.code(), 42);
        assert_eq!(Key::Backslash.name(), "\\");
        assert_eq!(Key::from_code(84), None);
        assert_eq!(Key::from_code(9999), None);
        assert_eq!(Key::from_name("GamepadRT"), Some(Key::GamepadRT));
        assert_eq!(Key::from_name("lshift"), None);
        for &k in Key::ALL {
            assert_eq!(Key::from_name(k.name()), Some(k));
            assert_eq!(Key::from_code(k.code()), Some(k));
        }
        assert!(Key::ALL.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn devices() {
        assert_eq!(Key::from_gamepad_mask(0x0001), Some(Key::DpadUp));
        assert_eq!(Key::from_gamepad_mask(0x0009), Some(Key::GamepadLT));
        assert_eq!(Key::from_gamepad_mask(0x000A), Some(Key::GamepadRT));
        assert_eq!(Key::from_gamepad_mask(0x1000), Some(Key::GamepadA));
        assert_eq!(Key::from_gamepad_mask(0x0B), None);
        assert_eq!(Key::from_mouse_button(0), Some(Key::LMouse));
        assert_eq!(Key::from_mouse_button(9), Some(Key::MWheelDown));
        assert_eq!(Key::from_mouse_button(10), None);
        assert!(Key::GamepadA.is_gamepad() && !Key::GamepadA.is_mouse());
        assert!(Key::LMouse.is_mouse());
    }
}
