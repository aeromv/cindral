// SPDX-License-Identifier: MIT OR Apache-2.0

//! Turns what the session knows (the inventory, the potion effects) into the
//! plain facts the built-in mods read from their [`ModContext`]
//! (`cindral_builtin_mods`). Pure functions: the window passes the data in.
//!
//! [`ModContext`]: cindral_builtin_mods::ModContext

use cindral_builtin_mods::{
    AmmoContext, AmmoKind, AmmoStack, ArmorPiece, EffectInfo, InventoryTotals, MAX_EFFECTS,
};
use cindral_game::inventory::HOTBAR_START;
use cindral_game::items;
use cindral_game::server::effects::ActiveEffect;
use cindral_protocol::packets::play::ItemStack;

/// The window slots of the worn armor in the player window, helmet first
/// (MCP `ContainerPlayer`: slots 5 to 8 hold armor piece 3 to 0).
const ARMOR_SLOTS: std::ops::Range<usize> = 5..9;

/// The duration marker of an endless effect, as the mods expect it.
const ENDLESS_TICKS: i32 = 32_767;

/// The armor shown for `stack`: its name and durability, `None` for an empty
/// slot or an id the item table does not know.
fn piece(stack: &ItemStack) -> Option<ArmorPiece> {
    let def = items::lookup(i32::from(stack.item_id))?;
    Some(ArmorPiece {
        name: def.name,
        damage: stack.damage,
        max_damage: def.max_damage,
    })
}

/// The four armor pieces worn (helmet first) and the item in the hand, from
/// the 45 slots of the player window and the selected hotbar slot.
#[must_use]
pub fn equipment(
    slots: &[Option<ItemStack>],
    selected: u8,
) -> ([Option<ArmorPiece>; 4], Option<ArmorPiece>) {
    let worn = |slot: usize| slots.get(slot).and_then(Option::as_ref).and_then(piece);
    let armor = std::array::from_fn(|index| worn(ARMOR_SLOTS.start + index));
    let held = worn(HOTBAR_START + usize::from(selected.min(8)));
    (armor, held)
}

/// Item ids of the 1.8 registry the item counter looks for.
const BOW: i16 = 261;
const ARROW: i16 = 262;
const GOLDEN_APPLE: i16 = 322;
const SNOWBALL: i16 = 332;
const MILK_BUCKET: i16 = 335;
const EGG: i16 = 344;
const ENDER_PEARL: i16 = 368;
const POTION: i16 = 373;
const EXPERIENCE_BOTTLE: i16 = 384;
/// The damage bit of a splash potion.
const SPLASH: i16 = 0x4000;

/// What the item counter counts for a held `id` with `damage`: the item
/// counted (arrows for a bow) and its kind, `None` for anything else.
fn counted(id: i16, damage: i16) -> Option<(i16, i16, AmmoKind)> {
    Some(match id {
        BOW => (ARROW, 0, AmmoKind::Arrow),
        ARROW => (ARROW, 0, AmmoKind::Arrow),
        ENDER_PEARL | SNOWBALL | EGG | EXPERIENCE_BOTTLE => (id, damage, AmmoKind::Throwable),
        POTION if damage & SPLASH != 0 => (id, damage, AmmoKind::Throwable),
        POTION | MILK_BUCKET => (id, damage, AmmoKind::Drink),
        GOLDEN_APPLE => (id, damage, AmmoKind::Food),
        1..=255 => (id, damage, AmmoKind::Block),
        _ if items::food_value(i32::from(id), damage).is_some() => (id, damage, AmmoKind::Food),
        _ => return None,
    })
}

/// The selected hotbar slot, what the item counter counts for it, and the
/// count of every item of the main inventory and hotbar.
pub fn ammo_context(slots: &[Option<ItemStack>], slot: u8) -> AmmoContext {
    let slot = slot.min(8);
    let mut totals = InventoryTotals::default();
    for stack in slots.iter().skip(9).take(36).flatten() {
        totals.add(
            stack.item_id,
            stack.damage,
            u32::from(stack.stack_size.max(0).unsigned_abs()),
        );
    }
    let held = slots
        .get(HOTBAR_START + usize::from(slot))
        .and_then(Option::as_ref);
    let stack = held
        .and_then(|held| counted(held.item_id, held.damage))
        .map(|(id, damage, kind)| AmmoStack {
            id,
            damage,
            count: totals.count(id, damage),
            kind,
        });
    AmmoContext {
        slot,
        empty: held.is_none(),
        stack,
        totals,
    }
}

