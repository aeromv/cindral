// SPDX-License-Identifier: MIT OR Apache-2.0

use std::fmt::Write;

use super::hud_style::hud_settings;
use crate::context::ModContext;
use crate::hud::{Anchor, HudContent, HudPlacement};
use crate::id::{ModCategory, ModId};
use crate::meta::ModMeta;
use crate::settings::{ModSettings, SettingDef, SettingKind};
use crate::traits::{BuiltinMod, HudSpec};

static META: ModMeta = ModMeta {
    id: ModId::new("status_bar"),
    name_key: "cindral.mods.status_bar.name",
    description_key: "cindral.mods.status_bar.desc",
    category: ModCategory::Hud,
    default_enabled: false,
};

const SETTINGS: &[SettingDef] = hud_settings![
    SettingDef {
        key: "toggle_sprint",
        label_key: "cindral.mods.status_bar.toggle_sprint",
        kind: SettingKind::Toggle { default: true },
    },
    SettingDef {
        key: "show_icon",
        label_key: "cindral.mods.status_bar.show_icon",
        kind: SettingKind::Toggle { default: true },
    },
    SettingDef {
        key: "walk",
        label_key: "cindral.mods.status_bar.walk",
        kind: SettingKind::Toggle { default: true }
    },
    SettingDef {
        key: "sneak",
        label_key: "cindral.mods.status_bar.sneak",
        kind: SettingKind::Toggle { default: true }
    },
    SettingDef {
        key: "sprint",
        label_key: "cindral.mods.status_bar.sprint",
        kind: SettingKind::Toggle { default: true }
    },
    SettingDef {
        key: "fly",
        label_key: "cindral.mods.status_bar.fly",
        kind: SettingKind::Toggle { default: true }
    },
];

pub(super) struct StatusBar;

impl BuiltinMod for StatusBar {
    fn meta(&self) -> &'static ModMeta {
        &META
    }
    fn settings(&self) -> &'static [SettingDef] {
        SETTINGS
    }
    fn hud(&self) -> Option<HudSpec> {
        Some(HudSpec {
            default_placement: HudPlacement::at(Anchor::TopLeft, 4.0, 16.0),
        })
    }
    fn draw(&self, ctx: &ModContext, settings: &ModSettings, out: &mut HudContent) {
        let [walking, sneaking, sprinting, flying] = ctx.movement;
        let status = if flying {
            ("fly", "Flying")
        } else if sneaking {
            ("sneak", "Sneaking")
        } else if sprinting {
            ("sprint", "Sprinting")
        } else if walking || ctx.sprint_latched {
            ("walk", "Walking")
        } else {
            return;
        };
        if settings.bool(status.0) {
            let icon = if settings.bool("show_icon") {
                crate::hud::HudIcon::Movement(match status.0 {
                    "sprint" => 1,
                    "sneak" => 2,
                    "fly" => 3,
                    _ => 0,
                })
            } else {
                crate::hud::HudIcon::None
            };
            let row = out.icon_line(icon, 0xffe9da);
            row.inline_detail = true;
            let line = &mut row.text;
            let _ = line.write_str(status.1);
            if ctx.sprint_latched && settings.bool("toggle_sprint") {
                line.push_str(" (Toggle Sprint)");
            }
        }
    }
}
