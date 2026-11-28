//! Key combinations: a chord of up to [`MAX_CHORD_KEYS`] keys held together,
//! tapped 1 to [`MAX_TAPS`] times.
//!
//! JSON forms:
//!
//! ```json
//! ["LShift", "1"]                      // chord, single tap (C++ "keyset" format)
//! {"keys": ["DpadUp"], "taps": 2}      // double tap
//! ```

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::keys::Key;

pub const MAX_CHORD_KEYS: usize = 4;
pub const MAX_TAPS: u8 = 3;

/// A chord plus its tap count.
///
/// Invariants: keys are sorted and unique; `1 <= taps <= MAX_TAPS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyCombo {
    /// Only the first `len` are used (the rest is filler).
    keys: [Key; MAX_CHORD_KEYS],
    len: u8,
    taps: u8,
}

impl Default for KeyCombo {
    fn default() -> Self {
        Self::NONE
    }
}

impl KeyCombo {
    /// No keys.
    pub const NONE: Self = Self { keys: [Key::Esc; MAX_CHORD_KEYS], len: 0, taps: 1 };

    /// Duplicates are dropped, keys beyond [`MAX_CHORD_KEYS`] are ignored and
    /// `taps` is clamped.
    pub fn new(keys: &[Key], taps: u8) -> Self {
        let mut sorted: Vec<Key> = keys.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        sorted.truncate(MAX_CHORD_KEYS);
        let mut combo = Self { taps: taps.clamp(1, MAX_TAPS), ..Self::NONE };
        combo.keys[..sorted.len()].copy_from_slice(&sorted);
        combo.len = sorted.len() as u8;
        combo
    }

    pub fn keys(&self) -> &[Key] {
        &self.keys[..self.len as usize]
    }

    pub fn taps(&self) -> u8 {
        self.taps
    }

    pub fn with_taps(self, taps: u8) -> Self {
        Self { taps: taps.clamp(1, MAX_TAPS), ..self }
    }

    /// The same chord with one tap.
    pub fn chord(self) -> Self {
        self.with_taps(1)
    }

    /// Returns a copy with key `index` replaced (`None` removes it).
    pub fn with_key_at(self, index: usize, key: Option<Key>) -> Self {
        let mut keys: Vec<Key> = self.keys().to_vec();
        match key {
            Some(k) if index < keys.len() => keys[index] = k,
            Some(k) => keys.push(k),
            None if index < keys.len() => {
                keys.remove(index);
            }
            None => {}
        }
        Self::new(&keys, self.taps)
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn len(&self) -> usize {
        self.len as usize
    }

    pub fn contains(&self, key: Key) -> bool {
        self.keys().contains(&key)
    }

    /// Whether every key of `self` is in `other`.
    pub fn is_subset_of(&self, other: &Self) -> bool {
        self.keys().iter().all(|k| other.contains(*k))
    }

    /// `LShift + 1`, followed by ` x2` for multi-taps. Empty combos give `""`.
    pub fn display(&self) -> String {
        // Modifiers first: `LShift + 1` reads better than `1 + LShift`.
        let mut keys = self.keys().to_vec();
        keys.sort_by_key(|&k| (!k.is_modifier(), k));
        let mut s = keys.iter().map(|k| k.name()).collect::<Vec<_>>().join(" + ");
        if self.taps > 1 && !s.is_empty() {
            s.push_str(&format!(" x{}", self.taps));
        }
        s
    }
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum ComboRepr {
    Keyset(Vec<String>),
    Object {
        #[serde(default)]
        keys: Vec<String>,
        #[serde(default = "one")]
        taps: u8,
    },
}

fn one() -> u8 {
    1
}

impl Serialize for KeyCombo {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let keys = self.keys().iter().map(|k| k.name().to_owned()).collect();
        let repr = if self.taps == 1 {
            ComboRepr::Keyset(keys)
        } else {
            ComboRepr::Object { keys, taps: self.taps }
        };
        repr.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for KeyCombo {
    /// Unknown key names are dropped (C++ behavior), so this never fails on
    /// well-formed JSON.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let (names, taps) = match ComboRepr::deserialize(deserializer)? {
            ComboRepr::Keyset(keys) => (keys, 1),
            ComboRepr::Object { keys, taps } => (keys, taps),
        };
        let keys: Vec<Key> =
            names.iter().take(MAX_CHORD_KEYS).filter_map(|n| Key::from_name(n)).collect();
        Ok(Self::new(&keys, taps))
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn normalizes() {
        let c = KeyCombo::new(&[Key::Backslash, Key::LShift, Key::LShift], 9);
        assert_eq!(c.keys(), &[Key::LShift, Key::Backslash]);
        assert_eq!(c.taps(), 3);
        assert_eq!(c.display(), "LShift + \\ x3");
        let five = [Key::Esc, Key::Digit1, Key::Digit2, Key::Digit3, Key::Digit4];
        assert_eq!(KeyCombo::new(&five, 1).len(), 4);
        assert!(KeyCombo::new(&[], 1).is_empty());
    }

    #[test]
    fn edits_keys() {
        let c = KeyCombo::new(&[Key::LShift], 2);
        assert_eq!(c.with_key_at(1, Some(Key::Digit1)).keys(), &[Key::Digit1, Key::LShift]);
        assert_eq!(c.with_key_at(0, None).keys(), &[] as &[Key]);
        assert_eq!(c.with_key_at(0, Some(Key::Digit2)).taps(), 2);
    }

    #[test]
    fn json_round_trip() {
        let single = KeyCombo::new(&[Key::LShift, Key::Digit1], 1);
        let double = KeyCombo::new(&[Key::DpadUp], 2);
        let json = serde_json::to_string(&[single, double]).unwrap();
        assert_eq!(json, r#"[["1","LShift"],{"keys":["DpadUp"],"taps":2}]"#);
        let back: Vec<KeyCombo> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, vec![single, double]);
    }

    #[test]
    fn reads_cpp_keysets() {
        let c: KeyCombo = serde_json::from_str(r#"["RShift", "\\", "", "Bogus"]"#).unwrap();
        assert_eq!(c, KeyCombo::new(&[Key::RShift, Key::Backslash], 1));
    }
}
