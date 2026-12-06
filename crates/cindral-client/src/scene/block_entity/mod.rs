// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tile-entity rendering: the blocks that vanilla draws with a renderer
//! instead of a block model (MCP `TileEntityRendererDispatcher`, P7c).
//!
//! The chunk mesher hands the render thread one
//! [`BlockEntityRef`] per chest and sign. Each frame this module turns the
//! ones in range into entity vertices grouped by texture, which the entity
//! pass draws like any mob.
//!
//! - `chest`: chests, trapped chests, ender chests, single and double, with the
//!   lid angle of the `Block Action` state.
//! - `sign`: standing and wall signs with their four lines of text.
//! - `banner`: standing and wall banners, textured by `banner_texture`.
//! - `skull`: placed skulls, with the owner's skin for a player skull.
//! - `item`: skull and banner items, drawn with the same models (`builtin/entity`).

mod additive;
mod banner;
mod banner_patterns;
mod banner_texture;
mod beacon;
mod book;
pub(crate) use book::facing;
mod book_state;
mod chest;
mod end_portal;
mod flower_pot;
mod item;
mod sign;
mod sign_text;
mod skull;
mod spawner;

use std::collections::HashMap;

use cindral_game::server::block_entities::{EntityTable, SignTable};
use cindral_game::server::chest_lids::ChestLids;
use cindral_mesh::{BlockEntityKind, BlockEntityRef};
use cindral_model::entity::{ModelVertex, TextureSlot};
use cindral_render::EntityVertex;
use cindral_ui::FontAtlas;
use cindral_world::LightLevel;
use glam::Vec3;

pub(crate) use flower_pot::push_pot_plants;
pub(crate) use item::{entity_item_mesh, is_entity_item, ENDER_CHEST, TRAPPED_CHEST};
pub(crate) use sign::SignCache;
pub(crate) use spawner::{mob_pose, spin_degrees};

use crate::scene::entity::{sphere_out_of_view, CullView, SkinLookup};
pub(crate) use banner_texture::{compose as compose_banner, BannerDesign, Image};

/// Squared distance beyond which a tile entity is not drawn
/// (`TileEntity.getMaxRenderDistanceSquared`, 64 blocks).
const MAX_RENDER_DISTANCE_SQUARED: f32 = 4096.0;
/// The same for a beacon, whose beam is seen from afar
/// (`TileEntityBeacon.getMaxRenderDistanceSquared`, 256 blocks).
const BEACON_RENDER_DISTANCE_SQUARED: f32 = 65_536.0;

/// What the renderers need besides the block itself.
pub(crate) struct BlockEntityScene<'a> {
    /// The lid angles of the chests.
    pub lids: &'a ChestLids,
    /// The text of the signs.
    pub signs: &'a SignTable,
    /// The last update of the other block entities (skull type, banner
    /// patterns, beacon levels, spawner mob, flower pot contents).
    pub data: &'a EntityTable,
    /// The downloaded skins, for the player skulls.
    pub skins: &'a dyn SkinLookup,
    /// Seconds since the client started, for the animations that do not
    /// follow the world clock (the beam, the book).
    pub seconds: f32,
    /// The font the sign text is laid out with, `None` before it is loaded.
    /// It must be the atlas `EntityTextures::sync_sign_font` was given, since
    /// the glyph UVs address that texture.
    pub font: Option<&'a FontAtlas>,
    /// Interpolation between two ticks.
    pub partial_tick: f32,
    /// The camera relative to [`Self::origin`], for the distance cut.
    pub camera: Vec3,
    /// The render origin (whole blocks): the entries the renderers get have
    /// their `position` relative to it, so the vertices are built from small
    /// numbers (F2-1b). Lookups by world position use
    /// [`BlockEntityScene::world_position`].
    pub origin: [i32; 3],
    /// The view, in the space of [`Self::camera`]: what lies outside it is
    /// not built, as the reference draws only the tile entities of the
    /// chunks in the frustum. `None` builds everything in range.
    pub cull: Option<CullView>,
    /// The sign text laid out in earlier frames; `None` lays it out again.
    pub sign_cache: Option<&'a SignCache>,
}

impl BlockEntityScene<'_> {
    /// The world position of `entry`, whose `position` is relative to the
    /// origin: the key of the data tables and the seed of the animations.
    pub(crate) fn world_position(&self, entry: &BlockEntityRef) -> [i32; 3] {
        let [x, y, z] = entry.position;
        let [ox, oy, oz] = self.origin;
        [x + ox, y + oy, z + oz]
    }
}

/// Vertices grouped by the texture they sample.
pub(crate) type Batches = HashMap<TextureSlot, Vec<EntityVertex>>;

/// The banner designs of a frame by the slot their vertices use; the texture
/// cache composes the ones it has not got.
pub(crate) type BannerDesigns = HashMap<TextureSlot, BannerDesign>;

