// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Particle pass (P8-a): billboards lit and fogged like the terrain. The
// shader is original. Group 0 is the terrain's (camera, block atlas array,
// sampler); group 1 holds the `particles.png` sheet, the footprint and the
// large explosion pictures. The fog falloff comes
// from fog.wgsl, concatenated in front.

struct Camera {
    view_proj: mat4x4<f32>,
    camera_pos: vec3<f32>,
    sun_brightness: f32,
    fog_color: vec3<f32>,
    fog_start: f32,
    fog_end: f32,
    gamma: f32,
    fog_density: f32,
    // 1 when the fog is measured by depth instead of distance (`fog_distance`).
    fog_planar: f32,
    // Integer world offset of the render origin: positions are sent to the
    // GPU relative to it (`view_proj` is built for that origin), so f32
    // keeps its precision far from the world origin.
    origin: vec3<f32>,
    // The vanilla lightmap, `[sky * 16 + block]` (`lightmap.rs`).
    lightmap: array<vec4<f32>, 256>,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var block_textures: texture_2d_array<f32>;
@group(0) @binding(2) var block_sampler: sampler;
@group(1) @binding(0) var sheet_texture: texture_2d<f32>;
@group(1) @binding(1) var sheet_sampler: sampler;
@group(1) @binding(2) var footprint_texture: texture_2d<f32>;
@group(1) @binding(3) var explosion_texture: texture_2d<f32>;
@group(1) @binding(4) var impact_texture: texture_2d<f32>;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    // Block atlas layer, or a negative value for a sheet: -1 particles.png,
    // -2 the footprint, -3 the large explosion.
    @location(2) layer: f32,
    @location(3) color: vec4<f32>,
    // Block and sky light, each 0..=15.
    @location(4) light: vec2<f32>,
};

struct VertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) layer: f32,
    @location(3) color: vec4<f32>,
    @location(4) light: vec3<f32>,
};

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip_position = camera.view_proj * vec4<f32>(in.position - camera.origin, 1.0);
    out.world_position = in.position - camera.origin;
    out.uv = in.uv;
    out.layer = in.layer;
    out.color = in.color;
    out.light = lightmap_sample(in.light.x, in.light.y);
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    // Derivatives must be evaluated before branching. The block atlas has
    // mips; the other sheets have exactly one level.
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    var texel: vec4<f32>;
    if (in.layer >= 0.0) {
        texel = textureSampleGrad(block_textures, block_sampler, in.uv, u32(in.layer), dx, dy);
    } else if (in.layer < -3.5) {
        // Exact texels retain the original pixel silhouette.
        let point = clamp(vec2<i32>(in.uv * vec2<f32>(16.0, 8.0)), vec2<i32>(0), vec2<i32>(15, 7));
        texel = textureLoad(impact_texture, point, 0);
    } else if (in.layer < -2.5) {
        texel = textureSampleLevel(explosion_texture, sheet_sampler, in.uv, 0.0);
    } else if (in.layer < -1.5) {
        texel = textureSampleLevel(footprint_texture, sheet_sampler, in.uv, 0.0);
    } else {
        texel = textureSampleLevel(sheet_texture, sheet_sampler, in.uv, 0.0);
    }
    let alpha = texel.a * in.color.a;
    // The reference's alpha test (`alphaFunc(GL_GREATER, 1/255)`).
    if (alpha <= 0.003921569) {
        discard;
    }
    let lit = texel.rgb * in.color.rgb * in.light;
    let fog_target = camera.fog_color * (0.15 + 0.85 * in.light);
    let fog = fog_amount(
        fog_distance(
            distance(in.world_position, camera.camera_pos),
            in.clip_position.w,
            camera.fog_planar,
        ),
        camera.fog_start,
        camera.fog_end,
        camera.fog_density,
    );
    return vec4<f32>(mix(lit, fog_target, fog), alpha);
}
