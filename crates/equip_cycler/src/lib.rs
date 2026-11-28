//! Equipment Cycle Hotkeys for Skyrim, on libskyrim.
//!
//! Module map (C++ original in parentheses):
//! - [`gear`] (`gear.h`, `equipsets.h` `Apply`): reading and equipping gear
//! - [`input`] (`InputHook`, `InputHandler`): key edges, hotkeys, editor input
//! - [`render`] (`RenderHook`, `ui::Init`): ImGui on the game's swap chain
//! - [`serialization`] (`main.cpp`): read-only import of C++ co-saves into presets
//! - [`state`]: global state
//!
//! Game-independent logic lives in `ech_core`, the editor window in `ech_imgui`.

pub mod gear;
pub mod hooks;
pub mod input;
pub mod notify;
pub mod paths;
pub mod render;
pub mod serialization;
#[cfg(feature = "menu-framework")]
pub mod smf;
pub mod state;

use libskyrim::{
    sdk::plugin::{self, LoadInterface, LogLevel},
    skse::{RuntimeCompatibility, StructCompatibility, VersionIndependence},
    skse_error, skse_message,
    version::Version,
};

pub const PLUGIN_NAME: &str = "EquipCycler";

libskyrim::plugin_declaration! {
    version: Version::new(0, 1, 0, 0),
    name: "EquipCycler",
    author: "SARDONYX",
    support_email: "",
    struct_compatibility: StructCompatibility::Independent,
    runtime_compatibility: RuntimeCompatibility::from_version_independence(
        VersionIndependence::AddressLibrary,
        false,
    ),
    minimum_skse_version: Version::new(0, 0, 0, 0),
}

/// Two 5-byte call hooks, 14-byte stubs each, rounded up.
const TRAMPOLINE_SIZE: usize = 1 << 6;

fn log_level(name: &str) -> LogLevel {
    match name.to_ascii_lowercase().as_str() {
        "trace" | "debug" => LogLevel::Debug,
        "warn" | "warning" => LogLevel::Warning,
        "error" => LogLevel::Error,
        "critical" | "fatal" | "off" => LogLevel::Fatal,
        _ => LogLevel::Info,
    }
}

/// # Safety
/// Called once by the `plugin_declaration!` load stub with SKSE's interface.
#[allow(clippy::result_unit_err)] // signature fixed by the load stub
#[unsafe(no_mangle)]
pub unsafe fn skse_plugin_rust_entry(skse: &LoadInterface) -> Result<(), ()> {
    plugin::init(skse);
    let settings = state::load_settings();
    plugin::set_level(log_level(&settings.log_level));
    skse_message!("{PLUGIN_NAME} v{}", env!("CARGO_PKG_VERSION"));

    {
        // Gear is resolved lazily, so the preset can be read before game data.
        let active = state::load_app_state()
            .map(|a| a.active_preset)
            .filter(|p| !p.trim().is_empty())
            .unwrap_or_else(|| settings.default_preset.clone());
        let mut st = state::lock();
        st.settings = settings;
        st.load_preset(&active);
    }

    plugin::alloc_trampoline(TRAMPOLINE_SIZE);
    input::install();
    render::install();
    serialization::install();
    register_messages();
    Ok(())
}

/// `sLanguage:General` of the game INI (`ENGLISH`, `JAPANESE`, ...).
fn game_language() -> Option<String> {
    let setting = libskyrim::re::get_ini_setting(c"sLanguage:General".as_ptr());
    let s = unsafe { setting.as_ref() }?.get_string_as_str().trim().to_owned();
    (!s.is_empty()).then_some(s)
}

fn register_messages() {
    // Every SKSE plugin is loaded now: pick where the editor lives.
    plugin::on_post_load(|_| {
        #[cfg(feature = "menu-framework")]
        smf::init();
    });

    plugin::on_input_loaded(|_| {
        {
            let mut st = state::lock();
            let language = if st.settings.language.is_empty() {
                game_language().unwrap_or_else(|| "english".into())
            } else {
                st.settings.language.clone()
            };
            st.texts = state::load_texts(&language);
            skse_message!("language: {}", st.texts.language);
        }
        if let Err(e) = render::init() {
            skse_error!("cannot initialize the UI: {e}");
        }
    });

    // Hotkey selection state does not carry over between games.
    let reset_selection = || state::lock().hotkeys.deselect();
    plugin::on_new_game(move |_| reset_selection());
    plugin::on_post_load_game(move |_| reset_selection());
}
