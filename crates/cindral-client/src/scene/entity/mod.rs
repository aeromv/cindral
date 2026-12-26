// SPDX-License-Identifier: MIT OR Apache-2.0

//! Entity meshing and rendering resources.
//!
//! - [`textures`]: the texture registry and its GPU upload.
//! - [`mobs`]: one builder per mob family, mapping a snapshot to mesh layers.
//! - [`player`]: the posed player model, shared with held items.
//! - `skins`: the downloads of player skins and capes.
//! - `capes`: the third-party capes of the Capes mod (ADR-0081).
//! - [`pose`]: the humanoid pose of a snapshot.
//! - [`transform`]: where a model stands, turns, falls and sleeps.
//! - [`hand`]: the first-person arm.
//! - `skin_layers`: the voxel outer layers of the 3D Skin Layers mod.
//!
//! Adding a new mob requires three steps:
//! 1. Add a [`TextureSlot`] variant in `cindral-model`.
//! 2. Add an entry in `textures::texture_specs` with the jar path and fallback.
//! 3. Add the kind to the matching family builder in [`mobs`].

mod animals;
mod appearance;
mod armor;
mod armor_stand;
mod arrows;
mod banner_cache;
mod bolt;
mod boxes;
mod capes;
mod creatures;
mod crowd;
pub(crate) mod cull;
mod custom_models;
mod dragon_beam;
mod dragon_death;
#[cfg(test)]
mod far_origin_tests;
mod fire;
pub(crate) mod fishing;
mod glow;
mod guardian_beam;
mod hand;
mod horse_coat;
mod mobs;
mod mushrooms;
mod paintings;
mod player;
mod pose;
mod random_entities;
mod rope;
mod shadow;
mod skin_layers;
mod skins;
mod skull;
mod small_models;
mod specs;
mod textures;
mod tnt_flash;
mod transform;
mod variants;
pub(crate) mod vehicles;
mod xp;

use std::collections::HashMap;

use cindral_game::entity::{EntityKind, EntityRenderSnapshot};
use cindral_model::entity::{BipedStyle, ModelVertex, TextureSlot};
use cindral_render::{EntityBox, EntityVertex, TextureMove};
use glam::{Mat4, Vec3};

use glow::UvMap;

pub(crate) use animals::WITCH_SCALE;
pub use capes::{CapeSettings, OwnCape};
pub use cull::{out_of_view, sphere_out_of_view, CullView};
pub use hand::hand_vertices;
pub(crate) use mobs::posed_humanoid_mob;
pub(crate) use player::{player_head, posed_player};
pub(crate) use pose::arm_pose;
pub(crate) use skin_layers::{too_far, voxel_hat};
pub use skin_layers::{MemorySkins, SkinLayerSettings};
pub(crate) use skins::head_face;
#[cfg(test)]
pub(crate) use skins::NoSkins;
pub(crate) use skins::SkinLookup;
pub(crate) use skull::{owner_skin_slot, skull_part, skull_texture};
pub use textures::{load_or_fallback, procedural_dirt_texture, EntityImages, EntityTextures};
pub(crate) use transform::{body_matrix, part_frame, x_mirror};

/// Meshes entity snapshots into batched vertex lists grouped by [`TextureSlot`].
#[must_use]
pub fn mesh_entities(
    snapshots: &[EntityRenderSnapshot],
) -> HashMap<TextureSlot, Vec<EntityVertex>> {
    let mut meshed = MeshedEntities::default();
    mesh_entities_with(
        &mut meshed,
        snapshots,
        &skins::NoSkins,
        Eye::default(),
        Viewer::default(),
        None,
    );
    meshed.solid
}

/// [`mesh_entities`] into a caller-provided map.
pub fn mesh_entities_into(
    snapshots: &[EntityRenderSnapshot],
    out: &mut HashMap<TextureSlot, Vec<EntityVertex>>,
) {
    *out = mesh_entities(snapshots);
}

