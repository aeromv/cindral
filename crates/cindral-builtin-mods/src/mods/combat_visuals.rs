// SPDX-License-Identifier: MIT OR Apache-2.0

//! Settings for visual effects rendered by the client.

use crate::id::{ModCategory, ModId};
use crate::meta::ModMeta;
use crate::settings::{SettingDef, SettingKind};
use crate::traits::BuiltinMod;

pub(super) struct VisualMod(&'static ModMeta, &'static [SettingDef]);

impl BuiltinMod for VisualMod {
    fn meta(&self) -> &'static ModMeta {
        self.0
    }
    fn settings(&self) -> &'static [SettingDef] {
        self.1
    }
}

pub(super) const IMPACT: VisualMod = VisualMod(
    &ModMeta {
        id: ModId::new("impact"),
        name_key: "cindral.mods.impact.name",
        description_key: "cindral.mods.impact.desc",
        category: ModCategory::Visual,
        default_enabled: false,
    },
    &[
        SettingDef {
            key: "source",
            label_key: "cindral.mods.impact.source",
            kind: SettingKind::Choice {
                options: &["pack", "cindral"],
                default: 0,
            },
        },
        SettingDef {
            key: "crit_color",
            label_key: "cindral.mods.impact.crit_color",
            kind: SettingKind::Color { default: "#f2904b" },
        },
        SettingDef {
            key: "magic_color",
            label_key: "cindral.mods.impact.magic_color",
            kind: SettingKind::Color { default: "#ac86ee" },
        },
        SettingDef {
            key: "crit_size",
            label_key: "cindral.mods.impact.crit_size",
            kind: SettingKind::Slider {
                min: 0.75,
                max: 2.0,
                step: 0.05,
                default: 1.25,
            },
        },
        SettingDef {
            key: "magic_size",
            label_key: "cindral.mods.impact.magic_size",
            kind: SettingKind::Slider {
                min: 0.75,
                max: 2.0,
                step: 0.05,
                default: 1.25,
            },
        },
        SettingDef {
            key: "density",
            label_key: "cindral.mods.impact.density",
            kind: SettingKind::Slider {
                min: 1.0,
                max: 1.5,
                step: 0.0625,
                default: 1.25,
            },
        },
    ],
);

pub(super) const TABLIST: VisualMod = VisualMod(
    &ModMeta {
        id: ModId::new("tablist"),
        name_key: "cindral.mods.tablist.name",
        description_key: "cindral.mods.tablist.desc",
        category: ModCategory::Hud,
        default_enabled: false,
    },
    &[
        SettingDef {
            key: "heads",
            label_key: "cindral.mods.tablist.heads",
            kind: SettingKind::Toggle { default: true },
        },
        SettingDef {
            key: "ping",
            label_key: "cindral.mods.tablist.ping",
            kind: SettingKind::Choice {
                options: &["bars", "number", "hidden"],
                default: 0,
            },
        },
        SettingDef {
            key: "opacity",
            label_key: "cindral.mods.tablist.opacity",
            kind: SettingKind::Slider {
                min: 0.0,
                max: 1.0,
                step: 0.05,
                default: 0.5,
            },
        },
        SettingDef {
            key: "count",
            label_key: "cindral.mods.tablist.count",
            kind: SettingKind::Toggle { default: false },
        },
    ],
);

pub(super) const ENVIRONMENT: VisualMod = VisualMod(
    &ModMeta {
        id: ModId::new("custom_environment"),
        name_key: "cindral.mods.custom_environment.name",
        description_key: "cindral.mods.custom_environment.desc",
        category: ModCategory::Visual,
        default_enabled: false,
    },
    &[
        SettingDef {
            key: "time",
            label_key: "cindral.mods.custom_environment.time",
            kind: SettingKind::Choice {
                options: &["server", "day", "sunset", "night"],
                default: 0,
            },
        },
        SettingDef {
            key: "weather",
            label_key: "cindral.mods.custom_environment.weather",
            kind: SettingKind::Choice {
                options: &["server", "clear"],
                default: 0,
            },
        },
    ],
);

