// SPDX-License-Identifier: MIT OR Apache-2.0

//! The players the graphics card places, written straight into the lists of
//! the frame.
//!
//! [`super::mobs::build_entity_layers_for`] makes layers any model fits: a
//! list of boxes for the body and one for each piece of armour, every one from
//! a model of its own posed again. A player and what it wears share one pose,
//! so here it is taken once and each box is one multiplication and a copy.
//! With sixty players in view that was a quarter of the game thread.

use cindral_game::entity::{EntityKind, EntityRenderSnapshot};
use cindral_render::{EntityBox, TextureMove};
use glam::Mat4;

use super::armor::worn_pieces;
use super::boxes::{armor_box_counts, part_matrices, Shapes};
use super::glow::glint_passes;
use super::mobs::{cape_layer, carried_layers, skin_slot, EntityLayer};
use super::player::posed_player;
use super::skin_layers::voxelize;
use super::skins::SkinLookup;
use super::{Batches, Viewer};

/// The lists a player goes to.
pub(super) struct PlayerLists<'a> {
    pub(super) boxes: &'a mut Batches<EntityBox>,
    pub(super) glint: &'a mut Vec<EntityBox>,
    pub(super) voxels: &'a mut Batches<cindral_render::EntityVertex>,
}

/// Whether [`add_player`] draws `ent`: a player whose body is seen, for a
/// viewer whose renderer places boxes.
pub(super) fn is_plain_player(ent: &EntityRenderSnapshot, viewer: Viewer) -> bool {
    viewer.compact && ent.kind == EntityKind::Player && !ent.flags.is_invisible() && !ent.meta.baby
}

/// Adds the body, the armour and the voxels of `ent`, carried to the world by
/// `matrix`, and returns its other layers.
pub(super) fn add_player(
    out: PlayerLists<'_>,
    ent: &EntityRenderSnapshot,
    skins: &dyn SkinLookup,
    viewer: Viewer,
    (matrix, light): (&Mat4, u32),
) -> Vec<EntityLayer> {
    let far = viewer.simplifies(ent);
    let (mut model, slim) = posed_player(ent, viewer.style);
    if far {
        model.show_skin_layers(0);
    }
    let slot = skin_slot(ent, slim, skins);
    let cape = cape_layer(ent, skins);
    let places = part_matrices(&model, 1.0);
    let voxels = voxelize(
        ent,
        (&mut model, &places),
        (slot, slim),
        cape.is_some(),
        skins,
        viewer.camera,
    );
    // The shells of the armour hang on the pivots of the body, with its pose.
    let placed = places.map(|place| EntityBox::new(*matrix * place, 0, light));

    let body = Shapes::Player { slim };
    let list = out.boxes.entry(slot).or_default();
    for (index, part) in model.parts().into_iter().enumerate() {
        let first = body.first_of(index);
        list.extend(
            (0..part.boxes.len() as u32).map(|over| placed[index].with_shape(first + over)),
        );
    }

    let mut passes = None;
    for piece in worn_pieces(ent) {
        let shell = Shapes::Armor(piece.slot);
        let counts = armor_box_counts(piece.slot);
        let boxes = placed.iter().zip(counts).enumerate();
        let boxes = boxes.flat_map(|(index, (placed, count))| {
            let first = shell.first_of(index);
            (first..first + count).map(|shape| placed.with_shape(shape))
        });
        for texture in piece.textures.into_iter().flatten() {
            let list = out.boxes.entry(texture).or_default();
            list.extend(boxes.clone());
        }
        // An enchanted piece glows over its texture, in two passes.
        if piece.glint && !far {
            let passes = passes.get_or_insert_with(|| {
                glint_passes(ent.age).map(|pass| {
                    let texture = TextureMove::new(pass.uv.shift, pass.uv.angle, pass.uv.scale);
                    (pass.light_word(), texture)
                })
            });
            out.glint.extend(boxes.flat_map(|placed| {
                passes.map(|(word, texture)| placed.moved_texture(word, texture))
            }));
        }
    }

    if let Some(voxels) = voxels {
        let list = out.voxels.entry(slot).or_default();
        voxels.append_quads(matrix, viewer.camera, light, list);
    }
    let mut rest = Vec::new();
    rest.extend(cape);
    rest.extend(carried_layers(ent, skins, viewer));
    rest
}

#[cfg(test)]
mod tests {
    use super::super::skins::NoSkins;
    use super::super::{mobs, transform};
    use super::*;
    use cindral_game::entity::{EntityFlags, EntityId, EntityItem};
    use glam::Vec3;
    use std::collections::HashMap;

    /// The short way gives the boxes of the layers any entity has.
    #[test]
    fn a_player_has_the_boxes_of_its_layers() {
        let viewer = Viewer {
            compact: true,
            ..Viewer::default()
        };
        // `{ench: [{id: 0s, lvl: 4s}]}`
        let enchanted: std::sync::Arc<[u8]> = std::sync::Arc::from(
            &b"\x0a\0\0\x09\0\x04ench\x0a\0\0\0\x01\x02\0\x02id\0\0\x02\0\x03lvl\0\x04\0\0"[..],
        );
        for index in 0..12_i16 {
            let at = Vec3::new(1.0, 2.0, f32::from(index));
            let mut ent = EntityRenderSnapshot::new(EntityId(index.into()), EntityKind::Player, at);
            ent.age = 40.0 + f32::from(index);
            ent.limb_swing = f32::from(index);
            ent.limb_swing_amount = 0.6;
            ent.swing_progress = f32::from(index % 3) * 0.3;
            ent.spectator = index == 7;
            ent.uuid = Some([index as u8; 16]);
            let sneaking = if index % 4 == 1 { 2 } else { 0 };
            ent.flags = EntityFlags::new(sneaking, if index % 5 == 2 { 0x42 } else { 0x7F });
            if index > 1 {
                // Leather, chain, iron, diamond and gold, and a mix of them.
                ent.armor = std::array::from_fn(|slot| {
                    let kind = if index > 9 { slot as i16 } else { index % 5 };
                    (slot != 1 || index != 5).then(|| EntityItem {
                        item_id: 298 + 4 * kind + 3 - slot as i16,
                        damage: 0,
                        count: 1,
                        nbt: (index % 2 == 0).then(|| enchanted.clone()),
                    })
                });
            }

            assert!(is_plain_player(&ent, viewer));
            let (matrix, light) = (transform::model_matrix(&ent), 0x51);
            let mut wanted: Batches<EntityBox> = HashMap::new();
            let mut wanted_glint = Vec::new();
            for layer in mobs::build_entity_layers_for(&ent, &NoSkins, viewer) {
                super::super::add_boxes(&mut wanted, &mut wanted_glint, &layer, &matrix, light);
            }
            let (mut boxes, mut glint, mut voxels) = Default::default();
            let lists = PlayerLists {
                boxes: &mut boxes,
                glint: &mut glint,
                voxels: &mut voxels,
            };
            let rest = add_player(lists, &ent, &NoSkins, viewer, (&matrix, light));
            assert!(rest.is_empty());
            assert_eq!(boxes, wanted, "player {index}");
            assert_eq!(glint, wanted_glint, "player {index}");
        }
    }
}