/// [`mesh_entities`] with the skin and the 3D Skin Layers settings of `skins`,
/// seen from `camera`: for the benchmark and the screenshots. The voxels go to
/// `voxels`, whose buffers a caller keeps from one frame to the next.
#[must_use]
pub fn mesh_entities_with_skins(
    voxels: &mut HashMap<TextureSlot, Vec<EntityVertex>>,
    snapshots: &[EntityRenderSnapshot],
    skins: &MemorySkins,
    camera: Vec3,
) -> HashMap<TextureSlot, Vec<EntityVertex>> {
    let eye = Eye {
        position: camera,
        ..Eye::default()
    };
    let viewer = Viewer {
        camera: Some(camera),
        ..Viewer::default()
    };
    let mut meshed = MeshedEntities {
        voxels: std::mem::take(voxels),
        ..MeshedEntities::default()
    };
    mesh_entities_with(&mut meshed, snapshots, skins, eye, viewer, None);
    *voxels = meshed.voxels;
    meshed.solid
}

/// The camera of the frame: where it is and where it looks (radians, in the
/// convention of `cindral_render::Camera`), which the sprites face and the
/// first-person rod hangs from.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Eye {
    /// The position, in the space of the snapshots.
    pub(super) position: Vec3,
    /// The yaw.
    pub(super) yaw: f32,
    /// The pitch.
    pub(super) pitch: f32,
    /// The swing progress of the first-person arm (`HandPose::swing`).
    pub(super) hand_swing: f32,
}

/// What the viewer's own state and settings change in the meshes.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Viewer {
    /// Whether the local player is a spectator, who sees invisible entities
    /// as ghosts.
    pub(super) spectator: bool,
    /// The pose of the players: 1.8, or 1.7 with the 1.7 Animations mod.
    pub(super) style: BipedStyle,
    /// Where the world is seen from, which the level of detail of the 3D
    /// Skin Layers depends on; `None` in the inventory preview.
    pub(super) camera: Option<Vec3>,
    /// Whether the renderer takes the players and the armour as boxes and the
    /// 3D skin layers as quads ([`MeshedEntities::boxes`]).
    pub(super) compact: bool,
    /// The distance past which the players of a crowd are drawn simpler, while
    /// the Crowd Mode option has it on.
    pub(super) simple_beyond: Option<f32>,
}

impl Viewer {
    /// Whether `ent` is a far player of a crowd, drawn without the outer skin
    /// layer and the enchantment glint. What it wears and holds stays.
    fn simplifies(&self, ent: &EntityRenderSnapshot) -> bool {
        let (Some(distance), Some(camera)) = (self.simple_beyond, self.camera) else {
            return false;
        };
        ent.kind == EntityKind::Player && ent.position.distance_squared(camera) > distance.powi(2)
    }
}

/// The lists of a frame, by the texture they are drawn with.
type Batches<T> = HashMap<TextureSlot, Vec<T>>;

/// The meshes of a frame: the lit entities, and the glowing layers that are
/// added over them.
#[derive(Default)]
pub(crate) struct MeshedEntities {
    pub(crate) solid: HashMap<TextureSlot, Vec<EntityVertex>>,
    pub(crate) additive: HashMap<TextureSlot, Vec<EntityVertex>>,
    /// The glint of armour, drawn only where the armour is.
    pub(crate) glint: HashMap<TextureSlot, Vec<EntityVertex>>,
    /// The invisible entities a spectator sees, drawn translucent.
    ghost: HashMap<TextureSlot, Vec<EntityVertex>>,
    /// The guardian beams, opaque and coloured by their tint.
    tinted: HashMap<TextureSlot, Vec<EntityVertex>>,
    /// The shadows under the entities.
    pub(crate) shadows: HashMap<TextureSlot, Vec<EntityVertex>>,
    /// The voxels of the lit players, apart from `solid`: they are the
    /// largest lists. Four vertices a quad for a [`Viewer::compact`], six
    /// otherwise.
    pub(crate) voxels: HashMap<TextureSlot, Vec<EntityVertex>>,
    /// The boxes of players and armour, for a [`Viewer::compact`] only.
    pub(crate) boxes: HashMap<TextureSlot, Vec<EntityBox>>,
    /// The glint over them.
    pub(crate) glint_boxes: Vec<EntityBox>,
}

