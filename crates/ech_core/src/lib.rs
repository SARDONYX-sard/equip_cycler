//! Game-independent parts of Equipment Cycle Hotkeys: key codes and combos,
//! gesture detection (chords, multi-taps, holds), hotkeys/equipsets, presets,
//! settings and translations. Everything here builds and tests without Skyrim.

pub mod combo;
pub mod detector;
pub mod editor;
pub mod equipset;
pub mod gear;
pub mod hotkeys;
pub mod i18n;
pub mod jsonc;
pub mod keys;
pub mod presets;
pub mod recorder;
pub mod settings;
