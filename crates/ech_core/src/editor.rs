//! Editable view model of [`Hotkeys`] for the UI.

use crate::{
    combo::KeyCombo,
    equipset::{Equipset, Equipsets},
    gear::{EquipItem, Gear, GearSlot},
    hotkeys::{Hotkey, Hotkeys},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotChoice {
    /// Equip the recorded gear.
    Gear,
    /// Leave the slot alone.
    Ignore,
    /// Empty the slot.
    Unequip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotUi {
    /// Kept when switching to Ignore/Unequip, so the choice can be undone.
    pub gear: Option<Gear>,
    pub choice: SlotChoice,
}

impl SlotUi {
    /// `Gear` only when there is gear.
    pub fn canonical_choice(&self) -> SlotChoice {
        if self.choice == SlotChoice::Gear && self.gear.is_none() {
            SlotChoice::Ignore
        } else {
            self.choice
        }
    }
}

/// One row of the equipset table: `slots[i]` is `GearSlot::ALL[i]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipsetUi {
    pub slots: [SlotUi; 4],
}

impl Default for EquipsetUi {
    fn default() -> Self {
        let slot = || SlotUi { gear: None, choice: SlotChoice::Ignore };
        Self { slots: [slot(), slot(), slot(), slot()] }
    }
}

impl EquipsetUi {
    pub fn from_equipset(es: &Equipset) -> Self {
        let mut ui = Self::default();
        for (slot, slot_ui) in GearSlot::ALL.iter().zip(&mut ui.slots) {
            match es.get(*slot) {
                Some(EquipItem::Gear(g)) => {
                    *slot_ui = SlotUi { gear: Some(g.clone()), choice: SlotChoice::Gear };
                }
                Some(EquipItem::Unequip(_)) => slot_ui.choice = SlotChoice::Unequip,
                None => {}
            }
        }
        ui
    }

    pub fn to_equipset(&self) -> Equipset {
        let items = GearSlot::ALL
            .iter()
            .zip(&self.slots)
            .filter_map(|(slot, s)| match s.canonical_choice() {
                SlotChoice::Gear => s.gear.clone().map(EquipItem::Gear),
                SlotChoice::Unequip => Some(EquipItem::Unequip(*slot)),
                SlotChoice::Ignore => None,
            })
            .collect();
        Equipset::new(items)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HotkeyUi {
    pub name: String,
    pub keysets: Vec<KeyCombo>,
    pub equipsets: Vec<EquipsetUi>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EditorModel {
    pub hotkeys: Vec<HotkeyUi>,
    /// Index of the hotkey shown on the right.
    pub focus: usize,
}

impl EditorModel {
    pub fn from_hotkeys(hotkeys: &Hotkeys) -> Self {
        let hotkeys = hotkeys
            .entries()
            .iter()
            .map(|hk| HotkeyUi {
                name: hk.name.clone(),
                keysets: hk.keysets.clone(),
                equipsets: hk.equipsets.sets().iter().map(EquipsetUi::from_equipset).collect(),
            })
            .collect();
        Self { hotkeys, focus: 0 }
    }

    /// Normalized hotkeys (empty keysets, equipsets and hotkeys are dropped).
    pub fn to_hotkeys(&self) -> Hotkeys {
        let list = self
            .hotkeys
            .iter()
            .map(|hk| Hotkey {
                name: hk.name.clone(),
                keysets: hk.keysets.clone(),
                equipsets: Equipsets::new(
                    hk.equipsets.iter().map(EquipsetUi::to_equipset).collect(),
                    0,
                ),
            })
            .collect();
        Hotkeys::new(list, None)
    }

    pub fn focused_mut(&mut self) -> Option<&mut HotkeyUi> {
        self.hotkeys.get_mut(self.focus)
    }

    pub fn add_hotkey(&mut self) {
        self.hotkeys.push(HotkeyUi::default());
        self.focus = self.hotkeys.len() - 1;
    }

    pub fn remove_hotkey(&mut self, index: usize) {
        if index >= self.hotkeys.len() {
            return;
        }
        self.hotkeys.remove(index);
        if index < self.focus || self.focus >= self.hotkeys.len() {
            self.focus = self.focus.saturating_sub(1);
        }
    }

    /// Swaps hotkeys `a` and `b`; focus follows the moved row.
    pub fn swap_hotkeys(&mut self, a: usize, b: usize) {
        if a < self.hotkeys.len() && b < self.hotkeys.len() {
            self.hotkeys.swap(a, b);
            self.focus = b;
        }
    }
}

/// Swaps two rows if both exist.
pub fn swap_rows<T>(rows: &mut [T], a: usize, b: usize) {
    if a < rows.len() && b < rows.len() {
        rows.swap(a, b);
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::{gear::FormRef, keys::Key};

    #[test]
    fn round_trip() {
        let es = Equipset::new(vec![
            EquipItem::Gear(Gear::new(GearSlot::Right, FormRef::new("a.esp", 1))),
            EquipItem::Unequip(GearSlot::Shout),
        ]);
        let hk = Hotkeys::new(
            vec![Hotkey {
                name: "n".into(),
                keysets: vec![KeyCombo::new(&[Key::Digit1], 1)],
                equipsets: Equipsets::new(vec![es.clone()], 0),
            }],
            None,
        );
        let mut model = EditorModel::from_hotkeys(&hk);
        assert_eq!(model.to_hotkeys(), hk);

        // Ignoring the gear keeps it for later.
        model.hotkeys[0].equipsets[0].slots[1].choice = SlotChoice::Ignore;
        assert_eq!(model.to_hotkeys().entries()[0].equipsets.sets()[0].items().len(), 1);
        model.hotkeys[0].equipsets[0].slots[1].choice = SlotChoice::Gear;
        assert_eq!(model.to_hotkeys(), hk);
    }

    #[test]
    fn focus_follows_edits() {
        let mut m = EditorModel::default();
        m.add_hotkey();
        m.add_hotkey();
        m.add_hotkey();
        assert_eq!(m.focus, 2);
        m.remove_hotkey(0);
        assert_eq!(m.focus, 1);
        m.swap_hotkeys(1, 0);
        assert_eq!(m.focus, 0);
        m.remove_hotkey(1);
        m.remove_hotkey(0);
        assert_eq!(m.focus, 0);
        assert!(m.hotkeys.is_empty());
    }
}
