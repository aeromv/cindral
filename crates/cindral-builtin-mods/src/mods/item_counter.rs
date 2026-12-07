// SPDX-License-Identifier: MIT OR Apache-2.0

//! Counts the selected item across the whole inventory, or arrows when a bow
//! is selected. Which kinds it counts is a setting: throwables and arrows by
//! default. When the selected stack runs out the counter keeps showing what
//! is left of the item elsewhere, and a red 0 only once none is left.

use std::fmt::Write;

use crate::context::{AmmoKind, AmmoStack, ModContext};
use crate::hud::{Anchor, HudContent, HudIcon, HudPlacement};
use crate::id::{ModCategory, ModId};
use crate::meta::ModMeta;
use crate::settings::{ModSettings, SettingDef, SettingKind};
use crate::traits::{BuiltinMod, HudSpec};

static META: ModMeta = ModMeta {
    id: ModId::new("item_counter"),
    name_key: "cindral.mods.item_counter.name",
    description_key: "cindral.mods.item_counter.desc",
    category: ModCategory::Hud,
    default_enabled: false,
};

const SETTINGS: &[SettingDef] = &[
    SettingDef {
        key: "throwables",
        label_key: "cindral.mods.item_counter.throwables",
        kind: SettingKind::Toggle { default: true },
    },
    SettingDef {
        key: "arrows",
        label_key: "cindral.mods.item_counter.arrows",
        kind: SettingKind::Toggle { default: true },
    },
    SettingDef {
        key: "food",
        label_key: "cindral.mods.item_counter.food",
        kind: SettingKind::Toggle { default: false },
    },
    SettingDef {
        key: "drinks",
        label_key: "cindral.mods.item_counter.drinks",
        kind: SettingKind::Toggle { default: false },
    },
    SettingDef {
        key: "blocks",
        label_key: "cindral.mods.item_counter.blocks",
        kind: SettingKind::Toggle { default: false },
    },
];

const ZERO_NOTICE_MS: u64 = 750;

/// Whether the settings count items of `kind`.
fn counts(settings: &ModSettings, kind: AmmoKind) -> bool {
    settings.bool(match kind {
        AmmoKind::Throwable => "throwables",
        AmmoKind::Arrow => "arrows",
        AmmoKind::Food => "food",
        AmmoKind::Drink => "drinks",
        AmmoKind::Block => "blocks",
    })
}

#[derive(Default)]
pub(super) struct ItemCounter {
    slot: Option<u8>,
    stack: Option<AmmoStack>,
    zero_until: u64,
}

