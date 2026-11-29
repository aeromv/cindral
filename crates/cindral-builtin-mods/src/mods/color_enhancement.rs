// SPDX-License-Identifier: MIT OR Apache-2.0

//! Settings for the world color grade applied by the renderer.

use crate::id::{ModCategory, ModId};
use crate::meta::ModMeta;
use crate::settings::{SettingDef, SettingKind};
use crate::traits::BuiltinMod;

pub(super) struct ColorEnhancement;

static META: ModMeta = ModMeta {
    id: ModId::new("color_enhancement"),
    name_key: "cindral.mods.color_enhancement.name",
    description_key: "cindral.mods.color_enhancement.desc",
    category: ModCategory::Visual,
    default_enabled: false,
};

const fn slider(
    key: &'static str,
    label_key: &'static str,
    min: f32,
    max: f32,
    default: f32,
) -> SettingDef {
    SettingDef {
        key,
        label_key,
        kind: SettingKind::Slider {
            min,
            max,
            step: 0.01,
            default,
        },
    }
}

const SETTINGS: &[SettingDef] = &[
    slider(
        "saturation",
        "cindral.mods.color_enhancement.saturation",
        0.0,
        1.5,
        1.10,
    ),
    slider(
        "contrast",
        "cindral.mods.color_enhancement.contrast",
        0.75,
        1.25,
        1.04,
    ),
    slider(
        "brightness",
        "cindral.mods.color_enhancement.brightness",
        0.75,
        1.25,
        1.0,
    ),
    slider(
        "vibrance",
        "cindral.mods.color_enhancement.vibrance",
        0.0,
        0.5,
        0.12,
    ),
];

impl BuiltinMod for ColorEnhancement {
    fn meta(&self) -> &'static ModMeta {
        &META
    }

    fn settings(&self) -> &'static [SettingDef] {
        SETTINGS
    }
}
