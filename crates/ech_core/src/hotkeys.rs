//! Hotkeys: key combos bound to a cycle of equipsets.

use serde::{Deserialize, Serialize};

use crate::{
    combo::KeyCombo,
    detector::{ComboDetector, Gesture},
    equipset::{Equipset, Equipsets},
};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hotkey {
    pub name: String,
    /// Any of these combos activates the hotkey.
    pub keysets: Vec<KeyCombo>,
    pub equipsets: Equipsets,
}

/// Runtime selection state, kept per save while the preset itself is shared.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Selection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotkey: Option<usize>,
    /// Selected equipset of each hotkey.
    #[serde(default)]
    pub equipsets: Vec<usize>,
}

/// Ordered hotkeys; the selected one is the most recently activated.
///
/// Invariants: every hotkey has a keyset or an equipset; no keyset is empty;
/// `selected` is in range.
#[derive(Debug, Clone, Default)]
pub struct Hotkeys {
    list: Vec<Hotkey>,
    selected: Option<usize>,
}

impl PartialEq for Hotkeys {
    /// Compares names, keysets and equipsets; ignores selection state.
    fn eq(&self, other: &Self) -> bool {
        self.list.len() == other.list.len()
            && self.list.iter().zip(&other.list).all(|(a, b)| {
                a.name == b.name
                    && a.keysets == b.keysets
                    && a.equipsets.sets() == b.equipsets.sets()
            })
    }
}

impl Hotkeys {
    pub fn new(list: Vec<Hotkey>, selected: Option<usize>) -> Self {
        let mut list = list;
        for hk in &mut list {
            hk.keysets.retain(|k| !k.is_empty());
        }
        list.retain(|hk| !hk.keysets.is_empty() || !hk.equipsets.is_empty());
        let selected = selected.filter(|&i| i < list.len());
        Self { list, selected }
    }

    pub fn entries(&self) -> &[Hotkey] {
        &self.list
    }

    pub fn into_entries(self) -> Vec<Hotkey> {
        self.list
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn deselect(&mut self) {
        self.selected = None;
    }

    pub fn selected_equipset(&self) -> Option<&Equipset> {
        self.list.get(self.selected?)?.equipsets.selected()
    }

    /// Binds every keyset to its hotkey index.
    pub fn bind_into(&self, detector: &mut ComboDetector<usize>) {
        for (i, hk) in self.list.iter().enumerate() {
            for combo in &hk.keysets {
                detector.bind(*combo, i);
            }
        }
    }

    /// Activates hotkey `index` and returns the equipset to apply, if any.
    ///
    /// - Press on the already selected hotkey: next equipset.
    /// - Press on another hotkey: its last selected equipset (hotkeys
    ///   remember their position).
    /// - Hold: the first equipset, unless nothing would change.
    pub fn activate(&mut self, index: usize, gesture: Gesture) -> Option<&Equipset> {
        let hk = self.list.get_mut(index)?;
        if hk.equipsets.is_empty() {
            return None;
        }
        let was_selected = self.selected == Some(index);
        let previous = hk.equipsets.selected_index();
        self.selected = Some(index);
        match gesture {
            Gesture::Press => {
                if was_selected {
                    hk.equipsets.select_next();
                }
            }
            Gesture::Hold => {
                hk.equipsets.select_first();
                if was_selected && previous == 0 {
                    return None;
                }
            }
        }
        hk.equipsets.selected()
    }

    pub fn selection(&self) -> Selection {
        Selection {
            hotkey: self.selected,
            equipsets: self.list.iter().map(|hk| hk.equipsets.selected_index()).collect(),
        }
    }

    /// Restores `selection`, ignoring out-of-range parts (the preset may have
    /// changed since it was saved).
    pub fn apply_selection(&mut self, selection: &Selection) {
        self.selected = selection.hotkey.filter(|&i| i < self.list.len());
        for (hk, &i) in self.list.iter_mut().zip(&selection.equipsets) {
            hk.equipsets.select(i);
        }
    }
}

/// JSON shape of one hotkey, compatible with the C++ profiles.
#[derive(Serialize, Deserialize, Default)]
struct HotkeyRepr {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    keysets: Vec<KeyCombo>,
    #[serde(default, skip_serializing_if = "is_zero")]
    selected_equipset: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    equipsets: Vec<Equipset>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// JSON shape of a preset / C++ profile.
#[derive(Serialize, Deserialize, Default)]
struct HotkeysRepr {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    selected_hotkey: Option<usize>,
    #[serde(default)]
    hotkeys: Vec<HotkeyRepr>,
}

impl Hotkeys {
    /// Preset JSON (pretty, without selection state).
    pub fn to_preset_json(&self) -> String {
        let repr = HotkeysRepr {
            selected_hotkey: None,
            hotkeys: self
                .list
                .iter()
                .map(|hk| HotkeyRepr {
                    name: hk.name.clone(),
                    keysets: hk.keysets.clone(),
                    selected_equipset: 0,
                    equipsets: hk.equipsets.sets().to_vec(),
                })
                .collect(),
        };
        serde_json::to_string_pretty(&repr).unwrap_or_default()
    }

