// SPDX-License-Identifier: MIT OR Apache-2.0

//! Worn armour of players and armoured mobs (MCP `LayerBipedArmor`,
//! `LayerArmorBase`).
//!
//! Each worn piece is a shell of the biped model, posed like the body, drawn
//! with the texture of its material. Leather is multiplied by its dye colour
//! (`display.color`) and gets a second, undyed overlay pass.

use crate::resources::game_files::GameFiles;
use cindral_game::entity::{EntityKind, EntityRenderSnapshot};
use cindral_game::item_nbt::ItemLook;
use cindral_model::entity::child::scale_mesh;
use cindral_model::entity::{
    ArmorMaterial, BipedStyle, HumanoidModel, HumanoidPose, ModelVertex, TextureSlot,
};

use super::boxes::{posed_boxes, PosedBox, Shapes};
use super::glow::glint_passes;
use super::mobs::EntityLayer;
use super::pose::humanoid_pose;

/// The colour of undyed leather armour (MCP `ItemArmor.getColor`, 10511680).
const DEFAULT_LEATHER: u32 = 0x00A0_6540;

/// How the armour of an entity is drawn.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ArmorLook {
    /// As boxes the graphics card places instead of vertices.
    pub(super) boxes: bool,
    /// Without the enchantment glint: a far player of a crowd.
    pub(super) plain: bool,
}

/// The armour layers of `ent`, helmet first. `scale` is the entity scale of
/// the mob wearing it, `style` the pose of its body.
pub(super) fn armor_layers(
    ent: &EntityRenderSnapshot,
    scale: f32,
    style: BipedStyle,
    look: ArmorLook,
) -> Vec<EntityLayer> {
    if !wears_armor(ent.kind) {
        return Vec::new();
    }
    let pose = HumanoidPose {
        style,
        ..humanoid_pose(ent, ent.kind != EntityKind::Player)
    };
    posed_armor_layers(ent, scale, look, |model| model.set_pose(&pose))
}

/// The armour layers of `ent`, helmet first, each shell posed by `pose`:
/// [`armor_layers`] poses it like a walking biped, the armour stand with its
/// metadata angles (`ModelArmorStandArmor`).
pub(super) fn posed_armor_layers(
    ent: &EntityRenderSnapshot,
    scale: f32,
    look: ArmorLook,
    pose: impl Fn(&mut HumanoidModel),
) -> Vec<EntityLayer> {
    let mut layers = Vec::new();
    for piece in worn_pieces(ent) {
        let mut model = HumanoidModel::armor(piece.slot);
        pose(&mut model);
        // A baby has other proportions, which the shapes do not know.
        let shell = if look.boxes && !ent.meta.baby {
            Shell::Boxes(posed_boxes(&model, Shapes::Armor(piece.slot), scale))
        } else {
            let mut vertices = if ent.meta.baby {
                model.emit_child_mesh()
            } else {
                model.emit_mesh()
            };
            scale_mesh(&mut vertices, scale);
            Shell::Vertices(vertices)
        };
        let [first, over] = piece.textures;
        if let (Some(first), Some(_)) = (first, over) {
            layers.push(shell.clone().on(first));
        }
        layers.extend(over.or(first).map(|slot| shell.on(slot)));
        // An enchanted piece glows over its texture, in two passes.
        if let Some(top) = layers.last_mut().filter(|_| piece.glint && !look.plain) {
            top.glint = Some(glint_passes(ent.age));
        }
    }
    layers
}

/// A piece of armour an entity wears.
pub(super) struct WornPiece {
    /// The equipment slot, 1 boots to 4 helmet.
    pub(super) slot: u8,
    /// Its textures: leather has a second, undyed one over the first.
    pub(super) textures: [Option<TextureSlot>; 2],
    /// Whether it is enchanted.
    pub(super) glint: bool,
}

/// What `ent` wears of armour, helmet first.
pub(super) fn worn_pieces(ent: &EntityRenderSnapshot) -> impl Iterator<Item = WornPiece> + '_ {
    (1..=4u8).rev().filter_map(|slot| {
        let item = ent.armor[usize::from(slot) - 1].as_ref()?;
        let material = ArmorMaterial::from_item_id(item.item_id)?;
        let leggings = slot == 2;
        let worn = item.nbt.as_deref().map(ItemLook::of).unwrap_or_default();
        let textures = if material == ArmorMaterial::Leather {
            let color = worn.leather_color.unwrap_or(DEFAULT_LEATHER);
            [
                Some(TextureSlot::LeatherArmor { leggings, color }),
                Some(TextureSlot::LeatherOverlay { leggings }),
            ]
        } else {
            [Some(TextureSlot::Armor { material, leggings }), None]
        };
        Some(WornPiece {
            slot,
            textures,
            glint: worn.glint,
        })
    })
}

/// The shape of an armour piece.
#[derive(Clone)]
enum Shell {
    Vertices(Vec<ModelVertex>),
    Boxes(Vec<PosedBox>),
}

impl Shell {
    /// The layer of this shape on `slot`.
    fn on(self, slot: TextureSlot) -> EntityLayer {
        match self {
            Self::Vertices(vertices) => EntityLayer::new(slot, vertices),
            Self::Boxes(boxes) => EntityLayer::of_boxes(slot, boxes),
        }
    }
}

