// SPDX-License-Identifier: MIT OR Apache-2.0

//! The items of entities (held, dropped, framed), placed by the graphics card.
//!
//! A sword is a hundred quads: its front, its back and an edge for every step
//! of the outline. Written out for each player who holds one, and again for the
//! enchantment glint, sixty swords were two megabytes of vertices a frame. Here
//! the geometry of an item is uploaded the first time it is seen (its *shape*)
//! and a frame sends one [`PlacedItem`] per item: its matrix and its light.
//! `vs_item` in `terrain.wgsl` does what `ItemMesh::push_quads_lit` does.

use std::sync::atomic::{AtomicU64, Ordering};

use bytemuck::{Pod, Zeroable};
use cindral_mesh::item::ItemMesh;
use cindral_mesh::VertexLight;
use glam::{Mat3, Mat4};

use crate::batch_buffer::GrowBuffer;
use crate::frame_writes::FrameWrites;
use crate::renderer::{create_gpu_mesh_pass, GpuMeshPass};

/// How many shapes are kept: more than are ever in view together. Dyed leather
/// and custom items can make new ones without end.
const KEPT_SHAPES: usize = 256;
/// How many frames a full list is kept before it starts again: a crowd with
/// more shapes than fit must not upload all of them every frame.
const FULL_FRAMES: u32 = 600;
/// How unequal the scales of the axes of a matrix may be, relative to the
/// largest: past it the shader would light the item wrong.
const SCALE_TOLERANCE: f32 = 1e-3;

/// Where an item is and how it is lit.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct PlacedItem {
    /// The three rows of the matrix from the item to the world, relative to
    /// the render origin.
    rows: [[f32; 4]; 3],
    /// The packed [`VertexLight`].
    light: u32,
}

/// What the instances of `vs_item` hold, after the attributes of a vertex.
pub(crate) const PLACED_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    6 => Float32x4,
    7 => Float32x4,
    8 => Float32x4,
    9 => Uint32,
];

/// The layout of the instance buffer of `vs_item`.
pub(crate) fn placed_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<PlacedItem>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &PLACED_ATTRIBUTES,
    }
}

/// What tells the geometry of an item from any other while the item models it
/// came from are loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShapeKey {
    /// The address of the list of its quads.
    pub quads: usize,
    /// Its tints.
    pub tints: [u32; 2],
    /// Whether only some of the quads are used.
    pub part: bool,
}

/// The items of a frame with the same shape that are drawn alike.
#[derive(Debug)]
struct Batch {
    shape: usize,
    /// Whether the matrices mirror the item, which turns its faces round.
    mirrored: bool,
    glint: bool,
    items: Vec<PlacedItem>,
}

/// The items of a frame and the shapes seen so far.
#[derive(Debug)]
pub struct PlacedItems {
    /// Tells these shapes from those of any other list, or of this one before
    /// [`Self::forget_shapes`].
    epoch: u64,
    keys: Vec<ShapeKey>,
    shapes: Vec<ItemMesh>,
    batches: Vec<Batch>,
    /// The frames since a shape was first refused.
    full_for: Option<u32>,
}

fn next_epoch() -> u64 {
    static EPOCHS: AtomicU64 = AtomicU64::new(1);
    EPOCHS.fetch_add(1, Ordering::Relaxed)
}

impl Default for PlacedItems {
    fn default() -> Self {
        Self {
            epoch: next_epoch(),
            keys: Vec::new(),
            shapes: Vec::new(),
            batches: Vec::new(),
            full_for: None,
        }
    }
}

impl PlacedItems {
    /// Removes the items and keeps the shapes, for the next frame.
    pub fn clear(&mut self) {
        if let Some(frames) = &mut self.full_for {
            *frames += 1;
            if *frames >= FULL_FRAMES {
                self.forget_shapes();
            }
        }
        for batch in &mut self.batches {
            batch.items.clear();
        }
    }

    /// Removes the items and the shapes. To be called when the item models are
    /// loaded again: a [`ShapeKey`] means nothing after that.
    pub fn forget_shapes(&mut self) {
        *self = Self::default();
    }

