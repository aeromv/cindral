// SPDX-License-Identifier: MIT OR Apache-2.0

//! The render pipelines the renderer builds itself (terrain and overlays),
//! and the GPU mesh helpers other passes share.

use cindral_mesh::Vertex;
use wgpu::util::DeviceExt;

use super::{GpuMeshPass, DEPTH_FORMAT, OVERLAY_ATTRIBUTES, TERRAIN_ATTRIBUTES};
use crate::items::placed_layout;
use crate::overlay::OverlayVertex;

const CHUNK_ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Uint16x2, 3 => Uint32];

/// The terrain shader with the shared fog falloff in front.
pub(super) const TERRAIN_WGSL: &str = concat!(
    include_str!("../fog.wgsl"),
    include_str!("../lightmap.wgsl"),
    include_str!("../dynamic_lights.wgsl"),
    include_str!("../terrain.wgsl")
);

/// Pipeline settings that differ between the opaque and transparent terrain
/// passes. Both share the vertex entry point and bind group layout.
pub(super) struct TerrainPipelineState {
    pub(super) label: &'static str,
    pub(super) fragment_entry: &'static str,
    pub(super) depth_write: bool,
    pub(super) depth_compare: wgpu::CompareFunction,
    pub(super) blend: wgpu::BlendState,
    pub(super) bias: wgpu::DepthBiasState,
    pub(super) cull_mode: Option<wgpu::Face>,
}

impl TerrainPipelineState {
    /// Opaque pass: closer depth wins, depth is written, alpha cutout runs in
    /// the fragment shader.
    ///
    /// `LessEqual`, not `Less`: a model may stack coplanar quads, and the
    /// later one must win at equal depth. The grass side draws its tinted
    /// `grass_side_overlay` over `grass_side` (a CUTOUT quad after a SOLID
    /// one); `Less` rejected the overlay and the side lost its biome colour.
    /// Vanilla sets `GL_LEQUAL` (MCP `Minecraft.startGame`:
    /// `GlStateManager.depthFunc(515)`).
    pub(super) fn opaque() -> Self {
        Self {
            label: "terrain pipeline",
            fragment_entry: "fs_main",
            depth_write: true,
            depth_compare: wgpu::CompareFunction::LessEqual,
            blend: wgpu::BlendState::REPLACE,
            bias: wgpu::DepthBiasState::default(),
            cull_mode: Some(wgpu::Face::Back),
        }
    }

    /// The opaque pass for quads that never need the alpha test: the same
    /// state, a fragment shader without `discard`, so the GPU keeps early
    /// depth rejection.
    pub(super) fn solid() -> Self {
        Self {
            label: "terrain solid pipeline",
            fragment_entry: "fs_solid",
            ..Self::opaque()
        }
    }

    /// Item icons: the opaque pass without back-face culling, because the
    /// GUI chains mirror space and the reference draws icons uncullled.
    pub(super) fn icon() -> Self {
        Self {
            label: "icon pipeline",
            fragment_entry: "fs_icon",
            cull_mode: None,
            ..Self::opaque()
        }
    }

    /// Transparent pass: `LessEqual` keeps coincident/behind faces from
    /// disappearing, depth write is off so blended faces accumulate, and
    /// straight alpha is blended (`SrcAlpha`/`OneMinusSrcAlpha`).
    pub(super) fn transparent() -> Self {
        Self {
            label: "terrain transparent pipeline",
            fragment_entry: "fs_transparent",
            depth_write: false,
            depth_compare: wgpu::CompareFunction::LessEqual,
            blend: wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
            },
            bias: wgpu::DepthBiasState::default(),
            cull_mode: Some(wgpu::Face::Back),
        }
    }

    /// Break cracks: the destroy-stage texture multiplies the colour below
    /// it twice (`DstColor`/`SrcColor`) and is pulled towards the camera so
    /// it does not fight the block faces (MCP
    /// `RenderGlobal.drawBlockDamageTexture`: `tryBlendFuncSeparate(774, 768,
    /// 1, 0)`, `doPolygonOffset(-3, -3)`).
    pub(super) fn cracks() -> Self {
        Self {
            label: "terrain crack pipeline",
            fragment_entry: "fs_crack",
            depth_write: false,
            depth_compare: wgpu::CompareFunction::LessEqual,
            blend: wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Dst,
                    dst_factor: wgpu::BlendFactor::Src,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::Zero,
                    operation: wgpu::BlendOperation::Add,
                },
            },
            bias: wgpu::DepthBiasState {
                constant: -3,
                slope_scale: -3.0,
                clamp: 0.0,
            },
            cull_mode: Some(wgpu::Face::Back),
        }
    }
}

/// Whether a chunk pipeline looks for textures larger than the layers of the
/// block array (`hires_blocks.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LargeTextures(pub(super) bool);

/// The three pipelines of the chunk passes.
///
/// They cover most of the screen, so they are built without the lookup of the
/// large textures while no texture needs it.
pub(super) struct ChunkPipelines {
    pub(super) solid: wgpu::RenderPipeline,
    pub(super) cutout: wgpu::RenderPipeline,
    pub(super) transparent: wgpu::RenderPipeline,
    /// The render target they draw into.
    pub(super) format: wgpu::TextureFormat,
    /// Whether they look the large textures up.
    pub(super) large_textures: bool,
}

