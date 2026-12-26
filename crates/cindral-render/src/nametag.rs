// SPDX-License-Identifier: MIT OR Apache-2.0

//! Name tags drawn in the world pass with the scene's depth buffer.
//!
//! Vanilla draws a standing player's tag twice (MCP `Render.renderLivingLabel`):
//! the box and a faint copy of the text with the depth test off, so they show
//! through terrain, then the text again at full strength with the depth test
//! on. A crouching player's tag (`RendererLivingEntity.renderName`) is only the
//! box and the faint text, with the depth test on. The UI overlay has no depth
//! test, so the tags come here instead: each one is a flat quad at the depth
//! of its anchor, which is what a billboard is.
//!
//! Every tag of the frame is one draw with one pipeline: the depth is an
//! attribute, the anchor's for the tested parts and 0 for the parts drawn
//! regardless (the near plane passes the less-equal test everywhere, as the
//! overlay pipeline's `Always` does, with the same blending and shader). The
//! quads keep the order of the tags, so the blending is unchanged; two
//! draws and two pipeline switches per tag cost an integrated GPU more than
//! the tags themselves (a hub with 115 tags in view).
//!
//! A text is laid out once ([`NametagText`]); a frame only moves and scales
//! its glyphs, one instance each. Laying every tag out again each frame was a
//! sixth of the game thread with sixty players in view.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use cindral_ui::{Color, FontAtlas};

use crate::batch_buffer::GrowBuffer;
use crate::frame_writes::FrameWrites;
use crate::renderer::DEPTH_FORMAT;
use crate::ui_pass::white_texel_uv;

/// Colour of the box behind the text.
const BOX_COLOR: Color = [0.0, 0.0, 0.0, 0.25];
/// The alpha of the see-through copy of the text (`0x20FFFFFF`).
const FAINT_ALPHA: f32 = 32.0 / 255.0;
/// Height of the box in font pixels.
const BOX_HEIGHT: f32 = 9.0;

/// A glyph of a laid out text.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TagGlyph {
    /// Its place from the top left of the text, in font pixels: left, top,
    /// width and height.
    place: [f32; 4],
    /// Where it is in the font atlas: the minimum and maximum corners.
    uv: [f32; 4],
    color: [f32; 3],
}

/// The text of a tag, laid out for the font atlas it was made from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NametagText {
    /// Width in font pixels.
    width: f32,
    white: [f32; 2],
    glyphs: Vec<TagGlyph>,
}

impl NametagText {
    /// Lays out `runs`, each a text and its colour, one after the other. Only
    /// the red, green and blue of a colour are used.
    #[must_use]
    pub fn new(runs: &[(String, Color)], atlas: &FontAtlas) -> Self {
        let plain: String = runs.iter().map(|(text, _)| text.as_str()).collect();
        let mut glyphs = Vec::with_capacity(plain.len());
        let mut start = 0.0;
        for (text, [red, green, blue, _]) in runs {
            let mut cursor = [start, 0.0];
            for character in text.chars() {
                if character == '\n' {
                    cursor = [start, cursor[1] + atlas.line_height];
                    continue;
                }
                let Some(glyph) = atlas.glyph_or_fallback(character) else {
                    continue;
                };
                let width = (glyph.uv_max[0] - glyph.uv_min[0]) * atlas.width as f32 * glyph.scale;
                let height =
                    (glyph.uv_max[1] - glyph.uv_min[1]) * atlas.height as f32 * glyph.scale;
                // A space has a cell in the atlas with nothing in it.
                if character != ' ' && width > 0.0 && height > 0.0 {
                    glyphs.push(TagGlyph {
                        place: [cursor[0], cursor[1], width, height],
                        uv: [
                            glyph.uv_min[0],
                            glyph.uv_min[1],
                            glyph.uv_max[0],
                            glyph.uv_max[1],
                        ],
                        color: [*red, *green, *blue],
                    });
                }
                // As `UiPass` moves the pen.
                cursor[0] += glyph.pen.trunc();
            }
            start += atlas.measure(text, 1.0);
        }
        Self {
            width: atlas.measure(&plain, 1.0),
            white: white_texel_uv(atlas),
            glyphs,
        }
    }
}