    /// Adds the item `key` placed by `pose`, `shape` giving its geometry the
    /// first time: unposed quads as `ItemMesh::push_quads` writes them.
    ///
    /// Returns whether it was added. A pose that stretches the item more along
    /// one axis than along another is refused, and so is a new shape when the
    /// list is full.
    pub fn place(
        &mut self,
        key: ShapeKey,
        (pose, light): (&Mat4, VertexLight),
        glint: bool,
        shape: impl FnOnce() -> ItemMesh,
    ) -> bool {
        let axes = Mat3::from_mat4(*pose);
        let scales = [axes.x_axis, axes.y_axis, axes.z_axis].map(|axis| axis.length_squared());
        let most = scales.into_iter().fold(0.0, f32::max);
        let even = scales
            .into_iter()
            .all(|scale| most - scale <= most * SCALE_TOLERANCE);
        if !even || !most.is_finite() || most <= 0.0 {
            return false;
        }
        let index = match self.keys.iter().position(|known| *known == key) {
            Some(index) => index,
            None if self.keys.len() >= KEPT_SHAPES => {
                self.full_for.get_or_insert(0);
                return false;
            }
            None => {
                self.keys.push(key);
                self.shapes.push(shape());
                self.keys.len() - 1
            }
        };
        let mirrored = axes.determinant() < 0.0;
        let item = PlacedItem {
            rows: [
                pose.row(0).to_array(),
                pose.row(1).to_array(),
                pose.row(2).to_array(),
            ],
            light: light.pack(),
        };
        let same = |batch: &&mut Batch| {
            batch.shape == index && batch.mirrored == mirrored && batch.glint == glint
        };
        match self.batches.iter_mut().find(same) {
            Some(batch) => batch.items.push(item),
            None => self.batches.push(Batch {
                shape: index,
                mirrored,
                glint,
                items: vec![item],
            }),
        }
        true
    }

    /// The number of items.
    #[must_use]
    pub fn len(&self) -> usize {
        self.batches.iter().map(|batch| batch.items.len()).sum()
    }

    /// Whether there is no item.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.batches.iter().all(|batch| batch.items.is_empty())
    }
}

/// A shape on the graphics card. Its indices are there twice, the second time
/// with the faces turned round.
struct GpuShape {
    mesh: Option<GpuMeshPass>,
    /// The indices of one of the two.
    count: u32,
}

impl GpuShape {
    fn new(device: &wgpu::Device, mesh: &ItemMesh) -> Self {
        let turned = mesh
            .indices
            .chunks_exact(3)
            .flat_map(|corners| [corners[0], corners[2], corners[1]]);
        let indices: Vec<u32> = mesh.indices.iter().copied().chain(turned).collect();
        Self {
            mesh: create_gpu_mesh_pass(device, "item shape", &mesh.vertices, &indices),
            count: mesh.indices.len() as u32,
        }
    }
}

struct Draw {
    shape: usize,
    mirrored: bool,
    glint: bool,
    first: u32,
    count: u32,
}

/// The shapes on the graphics card and the items of the frame.
#[derive(Default)]
pub(crate) struct PlacedItemPass {
    /// [`PlacedItems::epoch`] of the shapes.
    epoch: u64,
    shapes: Vec<GpuShape>,
    items: GrowBuffer,
    draws: Vec<Draw>,
    /// The bytes of the frame, kept for the next one.
    staged: Vec<PlacedItem>,
}