pub(super) const DYNAMIC_LIGHTS: VisualMod = VisualMod(
    &ModMeta {
        id: ModId::new("dynamic_lights"),
        name_key: "cindral.mods.dynamic_lights.name",
        description_key: "cindral.mods.dynamic_lights.desc",
        category: ModCategory::Visual,
        default_enabled: false,
    },
    &[SettingDef {
        key: "quality",
        label_key: "cindral.mods.dynamic_lights.quality",
        kind: SettingKind::Choice {
            options: &["off", "fast", "fancy"],
            default: 0,
        },
    }],
);

pub(super) const LOW_FIRE: VisualMod = VisualMod(
    &ModMeta {
        id: ModId::new("low_fire"),
        name_key: "cindral.mods.low_fire.name",
        description_key: "cindral.mods.low_fire.desc",
        category: ModCategory::Visual,
        default_enabled: false,
    },
    &[],
);

pub(super) const SMALL_BOSS_BAR: VisualMod = VisualMod(
    &ModMeta {
        id: ModId::new("small_boss_bar"),
        name_key: "cindral.mods.small_boss_bar.name",
        description_key: "cindral.mods.small_boss_bar.desc",
        category: ModCategory::Hud,
        default_enabled: false,
    },
    &[],
);

pub(super) const CLEAR_WATER: VisualMod = VisualMod(
    &ModMeta {
        id: ModId::new("clear_water"),
        name_key: "cindral.mods.clear_water.name",
        description_key: "cindral.mods.clear_water.desc",
        category: ModCategory::Visual,
        default_enabled: false,
    },
    &[],
);

pub(super) const OWN_NICKNAME: VisualMod = VisualMod(
    &ModMeta {
        id: ModId::new("own_nickname"),
        name_key: "cindral.mods.own_nickname.name",
        description_key: "cindral.mods.own_nickname.desc",
        category: ModCategory::Visual,
        default_enabled: true,
    },
    &[],
);

pub(super) const HIDE_SCOREBOARD_SCORES: VisualMod = VisualMod(
    &ModMeta {
        id: ModId::new("hide_scoreboard_scores"),
        name_key: "cindral.mods.hide_scoreboard_scores.name",
        description_key: "cindral.mods.hide_scoreboard_scores.desc",
        category: ModCategory::Hud,
        default_enabled: false,
    },
    &[
        SettingDef {
            key: "hide_scores",
            label_key: "cindral.mods.hide_scoreboard_scores.hide_scores",
            kind: SettingKind::Toggle { default: true },
        },
        SettingDef {
            key: "scale",
            label_key: "cindral.mods.hide_scoreboard_scores.scale",
            kind: SettingKind::Slider {
                min: 0.5,
                max: 1.5,
                step: 0.05,
                default: 1.0,
            },
        },
    ],
);

pub(super) const HIDE_COORDINATES: VisualMod = VisualMod(
    &ModMeta {
        id: ModId::new("hide_coordinates"),
        name_key: "cindral.mods.hide_coordinates.name",
        description_key: "cindral.mods.hide_coordinates.desc",
        category: ModCategory::Hud,
        default_enabled: false,
    },
    &[],
);

pub(super) const HEALTH_DISPLAY: VisualMod = VisualMod(
    &ModMeta {
        id: ModId::new("health_display"),
        name_key: "cindral.mods.health_display.name",
        description_key: "cindral.mods.health_display.desc",
        category: ModCategory::Hud,
        default_enabled: false,
    },
    &[],
);

pub(super) const WORLDEDIT_CUI: VisualMod = VisualMod(
    &ModMeta {
        id: ModId::new("worldedit_cui"),
        name_key: "cindral.mods.worldedit_cui.name",
        description_key: "cindral.mods.worldedit_cui.desc",
        category: ModCategory::Visual,
        default_enabled: false,
    },
    &[],
);
