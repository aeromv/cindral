// SPDX-License-Identifier: MIT OR Apache-2.0

@group(1) @binding(0) var<uniform> grade: vec4<f32>;

fn enhance_color(rgb: vec3<f32>) -> vec3<f32> {
    if all(grade == vec4<f32>(0.0)) {
        return rgb;
    }
    let luma = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let hi = max(max(rgb.r, rgb.g), rgb.b);
    let lo = min(min(rgb.r, rgb.g), rgb.b);
    let boost = grade.x + grade.w * (1.0 - (hi - lo)) * (1.0 + grade.x);
    let color = rgb + (rgb - vec3<f32>(luma)) * boost;
    let contrast = color + (color - vec3<f32>(0.5)) * grade.y;
    return clamp(contrast * (1.0 + grade.z), vec3<f32>(0.0), vec3<f32>(1.0));
}
