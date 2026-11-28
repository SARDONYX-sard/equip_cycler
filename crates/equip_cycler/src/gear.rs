//! Game side of gear: reading what is equipped, resolving stored
//! [`FormRef`]s and equipping (port of the C++ `gear.h`).

use ech_core::{
    equipset::Equipset,
    gear::{EquipItem, FormRef, Gear, GearCategory, GearSlot},
};
use libskyrim::{
    re::{
        Actor, ActorEquipManager, ActorValue, BGSEquipSlot, Delivery, EquipOptions, ExtraCharge,
        ExtraDataList, ExtraDataType, ExtraEnchantment, ExtraHealth, ExtraTextDisplayData,
        FormCastable, FormType, MagicItem, PlayerCharacter, ScrollItem, SpellItem, SpellType,
        TESBoundObject, TESDataHandler, TESForm, TESObjectARMO, TESObjectREFR, TESObjectWEAP,
        TESShout,
    },
    skse_debug,
};

const EQUP_RIGHT_HAND: u32 = 0x13F42;
const EQUP_LEFT_HAND: u32 = 0x13F43;
const EQUP_VOICE: u32 = 0x25BEE;
const WEAP_DUMMY: u32 = 0x20163;

fn lookup_id(id: u32) -> *mut TESForm {
    TESForm::lookup_by_id(id).unwrap_or(core::ptr::null_mut())
}

/// Resolves a stored form reference in the current game.
pub fn resolve(r: &FormRef) -> Option<&'static mut TESForm> {
    let form = if r.plugin.is_empty() {
        lookup_id(r.id)
    } else {
        let dh = TESDataHandler::get_singleton(false);
        let dh = unsafe { dh.as_ref() }?;
        dh.lookup_form(r.id, &r.plugin)
    };
    unsafe { form.as_mut() }
}

/// `(plugin, local ID)`, or `("", full ID)` for dynamic forms.
pub fn form_ref(form: &TESForm) -> FormRef {
    let file = form.get_file(0);
    match unsafe { file.as_ref() } {
        Some(file) => FormRef::new(file.get_filename_as_str(), form.get_local_form_id()),
        None => FormRef::new("", form.get_form_id()),
    }
}

/// C++ `form->As<T>()` for form classes: checked by form type, then a static
/// cast. Valid because these classes start with `TESForm` (primary base at
/// offset 0); components at other offsets are read through fields instead.
fn form_as<T: FormCastable>(form: &TESForm) -> Option<&T> {
    form.is(T::TARGET_FORM_TYPE).then(|| unsafe { &*core::ptr::from_ref(form).cast::<T>() })
}

/// Spells and scrolls (`ScrollItem` derives from `SpellItem`, but its form
/// type is `Scroll`).
fn as_spell(form: &TESForm) -> Option<&SpellItem> {
    form_as::<SpellItem>(form).or_else(|| form_as::<ScrollItem>(form).map(|scroll| &scroll.base))
}

fn as_weapon(form: &TESForm) -> Option<&TESObjectWEAP> {
    form_as::<TESObjectWEAP>(form)
}

fn as_shield(form: &TESForm) -> Option<&TESObjectARMO> {
    form_as::<TESObjectARMO>(form).filter(|a| a.biped_object_form.is_shield())
}

fn is_two_handed_weapon(form: &TESForm) -> bool {
    as_weapon(form).is_some_and(|w| {
        w.is_two_handed_axe() || w.is_two_handed_sword() || w.is_bow() || w.is_crossbow()
    })
}

fn is_voice_spell(spell: &SpellItem) -> bool {
    unsafe { spell.equip_type.equip_slot.as_ref() }.is_some_and(|s| {
        unsafe { &*(core::ptr::from_ref(s).cast::<TESForm>()) }.get_form_id() == EQUP_VOICE
    })
}

fn spell_is_two_handed(spell: &SpellItem) -> bool {
    spell.base.is_two_handed()
}