/// A tag on the screen. A standing player's box and a faint copy of the text
/// are drawn whatever is in front of them and the full text where nothing hides
/// it; a crouching player's tag is the box and the faint text, where nothing
/// hides them.
#[derive(Debug, Clone)]
pub struct Nametag {
    /// What it says.
    pub text: Arc<NametagText>,
    /// The middle of the top edge of the text, in window pixels.
    pub anchor: [f32; 2],
    /// Window pixels per font pixel.
    pub scale: f32,
    /// Normalised device depth of the anchor (`0..1`), as the world pass
    /// writes it.
    pub depth: f32,
    /// Whether the player crouches.
    pub sneaking: bool,
}

impl Nametag {
    /// Appends the quads of the tag for a window of `size` pixels.
    fn push_quads(&self, size: [f32; 2], out: &mut Vec<TagQuad>) {
        let (text, scale) = (self.text.as_ref(), self.scale);
        let usable = |value: f32| value.is_finite();
        if !self.anchor.into_iter().all(usable) || !usable(scale) || scale <= 0.0 {
            return;
        }
        let left = self.anchor[0] - text.width * scale / 2.0;
        let top = self.anchor[1];
        let at = |x: f32, y: f32| [2.0 * x / size[0] - 1.0, 1.0 - 2.0 * y / size[1]];
        let quad = |[x, y, width, height]: [f32; 4], uv, color, depth| {
            let (x, y) = (left + x * scale, top + y * scale);
            let (from, to) = (at(x, y), at(x + width * scale, y + height * scale));
            TagQuad {
                corners: [from[0], from[1], to[0], to[1]],
                uv,
                color,
                depth,
            }
        };
        // The near plane: drawn whatever the scene holds.
        let behind = if self.sneaking { self.depth } else { 0.0 };
        let [u, v] = text.white;
        let backdrop = [-1.0, -1.0, text.width + 2.0, BOX_HEIGHT];
        out.reserve(1 + 2 * text.glyphs.len());
        out.push(quad(backdrop, [u, v, u, v], BOX_COLOR, behind));
        let mut copy = |alpha: f32, depth: f32| {
            out.extend(text.glyphs.iter().map(|glyph| {
                let [red, green, blue] = glyph.color;
                quad(glyph.place, glyph.uv, [red, green, blue, alpha], depth)
            }));
        };
        copy(FAINT_ALPHA, behind);
        if !self.sneaking {
            copy(1.0, self.depth);
        }
    }
}

/// A quad of a tag as `vs_tag` reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct TagQuad {
    /// The top left and the bottom right corner in normalised device
    /// coordinates.
    corners: [f32; 4],
    uv: [f32; 4],
    color: [f32; 4],
    depth: f32,
}

const QUAD_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
    3 => Float32,
];

/// The depth-tested pipeline and the quads of the tags of the frame.
pub(crate) struct NametagRenderer {
    pipeline: wgpu::RenderPipeline,
    buffer: GrowBuffer,
    /// What the buffer holds this frame, rebuilt in place so a steady frame
    /// allocates nothing.
    quads: Vec<TagQuad>,
}