/// The time of the computer as hour, minute and second; UTC where the local
/// time zone is not known (only Windows asks the system).
#[must_use]
#[allow(unsafe_code)]
pub fn local_time() -> [u8; 3] {
    #[cfg(windows)]
    {
        let mut time = windows_sys::Win32::Foundation::SYSTEMTIME {
            wYear: 0,
            wMonth: 0,
            wDayOfWeek: 0,
            wDay: 0,
            wHour: 0,
            wMinute: 0,
            wSecond: 0,
            wMilliseconds: 0,
        };
        // SAFETY: `GetLocalTime` only writes the structure it is given.
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut time) };
        [time.wHour, time.wMinute, time.wSecond].map(|part| u8::try_from(part).unwrap_or(0))
    }
    #[cfg(not(windows))]
    {
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let of_day = seconds % 86_400;
        [of_day / 3600, of_day / 60 % 60, of_day % 60].map(|part| part as u8)
    }
}

/// The active effects as the mods read them, in id order; effects past
/// [`MAX_EFFECTS`] are left out (the game has 23 kinds, so none is).
#[must_use]
pub fn effects(active: &[ActiveEffect]) -> [Option<EffectInfo>; MAX_EFFECTS] {
    let mut out = [None; MAX_EFFECTS];
    for (slot, effect) in out.iter_mut().zip(active) {
        *slot = Some(EffectInfo {
            id: effect.effect_id,
            amplifier: effect.amplifier,
            ticks: if effect.max_duration {
                ENDLESS_TICKS
            } else {
                effect.duration
            },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(item_id: i16, damage: i16) -> ItemStack {
        ItemStack {
            item_id,
            stack_size: 1,
            damage,
            nbt: None,
        }
    }

    #[test]
    fn the_armor_is_read_helmet_first_and_the_held_item_from_the_hotbar() {
        let mut slots: Vec<Option<ItemStack>> = vec![None; 45];
        slots[5] = Some(stack(310, 13)); // diamond helmet
        slots[8] = Some(stack(309, 0)); // iron boots
        slots[HOTBAR_START + 2] = Some(stack(276, 61)); // diamond sword
        let (armor, held) = equipment(&slots, 2);
        assert_eq!(
            armor[0],
            Some(ArmorPiece {
                name: "diamond_helmet",
                damage: 13,
                max_damage: 363
            })
        );
        assert_eq!(armor[1], None);
        assert_eq!(armor[3].map(|p| p.name), Some("iron_boots"));
        assert_eq!(
            held,
            Some(ArmorPiece {
                name: "diamond_sword",
                damage: 61,
                max_damage: 1561
            })
        );
    }

    #[test]
    fn an_unknown_item_or_a_short_slot_list_shows_nothing() {
        let slots = vec![Some(stack(9999, 0))];
        assert_eq!(equipment(&slots, 0), ([None; 4], None));
    }

    fn many(item_id: i16, damage: i16, stack_size: i8) -> Option<ItemStack> {
        Some(ItemStack {
            stack_size,
            ..stack(item_id, damage)
        })
    }

    #[test]
    fn the_counter_counts_every_stack_and_sorts_items_by_kind() {
        let mut slots: Vec<Option<ItemStack>> = vec![None; 45];
        slots[HOTBAR_START] = many(368, 0, 16);
        slots[9] = many(368, 0, 16);
        slots[20] = many(368, 0, 5);
        slots[HOTBAR_START + 1] = many(261, 3, 1);
        slots[10] = many(262, 0, 64);
        slots[HOTBAR_START + 2] = many(373, 16_421, 1);
        slots[HOTBAR_START + 3] = many(373, 8_229, 1);
        slots[HOTBAR_START + 4] = many(364, 0, 30);
        slots[HOTBAR_START + 5] = many(276, 0, 1);
        let held = |slot| {
            ammo_context(&slots, slot)
                .stack
                .map(|s| (s.id, s.count, s.kind))
        };
        assert_eq!(held(0), Some((368, 37, AmmoKind::Throwable)));
        assert_eq!(held(1), Some((262, 64, AmmoKind::Arrow)));
        assert_eq!(held(2), Some((373, 1, AmmoKind::Throwable)));
        assert_eq!(held(3), Some((373, 1, AmmoKind::Drink)));
        assert_eq!(held(4), Some((364, 30, AmmoKind::Food)));
        assert_eq!(held(5), None);
        slots[HOTBAR_START] = None;
        let context = ammo_context(&slots, 0);
        assert!(context.empty);
        assert_eq!(context.totals.count(368, 0), 21);
    }

    #[test]
    fn effects_keep_their_ticks_and_mark_the_endless_ones() {
        let active = [
            ActiveEffect {
                effect_id: 1,
                amplifier: 1,
                duration: 1660,
                show_particles: true,
                max_duration: false,
            },
            ActiveEffect {
                effect_id: 12,
                amplifier: 0,
                duration: 5,
                show_particles: true,
                max_duration: true,
            },
        ];
        let out = effects(&active);
        assert_eq!(
            out[0],
            Some(EffectInfo {
                id: 1,
                amplifier: 1,
                ticks: 1660
            })
        );
        assert_eq!(out[1].map(|e| e.ticks), Some(32_767));
        assert_eq!(out[2], None);
    }
}
