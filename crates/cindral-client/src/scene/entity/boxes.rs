// SPDX-License-Identifier: MIT OR Apache-2.0

//! The players and the armour as boxes for the graphics card
//! (`cindral_render::EntityBox`): one matrix a cuboid instead of its
//! thirty-six vertices.
//!
//! The corners of every cuboid come from the models themselves, once, so the
//! picture is the one [`HumanoidModel::emit_mesh`] gives.

use std::sync::LazyLock;

use cindral_model::entity::HumanoidModel;
use cindral_render::{BoxCorner, CORNERS_PER_BOX};
use glam::{Mat4, Vec3};

/// Shapes a model may use: six parts of up to two boxes, the second the layer
/// over the first.
const SHAPES_PER_MODEL: u32 = 12;

/// The models whose boxes the graphics card knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shapes {
    /// The body of a player, with the arms of the classic or the slim model.
    Player {
        /// Three pixels wide instead of four.
        slim: bool,
    },
    /// The armour shell of a slot, 1 boots to 4 helmet.
    Armor(u8),
}

impl Shapes {
    /// Every model, in the order of [`Self::first`].
    const ALL: [Self; 6] = [
        Self::Player { slim: false },
        Self::Player { slim: true },
        Self::Armor(1),
        Self::Armor(2),
        Self::Armor(3),
        Self::Armor(4),
    ];

    /// The index of the first shape of the model.
    fn first(self) -> u32 {
        let model = match self {
            Self::Player { slim } => u32::from(slim),
            Self::Armor(slot) => 1 + u32::from(slot),
        };
        model * SHAPES_PER_MODEL
    }

    /// The index of the first shape of the part `index` of the model.
    pub(super) fn first_of(self, index: usize) -> u32 {
        self.first() + index as u32 * 2
    }

    /// The model, unposed and whole.
    fn model(self) -> HumanoidModel {
        match self {
            Self::Player { slim } => HumanoidModel::new(slim),
            Self::Armor(slot) => HumanoidModel::armor(slot),
        }
    }
}

/// Where a posed `model` scaled by `scale` about its feet puts its parts, in
/// blocks, in the order of [`HumanoidModel::parts`].
pub(super) fn part_matrices(model: &HumanoidModel, scale: f32) -> [Mat4; 6] {
    let root = Mat4::from_scale(Vec3::splat(scale / 16.0));
    model.parts().map(|part| part.transform(root))
}

/// The boxes of each part of the armour shell of `slot`, 1 boots to 4 helmet.
pub(super) fn armor_box_counts(slot: u8) -> [u32; 6] {
    static COUNTS: LazyLock<[[u32; 6]; 4]> = LazyLock::new(|| {
        [1, 2, 3, 4].map(|slot| {
            HumanoidModel::armor(slot)
                .parts()
                .map(|part| part.boxes.len() as u32)
        })
    });
    COUNTS[usize::from(slot.clamp(1, 4)) - 1]
}

/// A box of a posed model: its shape and where the model puts it, in blocks.
#[derive(Debug, Clone, Copy)]
pub(super) struct PosedBox {
    pub(super) matrix: Mat4,
    pub(super) shape: u32,
}

/// The boxes of the posed `model`, in the order `emit_mesh` writes them, with
/// the whole model scaled by `scale` about its feet.
pub(super) fn posed_boxes(model: &HumanoidModel, shapes: Shapes, scale: f32) -> Vec<PosedBox> {
    let parts = model.parts();
    let mut out = Vec::with_capacity(parts.iter().map(|part| part.boxes.len()).sum());
    for (index, (part, matrix)) in parts.iter().zip(part_matrices(model, scale)).enumerate() {
        let first = shapes.first_of(index);
        out.extend((0..part.boxes.len() as u32).map(|layer| PosedBox {
            matrix,
            shape: first + layer,
        }));
    }
    out
}

