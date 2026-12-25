// SPDX-License-Identifier: MIT OR Apache-2.0

//! The pictures of the mods menu: every HUD mod shows its own widget with the
//! numbers of a scripted fight, drawn with the settings the player has now, and
//! every mod has the Minecraft item that stands for it.
//!
//! The items come from the assets the player downloaded; without them the menu
//! falls back on its own pictograms.

use cindral_builtin_mods::{
    mods, AmmoContext, AmmoKind, AmmoStack, ArmorPiece, CombatInfo, EffectInfo, HudIcon, KeyState,
    ModContext, ModInput, ModRegistry, MAX_EFFECTS,
};
use cindral_protocol::packets::play::ItemStack;
use cindral_ui::menus::{ModSprite, ModsView};
use cindral_ui::mod_widget::ModIcon;

use crate::mods::hud::widget_view;
use crate::mods::icons::ModIcons;

/// Slots of the player window: the armor from the helmet down, then the first
/// one of the hotbar.
const ARMOR: [(usize, i16); 4] = [(5, 310), (6, 311), (7, 312), (8, 313)];
const HAND: (usize, i16) = (36, 276);
const PLAYER_SLOTS: usize = 45;

/// The sprite of the game that stands for the mod `id`, when one says it better
/// than an item: a sheet of `textures/gui/` and the texels in it.
fn sprite_of(id: &str) -> Option<(&'static str, [u32; 4])> {
    match id {
        // The full bars of the player list.
        "ping" => Some(("icons", [0, 176, 10, 8])),
        // A full heart.
        "health_display" => Some(("icons", [52, 0, 9, 9])),
        _ => None,
    }
}

/// The item that stands for the mod `id`, as its 1.8 id and damage.
fn item_of(id: &str) -> Option<(i16, i16)> {
    Some(match id {
        "info_bar" => (339, 0),               // paper
        "status_bar" => (313, 0),             // diamond boots
        "armor_status" => (311, 0),           // diamond chestplate
        "potion_effects" => (373, 8194),      // potion of swiftness
        "item_counter" => (262, 0),           // arrow
        "direction_hud" => (345, 0),          // compass
        "small_boss_bar" => (122, 0),         // dragon egg
        "tablist" => (386, 0),                // book and quill
        "custom_environment" => (175, 0),     // sunflower
        "dynamic_lights" => (50, 0),          // torch
        "motion_blur" => (368, 0),            // ender pearl
        "low_fire" => (259, 0),               // flint and steel
        "clear_water" => (326, 0),            // water bucket
        "impact" => (377, 0),                 // blaze powder
        "hit_color" => (351, 1),              // rose red
        "no_hurt_cam" => (335, 0),            // milk
        "legacy_animations" => (267, 0),      // iron sword
        "combo_counter" => (276, 0),          // diamond sword
        "fight_summary" => (387, 0),          // written book
        "own_nickname" => (421, 0),           // name tag
        "hide_scoreboard_scores" => (323, 0), // sign
        "keystrokes" => (69, 0),              // lever
        "worldedit_cui" => (271, 0),          // wooden axe
        "hide_coordinates" => (166, 0),       // barrier
        "health_display" => (322, 0),         // golden apple
        "fps" => (401, 0),                    // firework
        "coordinates" => (395, 0),            // empty map
        "cps" => (131, 0),                    // tripwire hook
        "ping" => (356, 0),                   // repeater, without the ping bars
        "clock" => (347, 0),                  // clock
        "toggle_sprint" => (353, 0),          // sugar, the speed of a potion
        "zoom" => (381, 0),                   // eye of ender
        "back_view" => (416, 0),              // armor stand
        "better_f3" => (340, 0),              // book
        "skin_layers_3d" => (298, 0),         // leather cap
        "capes" => (299, 0),                  // leather tunic
        "color_enhancement" => (351, 14),     // orange dye
        "fullbright" => (89, 0),              // glowstone
        "no_enchants" => (403, 0),            // enchanted book
        _ => return None,
    })
}