/// What the tile entities of a frame draw.
#[derive(Debug, Default)]
pub(crate) struct BlockEntityMeshes {
    /// Lit and opaque: chests, signs, skulls, banners.
    pub solid: Batches,
    /// Blended over the world: the beacon beam, the end portal.
    pub additive: Batches,
    /// The textures the banners of `solid` need.
    pub banners: BannerDesigns,
}

/// The vertices of every tile entity of `entries` in range, by texture.
#[must_use]
pub(crate) fn mesh_block_entities<'a>(
    entries: impl Iterator<Item = &'a BlockEntityRef>,
    scene: &BlockEntityScene<'_>,
) -> BlockEntityMeshes {
    let mut meshes = BlockEntityMeshes::default();
    let batches = &mut meshes.solid;
    let banners = &mut meshes.banners;
    let additive = &mut meshes.additive;
    for world in entries {
        let [x, y, z] = world.position;
        let [ox, oy, oz] = scene.origin;
        let entry = &BlockEntityRef {
            position: [x - ox, y - oy, z - oz],
            ..*world
        };
        if !in_range(entry, scene.camera) || scene.cull.is_some_and(|view| outside(entry, view)) {
            continue;
        }
        match BlockEntityKind::of(entry.state) {
            Some(BlockEntityKind::Beacon) => beacon::add_beam(additive, entry, scene),
            Some(BlockEntityKind::EndPortal) => end_portal::add_end_portal(additive, entry, scene),
            Some(
                BlockEntityKind::Chest
                | BlockEntityKind::TrappedChest
                | BlockEntityKind::EnderChest,
            ) => chest::add_chest(batches, entry, scene),
            Some(BlockEntityKind::StandingSign | BlockEntityKind::WallSign) => {
                sign::add_sign(batches, entry, scene);
            }
            Some(BlockEntityKind::StandingBanner | BlockEntityKind::WallBanner) => {
                banner::add_banner(batches, banners, entry, scene);
            }
            Some(BlockEntityKind::Skull) => skull::add_skull(batches, entry, scene),
            Some(BlockEntityKind::Spawner) => spawner::add_spawner(batches, entry, scene),
            Some(BlockEntityKind::EnchantingTable) => book::add_book(batches, entry, scene),
            // The plant is added to the terrain mesh, see `push_pot_plants`.
            Some(BlockEntityKind::FlowerPot) | None => {}
        }
    }
    meshes
}

/// How far a tile entity reaches from the centre of its block: a banner is
/// two blocks tall, and a chest lid or a sign board stays well inside.
const CULL_RADIUS: f32 = 2.0;

/// Whether the tile entity lies outside the view. The beacon beam and the
/// end portal reach far beyond their block and are always kept.
fn outside(entry: &BlockEntityRef, view: CullView) -> bool {
    if matches!(
        BlockEntityKind::of(entry.state),
        Some(BlockEntityKind::Beacon | BlockEntityKind::EndPortal)
    ) {
        return false;
    }
    let [x, y, z] = entry.position;
    let centre = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    sphere_out_of_view(centre, CULL_RADIUS, view)
}

/// Whether the block is near enough to draw; both are relative to the origin.
fn in_range(entry: &BlockEntityRef, camera: Vec3) -> bool {
    let [x, y, z] = entry.position;
    let centre = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let limit = if BlockEntityKind::of(entry.state) == Some(BlockEntityKind::Beacon) {
        BEACON_RENDER_DISTANCE_SQUARED
    } else {
        MAX_RENDER_DISTANCE_SQUARED
    };
    centre.distance_squared(camera) <= limit
}

/// The packed light word of a tile entity's vertices (`block | sky << 4`).
fn light_word(entry: &BlockEntityRef) -> u32 {
    packed_light(entry.light)
}

/// The packed light word of `light` (`block | sky << 4`).
fn packed_light(light: LightLevel) -> u32 {
    u32::from(light.block.min(15)) | (u32::from(light.sky.min(15)) << 4)
}

