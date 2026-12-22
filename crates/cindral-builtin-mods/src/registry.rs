// SPDX-License-Identifier: MIT OR Apache-2.0
//! The registry: owns every built-in mod and its state.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::config::{ModConfig, ModsConfig, SavedWidget};
use crate::context::ModContext;
use crate::hud::{HudContent, HudPlacement, HudPreset, HudStyle};
use crate::id::ModId;
use crate::meta::ModMeta;
use crate::settings::{ModSettings, SettingValue, SettingsError};
use crate::traits::{BuiltinMod, ModInput};

/// Why a registry operation failed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RegistryError {
    /// Two mods use the same id.
    #[error("two mods share the id `{0}`")]
    DuplicateId(ModId),
    /// No mod has this id.
    #[error("unknown mod `{0}`")]
    UnknownMod(String),
    /// The mod rejected the setting.
    #[error(transparent)]
    Setting(#[from] SettingsError),
}

/// A mod and everything the registry keeps about it.
struct Entry {
    module: Box<dyn BuiltinMod>,
    enabled: bool,
    settings: ModSettings,
    placement: HudPlacement,
    content: HudContent,
    locked: bool,
    custom: Option<SavedWidget>,
}

impl Entry {
    fn new(module: Box<dyn BuiltinMod>) -> Self {
        let meta = module.meta();
        let settings = ModSettings::defaults(module.settings());
        let placement = module
            .hud()
            .map(|h| h.default_placement)
            .unwrap_or_default();
        Self {
            enabled: meta.default_enabled,
            module,
            settings,
            placement,
            content: HudContent::default(),
            locked: false,
            custom: None,
        }
    }

    fn default_placement(&self) -> HudPlacement {
        self.module
            .hud()
            .map(|h| h.default_placement)
            .unwrap_or_default()
    }

    fn is_hud(&self) -> bool {
        self.module.hud().is_some()
    }
}

/// A read-only view of a mod, for the menu.
#[derive(Debug, Clone, Copy)]
pub struct ModView<'a> {
    /// The static description.
    pub meta: &'static ModMeta,
    /// Whether the mod is on.
    pub enabled: bool,
    /// Current values and schema of the settings.
    pub settings: &'a ModSettings,
    /// Where the widget is, if the mod has one.
    pub placement: Option<HudPlacement>,
    /// Whether the HUD editor leaves the widget where it is.
    pub locked: bool,
}

/// A widget to draw this frame.
#[derive(Debug, Clone, Copy)]
pub struct HudWidget<'a> {
    /// Which mod it belongs to.
    pub id: ModId,
    /// Where and how big.
    pub placement: HudPlacement,
    /// What to draw.
    pub content: &'a HudContent,
    /// The widget may move to avoid collisions when using its defaults.
    pub automatic: bool,
}

// Early preview builds persisted the default positions in each profile.
fn previous_preview_placement(id: &str) -> Option<HudPlacement> {
    use crate::hud::Anchor::*;
    Some(match id {
        "info_bar" => HudPlacement::at(TopLeft, 4.0, 16.0),
        "status_bar" => HudPlacement::at(TopLeft, 4.0, 29.0),
        "potion_effects" => HudPlacement::at(TopRight, -4.0, 4.0),
        "armor_status" => HudPlacement::at(BottomRight, -4.0, -4.0),
        "keystrokes" => HudPlacement::at(TopLeft, 4.0, 90.0),
        "cps" => HudPlacement::at(TopLeft, 4.0, 76.0),
        "item_counter" => HudPlacement::at(BottomRight, -4.0, -40.0),
        _ => return None,
    })
}

/// All built-in mods, their enabled state, settings and placements.
pub struct ModRegistry {
    entries: Vec<Entry>,
    /// Saved tables of ids no mod here claims, written back untouched.
    unknown: BTreeMap<String, ModConfig>,
}

impl ModRegistry {
    /// Builds a registry from mods, each at its defaults.
    ///
    /// # Errors
    ///
    /// [`RegistryError::DuplicateId`] if two mods have the same id.
    pub fn new(mods: Vec<Box<dyn BuiltinMod>>) -> Result<Self, RegistryError> {
        let mut entries: Vec<Entry> = Vec::with_capacity(mods.len());
        for module in mods {
            let id = module.meta().id;
            if entries.iter().any(|e| e.module.meta().id == id) {
                return Err(RegistryError::DuplicateId(id));
            }
            entries.push(Entry::new(module));
        }
        Ok(Self {
            entries,
            unknown: BTreeMap::new(),
        })
    }