impl PlacedItemPass {
    /// Replaces the items.
    pub(crate) fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &FrameWrites,
        placed: &PlacedItems,
    ) {
        if self.epoch != placed.epoch {
            self.shapes.clear();
            self.epoch = placed.epoch;
        }
        let new = placed.shapes.iter().skip(self.shapes.len());
        self.shapes
            .extend(new.map(|mesh| GpuShape::new(device, mesh)));
        self.staged.clear();
        self.draws.clear();
        for batch in placed
            .batches
            .iter()
            .filter(|batch| !batch.items.is_empty())
        {
            self.draws.push(Draw {
                shape: batch.shape,
                mirrored: batch.mirrored,
                glint: batch.glint,
                first: self.staged.len() as u32,
                count: batch.items.len() as u32,
            });
            self.staged.extend_from_slice(&batch.items);
        }
        self.items.write(
            device,
            queue,
            "placed items",
            bytemuck::cast_slice(&self.staged),
        );
    }

    /// Whether [`Self::draw`] draws anything.
    pub(crate) fn is_empty(&self, glint_only: bool) -> bool {
        !self.draws.iter().any(|draw| draw.glint || !glint_only)
    }

    /// Draws the items, or only the enchanted ones, with the pipeline and the
    /// bind groups the pass has set.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, glint_only: bool) {
        let Some(items) = self.items.get() else {
            return;
        };
        if self.is_empty(glint_only) {
            return;
        }
        pass.set_vertex_buffer(1, items.slice(..));
        for draw in self.draws.iter().filter(|draw| draw.glint || !glint_only) {
            let Some(shape) = self.shapes.get(draw.shape) else {
                continue;
            };
            let Some(mesh) = &shape.mesh else {
                continue;
            };
            pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
            pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            let first = if draw.mirrored { shape.count } else { 0 };
            pass.draw_indexed(
                first..first + shape.count,
                0,
                draw.first..draw.first + draw.count,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn key(quads: usize) -> ShapeKey {
        ShapeKey {
            quads,
            tints: [0xFF_FFFF; 2],
            part: false,
        }
    }

    fn light() -> VertexLight {
        VertexLight::new(3, 12, 15, false)
    }

    #[test]
    fn a_shape_is_made_once_and_its_items_share_a_batch() {
        let mut placed = PlacedItems::default();
        let mut made = 0;
        for step in 0..3 {
            let pose = Mat4::from_translation(Vec3::X * step as f32);
            assert!(placed.place(key(1), (&pose, light()), false, || {
                made += 1;
                ItemMesh::default()
            }));
        }
        assert_eq!((made, placed.len(), placed.batches.len()), (1, 3, 1));
        // An enchanted one, a mirrored one and another item are drawn apart.
        let mirror = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        placed.place(key(1), (&Mat4::IDENTITY, light()), true, ItemMesh::default);
        placed.place(key(1), (&mirror, light()), false, ItemMesh::default);
        placed.place(key(2), (&Mat4::IDENTITY, light()), false, ItemMesh::default);
        assert_eq!((placed.shapes.len(), placed.batches.len()), (2, 4));
        placed.clear();
        assert!(placed.is_empty());
        assert_eq!(placed.shapes.len(), 2, "the shapes stay");
    }

    #[test]
    fn a_stretched_item_is_refused() {
        let mut placed = PlacedItems::default();
        let mut place = |scale: Vec3| {
            let pose = Mat4::from_rotation_y(0.4) * Mat4::from_scale(scale);
            placed.place(key(1), (&pose, light()), false, ItemMesh::default)
        };
        assert!(place(Vec3::new(0.85, -0.85, 0.85)));
        assert!(!place(Vec3::new(0.85, 0.5, 0.85)));
        assert!(!place(Vec3::ZERO));
        assert_eq!(placed.len(), 1);
    }

    #[test]
    fn the_shapes_of_two_lists_are_never_mixed_up() {
        let mut placed = PlacedItems::default();
        let before = placed.epoch;
        assert_ne!(before, PlacedItems::default().epoch);
        placed.forget_shapes();
        assert_ne!(before, placed.epoch);
    }

    #[test]
    fn a_full_list_refuses_new_shapes_and_starts_again_later() {
        let mut placed = PlacedItems::default();
        let pose = Mat4::IDENTITY;
        let mut made = 0;
        let frame = |placed: &mut PlacedItems, made: &mut usize| {
            placed.clear();
            (0..KEPT_SHAPES + 50)
                .filter(|&quads| {
                    placed.place(key(quads), (&pose, light()), false, || {
                        *made += 1;
                        ItemMesh::default()
                    })
                })
                .count()
        };
        for _ in 0..FULL_FRAMES {
            assert_eq!(frame(&mut placed, &mut made), KEPT_SHAPES);
        }
        assert_eq!(made, KEPT_SHAPES);
        let epoch = placed.epoch;
        frame(&mut placed, &mut made);
        assert_ne!(placed.epoch, epoch);
        assert_eq!(made, 2 * KEPT_SHAPES);
    }
}
