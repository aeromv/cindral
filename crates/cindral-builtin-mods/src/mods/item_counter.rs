// SPDX-License-Identifier: MIT OR Apache-2.0

//! Ammo Display: how many of an item you carry, in the whole inventory.
//!
//! **Held item** (the default) counts what you hold, by kind: throwables and
//! arrows by default, food, drinks and blocks when turned on. A bow shows the
//! arrows. A throwable or a drink you used up or put away stays on screen
//! with what is left for a few seconds (`hide_after`), unless you pick up
//! another counted item, which takes its place at once; arrows, food and
//! blocks disappear as soon as you stop holding them.
//!
//! **Always** counts one chosen item, such as healing potions, all the time,
//! like the item counter of the big PvP clients.

use std::fmt::Write;

use super::hud_style::hud_settings_bare;
use super::parse_color;
use crate::context::{AmmoKind, AmmoStack, InventoryTotals, ModContext};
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

/// The items the Always mode can count, in menu order.
const ALWAYS_ITEMS: &[&str] = &[
    "healing",
    "ender_pearl",
    "golden_apple",
    "arrow",
    "soup",
    "snowball",
];

const SETTINGS: &[SettingDef] = hud_settings_bare![
    SettingDef {
        key: "mode",
        label_key: "cindral.mods.item_counter.mode",
        kind: SettingKind::Choice {
            options: &["held", "always"],
            default: 0,
        },
    },
    SettingDef {
        key: "always_item",
        label_key: "cindral.mods.item_counter.always_item",
        kind: SettingKind::Choice {
            options: ALWAYS_ITEMS,
            default: 0,
        },
    },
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
        key: "drinks",
        label_key: "cindral.mods.item_counter.drinks",
        kind: SettingKind::Toggle { default: false },
    },
    SettingDef {
        key: "food",
        label_key: "cindral.mods.item_counter.food",
        kind: SettingKind::Toggle { default: false },
    },
    SettingDef {
        key: "blocks",
        label_key: "cindral.mods.item_counter.blocks",
        kind: SettingKind::Toggle { default: false },
    },
    SettingDef {
        key: "hide_after",
        label_key: "cindral.mods.item_counter.hide_after",
        kind: SettingKind::Slider {
            min: 0.0,
            max: 10.0,
            step: 0.5,
            default: 3.0,
        },
    },
    SettingDef {
        key: "warn_empty",
        label_key: "cindral.mods.item_counter.warn_empty",
        kind: SettingKind::Toggle { default: true },
    },
    SettingDef {
        key: "low_at",
        label_key: "cindral.mods.item_counter.low_at",
        kind: SettingKind::Slider {
            min: 0.0,
            max: 32.0,
            step: 1.0,
            default: 0.0,
        },
    },
    SettingDef {
        key: "color",
        label_key: "cindral.mods.item_counter.color",
        kind: SettingKind::Color { default: "#ffffff" },
    },
];

/// The colour of a count at zero.
const EMPTY_COLOR: u32 = 0xff_4545;
/// The colour of a count at or under `low_at`.
const LOW_COLOR: u32 = 0xff_aa00;

/// The 1.8 item ids the Always mode looks for.
const POTION: i16 = 373;
const ENDER_PEARL: i16 = 368;
const GOLDEN_APPLE: i16 = 322;
const ARROW: i16 = 262;
const MUSHROOM_STEW: i16 = 282;
const SNOWBALL: i16 = 332;
/// A splash potion of healing II, the icon when none is carried.
const HEALING_II_SPLASH: i16 = 16_421;

/// Whether `damage` is a splash potion of healing (any level): effect 5 in
/// the low bits, the splash bit set.
fn is_healing_splash(damage: i16) -> bool {
    damage & 0x4000 != 0 && damage & 0xF == 5
}

/// The count of the Always item `name` and the stack to show for it.
fn always_stack(name: &str, totals: &InventoryTotals) -> AmmoStack {
    let (icon, kind): ((i16, i16), AmmoKind) = match name {
        "ender_pearl" => ((ENDER_PEARL, 0), AmmoKind::Throwable),
        "golden_apple" => ((GOLDEN_APPLE, 0), AmmoKind::Food),
        "arrow" => ((ARROW, 0), AmmoKind::Arrow),
        "soup" => ((MUSHROOM_STEW, 0), AmmoKind::Food),
        "snowball" => ((SNOWBALL, 0), AmmoKind::Throwable),
        _ => ((POTION, HEALING_II_SPLASH), AmmoKind::Throwable),
    };
    let (count, first) = totals.count_where(|id, damage| match name {
        "healing" | "" => id == POTION && is_healing_splash(damage),
        _ => id == icon.0,
    });
    let (id, damage) = first.unwrap_or(icon);
    AmmoStack {
        id,
        damage,
        count,
        kind,
    }
}