    /// Views of all mods, in registration order.
    pub fn mods(&self) -> impl Iterator<Item = ModView<'_>> {
        self.entries.iter().map(|e| ModView {
            meta: e.module.meta(),
            enabled: e.enabled,
            settings: &e.settings,
            placement: e.is_hud().then_some(e.placement),
            locked: e.locked,
        })
    }

    /// Turns a mod on or off.
    ///
    /// # Errors
    ///
    /// [`RegistryError::UnknownMod`] if no mod has this id.
    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<(), RegistryError> {
        self.entry_mut(id)?.enabled = enabled;
        Ok(())
    }

    /// Changes a setting of a mod.
    ///
    /// # Errors
    ///
    /// [`RegistryError::UnknownMod`] or [`RegistryError::Setting`].
    pub fn set_setting(
        &mut self,
        id: &str,
        key: &str,
        value: &SettingValue,
    ) -> Result<(), RegistryError> {
        Ok(self.entry_mut(id)?.settings.set(key, value)?)
    }

    /// Restores a mod's setting defaults and reports whether any value changed.
    ///
    /// # Errors
    ///
    /// [`RegistryError::UnknownMod`] if no mod has this id.
    pub fn reset_settings(&mut self, id: &str) -> Result<bool, RegistryError> {
        let entry = self.entry_mut(id)?;
        let defs = entry.module.settings();
        let changed = defs
            .iter()
            .any(|def| entry.settings.get(def.key) != Some(&def.default_value()));
        if changed {
            entry.settings = ModSettings::defaults(defs);
        }
        Ok(changed)
    }

    /// Moves or resizes a HUD widget. The placement is sanitized first.
    ///
    /// # Errors
    ///
    /// [`RegistryError::UnknownMod`] if no mod has this id.
    pub fn set_placement(
        &mut self,
        id: &str,
        placement: HudPlacement,
    ) -> Result<(), RegistryError> {
        self.entry_mut(id)?.placement = placement.sanitized();
        Ok(())
    }

    /// Puts a HUD widget back where its mod puts it by default.
    ///
    /// # Errors
    ///
    /// [`RegistryError::UnknownMod`] if no mod has this id.
    pub fn reset_placement(&mut self, id: &str) -> Result<(), RegistryError> {
        let entry = self.entry_mut(id)?;
        entry.placement = entry.default_placement();
        Ok(())
    }

    /// Locks or unlocks a HUD widget: a locked one stays where it is in the
    /// HUD editor, whatever the presets and the reset of the layout do.
    ///
    /// # Errors
    ///
    /// [`RegistryError::UnknownMod`] if no mod has this id.
    pub fn set_locked(&mut self, id: &str, locked: bool) -> Result<(), RegistryError> {
        self.entry_mut(id)?.locked = locked;
        Ok(())
    }

    /// Lays the HUD widgets out as `preset` says: which are on and where they
    /// are. A locked widget keeps its place; the "Custom" preset changes
    /// nothing for a widget that was never saved.
    pub fn apply_preset(&mut self, preset: HudPreset) {
        for entry in self.entries.iter_mut().filter(|e| e.is_hud()) {
            let meta = entry.module.meta();
            let (enabled, placement) = match preset {
                HudPreset::Default => (meta.default_enabled, entry.default_placement()),
                HudPreset::Custom => match entry.custom {
                    Some(saved) => (saved.enabled, saved.placement),
                    None => continue,
                },
                HudPreset::Pvp | HudPreset::Minimal => preset
                    .widget(meta.id.as_str())
                    .unwrap_or((false, entry.default_placement())),
            };
            entry.enabled = enabled;
            if !entry.locked {
                entry.placement = placement.sanitized();
            }
        }
    }

    /// Keeps the layout of the HUD widgets as the "Custom" preset.
    pub fn save_custom(&mut self) {
        for entry in self.entries.iter_mut().filter(|e| e.is_hud()) {
            entry.custom = Some(SavedWidget {
                enabled: entry.enabled,
                placement: entry.placement,
            });
        }
    }

    /// Whether a layout was saved as the "Custom" preset.
    #[must_use]
    pub fn has_custom(&self) -> bool {
        self.entries.iter().any(|e| e.custom.is_some())
    }

    /// Runs one frame of every enabled mod and refreshes its widget text.
    pub fn update(&mut self, ctx: &ModContext) {
        for entry in self.entries.iter_mut().filter(|e| e.enabled) {
            entry.module.update(ctx, &entry.settings);
            if entry.is_hud() {
                entry.content.clear();
                entry.module.draw(ctx, &entry.settings, &mut entry.content);
                entry.content.style = HudStyle::from_settings(&entry.settings);
            }
        }
    }

    /// What the widget of the HUD mod `id` would show for `ctx`, with the mod's own
    /// settings, without touching its state. The mods menu uses it to preview a
    /// widget that has nothing to show yet (a potion effect list with no effect).
    /// `None` for an unknown mod or one with no widget.
    #[must_use]
    pub fn preview(&self, id: &str, ctx: &ModContext) -> Option<HudContent> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.module.meta().id.as_str() == id && e.is_hud())?;
        let mut content = HudContent::default();
        entry.module.draw(ctx, &entry.settings, &mut content);
        content.style = HudStyle::from_settings(&entry.settings);
        Some(content)
    }

    /// What the widget of the HUD mod `id` shows for `ctx` with the state of the
    /// mod in this registry and its settings in `live`: a registry fed with a
    /// scripted fight previews the widgets of a player who has not played yet.
    #[must_use]
    pub fn preview_with(&self, live: &Self, id: &str, ctx: &ModContext) -> Option<HudContent> {
        let find = |registry: &'_ Self| {
            registry
                .entries
                .iter()
                .position(|e| e.module.meta().id.as_str() == id && e.is_hud())
        };
        let settings = &live.entries[find(live)?].settings;
        let mut content = HudContent::default();
        self.entries[find(self)?]
            .module
            .draw(ctx, settings, &mut content);
        content.style = HudStyle::from_settings(settings);
        Some(content)
    }

    /// Whether the player has enabled the sprint latch.
    #[must_use]
    pub fn sprint_latched(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.enabled && entry.module.sprint_latched())
    }

    /// The widgets to draw: enabled HUD mods, in registration order.
    pub fn hud_widgets(&self) -> impl Iterator<Item = HudWidget<'_>> {
        let enabled = |id| {
            self.entries
                .iter()
                .find(|e| e.enabled && e.module.meta().id.as_str() == id)
        };
        let info = enabled("info_bar");
        let hide_coordinates = enabled("hide_coordinates").is_some();
        let status = enabled("status_bar").is_some();
        self.entries
            .iter()
            .filter(move |e| {
                e.enabled
                    && e.is_hud()
                    && !match e.module.meta().id.as_str() {
                        "fps" => info.is_some_and(|bar| bar.settings.bool("fps")),
                        "coordinates" => {
                            hide_coordinates
                                || info.is_some_and(|bar| bar.settings.bool("position"))
                        }
                        "cps" => info.is_some_and(|bar| bar.settings.bool("cps")),
                        "toggle_sprint" => status,
                        _ => false,
                    }
            })
            .map(|e| HudWidget {
                id: e.module.meta().id,
                placement: e.placement,
                content: &e.content,
                automatic: !e.locked && e.placement == e.default_placement(),
            })
    }

    /// Lets every enabled mod rewrite the movement input.
    pub fn modify_input(&mut self, input: &mut ModInput) {
        for entry in self.entries.iter_mut().filter(|e| e.enabled) {
            entry.module.modify_input(input, &entry.settings);
        }
    }

    /// Whether a mod changed what it keeps between runs since the last call, so
    /// that the options are worth saving now.
    pub fn take_state_changed(&mut self) -> bool {
        let mut changed = false;
        for entry in &mut self.entries {
            changed |= entry.module.take_state_changed();
        }
        changed
    }

    /// Applies saved state over the defaults. Invalid values are repaired; tables of
    /// unknown mods are kept for [`config`](Self::config).
    pub fn apply_config(&mut self, config: &ModsConfig) {
        self.unknown.clear();
        for (id, saved) in &config.0 {
            match self
                .entries
                .iter_mut()
                .find(|e| e.module.meta().id.as_str() == id)
            {
                Some(entry) => {
                    if let Some(enabled) = saved.enabled {
                        entry.enabled = enabled;
                    }
                    entry.settings.load(&saved.settings);
                    if id == "hit_color" {
                        let color = entry.settings.text("color");
                        let strength = entry.settings.number("strength");
                        let old_default = [("#e32d24", 0.45_f32), ("#800000", 0.60_f32)]
                            .iter()
                            .any(|(hex, opacity)| {
                                color.eq_ignore_ascii_case(hex)
                                    && (strength - opacity).abs() < 0.001
                            });
                        if old_default {
                            entry.settings = ModSettings::defaults(entry.module.settings());
                        }
                    }
                    entry.module.load_state(&saved.state);
                    if let (Some(placement), true) = (saved.placement, entry.is_hud()) {
                        entry.placement =
                            if !saved.locked && previous_preview_placement(id) == Some(placement) {
                                entry.default_placement()
                            } else {
                                placement.sanitized()
                            };
                    }
                    entry.locked = saved.locked && entry.is_hud();
                    entry.custom =
                        saved
                            .custom
                            .filter(|_| entry.is_hud())
                            .map(|saved| SavedWidget {
                                placement: saved.placement.sanitized(),
                                ..saved
                            });
                }
                None => {
                    self.unknown.insert(id.clone(), saved.clone());
                }
            }
        }
    }

    /// The state to save: every mod, plus the tables of unknown mods.
    #[must_use]
    pub fn config(&self) -> ModsConfig {
        let mut tables = self.unknown.clone();
        for entry in &self.entries {
            tables.insert(
                entry.module.meta().id.as_str().to_owned(),
                ModConfig {
                    enabled: Some(entry.enabled),
                    settings: entry.settings.to_map(),
                    placement: entry.is_hud().then_some(entry.placement),
                    state: entry.module.state(),
                    locked: entry.locked,
                    custom: entry.custom,
                },
            );
        }
        ModsConfig(tables)
    }

    fn entry_mut(&mut self, id: &str) -> Result<&mut Entry, RegistryError> {
        self.entries
            .iter_mut()
            .find(|e| e.module.meta().id.as_str() == id)
            .ok_or_else(|| RegistryError::UnknownMod(id.to_owned()))
    }
}

#[cfg(test)]
mod tests;