impl MeshedEntities {
    /// Empties every list and keeps the buffers for the next frame: a crowd
    /// fills megabytes a frame, and asking the system for them each time costs
    /// more than the vertices. A list the last frame left empty is dropped, so
    /// the skins of players long gone hold no memory.
    fn recycle(&mut self) {
        for lists in [
            &mut self.solid,
            &mut self.additive,
            &mut self.glint,
            &mut self.ghost,
            &mut self.tinted,
            &mut self.shadows,
            &mut self.voxels,
        ] {
            lists.retain(|_, list| {
                let used = !list.is_empty();
                list.clear();
                used
            });
        }
        self.boxes.retain(|_, list| {
            let used = !list.is_empty();
            list.clear();
            used
        });
        self.glint_boxes.clear();
    }
}

/// [`mesh_entities`] with the downloaded skins and capes of players, into
/// `out`, whose lists of the last frame are replaced and whose buffers are
/// reused.
pub(super) fn mesh_entities_with(
    out: &mut MeshedEntities,
    snapshots: &[EntityRenderSnapshot],
    skins: &dyn skins::SkinLookup,
    eye: Eye,
    viewer: Viewer,
    view: Option<CullView>,
) {
    let (camera, view_yaw, view_pitch) = (eye.position, eye.yaw, eye.pitch);
    out.recycle();
    let MeshedEntities {
        solid,
        additive,
        glint,
        ghost,
        tinted,
        shadows,
        voxels: voxel_batches,
        boxes,
        glint_boxes,
    } = out;

    let vanilla_fire;
    let fire_strips = match skins.fire_strips() {
        Some(strips) => strips,
        None => {
            vanilla_fire = fire::FireStrips::default();
            &vanilla_fire
        }
    };
    for ent in snapshots {
        // A beam can be in view while its guardian is not
        // (`RenderGuardian.shouldRender`).
        guardian_beam::add_beam(tinted, ent);
        // What the player cannot see is not meshed; `snapshots` stays whole for the
        // entities that read another one (a bobber, a leash, a crystal beam).
        if view.is_some_and(|view| cull::out_of_view(ent, view)) {
            continue;
        }
        let matrix = transform::model_matrix(ent);
        let xform = MatrixTransform::new(matrix);
        let light = entity_light(ent);
        let layers = if crowd::is_plain_player(ent, viewer) {
            let lists = crowd::PlayerLists {
                boxes,
                glint: glint_boxes,
                voxels: voxel_batches,
            };
            crowd::add_player(lists, ent, skins, viewer, (&matrix, light))
        } else {
            mobs::build_entity_layers_for(ent, skins, viewer)
        };
        for layer in layers {
            if let Some(glow) = layer.glow {
                let word = glow.light_word();
                let map_uv = glow.uv.mapping();
                let target = if glow.equal_depth {
                    &mut *glint
                } else {
                    &mut *additive
                };
                let dest = target.entry(layer.slot).or_default();
                dest.reserve(layer.vertices.len());
                dest.extend(layer.vertices.into_iter().map(|mut vertex| {
                    vertex.uv = map_uv(vertex.uv);
                    xform.transform(vertex, word)
                }));
                continue;
            }
            let light = light | dye_bits(layer.dye) | (u32::from(layer.cutoff) << CUTOFF_SHIFT);
            if !layer.boxes.is_empty() {
                add_boxes(boxes, glint_boxes, &layer, &matrix, light);
            }
            let target = if layer.translucent {
                &mut *ghost
            } else {
                &mut *solid
            };
            let dest = target.entry(layer.slot).or_default();
            dest.reserve(layer.vertices.len());
            let start = dest.len();
            dest.extend(
                layer
                    .vertices
                    .into_iter()
                    .map(|vertex| xform.transform(vertex, light)),
            );
            // The glint lies on the same corners: only the colour and the
            // place in the texture differ.
            for pass in layer.glint.iter().flatten() {
                let word = pass.light_word();
                let map_uv = pass.uv.mapping();
                let shine = glint.entry(TextureSlot::EnchantGlint).or_default();
                shine.extend(dest[start..].iter().map(|vertex| EntityVertex {
                    uv: map_uv(vertex.uv),
                    light: word,
                    ..*vertex
                }));
            }
            if let Some(voxels) = &layer.voxels {
                if layer.translucent {
                    voxels.append(&matrix, viewer.camera, light, dest);
                } else {
                    let dest = voxel_batches.entry(layer.slot).or_default();
                    if viewer.compact {
                        voxels.append_quads(&matrix, viewer.camera, light, dest);
                    } else {
                        voxels.append(&matrix, viewer.camera, light, dest);
                    }
                }
            }
        }
        fire::add_fire(solid, ent, view_yaw, fire_strips);
        arrows::add_flying_arrow(solid, ent, light);
        vehicles::add_vehicle(solid, ent, light);
        xp::add_xp_orb(solid, ent, light, view_yaw, view_pitch);
        paintings::add_painting(solid, ent, light);
        small_models::add_small_model(solid, ent, light);
        bolt::add_lightning(additive, ent);
        tnt_flash::add_flash(additive, ent);
        rope::add_leash(solid, ent);
        dragon_beam::add_beam(solid, ent, snapshots);
        fishing::add_bobber(solid, ent, snapshots, light, eye);
        shadow::add_shadow(shadows, ent, camera);
    }
}

