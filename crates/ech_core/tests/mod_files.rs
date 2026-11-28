//! The files shipped in `build/` (the mod folder) parse and match the code.

use ech_core::i18n::{Text, Texts};

#[test]
fn translations_use_known_keys() {
    let src = include_str!("../../../build/SKSE/Plugins/EquipCycler/translations/japanese.json");
    let json: serde_json::Map<String, serde_json::Value> = serde_json::from_str(src).unwrap();
    for key in json.keys() {
        assert!(Text::from_key(key).is_some(), "unknown key {key}");
    }
    for t in Text::ALL {
        assert!(json.contains_key(t.key()), "missing key {}", t.key());
    }
    let t = Texts::from_jsonc("japanese", src).unwrap();
    assert_eq!(t.get(Text::Yes), "はい");
}
