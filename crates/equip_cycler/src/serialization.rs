//! Read-only import of the C++ Equipment Cycle Hotkeys co-save.
//!
//! This plugin never writes to the co-save: hotkeys live in preset files.
//! When a save made with the C++ version is loaded, its hotkeys (uid `ECH?`,
//! record `DATA`, a JSON profile) are exported to `presets/` once, unless an
//! identical preset already exists. The active preset is not changed.

use ech_core::hotkeys::Hotkeys;
use libskyrim::{
    skse::{SerializationInterface, get_serialization_interface},
    skse_debug, skse_error, skse_message,
};

use crate::state;

/// Unique ID of the C++ plugin.
const LEGACY_UNIQUE_ID: u32 = u32::from_be_bytes(*b"ECH?");
const LEGACY_RECORD: u32 = u32::from_be_bytes(*b"DATA");
/// Base name of exported presets.
const IMPORT_NAME: &str = "Imported from save";

pub fn install() {
    let Some(intfc) = (unsafe { get_serialization_interface().as_ref() }) else {
        skse_error!("serialization interface unavailable; old saves cannot be imported");
        return;
    };
    intfc.set_unique_id(LEGACY_UNIQUE_ID);
    intfc.set_load_callback(Some(load));
}

unsafe extern "system" fn load(intfc: *mut SerializationInterface) {
    let Some(intfc) = (unsafe { intfc.as_ref() }) else {
        return;
    };
    let (mut ty, mut version, mut length) = (0, 0, 0);
    while intfc.get_next_record_info(&mut ty, &mut version, &mut length) {
        if ty != LEGACY_RECORD {
            continue;
        }
        let mut buf = vec![0u8; length as usize];
        let read = intfc.read_record_data(buf.as_mut_ptr().cast(), length);
        buf.truncate(read as usize);
        let Some(hotkeys) =
            core::str::from_utf8(&buf).ok().and_then(|s| Hotkeys::from_preset_json(s).ok())
        else {
            skse_error!("cannot parse the C++ Equipment Cycle Hotkeys co-save record");
            continue;
        };
        export(&hotkeys);
    }
}

fn export(hotkeys: &Hotkeys) {
    if hotkeys.is_empty() {
        return;
    }
    let st = state::lock();
    if let Some(existing) = st.store.find_equal(hotkeys) {
        skse_debug!("co-save hotkeys already exported as preset '{existing}'");
        return;
    }
    let name = st.store.unique_name(IMPORT_NAME);
    match st.store.save(&name, hotkeys) {
        Ok(()) => skse_message!("exported C++ co-save hotkeys to preset '{name}'"),
        Err(e) => skse_error!(
            "cannot export co-save hotkeys to '{}': {e}",
            st.store.path(&name).display()
        ),
    }
}
