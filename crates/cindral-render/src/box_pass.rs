// SPDX-License-Identifier: MIT OR Apache-2.0

//! The boxes of posed models, placed by the graphics card.
//!
//! A player in enchanted armour is some forty cuboids. Written out as
//! triangles they are 60 kB of vertices a frame, each multiplied by two
//! matrices on the processor: in a crowd that was half of the frame. Here the
//! corners of every cuboid are uploaded once (the *shapes*), and a frame sends
//! one [`EntityBox`] per cuboid: its matrix, its light and how its texture
//! moves. The vertex shader does the rest (`vs_box` in `entity.wgsl`), reading
//! both from storage buffers.
//!
//! The enchantment glint must land on the very depth the armour wrote, so both
//! go through the same function of the shader with the same matrix.

use bytemuck::{Pod, Zeroable};

use crate::frame_writes::FrameWrites;

/// Corners of a shape: four per face, in the order of the shared quad indices.
pub const CORNERS_PER_BOX: usize = 24;
/// Quads of a shape.
const QUADS_PER_BOX: u32 = 6;
/// Indices of a shape.
const INDICES_PER_BOX: u32 = QUADS_PER_BOX * 6;
/// Set to `0`, this environment variable keeps the boxes on the processor, for
/// a driver that draws them wrong.
const BOXES_VAR: &str = "CINDRAL_ENTITY_BOXES";

/// Whether a value of [`BOXES_VAR`] leaves the boxes to the graphics card.
fn enabled_by(value: Option<&str>) -> bool {
    value.is_none_or(|value| value.trim() != "0")
}

/// A corner of a shape, in the space its matrix carries to the world.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub struct BoxCorner {
    /// Position.
    pub position: [f32; 3],
    /// Horizontal texture coordinate.
    pub u: f32,
    /// Normal of the face.
    pub normal: [f32; 3],
    /// Vertical texture coordinate.
    pub v: f32,
}

/// One cuboid of a frame.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct EntityBox {
    /// The three rows of the matrix from the shape to the world, relative to
    /// the render origin like the positions of [`crate::EntityVertex`].
    rows: [[f32; 4]; 3],
    /// How the texture coordinates move: `[cos, sin] * scale`, then the shift
    /// applied first. `[1, 0, 0, 0]` leaves them.
    uv: [f32; 4],
    /// The shape, an index in the list given to `Renderer::set_box_shapes`.
    shape: u32,
    /// The light word of [`crate::EntityVertex::light`].
    light: u32,
    unused: [u32; 2],
}

impl EntityBox {
    /// The cuboid `shape` carried to the world by `matrix`, with the light
    /// word `light` on every vertex.
    #[must_use]
    pub fn new(matrix: glam::Mat4, shape: u32, light: u32) -> Self {
        Self {
            rows: [
                matrix.row(0).to_array(),
                matrix.row(1).to_array(),
                matrix.row(2).to_array(),
            ],
            uv: [1.0, 0.0, 0.0, 0.0],
            shape,
            light,
            unused: [0; 2],
        }
    }

    /// The cuboid `shape` in the same place.
    #[must_use]
    pub fn with_shape(self, shape: u32) -> Self {
        Self { shape, ..self }
    }

    /// The same cuboid in the same place with another light word and its
    /// texture moved.
    #[must_use]
    pub fn moved_texture(self, light: u32, texture: TextureMove) -> Self {
        Self {
            uv: texture.0,
            light,
            ..self
        }
    }
}

/// How the texture of a cuboid moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextureMove([f32; 4]);

impl TextureMove {
    /// The texture shifted by `shift`, then turned by `angle` radians and
    /// scaled.
    #[must_use]
    pub fn new(shift: [f32; 2], angle: f32, scale: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        Self([cos * scale, sin * scale, shift[0], shift[1]])
    }
}

/// The boxes that share a texture.
struct Batch {
    first: u32,
    count: u32,
    texture: wgpu::BindGroup,
}

/// The shapes, the boxes of the frame and what binds them.
pub(crate) struct BoxPass {
    layout: wgpu::BindGroupLayout,
    shapes: Option<wgpu::Buffer>,
    boxes: Option<wgpu::Buffer>,
    /// Size of `boxes` in bytes.
    capacity: u64,
    bind_group: Option<wgpu::BindGroup>,
    lit: Vec<Batch>,
    glint: Vec<Batch>,
}

