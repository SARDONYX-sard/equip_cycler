//! Presets: named hotkey sets stored as `<dir>/<name>.json`, shared by every
//! save. The active one is recorded in [`AppState`].

use std::{
    io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::hotkeys::Hotkeys;

pub const PRESET_EXT: &str = "json";
pub const MAX_NAME_CHARS: usize = 64;

/// Global plugin state file (`state.json`): which preset is active. Shared
/// by every save; nothing is written to the SKSE co-save.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AppState {
    #[serde(default)]
    pub active_preset: String,
}

impl AppState {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        crate::jsonc::from_str(json)
    }
}

/// Makes `name` usable as a file name: drops characters Windows forbids,
/// trims spaces/dots, and caps the length. `None` when nothing is left or it
/// is a reserved device name.
pub fn normalize_name(name: &str) -> Option<String> {
    let cleaned: String = name
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
        .take(MAX_NAME_CHARS)
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').trim();
    if trimmed.is_empty() {
        return None;
    }
    let stem = trimmed.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    (!reserved).then(|| trimmed.to_owned())
}

#[derive(Debug, Clone)]
pub struct PresetStore {
    dir: PathBuf,
}

impl PresetStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.{PRESET_EXT}"))
    }

    /// Preset names, sorted case-insensitively. A missing directory is empty.
    pub fn list(&self) -> io::Result<Vec<String>> {
        let entries = match std::fs::read_dir(&self.dir) {
            Ok(e) => e,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(PRESET_EXT)))
            .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        Ok(names)
    }

    /// The stored name matching `name` case-insensitively (file names are
    /// case-insensitive on Windows).
    pub fn find(&self, name: &str) -> Option<String> {
        let lower = name.to_lowercase();
        self.list().ok()?.into_iter().find(|n| n.to_lowercase() == lower)
    }

    /// Loads a preset. A missing file is an empty preset.
    pub fn load(&self, name: &str) -> io::Result<Hotkeys> {
        match std::fs::read_to_string(self.path(name)) {
            Ok(json) => Hotkeys::from_preset_json(&crate::jsonc::strip(&json))
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Hotkeys::default()),
            Err(e) => Err(e),
        }
    }

    /// Writes a preset, creating the directory as needed.
    pub fn save(&self, name: &str, hotkeys: &Hotkeys) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        // Write then rename, so a crash never leaves a truncated preset.
        let path = self.path(name);
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, hotkeys.to_preset_json())?;
        std::fs::rename(&tmp, &path)
    }

    pub fn delete(&self, name: &str) -> io::Result<()> {
        std::fs::remove_file(self.path(name))
    }

    pub fn rename(&self, old: &str, new: &str) -> io::Result<()> {
        std::fs::rename(self.path(old), self.path(new))
    }

    /// `base`, or `base (2)`, `base (3)`, ... whichever is free.
    pub fn unique_name(&self, base: &str) -> String {
        if self.find(base).is_none() {
            return base.to_owned();
        }
        (2..).map(|i| format!("{base} ({i})")).find(|n| self.find(n).is_none()).unwrap_or_default()
    }

    /// A stored preset whose hotkeys equal `hotkeys`.
    pub fn find_equal(&self, hotkeys: &Hotkeys) -> Option<String> {
        self.list().ok()?.into_iter().find(|n| self.load(n).is_ok_and(|h| h == *hotkeys))
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::{combo::KeyCombo, hotkeys::Hotkey, keys::Key};

    #[test]
    fn normalizes_names() {
        assert_eq!(normalize_name("  a/b:c*  "), Some("abc".into()));
        assert_eq!(normalize_name("弓 プリセット"), Some("弓 プリセット".into()));
        assert_eq!(normalize_name("name..."), Some("name".into()));
        assert_eq!(normalize_name("con"), None);
        assert_eq!(normalize_name("COM1.txt"), None);
        assert_eq!(normalize_name("COMx"), Some("COMx".into()));
        assert_eq!(normalize_name(" ?? "), None);
        assert_eq!(normalize_name(&"x".repeat(100)).unwrap().chars().count(), MAX_NAME_CHARS);
    }

    #[test]
    #[cfg_attr(miri, ignore = "touches the file system")]
    fn store_round_trip() {
        let dir = std::env::temp_dir().join(format!("ech_presets_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = PresetStore::new(&dir);
        assert_eq!(store.list().unwrap(), Vec::<String>::new());
        assert!(store.load("missing").unwrap().is_empty());

        let hk = Hotkeys::new(
            vec![Hotkey {
                name: "x".into(),
                keysets: vec![KeyCombo::new(&[Key::Digit1], 2)],
                ..Default::default()
            }],
            None,
        );
        store.save("b", &hk).unwrap();
        store.save("A", &Hotkeys::default()).unwrap();
        assert_eq!(store.list().unwrap(), vec!["A".to_owned(), "b".to_owned()]);
        assert_eq!(store.load("b").unwrap(), hk);
        assert_eq!(store.find("B"), Some("b".into()));

        store.rename("b", "c").unwrap();
        store.delete("A").unwrap();
        assert_eq!(store.list().unwrap(), vec!["c".to_owned()]);
        assert_eq!(store.unique_name("c"), "c (2)");
        assert_eq!(store.unique_name("d"), "d");
        assert_eq!(store.find_equal(&hk), Some("c".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_state_json() {
        let d = AppState { active_preset: "p".into() };
        assert_eq!(AppState::from_json(&d.to_json()).unwrap(), d);
        assert_eq!(AppState::from_json("{}").unwrap(), AppState::default());
    }
}
