// SPDX-License-Identifier: MIT OR Apache-2.0
//! Keystrokes: the movement keys and the mouse buttons as a grid of boxes that
//! light up while held, with the clicks per second under each button, as the
//! PvP clients show them.

use std::fmt::Write;

use super::cps::ClickWindow;
use super::hud_style::hud_settings;
use super::parse_color;
use crate::context::ModContext;
use crate::hud::{Anchor, HudContent, HudPlacement};
use crate::id::{ModCategory, ModId};
use crate::meta::ModMeta;
use crate::settings::{ModSettings, SettingDef, SettingKind};
use crate::traits::{BuiltinMod, HudSpec};

static META: ModMeta = ModMeta {
    id: ModId::new("keystrokes"),
    name_key: "cindral.mods.keystrokes.name",
    description_key: "cindral.mods.keystrokes.desc",
    category: ModCategory::Hud,
    default_enabled: false,
};

const SETTINGS: &[SettingDef] = hud_settings![
    SettingDef {
        key: "mouse",
        label_key: "cindral.mods.keystrokes.mouse",
        kind: SettingKind::Toggle { default: true },
    },
    SettingDef {
        key: "cps",
        label_key: "cindral.mods.keystrokes.cps",
        kind: SettingKind::Toggle { default: true },
    },
    SettingDef {
        key: "space",
        label_key: "cindral.mods.keystrokes.space",
        kind: SettingKind::Toggle { default: true },
    },
    SettingDef {
        key: "color",
        label_key: "cindral.mods.keystrokes.color",
        kind: SettingKind::Color { default: "#ffffff" },
    },
];

/// The side of a key box, in GUI units.
const KEY: f32 = 20.0;
/// The height of the mouse buttons with their clicks under the name.
const BUTTON: f32 = 22.0;
/// The gap between two boxes.
const GAP: f32 = 2.0;
/// The height of the space bar box.
const SPACE_HEIGHT: f32 = 11.0;
/// How long a key stays lit after it is let go, in milliseconds.
const FADE_MS: f32 = 140.0;

/// The keystrokes mod.
#[derive(Default)]
pub(super) struct Keystrokes {
    left: ClickWindow,
    right: ClickWindow,
    /// How lit each key is: forward, left, back, right, the two buttons, jump.
    light: [f32; 7],
    last_ms: u64,
}

/// The keys in the order of [`Keystrokes::light`].
fn held(ctx: &ModContext) -> [bool; 7] {
    let keys = ctx.keys;
    [
        keys.forward,
        keys.left,
        keys.back,
        keys.right,
        keys.attack,
        keys.use_item,
        keys.jump,
    ]
}