/// Adds the boxes of `layer`, carried to the world by `matrix`, and the glint
/// over them.
fn add_boxes(
    boxes: &mut Batches<EntityBox>,
    glint: &mut Vec<EntityBox>,
    layer: &mobs::EntityLayer,
    matrix: &Mat4,
    light: u32,
) {
    let dest = boxes.entry(layer.slot).or_default();
    for posed in &layer.boxes {
        let placed = EntityBox::new(*matrix * posed.matrix, posed.shape, light);
        dest.push(placed);
        glint.extend(layer.glint.iter().flatten().map(|pass| {
            let UvMap {
                shift,
                angle,
                scale,
            } = pass.uv;
            placed.moved_texture(pass.light_word(), TextureMove::new(shift, angle, scale))
        }));
    }
}

/// One vertex through a model matrix.
fn transform_vertex(mv: ModelVertex, matrix: &Mat4, light: u32) -> EntityVertex {
    MatrixTransform::new(*matrix).transform(mv, light)
}

/// Bit of [`EntityVertex::light`] that tints the vertex red, as the hurt and
/// death flash does (read by `entity.wgsl`).
const HURT_BIT: u32 = 1 << 8;
/// Shift of the 4-bit white flash level (the fusing creeper).
const FLASH_SHIFT: u32 = 9;
/// Bit that enables the dye tint, and the shift of its 4-bit colour.
const DYE_BIT: u32 = 1 << 13;
const DYE_SHIFT: u32 = 14;
/// Shift of the 5-bit alpha cutoff of a dissolving layer.
const CUTOFF_SHIFT: u32 = 27;

/// Full block and sky light (`15728880` in the reference).
const FULL_LIGHT: u32 = 0x0000_00FF;

/// Whether the entity ignores the world light: the wither, the blaze and the
/// magma cube return the full light from `getBrightnessForRender`.
fn lights_itself(kind: EntityKind) -> bool {
    matches!(
        kind,
        EntityKind::Wither | EntityKind::Blaze | EntityKind::MagmaCube
    )
}