impl BoxPass {
    /// The pass, or `None` where vertex shaders cannot read storage buffers
    /// or [`BOXES_VAR`] turns it off.
    pub(crate) fn new(device: &wgpu::Device, supported: bool) -> Option<Self> {
        if !supported || !enabled_by(std::env::var(BOXES_VAR).ok().as_deref()) {
            return None;
        }
        let storage = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        Some(Self {
            layout: device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("entity boxes bind group layout"),
                entries: &[storage(0), storage(1)],
            }),
            shapes: None,
            boxes: None,
            capacity: 0,
            bind_group: None,
            lit: Vec::new(),
            glint: Vec::new(),
        })
    }

    /// The layout of [`Self::bind_group`].
    pub(crate) fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    /// Replaces the shapes: [`CORNERS_PER_BOX`] corners each.
    pub(crate) fn set_shapes(&mut self, device: &wgpu::Device, corners: &[BoxCorner]) {
        use wgpu::util::DeviceExt;
        if corners.is_empty() {
            self.shapes = None;
        } else {
            self.shapes = Some(
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("entity box shapes"),
                    contents: bytemuck::cast_slice(corners),
                    usage: wgpu::BufferUsages::STORAGE,
                }),
            );
        }
        self.bind_group = None;
    }

    /// Replaces the boxes of the frame. Returns how many quads the longest
    /// draw indexes.
    pub(crate) fn set(
        &mut self,
        device: &wgpu::Device,
        writes: &FrameWrites,
        lit: &[(&[EntityBox], &wgpu::BindGroup)],
        glint: &[(&[EntityBox], &wgpu::BindGroup)],
    ) -> u32 {
        self.clear();
        let Some(shapes) = &self.shapes else {
            return 0;
        };
        let mut parts: Vec<&[u8]> = Vec::with_capacity(lit.len() + glint.len());
        let mut total = 0_u32;
        for (from, to) in [(lit, &mut self.lit), (glint, &mut self.glint)] {
            for (boxes, texture) in from.iter().filter(|(boxes, _)| !boxes.is_empty()) {
                parts.push(bytemuck::cast_slice(boxes));
                to.push(Batch {
                    first: total,
                    count: boxes.len() as u32,
                    texture: (*texture).clone(),
                });
                total += boxes.len() as u32;
            }
        }
        if total == 0 {
            return 0;
        }
        let needed = u64::from(total) * std::mem::size_of::<EntityBox>() as u64;
        if needed > self.capacity || self.boxes.is_none() {
            self.capacity = needed.next_power_of_two().max(1 << 16);
            self.boxes = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("entity boxes"),
                size: self.capacity,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.bind_group = None;
        }
        let Some(boxes) = &self.boxes else {
            return 0;
        };
        writes.write_buffer_parts(boxes, 0, &parts);
        if self.bind_group.is_none() {
            self.bind_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("entity boxes bind group"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: boxes.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: shapes.as_entire_binding(),
                    },
                ],
            }));
        }
        total * QUADS_PER_BOX
    }

    /// Forgets the boxes; the buffers stay for the next frame.
    pub(crate) fn clear(&mut self) {
        self.lit.clear();
        self.glint.clear();
    }

    /// Allocated GPU memory in bytes.
    pub(crate) fn capacity_bytes(&self) -> u64 {
        self.capacity + self.shapes.as_ref().map_or(0, wgpu::Buffer::size)
    }

    /// Draws the lit boxes with `pipeline`. The quad indices and nothing else
    /// must be bound. Returns the draw calls.
    pub(crate) fn draw_lit(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        camera: &wgpu::BindGroup,
    ) -> u32 {
        self.draw(pass, pipeline, camera, &self.lit)
    }

    /// Draws the glint boxes, like [`Self::draw_lit`].
    pub(crate) fn draw_glint(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        camera: &wgpu::BindGroup,
    ) -> u32 {
        self.draw(pass, pipeline, camera, &self.glint)
    }

    /// Whether there is a lit box to draw.
    pub(crate) fn has_lit(&self) -> bool {
        !self.lit.is_empty()
    }

    /// Whether there is a glint box to draw.
    pub(crate) fn has_glint(&self) -> bool {
        !self.glint.is_empty()
    }

    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        camera: &wgpu::BindGroup,
        batches: &[Batch],
    ) -> u32 {
        let Some(boxes) = &self.bind_group else {
            return 0;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(2, boxes, &[]);
        for batch in batches {
            pass.set_bind_group(1, &batch.texture, &[]);
            // The index tells the shader both the box and the corner, so the
            // range is chosen by the indices and never by a base vertex.
            let first = batch.first * INDICES_PER_BOX;
            pass.draw_indexed(first..first + batch.count * INDICES_PER_BOX, 0, 0..1);
        }
        batches.len() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_zero_keeps_the_boxes_on_the_processor() {
        assert!(enabled_by(None));
        assert!(enabled_by(Some("1")));
        assert!(!enabled_by(Some(" 0 ")));
    }

    /// The layout the shader reads: `array<EntityBox>` has a stride of 80 and
    /// `array<BoxCorner>` of 32.
    #[test]
    fn the_records_have_the_stride_of_the_shader() {
        assert_eq!(std::mem::size_of::<EntityBox>(), 80);
        assert_eq!(std::mem::offset_of!(EntityBox, uv), 48);
        assert_eq!(std::mem::offset_of!(EntityBox, shape), 64);
        assert_eq!(std::mem::offset_of!(EntityBox, light), 68);
        assert_eq!(std::mem::size_of::<BoxCorner>(), 32);
        assert_eq!(std::mem::offset_of!(BoxCorner, normal), 16);
    }

    #[test]
    fn the_glint_keeps_the_place_of_the_box_under_it() {
        let place = glam::Mat4::from_translation(glam::Vec3::new(1.0, 2.0, 3.0));
        let armour = EntityBox::new(place, 7, 0xF0);
        let glint = armour.moved_texture(5, TextureMove::new([0.0, 0.25], 0.0, 0.5));
        assert_eq!(glint.rows, armour.rows);
        assert_eq!(glint.shape, 7);
        assert_eq!(glint.light, 5);
        assert_eq!(glint.uv, [0.5, 0.0, 0.0, 0.25]);
        assert_eq!(armour.rows[1], [0.0, 1.0, 0.0, 2.0]);
    }
}
