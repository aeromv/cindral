// SPDX-License-Identifier: MIT OR Apache-2.0

//! Counts only the selected item, or arrows when a bow is selected.

use std::fmt::Write;

use crate::context::{AmmoStack, ModContext};
use crate::hud::{Anchor, HudContent, HudIcon, HudPlacement};
use crate::id::{ModCategory, ModId};
use crate::meta::ModMeta;
use crate::settings::ModSettings;
use crate::traits::{BuiltinMod, HudSpec};

static META: ModMeta = ModMeta {
    id: ModId::new("item_counter"),
    name_key: "cindral.mods.item_counter.name",
    description_key: "cindral.mods.item_counter.desc",
    category: ModCategory::Hud,
    default_enabled: false,
};

const ZERO_NOTICE_MS: u64 = 750;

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

    fn hud(&self) -> Option<HudSpec> {
        Some(HudSpec {
            default_placement: HudPlacement::at(Anchor::BottomCenter, 106.0, -2.0),
        })
    }

    fn update(&mut self, ctx: &ModContext, _settings: &ModSettings) {
        let ammo = ctx.ammo;
        if self.slot != Some(ammo.slot) {
            self.slot = Some(ammo.slot);
            self.stack = None;
        }
        let next = ammo.stack.or_else(|| {
            if ammo.empty {
                self.stack.map(|stack| AmmoStack { count: 0, ..stack })
            } else {
                None
            }
        });
        if let Some(stack) = next {
            if stack.count == 0 && self.stack != next {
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
    use crate::AmmoContext;

    #[test]
    fn a_depleted_selected_stack_shows_red_zero_once_and_never_follows_a_slot_switch() {
        let mut counter = ItemCounter::default();
        let settings = ModSettings::defaults(&[]);
        let mut ctx = ModContext {
            ammo: AmmoContext {
                slot: 2,
                empty: false,
                stack: Some(AmmoStack {
                    id: 373,
                    damage: 16421,
                    count: 1,
                }),
            },
            ..Default::default()
        };
        counter.update(&ctx, &settings);
        ctx.ammo.empty = true;
        ctx.ammo.stack = None;
        ctx.now_ms = 100;
        counter.update(&ctx, &settings);
        let mut out = HudContent::default();
        counter.draw(&ctx, &settings, &mut out);
        assert_eq!(out.lines()[0].text, "0");
        assert_eq!(out.lines()[0].color, 0xff4545);
        ctx.now_ms = 900;
        counter.update(&ctx, &settings);
        let mut out = HudContent::default();
        counter.draw(&ctx, &settings, &mut out);
        assert!(out.is_empty());
        ctx.ammo.slot = 3;
        counter.update(&ctx, &settings);
        assert!(counter.stack.is_none());
    }
}