/// The block and sky light nibbles of an entity's vertices: the light of the
/// block it stands in (MCP `Entity.getBrightnessForRender`).
fn world_light_bits(entity: &EntityRenderSnapshot) -> u32 {
    if lights_itself(entity.kind) {
        return FULL_LIGHT;
    }
    u32::from(entity.light.block.min(15)) | (u32::from(entity.light.sky.min(15)) << 4)
}

/// The packed light of an entity's vertices: light, hurt tint and creeper
/// flash.
fn entity_light(entity: &EntityRenderSnapshot) -> u32 {
    let hurt = if entity.hurt { HURT_BIT } else { 0 };
    world_light_bits(entity) | hurt | (flash_level(entity.fuse_flash) << FLASH_SHIFT)
}

/// The white flash of a creeper as a level `0..=15`: it blinks, white every
/// other tenth of the fuse (MCP `RenderCreeper.getColorMultiplier`).
fn flash_level(fuse_flash: f32) -> u32 {
    if fuse_flash <= 0.0 || (fuse_flash * 10.0) as i32 % 2 == 0 {
        return 0;
    }
    (fuse_flash.min(1.0) * 15.0).round() as u32
}

/// The dye tint bits of a layer.
fn dye_bits(dye: Option<u8>) -> u32 {
    dye.map_or(0, |color| DYE_BIT | (u32::from(color & 15) << DYE_SHIFT))
}

struct MatrixTransform {
    matrix: Mat4,
    inv_normal_scale: Option<f32>,
}

impl MatrixTransform {
    fn new(matrix: Mat4) -> Self {
        let sx2 = matrix.x_axis.truncate().length_squared();
        let sy2 = matrix.y_axis.truncate().length_squared();
        let sz2 = matrix.z_axis.truncate().length_squared();
        let inv_normal_scale = if (sx2 - sy2).abs() < 1e-4 && (sx2 - sz2).abs() < 1e-4 && sx2 > 1e-6
        {
            Some(1.0 / sx2.sqrt())
        } else {
            None
        };
        Self {
            matrix,
            inv_normal_scale,
        }
    }

    #[inline(always)]
    fn transform(&self, mv: ModelVertex, light: u32) -> EntityVertex {
        let position = self
            .matrix
            .transform_point3(Vec3::from(mv.position))
            .to_array();
        let normal = match self.inv_normal_scale {
            Some(inv_scale) => {
                (self.matrix.transform_vector3(Vec3::from(mv.normal)) * inv_scale).to_array()
            }
            None => self
                .matrix
                .transform_vector3(Vec3::from(mv.normal))
                .normalize_or_zero()
                .to_array(),
        };
        EntityVertex {
            position,
            normal,
            uv: mv.uv,
            light,
        }
    }
}

#[cfg(test)]
mod light_tests {
    use super::*;

    #[test]
    fn the_flash_blinks_and_grows_with_the_fuse() {
        assert_eq!(flash_level(0.0), 0);
        assert_eq!(flash_level(0.05), 0, "the first tenth is dark");
        assert!(flash_level(0.15) > 0, "the second tenth is white");
        assert_eq!(flash_level(0.25), 0);
        assert_eq!(flash_level(0.95), 14);
    }

    #[test]
    fn a_dye_is_packed_above_the_hurt_and_flash_bits() {
        assert_eq!(dye_bits(None), 0);
        assert_eq!(dye_bits(Some(0)), DYE_BIT);
        assert_eq!(dye_bits(Some(14)), DYE_BIT | (14 << DYE_SHIFT));
        let entity = EntityRenderSnapshot::new(
            cindral_game::entity::EntityId(1),
            cindral_game::entity::EntityKind::Sheep,
            Vec3::ZERO,
        );
        assert_eq!(entity_light(&entity) & !0xFF, 0);
    }
}

