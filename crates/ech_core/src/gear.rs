//! Gear stored as plain data (plugin name + form ID), resolved to game forms
//! only when equipping. Unresolvable gear (missing plugin, another save's
//! dynamic forms) is therefore kept in presets instead of being dropped.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum GearSlot {
    #[default]
    /// 1h scrolls/spells/weapons, torches, shields.
    Left = 0,
    /// 1h/2h scrolls/spells/weapons.
    Right = 1,
    /// Arrows or bolts.
    Ammo = 2,
    /// Shouts and voice-equipped spells (powers).
    Shout = 3,
}

impl GearSlot {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Ammo, Self::Shout];

    pub fn from_index(i: usize) -> Option<Self> {
        Self::ALL.get(i).copied()
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// Groups of the equipset choice lists, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GearCategory {
    Weapon,
    Shield,
    Torch,
    Scroll,
    Destruction,
    Restoration,
    Conjuration,
    Alteration,
    Illusion,
    /// Spells of no school.
    Spell,
    Power,
    Shout,
    Ammo,
}

impl GearCategory {
    pub const ALL: [Self; 13] = [
        Self::Weapon,
        Self::Shield,
        Self::Torch,
        Self::Scroll,
        Self::Destruction,
        Self::Restoration,
        Self::Conjuration,
        Self::Alteration,
        Self::Illusion,
        Self::Spell,
        Self::Power,
        Self::Shout,
        Self::Ammo,
    ];
}

/// A form identified across load orders: `(plugin file name, local form ID)`.
/// An empty plugin means a dynamic form (`0xFF......`), where `id` is the full ID.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct FormRef {
    pub plugin: String,
    pub id: u32,
}

impl FormRef {
    pub fn new(plugin: impl Into<String>, id: u32) -> Self {
        Self { plugin: plugin.into(), id }
    }

    pub fn is_dynamic(&self) -> bool {
        self.plugin.is_empty()
    }
}

impl core::fmt::Display for FormRef {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if self.plugin.is_empty() {
            write!(f, "{:08X}", self.id)
        } else {
            write!(f, "{}|{:X}", self.plugin, self.id)
        }
    }
}

/// An item to equip into [`Gear::slot`].
///
/// Equality ignores [`Gear::name`], which is only a display cache.
#[derive(Debug, Clone, Default)]
pub struct Gear {
    pub slot: GearSlot,
    pub form: FormRef,
    /// Player-set custom name (only matches items renamed exactly so).
    /// Empty matches any name.
    pub extra_name: String,
    /// Custom enchantment (usually a dynamic form).
    pub extra_ench: Option<FormRef>,
    /// Base name at the time the gear was recorded, for display when the
    /// form cannot be resolved.
    pub name: String,
}

impl Gear {
    pub fn new(slot: GearSlot, form: FormRef) -> Self {
        Self { slot, form, ..Self::default() }
    }

    pub fn slot(&self) -> GearSlot {
        self.slot
    }

    /// Custom name, base name, or the form reference.
    pub fn display_name(&self) -> String {
        if !self.extra_name.is_empty() {
            self.extra_name.clone()
        } else if !self.name.is_empty() {
            self.name.clone()
        } else {
            self.form.to_string()
        }
    }
}

impl PartialEq for Gear {
    fn eq(&self, other: &Self) -> bool {
        self.slot() == other.slot()
            && self.form == other.form
            && self.extra_name == other.extra_name
            && self.extra_ench == other.extra_ench
    }
}
impl Eq for Gear {}

/// Equip a gear, or empty a slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EquipItem {
    Gear(Gear),
    Unequip(GearSlot),
}

impl EquipItem {
    pub fn slot(&self) -> GearSlot {
        match self {
            Self::Gear(g) => g.slot(),
            Self::Unequip(s) => *s,
        }
    }

    pub fn gear(&self) -> Option<&Gear> {
        match self {
            Self::Gear(g) => Some(g),
            Self::Unequip(_) => None,
        }
    }
}

/// JSON shape, compatible with the C++ Equipment Cycle Hotkeys.
#[derive(Serialize, Deserialize, Default)]
struct ItemRepr {
    slot: usize,
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    unequip: bool,
    #[serde(default, rename = "mod", skip_serializing_if = "String::is_empty")]
    plugin: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    id: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    extra_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    extra_ench_mod: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    extra_ench_id: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Serialize for EquipItem {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let repr = match self {
            Self::Unequip(slot) => ItemRepr { slot: slot.index(), unequip: true, ..Default::default() },
            Self::Gear(g) => {
                let (extra_ench_mod, extra_ench_id) = g
                    .extra_ench
                    .as_ref()
                    .map_or((String::new(), 0), |e| (e.plugin.clone(), e.id));
                ItemRepr {
                    slot: g.slot().index(),
                    unequip: false,
                    plugin: g.form.plugin.clone(),
                    id: g.form.id,
                    extra_name: g.extra_name.clone(),
                    extra_ench_mod,
                    extra_ench_id,
                    name: g.name.clone(),
                }
            }
        };
        repr.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for EquipItem {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;

        let r = ItemRepr::deserialize(deserializer)?;
        let slot = GearSlot::from_index(r.slot).ok_or_else(|| D::Error::custom("invalid slot"))?;
        if r.unequip {
            return Ok(Self::Unequip(slot));
        }
        if r.id == 0 {
            return Err(D::Error::custom("gear without form id"));
        }
        let extra_ench = (!r.extra_ench_mod.is_empty() || r.extra_ench_id != 0)
            .then(|| FormRef::new(r.extra_ench_mod, r.extra_ench_id));
        Ok(Self::Gear(Gear {
            slot,
            form: FormRef::new(r.plugin, r.id),
            extra_name: r.extra_name,
            extra_ench,
            name: r.name,
        }))
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn json_round_trip() {
        let mut g = Gear::new(GearSlot::Right, FormRef::new("Skyrim.esm", 0x12EB7));
        g.extra_ench = Some(FormRef::new("", 0xFF00_0801));
        g.name = "Iron Sword".into();
        let items = vec![EquipItem::Gear(g), EquipItem::Unequip(GearSlot::Ammo)];
        let json = serde_json::to_string(&items).unwrap();
        assert_eq!(
            json,
            r#"[{"slot":1,"mod":"Skyrim.esm","id":77495,"extra_ench_id":4278192129,"name":"Iron Sword"},{"slot":2,"unequip":true}]"#
        );
        let back: Vec<EquipItem> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, items);
    }

    #[test]
    fn rejects_bad_items() {
        assert!(serde_json::from_str::<EquipItem>(r#"{"slot":4,"unequip":true}"#).is_err());
        assert!(serde_json::from_str::<EquipItem>(r#"{"slot":0,"mod":"a.esp"}"#).is_err());
    }

    #[test]
    fn equality_ignores_display_name() {
        let a = Gear { name: "a".into(), ..Gear::new(GearSlot::Left, FormRef::new("x", 1)) };
        let b = Gear { name: "b".into(), ..a.clone() };
        assert_eq!(a, b);
    }
}