/// The slot `form` goes to; `prefer_left` only matters for 1h items.
pub fn expected_slot(form: &TESForm, prefer_left: bool) -> Option<GearSlot> {
    match form.get_form_type() {
        FormType::Ammo => Some(GearSlot::Ammo),
        FormType::Shout => Some(GearSlot::Shout),
        FormType::Light => Some(GearSlot::Left),
        FormType::Armor => as_shield(form).map(|_| GearSlot::Left),
        FormType::Weapon => Some(if !prefer_left || is_two_handed_weapon(form) {
            GearSlot::Right
        } else {
            GearSlot::Left
        }),
        FormType::Spell | FormType::Scroll => {
            let spell = as_spell(form)?;
            Some(if is_voice_spell(spell) {
                GearSlot::Shout
            } else if !prefer_left || spell_is_two_handed(spell) {
                GearSlot::Right
            } else {
                GearSlot::Left
            })
        }
        _ => None,
    }
}

/// Player-set name and custom enchantment of an extra list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Extra {
    name: String,
    ench: Option<FormRef>,
}

impl Extra {
    fn of(xl: Option<&ExtraDataList>) -> Self {
        let Some(xl) = xl else {
            return Self::default();
        };
        let mut extra = Self::default();
        if let Some(text) = unsafe { xl.get_by_type_typed::<ExtraTextDisplayData>().as_ref() }
            && text.owner_instance == ExtraTextDisplayData::owner_instance_custom_name()
        {
            let full = text.display_name.as_str();
            let len = text.custom_name_length as usize;
            extra.name = full.get(..len).unwrap_or(full).to_owned();
        }
        if let Some(ench) = unsafe { xl.get_by_type_typed::<ExtraEnchantment>().as_ref() }
            && let Some(form) = unsafe { ench.enchantment.cast::<TESForm>().as_ref() }
        {
            extra.ench = Some(form_ref(form));
        }
        extra
    }
}

/// Builds the stored form of an equipped item.
fn new_gear(form: &TESForm, prefer_left: bool, extra: Extra) -> Option<Gear> {
    let slot = expected_slot(form, prefer_left)?;
    let name = form.get_name_as_str().to_owned();
    let mut gear = Gear::new(slot, form_ref(form));
    if extra.name != name {
        gear.extra_name = extra.name;
    }
    gear.extra_ench = extra.ench;
    gear.name = name;
    Some(gear)
}

fn gear_matches(gear: &Gear, extra: &Extra) -> bool {
    gear.extra_ench == extra.ench && (gear.extra_name.is_empty() || gear.extra_name == extra.name)
}

pub fn player_actor() -> Option<&'static mut Actor> {
    unsafe { PlayerCharacter::get_singleton().cast::<Actor>().as_mut() }
}

/// The player's inventory changes (`TESObjectREFR::GetInventoryChanges`).
fn inventory_changes(actor: &Actor) -> Option<&'static libskyrim::re::InventoryChanges> {
    let refr = core::ptr::from_ref(actor).cast_mut().cast::<TESObjectREFR>();
    unsafe { (*refr).get_inventory_changes(false).as_ref() }
}

fn as_refr(actor: &Actor) -> &'static TESObjectREFR {
    unsafe { &*(core::ptr::from_ref(actor).cast::<TESObjectREFR>()) }
}

/// Non-null extra lists of the inventory entry of `obj`, and the total count
/// (inventory changes plus the base container).
fn inventory_of(actor: &Actor, obj: *mut TESBoundObject) -> (i32, Vec<*mut ExtraDataList>) {
    let refr = as_refr(actor);
    let mut count = 0;
    let mut xls = Vec::new();
    let mut leveled = false;
    if let Some(changes) = inventory_changes(actor)
        && let Some(entries) = unsafe { changes.entry_list.as_ref() }
    {
        for &entry in entries.iter() {
            let Some(entry) = (unsafe { entry.as_ref() }) else {
                continue;
            };
            if entry.object != obj {
                continue;
            }
            count += entry.count_delta;
            leveled = entry.is_leveled();
            if let Some(lists) = unsafe { entry.extra_lists.as_ref() } {
                xls.extend(lists.iter().copied().filter(|xl| !xl.is_null()));
            }
        }
    }
    if !leveled && let Some(container) = unsafe { refr.get_container().as_mut() } {
        container.for_each_container_object(|entry| {
            if entry.obj == obj {
                count += entry.count;
            }
            libskyrim::re::BSContainerForEachResult::Continue
        });
    }
    (count, xls)
}

