//! Equipsets: what one hotkey activation equips/unequips.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::gear::{EquipItem, Gear, GearSlot};

/// Gear to equip and slots to empty.
///
/// Invariants:
/// - at most one item per slot;
/// - items are in actuation order ([`actuation_index`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Equipset {
    items: Vec<EquipItem>,
}

/// Higher means later actuation (taking precedence over earlier items):
/// - unequip-left precedes equip-right because unequip-left removes 2h gear;
/// - equip-right precedes unequip-ammo because equipping a bow equips ammo.
fn actuation_index(item: &EquipItem) -> u8 {
    match (item, item.slot()) {
        (EquipItem::Gear(_), GearSlot::Left) => 0,
        (EquipItem::Unequip(_), GearSlot::Left) => 1,
        (EquipItem::Gear(_), GearSlot::Right) => 10,
        (EquipItem::Gear(_), GearSlot::Ammo) => 11,
        (EquipItem::Gear(_), GearSlot::Shout) => 12,
        (EquipItem::Unequip(_), GearSlot::Right) => 20,
        (EquipItem::Unequip(_), GearSlot::Ammo) => 21,
        (EquipItem::Unequip(_), GearSlot::Shout) => 22,
    }
}

impl Equipset {
    /// The first item of each slot is kept.
    pub fn new(items: Vec<EquipItem>) -> Self {
        let mut items = items;
        items.sort_by_key(EquipItem::slot); // stable: first of a slot wins
        items.dedup_by_key(|i| i.slot());
        items.sort_by_key(actuation_index);
        Self { items }
    }

    pub fn items(&self) -> &[EquipItem] {
        &self.items
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, slot: GearSlot) -> Option<&EquipItem> {
        self.items.iter().find(|i| i.slot() == slot)
    }

    pub fn gears(&self) -> impl Iterator<Item = &Gear> {
        self.items.iter().filter_map(EquipItem::gear)
    }
}

impl Serialize for Equipset {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.items.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Equipset {
    /// Invalid items are skipped (the C++ version discarded the whole set).
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let values = Vec::<serde_json::Value>::deserialize(deserializer)?;
        let items = values.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
        Ok(Self::new(items))
    }
}

/// An ordered list of equipsets with one selected.
///
/// Invariants: empty equipsets are pruned; `selected < len` unless empty
/// (then 0).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Equipsets {
    sets: Vec<Equipset>,
    selected: usize,
}

impl Equipsets {
    pub fn new(sets: Vec<Equipset>, selected: usize) -> Self {
        let mut sets = sets;
        // An empty equipset ignores every slot: cycling into it gives no feedback.
        sets.retain(|s| !s.is_empty());
        let selected = if selected < sets.len() { selected } else { 0 };
        Self { sets, selected }
    }

    pub fn sets(&self) -> &[Equipset] {
        &self.sets
    }

    pub fn is_empty(&self) -> bool {
        self.sets.is_empty()
    }

    pub fn len(&self) -> usize {
        self.sets.len()
    }

    pub fn selected_index(&self) -> usize {
        self.selected
    }

    pub fn selected(&self) -> Option<&Equipset> {
        self.sets.get(self.selected)
    }

    pub fn select(&mut self, index: usize) {
        if index < self.sets.len() {
            self.selected = index;
        }
    }

    pub fn select_first(&mut self) {
        self.selected = 0;
    }

    pub fn select_next(&mut self) {
        if !self.sets.is_empty() {
            self.selected = (self.selected + 1) % self.sets.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::gear::FormRef;

    fn gear(slot: GearSlot, id: u32) -> EquipItem {
        EquipItem::Gear(Gear::new(slot, FormRef::new("a.esp", id)))
    }

    #[test]
    fn orders_and_dedupes() {
        let es = Equipset::new(vec![
            EquipItem::Unequip(GearSlot::Ammo),
            gear(GearSlot::Right, 1),
            EquipItem::Unequip(GearSlot::Left),
            gear(GearSlot::Right, 2),
            gear(GearSlot::Shout, 3),
        ]);
        assert_eq!(
            es.items(),
            &[
                EquipItem::Unequip(GearSlot::Left),
                gear(GearSlot::Right, 1),
                gear(GearSlot::Shout, 3),
                EquipItem::Unequip(GearSlot::Ammo),
            ]
        );
    }

    #[test]
    fn cycles() {
        let one = Equipset::new(vec![gear(GearSlot::Left, 1)]);
        let two = Equipset::new(vec![gear(GearSlot::Left, 2)]);
        let mut sets = Equipsets::new(vec![one.clone(), Equipset::default(), two.clone()], 5);
        assert_eq!(sets.len(), 2);
        assert_eq!(sets.selected(), Some(&one));
        sets.select_next();
        assert_eq!(sets.selected(), Some(&two));
        sets.select_next();
        assert_eq!(sets.selected(), Some(&one));
        assert_eq!(Equipsets::default().selected(), None);
    }

    #[test]
    fn skips_invalid_items() {
        let es: Equipset =
            serde_json::from_str(r#"[{"slot":9},{"slot":0,"mod":"a.esp","id":1}]"#).unwrap();
        assert_eq!(es.items(), &[gear(GearSlot::Left, 1)]);
    }
}