/// The mod that sums up a fight once it is over.
const SUMMARY: &str = "fight_summary";

/// The scripted player the widgets are previewed with.
pub struct Pictures {
    /// The mods after a short fight: clicks, a combo, arrows shot.
    fight: ModRegistry,
    context: ModContext,
    /// The fight summary after a finished fight, and that moment.
    over: ModRegistry,
    after: ModContext,
    slots: Vec<Option<ItemStack>>,
}

impl Pictures {
    /// Plays the scripted fight.
    #[must_use]
    pub fn new() -> Self {
        let mut fight = ModRegistry::new(mods::all()).unwrap_or_else(|error| {
            tracing::error!(%error, "no previews in the mods menu");
            ModRegistry::new(Vec::new()).expect("an empty registry has no duplicate id")
        });
        let ids: Vec<_> = fight.mods().map(|view| view.meta.id).collect();
        for id in ids {
            // The ids come from the registry itself.
            let _ = fight.set_enabled(id.as_str(), true);
        }
        let mut context = context();
        fight.update(&context);
        // One press of the sprint key, for the mod that toggles it.
        let mut input = ModInput {
            sprint: true,
            forward: true,
        };
        fight.modify_input(&mut input);
        context.now_ms += 50;
        context.left_clicks = 11;
        context.right_clicks = 3;
        context.combat.hits = 7;
        fight.update(&context);
        let (over, after) = fight_over();
        let mut slots = vec![None; PLAYER_SLOTS];
        for (slot, id) in ARMOR.into_iter().chain([HAND]) {
            slots[slot] = Some(stack(id));
        }
        Self {
            fight,
            context,
            over,
            after,
            slots,
        }
    }

    /// Gives every card of `view` its picture, with the settings of `live`.
    pub fn fill(&self, view: &mut ModsView, live: &ModRegistry, icons: &ModIcons<'_>) {
        let staged = ModIcons {
            slots: Some(&self.slots),
            selected: 0,
            ..*icons
        };
        for card in &mut view.cards {
            let (stage, context) = if card.id == SUMMARY {
                (&self.over, &self.after)
            } else {
                (&self.fight, &self.context)
            };
            card.picture.widget = stage
                .preview_with(live, &card.id, context)
                .filter(|content| !content.is_empty())
                .map(|content| widget_view(&content, &staged));
            card.picture.sprite = sprite_of(&card.id).and_then(|(sheet, texels)| {
                let [x, y, width, height] = texels;
                Some(ModSprite {
                    src: staged
                        .gui_atlas?
                        .region(sheet)?
                        .sub_region(x, y, width, height),
                    aspect: width as f32 / height as f32,
                })
            });
            card.picture.item = item_of(&card.id)
                .map(|(id, damage)| staged.resolve(HudIcon::Item { id, damage }))
                .and_then(|icon| match icon {
                    ModIcon::Item { key, .. } => Some(key),
                    _ => None,
                });
        }
    }
}

impl Default for Pictures {
    fn default() -> Self {
        Self::new()
    }
}

/// A finished fight, for the one mod that shows nothing during it.
fn fight_over() -> (ModRegistry, ModContext) {
    let mut summary = mods::all();
    summary.retain(|module| module.meta().id.as_str() == SUMMARY);
    let mut over = ModRegistry::new(summary).expect("one mod has no duplicate id");
    // The id comes from the registry itself.
    let _ = over.set_enabled(SUMMARY, true);
    let mut context = context();
    over.update(&context);
    // Eighteen hits over 47 seconds, struck back after the first eleven.
    for step in 0..48_u32 {
        context.now_ms += 1000;
        let struck = (11..=40).contains(&step);
        context.combat.hits += u32::from(!struck);
        context.combat.hurts += u32::from(struck && step % 4 == 0);
        over.update(&context);
    }
    context.now_ms += 5000;
    over.update(&context);
    (over, context)
}