#[cfg(test)]
mod world_light_tests {
    use super::*;
    use cindral_game::entity::EntityId;
    use cindral_world::LightLevel;

    fn entity(kind: EntityKind, light: LightLevel) -> EntityRenderSnapshot {
        let mut entity = EntityRenderSnapshot::new(EntityId(1), kind, Vec3::ZERO);
        entity.light = light;
        entity
    }

    #[test]
    fn a_mob_is_lit_by_the_block_it_stands_in() {
        let dark = entity(EntityKind::Zombie, LightLevel::DARK);
        assert_eq!(entity_light(&dark) & 0xFF, 0);
        let lamp = entity(EntityKind::Zombie, LightLevel { block: 7, sky: 3 });
        assert_eq!(entity_light(&lamp) & 0xFF, 7 | (3 << 4));
        let day = entity(EntityKind::Zombie, LightLevel::FULL_SKY);
        assert_eq!(entity_light(&day) & 0xFF, 15 << 4);
    }

    #[test]
    fn the_wither_the_blaze_and_the_magma_cube_ignore_the_world_light() {
        for kind in [EntityKind::Wither, EntityKind::Blaze, EntityKind::MagmaCube] {
            assert_eq!(entity_light(&entity(kind, LightLevel::DARK)) & 0xFF, 0xFF);
        }
        assert_eq!(
            entity_light(&entity(EntityKind::Creeper, LightLevel::DARK)) & 0xFF,
            0
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cindral_game::entity::{EntityFlags, EntityId, EntityKind};

    #[test]
    fn empty_snapshots_produce_empty_batches() {
        let batches = mesh_entities(&[]);
        assert!(batches.is_empty());
    }

    #[test]
    fn live_entities_mesh_into_their_respective_batches() {
        let snapshots = [
            EntityRenderSnapshot {
                id: EntityId(1),
                kind: EntityKind::Player,
                light: cindral_world::LightLevel::FULL_SKY,
                origin: glam::DVec3::ZERO,
                position: Vec3::new(10.0, 64.0, 10.0),
                yaw: 0.0,
                body_yaw: 0.0,
                pitch: 0.0,
                head_yaw: 0.0,
                limb_swing: 0.5,
                limb_swing_amount: 0.3,
                swing_progress: 0.0,
                fuse_flash: 0.0,
                hurt: false,
                death_time: 0.0,
                bed: None,
                meta: Default::default(),
                cape: Default::default(),
                name_tag: None,
                profile: None,
                uuid: Some([0; 16]),
                held: None,
                armor: [None, None, None, None],
                spectator: false,
                object_data: 0,
                shadow: Default::default(),
                item: None,
                age: 0.0,
                frame_direction: 0,
                frame_rotation: 0,
                use_ticks: 0,
                fishing: false,
                riding: false,
                leash: None,
                beam: None,
                flight: None,
                squish: 0.0,
                squid: Default::default(),
                horse: None,
                mob: cindral_game::entity::MobPose::None,
                ridden: false,
                block_lights: std::sync::Arc::default(),
                tied_to_hand: false,
                local: false,
                ghost_visible: false,
                flags: EntityFlags::new(0, 0x7F),
            },
            EntityRenderSnapshot {
                id: EntityId(2),
                kind: EntityKind::Zombie,
                light: cindral_world::LightLevel::FULL_SKY,
                origin: glam::DVec3::ZERO,
                position: Vec3::new(12.0, 64.0, 10.0),
                yaw: 90.0,
                body_yaw: 90.0,
                pitch: 0.0,
                head_yaw: 90.0,
                limb_swing: 0.0,
                limb_swing_amount: 0.0,
                swing_progress: 0.0,
                fuse_flash: 0.0,
                hurt: false,
                death_time: 0.0,
                bed: None,
                meta: Default::default(),
                cape: Default::default(),
                name_tag: None,
                profile: None,
                uuid: None,
                held: None,
                armor: [None, None, None, None],
                spectator: false,
                object_data: 0,
                shadow: Default::default(),
                item: None,
                age: 0.0,
                frame_direction: 0,
                frame_rotation: 0,
                use_ticks: 0,
                fishing: false,
                riding: false,
                leash: None,
                beam: None,
                flight: None,
                squish: 0.0,
                squid: Default::default(),
                horse: None,
                mob: cindral_game::entity::MobPose::None,
                ridden: false,
                block_lights: std::sync::Arc::default(),
                tied_to_hand: false,
                local: false,
                ghost_visible: false,
                flags: EntityFlags::default(),
            },
            EntityRenderSnapshot {
                id: EntityId(3),
                kind: EntityKind::Cow,
                light: cindral_world::LightLevel::FULL_SKY,
                origin: glam::DVec3::ZERO,
                position: Vec3::new(14.0, 64.0, 10.0),
                yaw: 180.0,
                body_yaw: 180.0,
                pitch: 0.0,
                head_yaw: 180.0,
                limb_swing: 1.0,
                limb_swing_amount: 0.5,
                swing_progress: 0.0,
                fuse_flash: 0.0,
                hurt: false,
                death_time: 0.0,
                bed: None,
                meta: Default::default(),
                cape: Default::default(),
                name_tag: None,
                profile: None,
                uuid: None,
                held: None,
                armor: [None, None, None, None],
                spectator: false,
                object_data: 0,
                shadow: Default::default(),
                item: None,
                age: 0.0,
                frame_direction: 0,
                frame_rotation: 0,
                use_ticks: 0,
                fishing: false,
                riding: false,
                leash: None,
                beam: None,
                flight: None,
                squish: 0.0,
                squid: Default::default(),
                horse: None,
                mob: cindral_game::entity::MobPose::None,
                ridden: false,
                block_lights: std::sync::Arc::default(),
                tied_to_hand: false,
                local: false,
                ghost_visible: false,
                flags: EntityFlags::default(),
            },
            // A dropped item has no entity mesh: P3 draws it from its item model.
            EntityRenderSnapshot {
                id: EntityId(4),
                kind: EntityKind::Item,
                light: cindral_world::LightLevel::FULL_SKY,
                origin: glam::DVec3::ZERO,
                position: Vec3::new(16.0, 64.25, 10.0),
                yaw: 45.0,
                body_yaw: 45.0,
                pitch: 0.0,
                head_yaw: 45.0,
                limb_swing: 0.0,
                limb_swing_amount: 0.0,
                swing_progress: 0.0,
                fuse_flash: 0.0,
                hurt: false,
                death_time: 0.0,
                bed: None,
                meta: Default::default(),
                cape: Default::default(),
                name_tag: None,
                profile: None,
                uuid: None,
                held: None,
                armor: [None, None, None, None],
                spectator: false,
                object_data: 0,
                shadow: Default::default(),
                item: None,
                age: 0.0,
                frame_direction: 0,
                frame_rotation: 0,
                use_ticks: 0,
                fishing: false,
                riding: false,
                leash: None,
                beam: None,
                flight: None,
                squish: 0.0,
                squid: Default::default(),
                horse: None,
                mob: cindral_game::entity::MobPose::None,
                ridden: false,
                block_lights: std::sync::Arc::default(),
                tied_to_hand: false,
                local: false,
                ghost_visible: false,
                flags: EntityFlags::default(),
            },
        ];

        let batches = mesh_entities(&snapshots);
        assert_eq!(batches[&TextureSlot::Steve].len(), 432);
        assert_eq!(batches[&TextureSlot::Zombie].len(), 432);
        assert_eq!(batches[&TextureSlot::Cow].len(), 324);
        assert_eq!(batches.len(), 3, "the dropped item adds no entity batch");
        assert!(!batches.contains_key(&TextureSlot::Alex));
    }
}