/// Moves model-space vertices to the block at `entry` and appends them.
fn push_at_block(
    out: &mut Vec<EntityVertex>,
    vertices: impl IntoIterator<Item = ModelVertex>,
    entry: &BlockEntityRef,
) {
    let [x, y, z] = entry.position;
    let origin = Vec3::new(x as f32, y as f32, z as f32);
    let light = light_word(entry);
    out.extend(vertices.into_iter().map(|vertex| EntityVertex {
        position: (Vec3::from(vertex.position) + origin).to_array(),
        normal: vertex.normal,
        uv: vertex.uv,
        light,
    }));
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use cindral_game::server::block_entities::{EntityTable, SignTable};
    use cindral_world::BlockState;

    use super::*;

    const STANDING_SIGN: u16 = 63;
    const CHEST: u16 = 54;
    const BEACON: u16 = 138;

    fn at(id: u16, position: [i32; 3]) -> BlockEntityRef {
        BlockEntityRef {
            position,
            state: BlockState::new(id, 0),
            same_neighbour: cindral_mesh::SameNeighbours::default(),
            light: LightLevel { block: 0, sky: 15 },
        }
    }

    /// Looking down -z from the origin, with a 70-degree view.
    const VIEW: CullView = CullView {
        eye: Vec3::ZERO,
        forward: Vec3::NEG_Z,
        half_angle: 0.959,
    };

    struct World {
        lids: ChestLids,
        signs: SignTable,
        data: EntityTable,
        font: Arc<FontAtlas>,
    }

    impl World {
        fn new(signs: SignTable) -> Self {
            Self {
                lids: ChestLids::default(),
                signs,
                data: EntityTable::new(),
                font: Arc::new(FontAtlas::fallback()),
            }
        }

        fn scene<'a>(
            &'a self,
            cull: Option<CullView>,
            sign_cache: Option<&'a SignCache>,
        ) -> BlockEntityScene<'a> {
            BlockEntityScene {
                lids: &self.lids,
                signs: &self.signs,
                data: &self.data,
                skins: &crate::scene::entity::NoSkins,
                seconds: 0.0,
                font: Some(&self.font),
                partial_tick: 0.0,
                camera: Vec3::ZERO,
                origin: [0; 3],
                cull,
                sign_cache,
            }
        }
    }

    fn vertices(meshes: &BlockEntityMeshes) -> usize {
        meshes
            .solid
            .values()
            .chain(meshes.additive.values())
            .map(Vec::len)
            .sum()
    }

    #[test]
    fn what_is_behind_or_beside_the_view_is_not_built() {
        let world = World::new(SignTable::new());
        let ahead = [at(CHEST, [0, 0, -10])];
        let behind = [at(CHEST, [0, 0, 10])];
        let beside = [at(CHEST, [30, 0, -1])];
        let close_behind = [at(CHEST, [0, 0, 2])];
        let scene = world.scene(Some(VIEW), None);
        assert!(vertices(&mesh_block_entities(ahead.iter(), &scene)) > 0);
        assert_eq!(vertices(&mesh_block_entities(behind.iter(), &scene)), 0);
        assert_eq!(vertices(&mesh_block_entities(beside.iter(), &scene)), 0);
        assert!(
            vertices(&mesh_block_entities(close_behind.iter(), &scene)) > 0,
            "near the eye everything is kept"
        );
        // Without a view everything in range is built, as before.
        let all = world.scene(None, None);
        assert!(vertices(&mesh_block_entities(behind.iter(), &all)) > 0);
    }

    #[test]
    fn a_beacon_behind_the_view_keeps_its_beam() {
        let world = World::new(SignTable::new());
        let behind = [at(BEACON, [0, 0, 20])];
        let scene = world.scene(Some(VIEW), None);
        let uncut = world.scene(None, None);
        assert_eq!(
            vertices(&mesh_block_entities(behind.iter(), &scene)),
            vertices(&mesh_block_entities(behind.iter(), &uncut))
        );
    }

    /// Times a lobby wall of signs and chests, with and without the view cut
    /// and the sign cache; run in release on the reference PC:
    /// `cargo test --release -p cindral-client --lib sign_wall_timing -- --ignored --nocapture`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn sign_wall_timing() {
        // The game installs its language at start; without one every chat
        // parse builds the fallback table, which would swamp the timing.
        crate::language::install(Arc::new(crate::language::offline()));
        let mut signs = SignTable::new();
        let mut entries = Vec::new();
        for x in -15..15 {
            for y in 0..6 {
                for z in [-12, 12] {
                    entries.push(at(STANDING_SIGN, [x, y, z]));
                    signs.insert(
                        (x, y, z),
                        [
                            r#"{"text":"","extra":[{"text":"[Join]","color":"green","bold":true}]}"#
                                .to_owned(),
                            r#"{"text":"Bedwars Solo"}"#.to_owned(),
                            r#"{"text":"12/16 players","color":"gray"}"#.to_owned(),
                            r#"{"text":"Click to play!","italic":true}"#.to_owned(),
                        ],
                    );
                }
            }
            entries.push(at(CHEST, [x, 0, -6]));
            entries.push(at(CHEST, [x, 0, 6]));
        }
        let world = World::new(signs);
        let cache = SignCache::default();
        let time = |cull: Option<CullView>, cache: Option<&SignCache>| {
            let scene = world.scene(cull, cache);
            let frames = 200;
            let start = std::time::Instant::now();
            let mut total = 0;
            for _ in 0..frames {
                if let Some(cache) = cache {
                    cache.begin_frame(Some(&world.font));
                }
                total += vertices(&mesh_block_entities(entries.iter(), &scene));
            }
            (
                start.elapsed().as_secs_f64() * 1e6 / f64::from(frames),
                total / 200,
            )
        };
        let before = time(None, None);
        let culled = time(Some(VIEW), None);
        let after = time(Some(VIEW), Some(&cache));
        println!(
            "{} block entities: every frame {:.0} us ({} vertices); view cut {:.0} us ({}); view cut and sign cache {:.0} us ({})",
            entries.len(),
            before.0,
            before.1,
            culled.0,
            culled.1,
            after.0,
            after.1
        );
    }
}
