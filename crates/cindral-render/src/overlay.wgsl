// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Overlay shader: NDC quads sampling an R8 glyph atlas. The vertex colour is
// straight-alpha RGBA, blended by the pipeline.

struct VertexIn {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@group(0) @binding(0) var font_atlas: texture_2d<f32>;
@group(0) @binding(1) var font_sampler: sampler;

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.position = vec4<f32>(in.position, 0.0, 1.0);
    out.uv = in.uv;
    out.color = in.color;
    return out;
}

// A quad of a name tag, flat at the depth of its anchor: one per instance, its
// top left and bottom right corners in normalised device coordinates.
struct TagIn {
    @location(0) corners: vec4<f32>,
    @location(1) uv: vec4<f32>,
    @location(2) color: vec4<f32>,
    @location(3) depth: f32,
};

@vertex
fn vs_tag(@builtin(vertex_index) index: u32, in: TagIn) -> VertexOut {
    // The corners 0 1 2 0 2 3, clockwise from the top left.
    let right = index == 1u || index == 2u || index == 4u;
    let low = index == 2u || index == 4u || index == 5u;
    var out: VertexOut;
    out.position = vec4<f32>(
        select(in.corners.x, in.corners.z, right),
        select(in.corners.y, in.corners.w, low),
        in.depth,
        1.0,
    );
    out.uv = vec2<f32>(select(in.uv.x, in.uv.z, right), select(in.uv.y, in.uv.w, low));
    out.color = in.color;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let coverage = textureSample(font_atlas, font_sampler, in.uv).r;
    if (coverage < 0.5) {
        discard;
    }
    return vec4<f32>(in.color.rgb, in.color.a * coverage);
}

// Smooth text (the brand face): the antialiased coverage of the glyph is the
// alpha, with no threshold, because the atlas is sampled with linear filtering.
@fragment
fn fs_smooth(in: VertexOut) -> @location(0) vec4<f32> {
    let coverage = textureSample(font_atlas, font_sampler, in.uv).r;
    return vec4<f32>(in.color.rgb, in.color.a * coverage);
}
