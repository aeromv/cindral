// SPDX-License-Identifier: MIT OR Apache-2.0

use std::fmt::Write;

use super::hud_style::hud_settings_bare;
use crate::context::ModContext;
use crate::hud::{Anchor, HudContent, HudPlacement};
use crate::id::{ModCategory, ModId};
use crate::meta::ModMeta;
use crate::settings::{ModSettings, SettingDef, SettingKind};
use crate::traits::{BuiltinMod, HudSpec};

static META: ModMeta = ModMeta {
    id: ModId::new("info_bar"),
    name_key: "cindral.mods.info_bar.name",
    description_key: "cindral.mods.info_bar.desc",
    category: ModCategory::Hud,
    default_enabled: false,
};

const SETTINGS: &[SettingDef] = hud_settings_bare![
    SettingDef {
        key: "fps",
        label_key: "cindral.mods.info_bar.fps",
        kind: SettingKind::Toggle { default: true }
    },
    SettingDef {
        key: "position",
        label_key: "cindral.mods.info_bar.position",
        kind: SettingKind::Toggle { default: true }
    },
    SettingDef {
        key: "direction",
        label_key: "cindral.mods.info_bar.direction",
        kind: SettingKind::Toggle { default: true }
    },
    SettingDef {
        key: "cps",
        label_key: "cindral.mods.info_bar.cps",
        kind: SettingKind::Toggle { default: true }
    },
    SettingDef {
        key: "cps_mode",
        label_key: "cindral.mods.info_bar.cps_mode",
        kind: SettingKind::Choice {
            options: &["total", "left", "right", "split"],
            default: 0
        },
    },
];

#[derive(Default)]
pub(super) struct InfoBar {
    left: super::cps::ClickWindow,
    right: super::cps::ClickWindow,
}

impl BuiltinMod for InfoBar {
    fn meta(&self) -> &'static ModMeta {
        &META
    }
    fn settings(&self) -> &'static [SettingDef] {
        SETTINGS
    }
    fn hud(&self) -> Option<HudSpec> {
        Some(HudSpec {
            default_placement: HudPlacement::at(Anchor::TopLeft, 4.0, 4.0),
        })
    }
    fn update(&mut self, ctx: &ModContext, settings: &ModSettings) {
        if settings.bool("cps") {
            self.left.record(ctx.now_ms, ctx.left_clicks);
            self.right.record(ctx.now_ms, ctx.right_clicks);
        }
    }

    fn draw(&self, ctx: &ModContext, settings: &ModSettings, out: &mut HudContent) {
        let any_field = settings.bool("fps")
            || settings.bool("position")
            || settings.bool("direction")
            || settings.bool("cps");
        if !any_field {
            return;
        }
        let line = out.line(0xffe9da);
        let mut fields = false;
        let mut field = |value: std::fmt::Arguments<'_>| {
            if fields {
                line.push_str("  |  ");
            }
            let _ = line.write_fmt(value);
            fields = true;
        };
        if settings.bool("fps") {
            field(format_args!("{} FPS", ctx.fps));
        }
        if settings.bool("position") {
            let [x, y, z] = ctx.position.map(f64::floor);
            if ctx.hide_coordinates {
                field(format_args!("XYZ: ?, ?, ?"));
            } else {
                field(format_args!("XYZ: {x:.0}, {y:.0}, {z:.0}"));
            }
        }
        if settings.bool("direction") {
            field(format_args!("{}", super::coordinates::cardinal(ctx.yaw)));
        }
        if settings.bool("cps") {
            let (left, right) = (self.left.total, self.right.total);
            match settings.text("cps_mode") {
                "left" => field(format_args!("{left} CPS")),
                "right" => field(format_args!("{right} CPS")),
                "split" => field(format_args!("{left}/{right} CPS")),
                _ => field(format_args!("{} CPS", left.saturating_add(right))),
            };
        }
    }
}