impl NametagRenderer {
    pub(crate) fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
    ) -> Self {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("nametag pipeline layout"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("nametag pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_tag"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<TagQuad>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &QUAD_ATTRIBUTES,
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            buffer: GrowBuffer::default(),
            quads: Vec::new(),
        }
    }

    /// Replaces the tags of the frame; `size` is the window in pixels. A frame
    /// with no tag writes nothing.
    pub(crate) fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &FrameWrites,
        tags: &[Nametag],
        size: (u32, u32),
    ) {
        self.quads.clear();
        let size = [size.0.max(1) as f32, size.1.max(1) as f32];
        for tag in tags {
            tag.push_quads(size, &mut self.quads);
        }
        self.buffer.write(
            device,
            queue,
            "nametag quads",
            bytemuck::cast_slice(&self.quads),
        );
    }

    /// Draws the tags over the UI font atlas.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, font_bind_group: &wgpu::BindGroup) {
        let (false, Some(quads)) = (self.quads.is_empty(), self.buffer.get()) else {
            return;
        };
        pass.set_bind_group(0, font_bind_group, &[]);
        pass.set_vertex_buffer(0, quads.slice(..));
        pass.set_pipeline(&self.pipeline);
        pass.draw(0..6, 0..self.quads.len() as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_pass::UiPass;
    use cindral_ui::{DrawList, Rect, TextStyle};

    const RED: Color = [1.0, 0.25, 0.25, 1.0];
    const SIZE: [f32; 2] = [1280.0, 720.0];

    fn runs() -> Vec<(String, Color)> {
        vec![("[R] ".to_owned(), RED), ("Bob_7".to_owned(), [1.0; 4])]
    }

    fn quads(sneaking: bool) -> Vec<TagQuad> {
        let tag = Nametag {
            text: Arc::new(NametagText::new(&runs(), &FontAtlas::fallback())),
            anchor: [640.0, 300.0],
            scale: 2.5,
            depth: 0.9,
            sneaking,
        };
        let mut out = Vec::new();
        tag.push_quads(SIZE, &mut out);
        out
    }

    /// The parts of a tag as their alpha and depth, in the order drawn.
    fn parts(quads: &[TagQuad]) -> Vec<(f32, f32)> {
        let mut parts: Vec<_> = quads.iter().map(|q| (q.color[3], q.depth)).collect();
        parts.dedup();
        parts
    }

    #[test]
    fn a_standing_tag_shows_through_terrain_faintly_and_fully_where_visible() {
        assert_eq!(
            parts(&quads(false)),
            [(0.25, 0.0), (FAINT_ALPHA, 0.0), (1.0, 0.9)]
        );
    }

    #[test]
    fn a_crouching_tag_is_only_the_faint_text_behind_the_depth_test() {
        assert_eq!(parts(&quads(true)), [(0.25, 0.9), (FAINT_ALPHA, 0.9)]);
    }

    /// The box and the glyphs are where the interface draws the same text.
    #[test]
    fn a_tag_is_laid_out_as_the_interface_lays_out_text() {
        let atlas = FontAtlas::fallback();
        let scale = 2.5;
        let width: f32 = runs().iter().map(|(t, _)| atlas.measure(t, scale)).sum();
        let left = 640.0 - width / 2.0;
        let mut list = DrawList::new();
        list.rect(
            Rect::new(
                left - scale,
                300.0 - scale,
                width + 2.0 * scale,
                9.0 * scale,
            ),
            BOX_COLOR,
        );
        let mut x = left;
        for (text, [red, green, blue, _]) in runs() {
            let style = TextStyle::new(scale, [red, green, blue, FAINT_ALPHA]);
            x += atlas.measure(&text, scale);
            list.text([x - atlas.measure(&text, scale), 300.0], text, style);
        }
        let mut pass = UiPass::new(1280, 720);
        pass.rebuild(&list, &atlas);
        // Six vertices a quad: the first is the top left corner and the third
        // the bottom right one. The space draws nothing.
        let wanted: Vec<_> = pass
            .vertices()
            .chunks_exact(6)
            .enumerate()
            .filter(|(index, _)| *index != 4)
            .map(|(_, corners)| (corners[0], corners[2]))
            .collect();
        let tag = quads(true);
        assert_eq!(tag.len(), wanted.len());
        for (quad, (from, to)) in tag.iter().zip(wanted) {
            let near = |a: [f32; 2], b: [f32; 2]| {
                assert!((a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5);
            };
            let ([x0, y0, x1, y1], [u0, v0, u1, v1]) = (quad.corners, quad.uv);
            near([x0, y0], from.position);
            near([x1, y1], to.position);
            near([u0, v0], from.uv);
            near([u1, v1], to.uv);
            assert_eq!(quad.color, from.color);
        }
    }
}