/// The corners of every shape, for `Renderer::set_box_shapes`. A shape no
/// model uses is a point.
pub(super) fn corners() -> Vec<BoxCorner> {
    let mut out =
        vec![BoxCorner::default(); Shapes::ALL.len() * SHAPES_PER_MODEL as usize * CORNERS_PER_BOX];
    let mut mesh = Vec::new();
    for shapes in Shapes::ALL {
        let model = shapes.model();
        for (index, part) in model.parts().into_iter().enumerate() {
            for (layer, cuboid) in part.boxes.iter().enumerate() {
                mesh.clear();
                cuboid.emit_triangles(Mat4::IDENTITY, &mut mesh);
                let shape = shapes.first_of(index) as usize + layer;
                // A face is written as the corners 0 1 2 0 2 3.
                let quads = mesh
                    .chunks_exact(6)
                    .flat_map(|quad| [quad[0], quad[1], quad[2], quad[5]]);
                for (corner, vertex) in out[shape * CORNERS_PER_BOX..].iter_mut().zip(quads) {
                    *corner = BoxCorner {
                        position: vertex.position,
                        u: vertex.uv[0],
                        normal: vertex.normal,
                        v: vertex.uv[1],
                    };
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cindral_model::entity::HumanoidPose;

    /// What the vertex shader makes of `boxes`, as triangles.
    fn expand(boxes: &[PosedBox]) -> Vec<([f32; 3], [f32; 2])> {
        let corners = corners();
        boxes
            .iter()
            .flat_map(|posed| {
                let shape = &corners[posed.shape as usize * CORNERS_PER_BOX..][..CORNERS_PER_BOX];
                shape
                    .chunks_exact(4)
                    .flat_map(|quad| [0, 1, 2, 0, 2, 3].map(|index| quad[index]))
                    .map(|corner| {
                        let at = posed.matrix.transform_point3(Vec3::from(corner.position));
                        (at.to_array(), [corner.u, corner.v])
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The boxes of every model are its mesh, corner for corner, whatever its
    /// pose, its scale and its hidden layers.
    #[test]
    fn the_boxes_are_the_mesh_of_the_model() {
        let pose = HumanoidPose {
            limb_swing: 1.3,
            limb_swing_amount: 0.8,
            ..HumanoidPose::default()
        };
        for shapes in Shapes::ALL {
            for (hidden, scale) in [(false, 1.0), (true, 1.0), (false, 1.2)] {
                let mut model = shapes.model();
                if hidden {
                    model.show_skin_layers(0x42);
                }
                model.set_pose(&pose);
                let mesh = model.emit_mesh();
                let boxes = expand(&posed_boxes(&model, shapes, scale));
                assert_eq!(boxes.len(), mesh.len(), "{shapes:?}");
                for (index, (vertex, (position, uv))) in mesh.iter().zip(boxes).enumerate() {
                    let wanted = Vec3::from(vertex.position) * scale;
                    let distance = wanted.distance(Vec3::from(position));
                    assert!(distance < 1e-5, "{shapes:?} vertex {index}: {distance}");
                    assert_eq!(vertex.uv, uv, "{shapes:?} vertex {index}");
                }
            }
        }
    }

    /// Players in every kind of armour, enchanted, hurt, crouching, slim and
    /// with 3D skin layers, drawn from vertices and as boxes: the same picture.
    #[test]
    #[ignore = "requires a GPU adapter"]
    fn the_graphics_card_draws_the_same_players() {
        use super::super::{mesh_entities_with, Eye, MemorySkins, MeshedEntities, Viewer};
        use cindral_game::entity::{
            EntityFlags, EntityId, EntityItem, EntityKind, EntityRenderSnapshot,
        };
        use cindral_model::entity::TextureSlot;
        use cindral_render::{Camera, EntityTexture, Overlay, Renderer};
        use std::collections::HashMap;

        let (width, height) = (960, 540);
        let skin = cindral_assets::skin::procedural_fallback_skin(Default::default());
        let camera = Camera::new(Vec3::new(0.0, 2.2, 5.0), 0.0, -0.2);
        let origin = camera.render_origin().as_vec3();
        // `{ench: [{id: 0s, lvl: 4s}]}`
        let enchanted: std::sync::Arc<[u8]> = std::sync::Arc::from(
            &b"\x0a\0\0\x09\0\x04ench\x0a\0\0\0\x01\x02\0\x02id\0\0\x02\0\x03lvl\0\x04\0\0"[..],
        );
        let entities: Vec<EntityRenderSnapshot> = (0..14_u16)
            .map(|index| {
                let row = f32::from(index / 7);
                let at = Vec3::new(f32::from(index % 7) * 1.1 - 3.3, 0.0, -row * 1.5);
                let mut ent = EntityRenderSnapshot::new(
                    EntityId(i32::from(index)),
                    EntityKind::Player,
                    at - origin,
                );
                ent.light = cindral_world::LightLevel { block: 9, sky: 12 };
                ent.body_yaw = f32::from(index) * 37.0;
                ent.head_yaw = ent.body_yaw + 20.0;
                ent.pitch = f32::from(index) * 5.0 - 30.0;
                ent.limb_swing = f32::from(index);
                ent.limb_swing_amount = 0.7;
                ent.swing_progress = f32::from(index % 4) * 0.2;
                ent.age = 100.0 + f32::from(index);
                ent.hurt = index % 5 == 2;
                ent.uuid = Some([index as u8; 16]);
                let sneaking = if index % 6 == 3 { 2 } else { 0 };
                ent.flags = EntityFlags::new(sneaking, 0x7F);
                if index % 7 != 0 {
                    let first = 298 + 4 * (index as i16 % 5);
                    ent.armor = std::array::from_fn(|slot| {
                        Some(EntityItem {
                            item_id: first + 3 - slot as i16,
                            damage: 0,
                            count: 1,
                            nbt: (index % 2 == 1).then(|| enchanted.clone()),
                        })
                    });
                }
                ent
            })
            .collect();

        let settings = super::super::SkinLayerSettings {
            parts: 0x7F,
            first_person_arm: true,
            skulls: true,
            lod_distance: 40.0,
            head_size: 1.18,
            body_size: 1.15,
            fast: true,
        };
        let skins = MemorySkins::new(Some(settings), &skin);
        let mut renderer = Renderer::new_offscreen(width, height).expect("offscreen renderer");
        assert!(renderer.places_boxes(), "the adapter places boxes");
        renderer.set_box_shapes(&corners());
        let mut textures: HashMap<TextureSlot, EntityTexture> = HashMap::new();
        let mut frame = |compact: bool| {
            let mut meshed = MeshedEntities::default();
            let viewer = Viewer {
                camera: Some(camera.position() - origin),
                compact,
                ..Viewer::default()
            };
            mesh_entities_with(&mut meshed, &entities, &skins, Eye::default(), viewer, None);
            assert_eq!(compact, !meshed.boxes.is_empty());
            assert_eq!(compact, !meshed.glint_boxes.is_empty());
            for slot in meshed.solid.keys().chain(meshed.boxes.keys()) {
                // Any picture will do, as long as each texel is its own.
                textures.entry(*slot).or_insert_with(|| {
                    if matches!(slot, TextureSlot::Steve | TextureSlot::Alex) {
                        return renderer.create_entity_texture(&skin, 64, 64);
                    }
                    let noise = |i: u32| (i.wrapping_mul(2_654_435_761) >> 24) as u8;
                    let rgba: Vec<u8> = (0..64 * 32)
                        .flat_map(|i| [noise(i), noise(i + 7), noise(i + 99), 255])
                        .collect();
                    renderer.create_entity_texture(&rgba, 64, 32)
                });
            }
            let glint = textures
                .entry(TextureSlot::EnchantGlint)
                .or_insert_with(|| {
                    let rgba: Vec<u8> = (0..64 * 64_u32)
                        .flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 4) as u8, 200, 255])
                        .collect();
                    renderer.create_repeating_entity_texture(&rgba, 64, 64)
                });
            let glint = glint.bind_group().clone();
            let bind = |slot: &TextureSlot| textures[slot].bind_group();
            let mut solid: Vec<_> = meshed
                .solid
                .iter()
                .map(|(slot, list)| (list.as_slice(), bind(slot)))
                .collect();
            let voxels: Vec<_> = meshed
                .voxels
                .iter()
                .map(|(slot, list)| (list.as_slice(), bind(slot)))
                .collect();
            assert!(!voxels.is_empty(), "the bare players have voxels");
            renderer.clear_entities();
            if compact {
                renderer.upload_entity_quads(&voxels);
                let boxes: Vec<_> = meshed
                    .boxes
                    .iter()
                    .map(|(slot, list)| (list.as_slice(), bind(slot)))
                    .collect();
                renderer.upload_entity_boxes(&boxes, &[(&meshed.glint_boxes, &glint)]);
            } else {
                solid.extend(voxels);
                let list = meshed.glint.get(&TextureSlot::EnchantGlint);
                renderer.upload_glint_entities(&[(list.expect("a glint"), &glint)]);
            }
            renderer.upload_entities(&solid);
            let mut camera = camera;
            camera.set_aspect(width, height);
            renderer
                .render(&camera, &Overlay::new(width, height))
                .expect("render");
            renderer.read_pixels().expect("pixels")
        };
        let vertices = frame(false);
        let boxes = frame(true);
        if let Ok(folder) = std::env::var("CINDRAL_BOX_DUMP") {
            for (name, image) in [("vertices", &vertices), ("boxes", &boxes)] {
                let file = std::fs::File::create(format!("{folder}/players_{name}.png"));
                let mut encoder =
                    png::Encoder::new(file.expect("dump file"), image.width, image.height);
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                encoder
                    .write_header()
                    .and_then(|mut writer| writer.write_image_data(&image.rgba))
                    .expect("png");
            }
        }
        let pairs = || {
            vertices
                .rgba
                .chunks_exact(4)
                .zip(boxes.rgba.chunks_exact(4))
        };
        let drawn = pairs().filter(|(a, _)| *a != &vertices.rgba[..4]).count();
        assert!(drawn > 20_000, "{drawn} pixels");
        // The last bit of a corner may fall on the other side of a pixel.
        let changed = pairs().filter(|(a, b)| a != b).count();
        assert!(changed * 500 < drawn, "{changed} of {drawn} pixels differ");
    }

    /// A far player of a crowd keeps its body and its armour, and loses the
    /// outer skin layer and the glint; a near one keeps everything.
    #[test]
    fn a_far_player_of_a_crowd_is_drawn_simpler() {
        use super::super::{mesh_entities_with, Eye, MeshedEntities, NoSkins, Viewer};
        use cindral_game::entity::EntityRenderSnapshot;
        use cindral_game::entity::{EntityFlags, EntityId, EntityItem, EntityKind};

        let boxes = |distance: f32, simple_beyond: Option<f32>| {
            let at = Vec3::new(0.0, 0.0, distance);
            let mut ent = EntityRenderSnapshot::new(EntityId(1), EntityKind::Player, at);
            ent.flags = EntityFlags::new(0, 0x7F);
            let ench = b"\x0a\0\0\x09\0\x04ench\x0a\0\0\0\x01\x02\0\x02id\0\0\0\0";
            ent.armor[3] = Some(EntityItem {
                item_id: 310,
                damage: 0,
                count: 1,
                nbt: Some(std::sync::Arc::from(&ench[..])),
            });
            let viewer = Viewer {
                camera: Some(Vec3::ZERO),
                compact: true,
                simple_beyond,
                ..Viewer::default()
            };
            let mut meshed = MeshedEntities::default();
            mesh_entities_with(&mut meshed, &[ent], &NoSkins, Eye::default(), viewer, None);
            let lit: usize = meshed.boxes.values().map(Vec::len).sum();
            (lit, meshed.glint_boxes.len())
        };
        // Twelve boxes of skin, two of a helmet, and two glints on each.
        assert_eq!(boxes(30.0, None), (14, 4));
        assert_eq!(boxes(10.0, Some(20.0)), (14, 4));
        assert_eq!(boxes(30.0, Some(20.0)), (8, 0));
    }

    #[test]
    fn a_spectator_is_only_a_head() {
        let mut model = HumanoidModel::new(true);
        model.keep_head_only();
        let shapes = Shapes::Player { slim: true };
        let boxes = posed_boxes(&model, shapes, 1.0);
        let shapes: Vec<u32> = boxes.iter().map(|posed| posed.shape).collect();
        assert_eq!(shapes, [12, 13]);
    }
}