    /// Reads a preset or a C++ profile (whose selection state is kept).
    pub fn from_preset_json(json: &str) -> Result<Self, serde_json::Error> {
        let repr: HotkeysRepr = serde_json::from_str(json)?;
        let list = repr
            .hotkeys
            .into_iter()
            .map(|r| Hotkey {
                name: r.name,
                keysets: r.keysets,
                equipsets: Equipsets::new(r.equipsets, r.selected_equipset),
            })
            .collect();
        // Selection applies after pruning like in C++.
        Ok(Self::new(list, repr.selected_hotkey))
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::{
        gear::{EquipItem, FormRef, Gear, GearSlot},
        keys::Key,
    };

    fn set(id: u32) -> Equipset {
        Equipset::new(vec![EquipItem::Gear(Gear::new(GearSlot::Right, FormRef::new("a.esp", id)))])
    }

    fn hotkeys() -> Hotkeys {
        Hotkeys::new(
            vec![
                Hotkey {
                    name: "a".into(),
                    keysets: vec![KeyCombo::new(&[Key::Digit1], 1)],
                    equipsets: Equipsets::new(vec![set(1), set(2), set(3)], 0),
                },
                Hotkey { name: "empty".into(), ..Default::default() },
                Hotkey {
                    name: "b".into(),
                    keysets: vec![KeyCombo::new(&[Key::Digit2], 2)],
                    equipsets: Equipsets::new(vec![set(4), set(5)], 0),
                },
            ],
            None,
        )
    }

    #[test]
    fn prunes_empty_hotkeys() {
        assert_eq!(hotkeys().entries().len(), 2);
    }

    #[test]
    fn press_and_hold() {
        let mut hk = hotkeys();
        assert_eq!(hk.activate(0, Gesture::Press), Some(&set(1))); // newly selected: keep
        assert_eq!(hk.activate(0, Gesture::Press), Some(&set(2))); // cycle
        assert_eq!(hk.activate(1, Gesture::Press), Some(&set(4)));
        assert_eq!(hk.activate(0, Gesture::Press), Some(&set(2))); // remembered
        assert_eq!(hk.activate(0, Gesture::Hold), Some(&set(1))); // reset
        assert_eq!(hk.activate(0, Gesture::Hold), None); // already first
        assert_eq!(hk.activate(9, Gesture::Press), None);
    }

    #[test]
    fn selection_round_trip() {
        let mut hk = hotkeys();
        hk.activate(1, Gesture::Press);
        hk.activate(1, Gesture::Press);
        let sel = hk.selection();
        assert_eq!(sel, Selection { hotkey: Some(1), equipsets: vec![0, 1] });
        let mut other = hotkeys();
        other.apply_selection(&sel);
        assert_eq!(other.selected_equipset(), Some(&set(5)));
    }

    #[test]
    fn preset_json_round_trip() {
        let hk = hotkeys();
        let json = hk.to_preset_json();
        let back = Hotkeys::from_preset_json(&json).unwrap();
        assert_eq!(back, hk);
        assert_eq!(back.selected(), None);
    }

    #[test]
    fn reads_cpp_profile() {
        let json = r#"{"selected_hotkey":0,"hotkeys":[{"name":"x","keysets":[["LShift","1"]],
            "selected_equipset":1,"equipsets":[[{"slot":0,"unequip":true}],[{"slot":3,"mod":"Skyrim.esm","id":5}]]}]}"#;
        let hk = Hotkeys::from_preset_json(json).unwrap();
        assert_eq!(hk.selected(), Some(0));
        assert_eq!(hk.entries()[0].keysets, vec![KeyCombo::new(&[Key::LShift, Key::Digit1], 1)]);
        assert_eq!(hk.selected_equipset().unwrap().items()[0].slot(), GearSlot::Shout);
    }
}