impl BuiltinMod for ItemCounter {
    fn meta(&self) -> &'static ModMeta {
        &META
    }

    fn settings(&self) -> &'static [SettingDef] {
        SETTINGS
    }

    fn hud(&self) -> Option<HudSpec> {
        Some(HudSpec {
            default_placement: HudPlacement::at(Anchor::BottomCenter, 106.0, -2.0),
        })
    }

    fn update(&mut self, ctx: &ModContext, settings: &ModSettings) {
        let ammo = ctx.ammo;
        if self.slot != Some(ammo.slot) {
            self.slot = Some(ammo.slot);
            self.stack = None;
        }
        let next = match ammo.stack {
            Some(stack) => Some(stack),
            // The selected stack ran out: keep counting the same item in the
            // rest of the inventory.
            None if ammo.empty => self.stack.map(|stack| AmmoStack {
                count: ammo.totals.count(stack.id, stack.damage),
                ..stack
            }),
            None => None,
        }
        .filter(|stack| counts(settings, stack.kind));
        if let Some(stack) = next {
            if stack.count == 0 && self.stack.map(|last| last.count) != Some(0) {
                self.zero_until = ctx.now_ms.saturating_add(ZERO_NOTICE_MS);
            }
        }
        self.stack = next;
    }

    fn draw(&self, ctx: &ModContext, _settings: &ModSettings, out: &mut HudContent) {
        let Some(stack) = self.stack else { return };
        if stack.count == 0 && ctx.now_ms >= self.zero_until {
            return;
        }
        let color = if stack.count == 0 { 0xff4545 } else { 0xffffff };
        let line = out.icon_line(
            HudIcon::Item {
                id: stack.id,
                damage: stack.damage,
            },
            color,
        );
        line.stacked_icon = true;
        let _ = write!(line.text, "{}", stack.count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AmmoContext, InventoryTotals};

    fn pearls(count: u32) -> Option<AmmoStack> {
        Some(AmmoStack {
            id: 368,
            damage: 0,
            count,
            kind: AmmoKind::Throwable,
        })
    }

    fn shown(
        counter: &ItemCounter,
        ctx: &ModContext,
        settings: &ModSettings,
    ) -> Option<(String, u32)> {
        let mut out = HudContent::default();
        counter.draw(ctx, settings, &mut out);
        out.lines()
            .first()
            .map(|line| (line.text.clone(), line.color))
    }

    #[test]
    fn a_finished_stack_keeps_counting_the_rest_of_the_inventory() {
        let mut counter = ItemCounter::default();
        let settings = ModSettings::defaults(SETTINGS);
        let mut ctx = ModContext::default();
        ctx.ammo.slot = 2;
        ctx.ammo.stack = pearls(64);
        counter.update(&ctx, &settings);
        assert_eq!(
            shown(&counter, &ctx, &settings),
            Some(("64".into(), 0xffffff))
        );
        // The selected 16 ran out; 48 are left in other slots.
        let mut totals = InventoryTotals::default();
        totals.add(368, 0, 48);
        ctx.ammo = AmmoContext {
            slot: 2,
            empty: true,
            stack: None,
            totals,
        };
        ctx.now_ms = 100;
        counter.update(&ctx, &settings);
        assert_eq!(
            shown(&counter, &ctx, &settings),
            Some(("48".into(), 0xffffff))
        );
        ctx.now_ms = 5_000;
        counter.update(&ctx, &settings);
        assert_eq!(
            shown(&counter, &ctx, &settings),
            Some(("48".into(), 0xffffff))
        );
    }

    #[test]
    fn the_last_one_shows_red_zero_once_and_never_follows_a_slot_switch() {
        let mut counter = ItemCounter::default();
        let settings = ModSettings::defaults(SETTINGS);
        let mut ctx = ModContext::default();
        ctx.ammo.slot = 2;
        ctx.ammo.stack = pearls(1);
        counter.update(&ctx, &settings);
        ctx.ammo.empty = true;
        ctx.ammo.stack = None;
        ctx.now_ms = 100;
        counter.update(&ctx, &settings);
        assert_eq!(
            shown(&counter, &ctx, &settings),
            Some(("0".into(), 0xff4545))
        );
        ctx.now_ms = 900;
        counter.update(&ctx, &settings);
        assert_eq!(shown(&counter, &ctx, &settings), None);
        ctx.ammo.slot = 3;
        counter.update(&ctx, &settings);
        assert!(counter.stack.is_none());
    }

    #[test]
    fn only_the_chosen_kinds_are_counted() {
        let mut counter = ItemCounter::default();
        let mut settings = ModSettings::defaults(SETTINGS);
        let mut ctx = ModContext::default();
        ctx.ammo.stack = Some(AmmoStack {
            id: 364,
            damage: 0,
            count: 30,
            kind: AmmoKind::Food,
        });
        counter.update(&ctx, &settings);
        assert_eq!(
            shown(&counter, &ctx, &settings),
            None,
            "food is off by default"
        );
        settings
            .set("food", &crate::settings::SettingValue::Bool(true))
            .expect("a toggle");
        counter.update(&ctx, &settings);
        assert_eq!(
            shown(&counter, &ctx, &settings),
            Some(("30".into(), 0xffffff))
        );
    }
}