/// Whether the settings count items of `kind` you hold.
fn counts(settings: &ModSettings, kind: AmmoKind) -> bool {
    settings.bool(match kind {
        AmmoKind::Throwable => "throwables",
        AmmoKind::Arrow => "arrows",
        AmmoKind::Food => "food",
        AmmoKind::Drink => "drinks",
        AmmoKind::Block => "blocks",
    })
}

/// Whether an item of `kind` stays on screen for a moment once you stop
/// holding it: what you throw or drink in a fight, not arrows (they belong
/// to the bow), food or blocks.
fn lingers(kind: AmmoKind) -> bool {
    matches!(kind, AmmoKind::Throwable | AmmoKind::Drink)
}

#[derive(Default)]
pub(super) struct ItemCounter {
    /// What the counter shows.
    shown: Option<AmmoStack>,
    /// When a lingering count disappears, once the item is no longer held.
    hide_at: Option<u64>,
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
        let ammo = &ctx.ammo;
        if settings.text("mode") == "always" {
            self.shown = Some(always_stack(settings.text("always_item"), &ammo.totals));
            self.hide_at = None;
            return;
        }
        if let Some(held) = ammo.stack.filter(|stack| counts(settings, stack.kind)) {
            // A counted item in the hand replaces whatever was shown.
            self.shown = Some(held);
            self.hide_at = None;
            return;
        }
        let Some(last) = self.shown else { return };
        let hide_ms = (settings.number("hide_after").max(0.0) * 1000.0) as u64;
        if !lingers(last.kind) || hide_ms == 0 {
            self.shown = None;
            self.hide_at = None;
            return;
        }
        let hide_at = *self
            .hide_at
            .get_or_insert(ctx.now_ms.saturating_add(hide_ms));
        self.shown = (ctx.now_ms < hide_at).then(|| AmmoStack {
            count: ammo.totals.count(last.id, last.damage),
            ..last
        });
        if self.shown.is_none() {
            self.hide_at = None;
        }
    }

    fn draw(&self, _ctx: &ModContext, settings: &ModSettings, out: &mut HudContent) {
        let Some(stack) = self.shown else { return };
        let low_at = settings.number("low_at").max(0.0) as u32;
        let color = if stack.count == 0 {
            if !settings.bool("warn_empty") {
                return;
            }
            EMPTY_COLOR
        } else if stack.count <= low_at {
            LOW_COLOR
        } else {
            parse_color(settings.text("color"))
        };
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
    use crate::settings::SettingValue;
    use crate::AmmoContext;

    fn stack(id: i16, damage: i16, count: u32, kind: AmmoKind) -> AmmoStack {
        AmmoStack {
            id,
            damage,
            count,
            kind,
        }
    }

    fn heals(count: u32) -> AmmoStack {
        stack(POTION, HEALING_II_SPLASH, count, AmmoKind::Throwable)
    }

    fn totals(items: &[(i16, i16, u32)]) -> InventoryTotals {
        let mut totals = InventoryTotals::default();
        for &(id, damage, count) in items {
            totals.add(id, damage, count);
        }
        totals
    }

    /// The counter after an update at `now_ms` with `held` in the hand and
    /// `inventory` in the slots: the text and colour shown, if any.
    fn step(
        counter: &mut ItemCounter,
        settings: &ModSettings,
        now_ms: u64,
        held: Option<AmmoStack>,
        inventory: &[(i16, i16, u32)],
    ) -> Option<(String, u32)> {
        let ctx = ModContext {
            now_ms,
            ammo: AmmoContext {
                slot: 0,
                empty: held.is_none(),
                stack: held,
                totals: totals(inventory),
            },
            ..Default::default()
        };
        counter.update(&ctx, settings);
        let mut out = HudContent::default();
        counter.draw(&ctx, settings, &mut out);
        out.lines()
            .first()
            .map(|line| (line.text.clone(), line.color))
    }

    fn shows(text: &str) -> Option<(String, u32)> {
        Some((text.to_owned(), 0xff_ffff))
    }

    #[test]
    fn a_thrown_heal_counts_down_and_the_count_stays_three_seconds() {
        let mut counter = ItemCounter::default();
        let settings = ModSettings::defaults(SETTINGS);
        let pots = |n| [(POTION, HEALING_II_SPLASH, n)];
        assert_eq!(
            step(&mut counter, &settings, 0, Some(heals(5)), &pots(5)),
            shows("5")
        );
        assert_eq!(
            step(&mut counter, &settings, 100, Some(heals(4)), &pots(4)),
            shows("4")
        );
        // The slot is empty now; three heals are left elsewhere.
        assert_eq!(
            step(&mut counter, &settings, 200, None, &pots(3)),
            shows("3")
        );
        assert_eq!(
            step(&mut counter, &settings, 3_100, None, &pots(3)),
            shows("3")
        );
        assert_eq!(step(&mut counter, &settings, 3_200, None, &pots(3)), None);
    }

    #[test]
    fn another_counted_item_replaces_a_lingering_count_at_once() {
        let mut counter = ItemCounter::default();
        let settings = ModSettings::defaults(SETTINGS);
        step(&mut counter, &settings, 0, Some(heals(2)), &[]);
        assert!(step(&mut counter, &settings, 10, None, &[]).is_some());
        let pearl = stack(ENDER_PEARL, 0, 16, AmmoKind::Throwable);
        assert_eq!(
            step(&mut counter, &settings, 20, Some(pearl), &[]),
            shows("16")
        );
    }

    #[test]
    fn the_last_heal_shows_a_red_zero_until_it_hides() {
        let mut counter = ItemCounter::default();
        let mut settings = ModSettings::defaults(SETTINGS);
        step(&mut counter, &settings, 0, Some(heals(1)), &[]);
        assert_eq!(
            step(&mut counter, &settings, 10, None, &[]),
            Some(("0".to_owned(), EMPTY_COLOR))
        );
        settings
            .set("warn_empty", &SettingValue::Bool(false))
            .expect("a toggle");
        assert_eq!(step(&mut counter, &settings, 20, None, &[]), None);
    }

    #[test]
    fn a_drink_lingers_like_a_throwable_when_drinks_are_counted() {
        let mut counter = ItemCounter::default();
        let mut settings = ModSettings::defaults(SETTINGS);
        let speed = stack(POTION, 8_226, 2, AmmoKind::Drink);
        assert_eq!(
            step(&mut counter, &settings, 0, Some(speed), &[]),
            None,
            "off by default"
        );
        settings
            .set("drinks", &SettingValue::Bool(true))
            .expect("a toggle");
        assert_eq!(
            step(&mut counter, &settings, 0, Some(speed), &[]),
            shows("2")
        );
        assert_eq!(
            step(&mut counter, &settings, 500, None, &[(POTION, 8_226, 1)]),
            shows("1")
        );
    }

    #[test]
    fn arrows_and_food_disappear_as_soon_as_they_are_put_away() {
        let mut counter = ItemCounter::default();
        let mut settings = ModSettings::defaults(SETTINGS);
        settings
            .set("food", &SettingValue::Bool(true))
            .expect("a toggle");
        let arrows = stack(ARROW, 0, 64, AmmoKind::Arrow);
        assert_eq!(
            step(&mut counter, &settings, 0, Some(arrows), &[]),
            shows("64")
        );
        assert_eq!(
            step(&mut counter, &settings, 10, None, &[(ARROW, 0, 64)]),
            None
        );
        let steak = stack(364, 0, 30, AmmoKind::Food);
        assert_eq!(
            step(&mut counter, &settings, 20, Some(steak), &[]),
            shows("30")
        );
        assert_eq!(
            step(&mut counter, &settings, 30, None, &[(364, 0, 29)]),
            None
        );
    }

    #[test]
    fn hide_after_zero_hides_at_once() {
        let mut counter = ItemCounter::default();
        let mut settings = ModSettings::defaults(SETTINGS);
        settings
            .set("hide_after", &SettingValue::Number(0.0))
            .expect("a slider");
        step(&mut counter, &settings, 0, Some(heals(3)), &[]);
        assert_eq!(step(&mut counter, &settings, 10, None, &[]), None);
    }

    #[test]
    fn always_counts_every_healing_splash_whatever_is_held() {
        let mut counter = ItemCounter::default();
        let mut settings = ModSettings::defaults(SETTINGS);
        settings
            .set("mode", &SettingValue::Text("always".into()))
            .expect("a choice");
        let inventory = [
            (POTION, 16_421, 20),
            (POTION, 16_389, 3),
            (POTION, 8_226, 2),
            (ENDER_PEARL, 0, 16),
        ];
        let sword = None;
        assert_eq!(
            step(&mut counter, &settings, 0, sword, &inventory),
            shows("23")
        );
        assert_eq!(
            step(&mut counter, &settings, 0, sword, &[]),
            Some(("0".to_owned(), EMPTY_COLOR))
        );
        settings
            .set("always_item", &SettingValue::Text("ender_pearl".into()))
            .expect("a choice");
        assert_eq!(
            step(&mut counter, &settings, 0, sword, &inventory),
            shows("16")
        );
    }

    #[test]
    fn a_low_count_turns_amber() {
        let mut counter = ItemCounter::default();
        let mut settings = ModSettings::defaults(SETTINGS);
        settings
            .set("low_at", &SettingValue::Number(4.0))
            .expect("a slider");
        assert_eq!(
            step(&mut counter, &settings, 0, Some(heals(4)), &[]),
            Some(("4".to_owned(), LOW_COLOR))
        );
        assert_eq!(
            step(&mut counter, &settings, 0, Some(heals(5)), &[]),
            shows("5")
        );
    }
}