impl ChunkPipelines {
    pub(super) fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
        large_textures: bool,
    ) -> Self {
        let build = |state| {
            let chunk = Some(LargeTextures(large_textures));
            create_terrain_pipeline(device, shader, layout, format, state, chunk)
        };
        Self {
            solid: build(TerrainPipelineState::solid()),
            cutout: build(TerrainPipelineState::opaque()),
            transparent: build(TerrainPipelineState::transparent()),
            format,
            large_textures,
        }
    }
}

/// The opaque pipeline of the items the graphics card places.
pub(super) fn create_placed_item_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let state = TerrainPipelineState {
        label: "placed item pipeline",
        ..TerrainPipelineState::opaque()
    };
    let buffers = [Some(vertex_layout()), Some(placed_layout())];
    build_pipeline(
        device,
        shader,
        layout,
        format,
        state,
        ("vs_item", &buffers, true),
    )
}

/// The layout of a buffer of [`Vertex`]es.
pub(crate) fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &TERRAIN_ATTRIBUTES,
    }
}

/// Builds a terrain pipeline: over the packed vertices of the chunk arena with
/// `chunk`, over plain [`Vertex`]es without.
pub(super) fn create_terrain_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    bind_group_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    state: TerrainPipelineState,
    chunk: Option<LargeTextures>,
) -> wgpu::RenderPipeline {
    let (entry, vertices) = if chunk.is_some() {
        let packed = wgpu::VertexBufferLayout {
            array_stride: crate::arena::VERTEX_BYTES,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &CHUNK_ATTRIBUTES,
        };
        ("vs_chunk", packed)
    } else {
        ("vs_main", vertex_layout())
    };
    let large = chunk.is_none_or(|LargeTextures(on)| on);
    let vertex = (entry, &[Some(vertices)][..], large);
    build_pipeline(device, shader, bind_group_layout, format, state, vertex)
}

/// Builds a pipeline of the terrain shader from its vertex entry point, the
/// buffers that one reads and whether the large textures are looked up.
fn build_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    bind_group_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    state: TerrainPipelineState,
    (entry, buffers, large_textures): (&str, &[Option<wgpu::VertexBufferLayout<'_>>], bool),
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("terrain pipeline layout"),
        bind_group_layouts: &[Some(bind_group_layout)],
        immediate_size: 0,
    });
    let constants = [("LARGE_TEXTURES", f64::from(u8::from(large_textures)))];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(state.label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: state.cull_mode,
            unclipped_depth: false,
            polygon_mode: wgpu::PolygonMode::Fill,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(state.depth_write),
            depth_compare: Some(state.depth_compare),
            stencil: wgpu::StencilState::default(),
            bias: state.bias,
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(state.fragment_entry),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &constants,
                ..Default::default()
            },
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(state.blend),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Uploads one mesh pass, returning `None` when the pass has no drawable
/// geometry.
///
/// Both slices are required: wgpu rejects a zero-sized buffer, and a malformed
/// pass with indices but no vertices cannot be drawn. Valid `cindral-mesh`
/// output always has four vertices per face.
pub(crate) fn create_gpu_mesh_pass(
    device: &wgpu::Device,
    label: &str,
    vertices: &[Vertex],
    indices: &[u32],
) -> Option<GpuMeshPass> {
    if vertices.is_empty() || indices.is_empty() {
        return None;
    }
    let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    Some(GpuMeshPass {
        vertex_buffer,
        index_buffer,
        index_count: indices.len() as u32,
    })
}

/// Binds and draws one uploaded mesh pass.
pub(crate) fn draw_gpu_pass(pass: &mut wgpu::RenderPass<'_>, mesh: &GpuMeshPass) {
    draw_gpu_pass_buffers(
        pass,
        &mesh.vertex_buffer,
        &mesh.index_buffer,
        mesh.index_count,
    );
}

/// Binds and draws the first `index_count` indices of two mesh buffers.
pub(crate) fn draw_gpu_pass_buffers(
    pass: &mut wgpu::RenderPass<'_>,
    vertices: &wgpu::Buffer,
    indices: &wgpu::Buffer,
    index_count: u32,
) {
    pass.set_vertex_buffer(0, vertices.slice(..));
    pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
    pass.draw_indexed(0..index_count, 0, 0..1);
}

/// Builds a UI overlay pipeline over [`OverlayVertex`] quads with `blend`.
pub(crate) fn create_overlay_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    bind_group_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    blend: wgpu::BlendState,
) -> wgpu::RenderPipeline {
    create_overlay_pipeline_with_entry(device, shader, bind_group_layout, format, blend, "fs_main")
}

/// [`create_overlay_pipeline`] with a named fragment entry point of `shader`.
pub(super) fn create_overlay_pipeline_with_entry(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    bind_group_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    blend: wgpu::BlendState,
    fragment_entry: &str,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("overlay pipeline layout"),
        bind_group_layouts: &[Some(bind_group_layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("overlay pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<OverlayVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &OVERLAY_ATTRIBUTES,
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(blend),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