fn stack(item_id: i16) -> ItemStack {
    ItemStack {
        item_id,
        stack_size: 1,
        damage: 0,
        nbt: None,
    }
}

fn piece(name: &'static str, max_damage: u16, damage: i16) -> Option<ArmorPiece> {
    Some(ArmorPiece {
        name,
        damage,
        max_damage,
    })
}

fn context() -> ModContext {
    let mut effects = [None; MAX_EFFECTS];
    // Speed II and Strength.
    for (slot, (id, amplifier, seconds)) in [(1, 1, 83), (5, 0, 41)].into_iter().enumerate() {
        effects[slot] = Some(EffectInfo {
            id,
            amplifier,
            ticks: 20 * seconds,
        });
    }
    ModContext {
        now_ms: 10_000,
        fps: 312,
        frame_ms: 3.2,
        position: [128.5, 71.0, -342.5],
        yaw: 0.0,
        sprinting: true,
        movement: [true, false, true, false],
        ping_ms: Some(24),
        keys: KeyState {
            forward: true,
            attack: true,
            ..KeyState::default()
        },
        combat: CombatInfo::default(),
        armor: [
            piece("diamond_helmet", 363, 41),
            piece("diamond_chestplate", 528, 97),
            piece("diamond_leggings", 495, 73),
            piece("diamond_boots", 429, 58),
        ],
        held: piece("diamond_sword", 1561, 212),
        effects,
        local_time: Some([21, 47, 0]),
        ammo: AmmoContext {
            stack: Some(AmmoStack {
                id: 262,
                damage: 0,
                count: 48,
                kind: AmmoKind::Arrow,
            }),
            ..AmmoContext::default()
        },
        ..ModContext::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::menu;

    fn filled(live: &ModRegistry) -> ModsView {
        let lang = crate::language::load(cindral_core::lang::Lang::DEFAULT_CODE);
        let mut view = menu::build(live, &lang);
        Pictures::new().fill(&mut view, live, &ModIcons::default());
        view
    }

    #[test]
    fn every_mod_has_an_item_of_its_own() {
        let mut seen = std::collections::HashSet::new();
        for module in mods::all() {
            let id = module.meta().id.as_str();
            let item = item_of(id);
            assert!(item.is_some(), "{id} has no item");
            assert!(seen.insert(item), "{id} shares its item");
        }
    }

    #[test]
    fn every_hud_mod_shows_its_widget_before_it_was_ever_on() {
        let live = ModRegistry::new(mods::all()).unwrap();
        let view = filled(&live);
        for module in live.mods() {
            let id = module.meta.id.as_str();
            let card = view.cards.iter().find(|card| card.id == id).unwrap();
            assert_eq!(
                card.picture.widget.is_some(),
                module.placement.is_some(),
                "{id}"
            );
        }
        let combo = view.cards.iter().find(|c| c.id == "combo_counter").unwrap();
        let widget = combo.picture.widget.as_ref().unwrap();
        assert_eq!(widget.lines[0].text, "7 Combo");
        let summary = view.cards.iter().find(|c| c.id == SUMMARY).unwrap();
        let lines = &summary.picture.widget.as_ref().unwrap().lines;
        let texts: Vec<_> = lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(
            texts,
            ["Fight 0:47", "Hits 18 - 8", "Best Combo 11", "Ping 24 ms"]
        );
    }

    #[test]
    fn a_picture_follows_the_settings_of_the_player() {
        let mut live = ModRegistry::new(mods::all()).unwrap();
        let color = cindral_builtin_mods::SettingValue::Text("#ff5555".into());
        live.set_setting("fps", "color", &color).unwrap();
        let view = filled(&live);
        let fps = view.cards.iter().find(|c| c.id == "fps").unwrap();
        let widget = fps.picture.widget.as_ref().unwrap();
        assert_eq!(widget.lines[0].color, 0xFF_55_55);
    }
}
