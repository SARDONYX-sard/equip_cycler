//! The files shipped in `build/` (the mod folder) parse and match the code.

use ech_core::i18n::{DEFAULTS, Texts};
use ech_core::settings::Settings;

#[test]
fn sample_settings_equal_defaults() {
    let src = include_str!("../../../build/SKSE/Plugins/EquipCycler.json");
    assert_eq!(Settings::from_jsonc(src).unwrap(), Settings::default());
}

#[test]
fn translations_use_known_keys() {
    let src = include_str!("../../../build/SKSE/Plugins/EquipCycler/translations/japanese.json");
    let json: serde_json::Map<String, serde_json::Value> = serde_json::from_str(src).unwrap();
    for key in json.keys() {
        assert!(DEFAULTS.iter().any(|(k, _)| k == key), "unknown key {key}");
    }
    for (key, _) in DEFAULTS {
        assert!(json.contains_key(*key), "missing key {key}");
    }
    let t = Texts::from_jsonc("japanese", src).unwrap();
    assert_eq!(t.get("yes"), "はい");
}