impl BuiltinMod for Keystrokes {
    fn meta(&self) -> &'static ModMeta {
        &META
    }

    fn settings(&self) -> &'static [SettingDef] {
        SETTINGS
    }

    fn hud(&self) -> Option<HudSpec> {
        Some(HudSpec {
            default_placement: HudPlacement::at(Anchor::BottomLeft, 4.0, -4.0),
        })
    }

    fn update(&mut self, ctx: &ModContext, _settings: &ModSettings) {
        self.left.record(ctx.now_ms, ctx.left_clicks);
        self.right.record(ctx.now_ms, ctx.right_clicks);
        let passed = ctx.now_ms.saturating_sub(self.last_ms) as f32 / FADE_MS;
        self.last_ms = ctx.now_ms;
        for (light, held) in self.light.iter_mut().zip(held(ctx)) {
            *light = if held {
                1.0
            } else {
                (*light - passed).max(0.0)
            };
        }
    }

    fn draw(&self, ctx: &ModContext, settings: &ModSettings, out: &mut HudContent) {
        let color = parse_color(settings.text("color"));
        let down = held(ctx);
        // A held key is lit at once, also before the first update.
        let light = |key: usize| if down[key] { 1.0 } else { self.light[key] };
        let step = KEY + GAP;
        let width = 3.0 * KEY + 2.0 * GAP;
        let places = [(step, 0.0), (0.0, step), (step, step), (2.0 * step, step)];
        for (key, ((x, y), name)) in places.into_iter().zip(['W', 'A', 'S', 'D']).enumerate() {
            out.cell([x, y, KEY, KEY], light(key), color)
                .text
                .push(name);
        }
        let mut y = 2.0 * step;
        if settings.bool("mouse") {
            let half = (width - GAP) / 2.0;
            let cps = settings.bool("cps") && !ctx.separate_click_readout;
            let height = if cps { BUTTON } else { KEY };
            let buttons = [
                (0.0, "LMB", 4, self.left.total),
                (half + GAP, "RMB", 5, self.right.total),
            ];
            for (x, name, key, clicks) in buttons {
                let cell = out.cell([x, y, half, height], light(key), color);
                cell.text.push_str(name);
                if cps {
                    // Writing into a `String` cannot fail.
                    let _ = write!(cell.detail, "{clicks}");
                }
            }
            y += height + GAP;
        }
        if settings.bool("space") {
            out.cell([0.0, y, width, SPACE_HEIGHT], light(6), color).bar = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::KeyState;
    use crate::mods::assert_reads_only_schema_keys;
    use crate::settings::SettingValue;

    fn draw(keystrokes: &Keystrokes, ctx: &ModContext, settings: &ModSettings) -> HudContent {
        let mut out = HudContent::default();
        keystrokes.draw(ctx, settings, &mut out);
        out
    }

    #[test]
    fn the_held_keys_light_up() {
        let ctx = ModContext {
            keys: KeyState {
                forward: true,
                attack: true,
                ..KeyState::default()
            },
            ..ModContext::default()
        };
        let out = draw(
            &Keystrokes::default(),
            &ctx,
            &ModSettings::defaults(SETTINGS),
        );
        let lit: Vec<_> = out
            .cells()
            .iter()
            .filter(|cell| cell.light > 0.0)
            .map(|cell| cell.text.as_str())
            .collect();
        assert_eq!(lit, ["W", "LMB"]);
        assert_eq!(out.cells().len(), 7, "WASD, two buttons, the space bar");
    }

    #[test]
    fn the_buttons_count_the_clicks_of_the_last_second() {
        let mut keystrokes = Keystrokes::default();
        let settings = ModSettings::defaults(SETTINGS);
        for (now_ms, left_clicks) in [(0, 2), (400, 3), (900, 1)] {
            keystrokes.update(
                &ModContext {
                    now_ms,
                    left_clicks,
                    ..ModContext::default()
                },
                &settings,
            );
        }
        let out = draw(&keystrokes, &ModContext::default(), &settings);
        assert_eq!(out.cells()[4].detail, "6");
        assert_eq!(out.cells()[5].detail, "0");
    }

    #[test]
    fn a_key_fades_after_it_is_let_go() {
        let mut keystrokes = Keystrokes::default();
        let settings = ModSettings::defaults(SETTINGS);
        let at = |now_ms, forward| ModContext {
            now_ms,
            keys: KeyState {
                forward,
                ..KeyState::default()
            },
            ..ModContext::default()
        };
        keystrokes.update(&at(1000, true), &settings);
        keystrokes.update(&at(1070, false), &settings);
        let half = draw(&keystrokes, &at(1070, false), &settings).cells()[0].light;
        assert!((half - 0.5).abs() < 1e-5, "{half}");
        keystrokes.update(&at(1200, false), &settings);
        let out = draw(&keystrokes, &at(1200, false), &settings);
        assert!(out.cells().iter().all(|cell| cell.light == 0.0));
    }

    #[test]
    fn the_rows_can_be_hidden() {
        let mut settings = ModSettings::defaults(SETTINGS);
        for key in ["mouse", "space"] {
            settings
                .set(key, &SettingValue::Bool(false))
                .expect("known key");
        }
        let out = draw(&Keystrokes::default(), &ModContext::default(), &settings);
        assert_eq!(out.cells().len(), 4);
        assert!(out.lines().is_empty());
    }

    #[test]
    fn reads_only_its_schema() {
        assert_reads_only_schema_keys(&Keystrokes::default(), &["mouse", "cps", "space", "color"]);
    }
}
