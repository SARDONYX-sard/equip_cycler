//! The Equipment Cycle Hotkeys editor on Dear ImGui, independent of the game
//! (game access goes through [`editor::EditorHost`]). Drawing goes through
//! [`gui::Gui`], so the same editor runs in this plugin's own ImGui context or
//! inside SKSE Menu Framework (feature `menu-framework`).

#[macro_use]
pub mod gui;
pub mod editor;
pub mod input;
pub mod style;

pub use editor::{Editor, EditorHost, Finished};
#[cfg(feature = "menu-framework")]
pub use gui::SmfGui;
pub use gui::{Gui, RsGui};
