// SPDX-License-Identifier: MIT OR Apache-2.0

//! Opt-in offscreen test of the name tags of the world pass: the full text of a
//! tag is hidden by terrain in front of its anchor and the box and the faint
//! text are not (MCP `Render.renderLivingLabel`).
//!
//! Run with
//! `cargo test -p cindral-render --test offscreen_nametag -- --ignored`
//! on a machine with a wgpu adapter.

use std::sync::Arc;

use cindral_mesh::{Mesh, Vertex, VertexLight};
use cindral_render::{
    fallback_atlas, Camera, MotionBlurSettings, MotionBlurVersion, Nametag, NametagText, Overlay,
    RenderEnvironment, Renderer,
};
use cindral_world::ChunkPos;
use glam::Vec3;

const WIDTH: u32 = 128;
const HEIGHT: u32 = 96;
const WALL_Z: f32 = -5.0;
const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

/// A wall facing the camera at `WALL_Z`, in the chunk (0, -1).
fn wall() -> Mesh {
    let vertex = |x: f32, y: f32, uv: [f32; 2]| Vertex {
        position: [x, y, WALL_Z],
        normal: [0.0, 0.0, 1.0],
        uv,
        layer: 0,
        light: VertexLight::new(15, 0, VertexLight::AO_OPEN, false).pack(),
        tint: cindral_mesh::tint::WHITE,
    };
    Mesh {
        vertices: vec![
            vertex(0.0, 70.0, [0.0, 1.0]),
            vertex(16.0, 70.0, [1.0, 1.0]),
            vertex(16.0, 90.0, [1.0, 0.0]),
            vertex(0.0, 90.0, [0.0, 0.0]),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Mesh::default()
    }
}

/// A tag saying `text` in red over the middle of the frame, at `z`.
fn tag(camera: &Camera, text: &str, z: f32, sneaking: bool) -> Nametag {
    let clip = camera.view_projection() * Vec3::new(8.0, 80.0, z).extend(1.0);
    Nametag {
        text: Arc::new(NametagText::new(
            &[(text.to_owned(), RED)],
            &fallback_atlas(),
        )),
        anchor: [WIDTH as f32 / 2.0, 13.0],
        scale: 10.0,
        depth: clip.z / clip.w,
        sneaking,
    }
}

fn camera(yaw: f32) -> Camera {
    let mut camera = Camera::new(Vec3::new(8.0, 80.0, 0.0), yaw, 0.0);
    camera.set_aspect(WIDTH, HEIGHT);
    camera
}

/// The wall and the tags.
fn draw(tags: &[Nametag]) -> Vec<u8> {
    let mut renderer = Renderer::new_offscreen(WIDTH, HEIGHT).expect("offscreen renderer");
    renderer.upload_mesh(ChunkPos::new(0, -1), &wall());
    renderer.set_nametags(tags, (WIDTH, HEIGHT));
    renderer.set_environment(RenderEnvironment::new(0, 6_000, 0.0, 8));
    renderer
        .render(&camera(0.0), &Overlay::new(WIDTH, HEIGHT))
        .expect("render");
    renderer.read_pixels().expect("read back the frame").rgba
}

/// How many pixels are the red of the text at full strength.
fn red(pixels: &[u8]) -> usize {
    pixels
        .chunks_exact(4)
        .filter(|p| p[0] > 200 && p[1] < 60 && p[2] < 60)
        .count()
}

#[test]
#[ignore = "requires a GPU adapter"]
fn the_full_text_is_hidden_by_terrain_in_front_of_it() {
    let bare = draw(&[]);
    assert_eq!(red(&bare), 0);
    let front = draw(&[tag(&camera(0.0), "M", -3.0, false)]);
    assert!(red(&front) > 100, "in front of the wall: {}", red(&front));
    let behind = draw(&[tag(&camera(0.0), "M", -10.0, false)]);
    assert_eq!(red(&behind), 0, "behind the wall");
    assert_ne!(behind, bare, "the box and the faint text show through");
}

#[test]
#[ignore = "requires a GPU adapter"]
fn the_tag_of_a_crouching_player_is_faint_and_hidden_by_terrain() {
    let bare = draw(&[]);
    let front = draw(&[tag(&camera(0.0), "M", -3.0, true)]);
    assert_ne!(front, bare, "in front of the wall");
    assert_eq!(red(&front), 0, "never at full strength");
    assert_eq!(draw(&[tag(&camera(0.0), "M", -10.0, true)]), bare, "behind");
}

/// The frame after the camera turned through `yaws` with the motion blur `version`
/// on, and a tag that is only its box behind the wall when `tagged`.
fn turned_with_blur(version: MotionBlurVersion, yaws: &[f32], tagged: bool) -> Vec<u8> {
    let mut renderer = Renderer::new_offscreen(WIDTH, HEIGHT).expect("offscreen renderer");
    renderer.upload_mesh(ChunkPos::new(0, -1), &wall());
    renderer.set_motion_blur(Some(MotionBlurSettings {
        version,
        strength: 1.0,
    }));
    renderer.set_environment(RenderEnvironment::new(0, 6_000, 0.0, 8));
    let mut pixels = Vec::new();
    for &yaw in yaws {
        let camera = camera(yaw);
        let tags = tagged.then(|| tag(&camera, "", -10.0, false));
        renderer.set_nametags(tags.as_slice(), (WIDTH, HEIGHT));
        renderer
            .render(&camera, &Overlay::new(WIDTH, HEIGHT))
            .expect("render");
        pixels = renderer.read_pixels().expect("read back the frame").rgba;
    }
    pixels
}

#[test]
#[ignore = "requires a GPU adapter"]
fn a_tag_behind_a_wall_is_not_blurred_by_the_motion_blur() {
    let row = (HEIGHT / 2 * WIDTH) as usize;
    for version in [
        MotionBlurVersion::V1,
        MotionBlurVersion::V2,
        MotionBlurVersion::V3,
    ] {
        let [with, without] =
            [true, false].map(|tagged| turned_with_blur(version, &[0.0, 0.03, 0.06, 0.09], tagged));
        let changed: Vec<usize> = (0..WIDTH as usize)
            .filter(|x| {
                let pixel = (row + x) * 4;
                with[pixel..pixel + 3] != without[pixel..pixel + 3]
            })
            .collect();
        // The box of a tag with no text is two font pixels wide.
        assert_eq!(changed, (54..74).collect::<Vec<_>>(), "{version:?}");
    }
}
