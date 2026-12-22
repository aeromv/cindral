// SPDX-License-Identifier: MIT OR Apache-2.0
//! Back View: a key (V by default) turns the camera round to look behind the
//! player, from the front third-person view, while it is held or until it is
//! pressed again.
//!
//! The mod holds its settings only. The window reads them each frame
//! (`ModsRuntime::back_view`), and the key is listed in Controls while the
//! mod is on.

use crate::id::{ModCategory, ModId};
use crate::meta::ModMeta;
use crate::settings::{SettingDef, SettingKind};
use crate::traits::BuiltinMod;

static META: ModMeta = ModMeta {
    id: ModId::new("back_view"),
    name_key: "cindral.mods.back_view.name",
    description_key: "cindral.mods.back_view.desc",
    category: ModCategory::Gameplay,
    default_enabled: true,
};

const SETTINGS: &[SettingDef] = &[SettingDef {
    key: "mode",
    label_key: "cindral.mods.back_view.mode",
    kind: SettingKind::Choice {
        options: &["hold", "toggle"],
        default: 0,
    },
}];

/// The back view mod.
pub(super) struct BackView;

impl BuiltinMod for BackView {
    fn meta(&self) -> &'static ModMeta {
        &META
    }

    fn settings(&self) -> &'static [SettingDef] {
        SETTINGS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ModSettings;

    #[test]
    fn it_starts_on_and_works_while_the_key_is_held() {
        assert!(BackView.meta().default_enabled);
        assert!(BackView.hud().is_none(), "it draws no widget");
        assert_eq!(
            ModSettings::defaults(BackView.settings()).text("mode"),
            "hold"
        );
    }
}