fn xl_count(xls: &[*mut ExtraDataList]) -> i32 {
    xls.iter().filter_map(|xl| unsafe { xl.as_ref() }).map(ExtraDataList::get_count).sum()
}

fn xl_health(xl: *mut ExtraDataList) -> f32 {
    unsafe { xl.as_ref() }
        .and_then(|xl| unsafe { xl.get_by_type_typed::<ExtraHealth>().as_ref() })
        .map_or(1.0, |h| h.health)
}

fn xl_ench_charge(xl: *mut ExtraDataList) -> f32 {
    let Some(xl) = (unsafe { xl.as_ref() }) else {
        return f32::NEG_INFINITY;
    };
    let Some(ench) = (unsafe { xl.get_by_type_typed::<ExtraEnchantment>().as_ref() }) else {
        return f32::NEG_INFINITY;
    };
    unsafe { xl.get_by_type_typed::<ExtraCharge>().as_ref() }
        .map_or(ench.charge as f32, |c| c.charge)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Worn {
    Any,
    Unworn,
    Right,
    Left,
}

fn xl_matches(gear: &Gear, xl: *mut ExtraDataList, worn: Worn) -> bool {
    let Some(list) = (unsafe { xl.as_ref() }) else {
        return false;
    };
    if !gear_matches(gear, &Extra::of(Some(list))) {
        return false;
    }
    let is_worn = list.has_type(ExtraDataType::Worn);
    let is_worn_left = list.has_type(ExtraDataType::WornLeft);
    match worn {
        Worn::Any => true,
        Worn::Unworn => !is_worn && !is_worn_left,
        Worn::Right => is_worn,
        Worn::Left => is_worn_left,
    }
}

fn first_xl(gear: &Gear, xls: &[*mut ExtraDataList], worn: &[Worn]) -> *mut ExtraDataList {
    worn.iter()
        .find_map(|&w| xls.iter().copied().find(|&xl| xl_matches(gear, xl, w)))
        .unwrap_or(core::ptr::null_mut())
}

/// Count of matching inventory items and the matching extra lists, best
/// first (tempering, then enchantment charge).
fn matching_inventory(
    gear: &Gear,
    actor: &Actor,
    obj: *mut TESBoundObject,
) -> (i32, Vec<*mut ExtraDataList>) {
    let (count, mut xls) = inventory_of(actor, obj);
    let count_without_xl = count - xl_count(&xls);
    xls.retain(|&xl| xl_matches(gear, xl, Worn::Any));
    xls.sort_by(|&a, &b| xl_ench_charge(b).total_cmp(&xl_ench_charge(a)));
    xls.sort_by(|&a, &b| xl_health(b).total_cmp(&xl_health(a)));
    let mut matched = xl_count(&xls);
    if gear.extra_name.is_empty() && gear.extra_ench.is_none() {
        matched += count_without_xl;
    }
    (matched, xls)
}

fn equip_slot_form(slot: GearSlot) -> *const BGSEquipSlot {
    let id = match slot {
        GearSlot::Left => EQUP_LEFT_HAND,
        GearSlot::Right => EQUP_RIGHT_HAND,
        GearSlot::Shout => EQUP_VOICE,
        GearSlot::Ammo => return core::ptr::null(),
    };
    lookup_id(id).cast::<BGSEquipSlot>()
}

const NO_QUEUE_SOUND: EquipOptions =
    EquipOptions { queue_equip: false, force_equip: false, play_sounds: true, apply_now: true };
const SILENT_NOW: EquipOptions =
    EquipOptions { queue_equip: false, force_equip: false, play_sounds: false, apply_now: true };

fn unequip_hand(aem: &mut ActorEquipManager, actor: *mut Actor, left: bool) {
    let slot = equip_slot_form(if left { GearSlot::Left } else { GearSlot::Right });
    let dummy = lookup_id(WEAP_DUMMY).cast::<TESBoundObject>();
    if slot.is_null() || dummy.is_null() {
        libskyrim::skse_error!("unequip failed: cannot look up the hand slot or the dummy weapon");
        return;
    }
    aem.equip_object(actor, dummy, core::ptr::null_mut(), 1, slot, SILENT_NOW);
    aem.unequip_object(actor, dummy, core::ptr::null_mut(), 1, slot, SILENT_NOW);
}

/// Empties `slot`.
pub fn unequip_slot(aem: &mut ActorEquipManager, actor: &mut Actor, slot: GearSlot) {
    let actor_ptr: *mut Actor = actor;
    match slot {
        GearSlot::Left => unequip_hand(aem, actor_ptr, true),
        GearSlot::Right => unequip_hand(aem, actor_ptr, false),
        GearSlot::Ammo => {
            let ammo = as_refr(actor).get_current_ammo();
            if !ammo.is_null() {
                aem.unequip_object(
                    actor_ptr,
                    ammo.cast(),
                    core::ptr::null_mut(),
                    1,
                    core::ptr::null(),
                    EquipOptions::DEFAULT,
                );
            }
        }
        GearSlot::Shout => {
            let power = actor.get_actor_runtime_data().selected_power;
            let Some(form) = (unsafe { power.as_ref() }) else {
                return;
            };
            if form.is(FormType::Shout) {
                aem.unequip_shout(actor_ptr, power.cast::<TESShout>());
            } else if let Some(spell) = as_spell(form) {
                aem.unequip_spell(actor_ptr, core::ptr::from_ref(spell).cast_mut(), 2);
            }
        }
    }
    skse_debug!("{slot:?} unequipped");
}

/// Equips `gear` when the player has it. Returns false when it is missing.
pub fn equip(aem: &mut ActorEquipManager, actor: &mut Actor, gear: &Gear) -> bool {
    let Some(form) = resolve(&gear.form) else {
        skse_debug!("{:?} ignored: {} not found", gear.slot(), gear.form);
        return false;
    };
    let actor_ptr: *mut Actor = actor;
    let obj = core::ptr::from_mut(form).cast::<TESBoundObject>();
    let slot = equip_slot_form(gear.slot());
    let ty = form.get_form_type();

    let done = match (gear.slot(), ty) {
        (GearSlot::Left | GearSlot::Right, FormType::Scroll) => {
            let (count, xls) = matching_inventory(gear, actor, obj);
            if count <= 0 {
                false
            } else {
                if count == 1 {
                    if gear.slot() == GearSlot::Left
                        && !first_xl(gear, &xls, &[Worn::Right]).is_null()
                    {
                        unequip_slot(aem, actor, GearSlot::Right);
                    } else if gear.slot() == GearSlot::Right
                        && !first_xl(gear, &xls, &[Worn::Left]).is_null()
                    {
                        unequip_slot(aem, actor, GearSlot::Left);
                    }
                }
                aem.equip_object(actor_ptr, obj, core::ptr::null_mut(), 1, slot, NO_QUEUE_SOUND);
                true
            }
        }
        (GearSlot::Left | GearSlot::Right | GearSlot::Shout, FormType::Spell) => {
            let spell = core::ptr::from_mut(form).cast::<SpellItem>();
            if actor.has_spell(spell) {
                aem.equip_spell(actor_ptr, spell, slot);
                true
            } else {
                false
            }
        }
        (GearSlot::Left | GearSlot::Right, FormType::Weapon) => {
            let (mut count, mut xls) = matching_inventory(gear, actor, obj);
            if count > 0 {
                if count == 1 {
                    if gear.slot() == GearSlot::Left
                        && !first_xl(gear, &xls, &[Worn::Right]).is_null()
                    {
                        unequip_slot(aem, actor, GearSlot::Right);
                        (count, xls) = matching_inventory(gear, actor, obj);
                    } else if gear.slot() == GearSlot::Right
                        && !first_xl(gear, &xls, &[Worn::Left]).is_null()
                    {
                        unequip_slot(aem, actor, GearSlot::Left);
                        (count, xls) = matching_inventory(gear, actor, obj);
                    }
                }
                let xl = if count - xl_count(&xls) > 0 {
                    core::ptr::null_mut() // matches an item without extra list
                } else if gear.slot() == GearSlot::Left {
                    first_xl(gear, &xls, &[Worn::Left, Worn::Unworn])
                } else {
                    first_xl(gear, &xls, &[Worn::Right, Worn::Unworn])
                };
                aem.equip_object(actor_ptr, obj, xl, 1, slot, NO_QUEUE_SOUND);
            }
            count > 0
        }
        (GearSlot::Left, FormType::Light) => {
            let ok = matching_inventory(gear, actor, obj).0 > 0;
            if ok {
                aem.equip_object(
                    actor_ptr,
                    obj,
                    core::ptr::null_mut(),
                    1,
                    core::ptr::null(),
                    EquipOptions::DEFAULT,
                );
            }
            ok
        }
        (GearSlot::Left, FormType::Armor) => match as_shield(form) {
            Some(armor) => {
                let (count, xls) = matching_inventory(gear, actor, obj);
                if count > 0 {
                    let xl = first_xl(gear, &xls, &[Worn::Any]);
                    aem.equip_object(
                        actor_ptr,
                        obj,
                        xl,
                        1,
                        armor.equip_type.equip_slot,
                        EquipOptions::DEFAULT,
                    );
                }
                count > 0
            }
            None => false,
        },
        (GearSlot::Ammo, FormType::Ammo) => {
            let count = matching_inventory(gear, actor, obj).0;
            if count > 0 {
                aem.equip_object(
                    actor_ptr,
                    obj,
                    core::ptr::null_mut(),
                    count as u32,
                    core::ptr::null(),
                    EquipOptions::DEFAULT,
                );
            }
            count > 0
        }
        (GearSlot::Shout, FormType::Shout) => {
            let shout = core::ptr::from_mut(form).cast::<TESShout>();
            if actor.has_shout(shout) {
                aem.equip_shout(actor_ptr, shout);
                true
            } else {
                false
            }
        }
        _ => false,
    };
    if done {
        skse_debug!("{:?} equipped {}", gear.slot(), gear.form);
    } else {
        skse_debug!("{:?} ignored: {} not in inventory", gear.slot(), gear.form);
    }
    done
}

/// Applies `equipset` to the player. Returns the gear that was equipped.
pub fn apply(equipset: &Equipset) -> Vec<Gear> {
    let (Some(aem), Some(actor)) =
        (unsafe { ActorEquipManager::get_singleton().as_mut() }, player_actor())
    else {
        return Vec::new();
    };
    let mut equipped = Vec::new();
    for item in equipset.items() {
        match item {
            EquipItem::Gear(g) => {
                if equip(aem, actor, g) {
                    equipped.push(g.clone());
                }
            }
            EquipItem::Unequip(slot) => unequip_slot(aem, actor, *slot),
        }
    }
    equipped
}

fn equipped_hand_item(actor: &Actor, left: bool) -> Option<Gear> {
    let form = unsafe { actor.get_equipped_object(left).as_ref() }?;
    match form.get_form_type() {
        FormType::Scroll | FormType::Spell => {
            let spell = as_spell(form)?;
            if left && spell_is_two_handed(spell) {
                return None;
            }
            new_gear(form, left, Extra::default())
        }
        FormType::Weapon => {
            if left && is_two_handed_weapon(form) {
                return None;
            }
            let entry = unsafe { actor.get_equipped_entry_data(left).as_ref() }?;
            if !entry.is_worn() {
                return None;
            }
            let xl = unsafe { entry.extra_lists.as_ref() }
                .and_then(|lists| lists.iter().copied().find(|xl| !xl.is_null()))
                .and_then(|xl| unsafe { xl.as_ref() });
            new_gear(form, left, Extra::of(xl))
        }
        FormType::Light if left => new_gear(form, true, Extra::default()),
        _ => None,
    }
}

/// The worn shield, with its extra data.
fn equipped_shield(actor: &Actor) -> Option<Gear> {
    let changes = inventory_changes(actor)?;
    let entries = unsafe { changes.entry_list.as_ref() }?;
    for &entry in entries.iter() {
        let Some(entry) = (unsafe { entry.as_ref() }) else {
            continue;
        };
        let Some(form) = (unsafe { entry.object.cast::<TESForm>().as_ref() }) else {
            continue;
        };
        if as_shield(form).is_none() {
            continue;
        }
        let Some(lists) = (unsafe { entry.extra_lists.as_ref() }) else {
            continue;
        };
        for &xl in lists.iter() {
            if let Some(list) = unsafe { xl.as_ref() }
                && (list.has_type(ExtraDataType::Worn) || list.has_type(ExtraDataType::WornLeft))
            {
                return new_gear(form, true, Extra::of(Some(list)));
            }
        }
    }
    None
}

/// What the player has in `slot`.
pub fn equipped_gear(actor: &Actor, slot: GearSlot) -> Option<Gear> {
    match slot {
        GearSlot::Left => equipped_hand_item(actor, true).or_else(|| equipped_shield(actor)),
        GearSlot::Right => equipped_hand_item(actor, false),
        GearSlot::Ammo => {
            let ammo = as_refr(actor).get_current_ammo();
            new_gear(unsafe { ammo.cast::<TESForm>().as_ref() }?, false, Extra::default())
        }
        GearSlot::Shout => {
            let power = actor.get_actor_runtime_data().selected_power;
            new_gear(unsafe { power.as_ref() }?, false, Extra::default())
        }
    }
}

/// The player's current gear as an equipset (empty slots are ignored).
pub fn equipped_equipset() -> Option<Equipset> {
    let actor = player_actor()?;
    let items = GearSlot::ALL
        .iter()
        .filter_map(|&s| equipped_gear(actor, s))
        .map(EquipItem::Gear)
        .collect();
    Some(Equipset::new(items))
}

/// Current name of `gear`, `None` when its form is not in this game.
pub fn gear_name(gear: &Gear) -> Option<String> {
    let form = resolve(&gear.form)?;
    let name = form.get_name_as_str();
    Some(if name.is_empty() { "???".to_owned() } else { name.to_owned() })
}

/// Every inventory item: `(object, total count, extra lists)`.
fn full_inventory(actor: &Actor) -> Vec<(*mut TESBoundObject, i32, Vec<*mut ExtraDataList>)> {
    let mut items: Vec<(*mut TESBoundObject, i32, Vec<*mut ExtraDataList>, bool)> = Vec::new();
    if let Some(changes) = inventory_changes(actor)
        && let Some(entries) = unsafe { changes.entry_list.as_ref() }
    {
        for &entry in entries.iter() {
            let Some(entry) = (unsafe { entry.as_ref() }) else {
                continue;
            };
            if entry.object.is_null() {
                continue;
            }
            let xls = unsafe { entry.extra_lists.as_ref() }
                .map(|lists| lists.iter().copied().filter(|xl| !xl.is_null()).collect())
                .unwrap_or_default();
            items.push((entry.object, entry.count_delta, xls, entry.is_leveled()));
        }
    }
    if let Some(container) = unsafe { as_refr(actor).get_container().as_mut() } {
        container.for_each_container_object(|entry| {
            match items.iter_mut().find(|i| i.0 == entry.obj) {
                Some(item) if !item.3 => item.1 += entry.count,
                Some(_) => {}
                None if !entry.obj.is_null() => {
                    items.push((entry.obj, entry.count, Vec::new(), false))
                }
                None => {}
            }
            libskyrim::re::BSContainerForEachResult::Continue
        });
    }
    items.into_iter().map(|(o, c, x, _)| (o, c, x)).collect()
}

/// Spells and shouts the player knows: `(spells, shouts)`.
fn known_magic(actor: &Actor) -> (Vec<*mut SpellItem>, Vec<*mut TESShout>) {
    let mut spells: Vec<*mut SpellItem> =
        unsafe { actor.get_actor_runtime_data().added_spells.as_slice() }.to_vec();
    let mut shouts = Vec::new();
    if let Some(npc) = unsafe { actor.get_actor_base().as_ref() }
        && let Some(data) = unsafe { npc.actor_base.spell_list.actor_effects.as_ref() }
    {
        if !data.spells.is_null() {
            spells.extend_from_slice(unsafe {
                core::slice::from_raw_parts(data.spells, data.num_spells as usize)
            });
        }
        if !data.shouts.is_null() {
            shouts.extend_from_slice(unsafe {
                core::slice::from_raw_parts(data.shouts, data.num_shouts as usize)
            });
        }
    }
    spells.retain(|s| !s.is_null());
    shouts.retain(|s| !s.is_null());
    (spells, shouts)
}

/// School of a spell's costliest effect.
fn spell_category(spell: &SpellItem) -> GearCategory {
    if matches!(
        spell.data.spell_type,
        SpellType::Power | SpellType::LesserPower | SpellType::VoicePower
    ) {
        return GearCategory::Power;
    }
    let magic: &MagicItem = &spell.base;
    let skill = unsafe { magic.get_costliest_effect_item(Delivery::None, false).as_ref() }
        .and_then(|effect| unsafe { effect.base_effect.as_ref() })
        .map(|setting| setting.get_magick_skill());
    match skill {
        Some(ActorValue::Destruction) => GearCategory::Destruction,
        Some(ActorValue::Restoration) => GearCategory::Restoration,
        Some(ActorValue::Conjuration) => GearCategory::Conjuration,
        Some(ActorValue::Alteration) => GearCategory::Alteration,
        Some(ActorValue::Illusion) => GearCategory::Illusion,
        _ => GearCategory::Spell,
    }
}

fn item_category(form: &TESForm) -> GearCategory {
    match form.get_form_type() {
        FormType::Armor => GearCategory::Shield,
        FormType::Light => GearCategory::Torch,
        FormType::Scroll => GearCategory::Scroll,
        FormType::Ammo => GearCategory::Ammo,
        _ => GearCategory::Weapon,
    }
}

/// What the player could put into `slot`: owned weapons/shields/torches/
/// scrolls/ammo (one entry per custom name/enchantment) and known spells,
/// powers and shouts, with their group.
///
/// Only gear whose slot is `slot` is listed, so two-handed weapons and
/// spells (always the right hand) never show up for the left hand.
pub fn candidates(slot: GearSlot) -> Vec<(Gear, GearCategory)> {
    let Some(actor) = player_actor() else {
        return Vec::new();
    };
    let left = slot == GearSlot::Left;
    let mut out: Vec<(Gear, GearCategory)> = Vec::new();
    let mut push = |gear: Option<Gear>, cat: GearCategory| {
        if let Some(g) = gear
            && g.slot() == slot
            && !out.iter().any(|(o, _)| *o == g)
        {
            out.push((g, cat));
        }
    };

    for (obj, count, xls) in full_inventory(actor) {
        if count <= 0 {
            continue;
        }
        let Some(form) = (unsafe { obj.cast::<TESForm>().as_ref() }) else {
            continue;
        };
        if !matches!(
            form.get_form_type(),
            FormType::Weapon
                | FormType::Armor
                | FormType::Light
                | FormType::Scroll
                | FormType::Ammo
        ) {
            continue;
        }
        let cat = item_category(form);
        if count - xl_count(&xls) > 0 {
            push(new_gear(form, left, Extra::default()), cat);
        }
        for xl in xls {
            push(new_gear(form, left, Extra::of(unsafe { xl.as_ref() })), cat);
        }
    }

    let (spells, shouts) = known_magic(actor);
    for spell in spells {
        // Only castable spells and powers (not abilities, diseases, ...).
        let castable = unsafe { spell.as_ref() }.is_some_and(|s| {
            matches!(
                s.data.spell_type,
                SpellType::Spell
                    | SpellType::Power
                    | SpellType::LesserPower
                    | SpellType::VoicePower
            )
        });
        if !castable {
            continue;
        }
        if let (Some(form), Some(s)) =
            (unsafe { spell.cast::<TESForm>().as_ref() }, unsafe { spell.as_ref() })
        {
            push(new_gear(form, left, Extra::default()), spell_category(s));
        }
    }
    for shout in shouts {
        if let Some(form) = unsafe { shout.cast::<TESForm>().as_ref() } {
            push(new_gear(form, false, Extra::default()), GearCategory::Shout);
        }
    }
    out
}