/// The kinds whose renderer has a `LayerBipedArmor`.
fn wears_armor(kind: EntityKind) -> bool {
    matches!(
        kind,
        EntityKind::Player
            | EntityKind::Zombie
            | EntityKind::Skeleton
            | EntityKind::ZombiePigman
            | EntityKind::Giant
    )
}

/// The jar path of an armour texture.
fn path(name: &str, leggings: bool, suffix: &str) -> String {
    let layer = if leggings { 2 } else { 1 };
    format!("assets/minecraft/textures/models/armor/{name}_layer_{layer}{suffix}.png")
}

/// The pixels of the armour texture of `slot`, or `None` for another slot
/// and when neither the packs nor the jar have such a texture (the piece is then not drawn: an
/// original stand-in cannot reproduce the official art).
pub(super) fn armor_texture(files: &GameFiles, slot: TextureSlot) -> Option<(Vec<u8>, u32, u32)> {
    let (name, leggings, suffix, color) = match slot {
        TextureSlot::Armor { material, leggings } => (material.texture_name(), leggings, "", None),
        TextureSlot::LeatherArmor { leggings, color } => ("leather", leggings, "", Some(color)),
        TextureSlot::LeatherOverlay { leggings } => ("leather", leggings, "_overlay", None),
        _ => return None,
    };
    let (mut rgba, w, h) = files.read_png(&path(name, leggings, suffix))?;
    if let Some(color) = color {
        tint(&mut rgba, color);
    }
    Some((rgba, w, h))
}

/// Multiplies the colour channels by `0xRRGGBB`, as `GlStateManager.color`
/// does for the leather pass.
fn tint(rgba: &mut [u8], color: u32) {
    let channels = [(color >> 16) & 255, (color >> 8) & 255, color & 255];
    for pixel in rgba.chunks_exact_mut(4) {
        for (value, factor) in pixel.iter_mut().zip(channels) {
            *value = (u32::from(*value) * factor / 255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cindral_game::entity::{EntityId, EntityItem};

    fn item(item_id: i16) -> Option<EntityItem> {
        Some(EntityItem {
            item_id,
            damage: 0,
            count: 1,
            nbt: None,
        })
    }

    fn player() -> EntityRenderSnapshot {
        EntityRenderSnapshot::new(EntityId(1), EntityKind::Player, glam::Vec3::ZERO)
    }

    fn slots(ent: &EntityRenderSnapshot) -> Vec<TextureSlot> {
        armor_layers(ent, 1.0, BipedStyle::V1_8, ArmorLook::default())
            .iter()
            .map(|l| l.slot)
            .collect()
    }

    #[test]
    fn a_bare_player_wears_nothing() {
        assert!(slots(&player()).is_empty());
    }

    #[test]
    fn each_piece_uses_its_material_and_the_leggings_texture_is_layer_two() {
        let mut ent = player();
        ent.armor = [item(309), item(308), item(307), item(306)];
        let iron = |leggings| TextureSlot::Armor {
            material: ArmorMaterial::Iron,
            leggings,
        };
        assert_eq!(
            slots(&ent),
            vec![iron(false), iron(false), iron(true), iron(false)]
        );
    }

    #[test]
    fn leather_gets_a_dyed_pass_and_an_overlay() {
        let mut ent = player();
        ent.armor = [item(301), None, None, None];
        assert_eq!(
            slots(&ent),
            vec![
                TextureSlot::LeatherArmor {
                    leggings: false,
                    color: DEFAULT_LEATHER
                },
                TextureSlot::LeatherOverlay { leggings: false },
            ]
        );
    }

    #[test]
    fn an_item_that_is_not_armour_is_not_drawn() {
        let mut ent = player();
        ent.armor = [None, None, None, item(276)];
        assert!(slots(&ent).is_empty());
    }

    #[test]
    fn mobs_without_a_biped_armour_layer_wear_nothing() {
        let mut ent = EntityRenderSnapshot::new(EntityId(2), EntityKind::Cow, glam::Vec3::ZERO);
        ent.armor = [None, None, None, item(306)];
        assert!(slots(&ent).is_empty());
    }

    #[test]
    fn the_dye_multiplies_the_colour_channels() {
        let mut pixels = [255, 128, 0, 200];
        tint(&mut pixels, 0x80_FF_00);
        assert_eq!(pixels, [128, 128, 0, 200], "alpha is untouched");
    }

    #[test]
    fn the_paths_follow_the_vanilla_pattern() {
        assert_eq!(
            path("leather", true, "_overlay"),
            "assets/minecraft/textures/models/armor/leather_layer_2_overlay.png"
        );
    }

    /// Regression: armour textures were read from the jar alone, so a pack
    /// could not replace them.
    #[test]
    fn a_pack_armour_texture_is_used() {
        use crate::resources::game_files::test_support::{files_with, png};
        let files = files_with(
            "assets/minecraft/textures/models/armor/iron_layer_1.png",
            png(64, 32),
        );
        let slot = TextureSlot::Armor {
            material: ArmorMaterial::Iron,
            leggings: false,
        };
        assert_eq!(
            armor_texture(&files, slot).map(|(_, w, h)| (w, h)),
            Some((64, 32))
        );
    }
}
