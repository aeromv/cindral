// SPDX-License-Identifier: MIT OR Apache-2.0

//! The landscape of Cindral's own menus: a dusk sky over blocky hills, with
//! embers rising in front of it. It is made of plain rectangles, so it needs no
//! picture, and costs a few hundred of them.
//!
//! The title screen lets it drift; the cards of the mods menu use the same
//! hills in small (see `menus::mods::picture`).

use crate::context::Ui;
use crate::draw::Color;
use crate::geom::Rect;
use crate::modern::theme::{mix, with_opacity};

/// The sky from its top to the horizon.
const SKY: [Color; 3] = [
    [0.098, 0.094, 0.180, 1.0],
    [0.430, 0.255, 0.335, 1.0],
    [0.960, 0.530, 0.255, 1.0],
];
/// Where the middle colour of the sky and the horizon are, from the top.
const SKY_MIDDLE: f32 = 0.40;
const HORIZON: f32 = 0.72;
/// The sun, half set, and the haze around it.
const SUN: Color = [1.0, 0.800, 0.480, 1.0];
/// How many stars, and how many embers.
const STARS: u32 = 46;
const EMBERS: u32 = 34;
/// The rows of hills from the farthest to the nearest.
const ROWS: [Row; 4] = [
    Row {
        color: [0.640, 0.330, 0.270, 1.0],
        block: 4.0,
        base: 0.66,
        rise: 0.055,
        drift: 0.010,
        trees: false,
    },
    Row {
        color: [0.415, 0.215, 0.215, 1.0],
        block: 6.0,
        base: 0.73,
        rise: 0.060,
        drift: 0.022,
        trees: false,
    },
    Row {
        color: [0.220, 0.128, 0.142, 1.0],
        block: 8.0,
        base: 0.81,
        rise: 0.055,
        drift: 0.045,
        trees: true,
    },
    Row {
        color: [0.082, 0.056, 0.064, 1.0],
        block: 11.0,
        base: 0.90,
        rise: 0.045,
        drift: 0.085,
        trees: true,
    },
];

/// One row of hills. Heights are shares of the height of the screen.
struct Row {
    color: Color,
    /// The side of a block, in GUI units.
    block: f32,
    base: f32,
    rise: f32,
    /// GUI units it moves per tick.
    drift: f32,
    trees: bool,
}

/// A number in `0.0..1.0` that depends only on `seed`.
fn noise(seed: u32) -> f32 {
    let mut value = seed.wrapping_mul(0x9E37_79B9) ^ 0x5bf0_3635;
    value = (value ^ (value >> 15)).wrapping_mul(0x85EB_CA6B);
    value = (value ^ (value >> 13)).wrapping_mul(0xC2B2_AE35);
    ((value ^ (value >> 16)) & 0xFFFF) as f32 / 65_536.0
}

/// Draws the landscape over the whole screen, `time` ticks after it appeared;
/// `scale` is the pixels of a GUI unit.
pub(crate) fn draw_dusk(ui: &mut Ui, time: f32, scale: f32) {
    let screen = ui.viewport();
    let at = |share: f32| (screen.y + screen.height * share).round();
    let band = |from: f32, to: f32| Rect::new(screen.x, at(from), screen.width, at(to) - at(from));
    ui.draw().rect(band(HORIZON, 1.0), SKY[2]);
    ui.draw()
        .vertical_gradient(band(0.0, SKY_MIDDLE), SKY[0], SKY[1]);
    ui.draw()
        .vertical_gradient(band(SKY_MIDDLE, HORIZON), SKY[1], SKY[2]);
    stars(ui, screen, time, scale);
    sun(ui, screen, scale);
    for (index, row) in ROWS.iter().enumerate() {
        hills(ui, screen, row, (index as u32, time, scale));
    }
    embers(ui, screen, time, scale);
}

fn stars(ui: &mut Ui, screen: Rect, time: f32, scale: f32) {
    let side = scale.round().max(1.0);
    for index in 0..STARS {
        let height = noise(index * 3 + 1) * 0.42;
        let twinkle = 0.75 + 0.25 * (time * 0.05 + index as f32 * 1.9).sin();
        let star = Rect::new(
            (screen.x + screen.width * noise(index * 3)).round(),
            (screen.y + screen.height * height).round(),
            side,
            side,
        );
        let alpha = (1.0 - height / 0.42) * twinkle * 0.8;
        ui.draw().rect(star, [1.0, 0.93, 0.86, alpha]);
    }
}

/// A square sun, as the sky of the game has, in a haze of larger squares.
fn sun(ui: &mut Ui, screen: Rect, scale: f32) {
    let centre = (
        screen.x + screen.width * 0.70,
        screen.y + screen.height * 0.575,
    );
    for (side, alpha) in [(150.0, 0.05), (112.0, 0.07), (80.0, 0.11), (46.0, 1.0)] {
        let side = (side * scale).round();
        let square = Rect::new(
            (centre.0 - side * 0.5).round(),
            (centre.1 - side * 0.5).round(),
            side,
            side,
        );
        ui.draw().rect(square, with_opacity(SUN, alpha));
    }
}

fn hills(ui: &mut Ui, screen: Rect, row: &Row, (index, time, scale): (u32, f32, f32)) {
    let block = (row.block * scale).round().max(1.0);
    let moved = (time * row.drift * scale).round();
    let first = (moved / block).floor();
    let bottom = screen.bottom();
    // One block early: a tree may lean in from outside.
    let count = (screen.width / block).ceil() as i32 + 3;
    for step in -1..count {
        let column = first + step as f32;
        let phase = index as f32 * 2.7;
        let wave = (column * 0.17 + phase).sin()
            + 0.55 * (column * 0.41 + phase * 1.9).sin()
            + 0.25 * (column * 0.93 + phase * 0.7).sin();
        let share = 1.0 - row.base + row.rise * wave;
        let height = (screen.height * share / block).round().max(1.0) * block;
        let x = screen.x + column * block - moved;
        let hill = Rect::new(x, bottom - height, block, height);
        ui.draw().rect(hill, row.color);
        // The lit edge of the ground, towards the sun.
        let edge = Rect::new(x, bottom - height, block, (scale * 0.5).round().max(1.0));
        ui.draw().rect(edge, mix(row.color, SKY[2], 0.32));
        let seed = (column as i32 as u32).wrapping_mul(7) + index;
        if row.trees && noise(seed) > 0.86 {
            tree(
                ui,
                row.color,
                (x, bottom - height),
                (block, noise(seed + 3)),
            );
        }
    }
}

/// A spruce made of blocks, standing on `(x, ground)`.
fn tree(ui: &mut Ui, color: Color, (x, ground): (f32, f32), (block, tall): (f32, f32)) {
    let unit = (block * 0.5).round().max(1.0);
    let layers = 5 + (tall * 4.0) as i32;
    let middle = x + block * 0.5;
    ui.draw().rect(
        Rect::new(middle - unit * 0.5, ground - unit, unit, unit),
        color,
    );
    for layer in 0..layers {
        // From the top: a tip, then a wide and a narrow row in turn, each pair
        // wider than the one above.
        let reach = ((layer + 1) / 2) as f32 + if layer % 2 == 1 { 0.5 } else { 0.0 };
        let half = reach.max(0.5) * unit;
        let y = ground - (layers - layer + 1) as f32 * unit;
        ui.draw()
            .rect(Rect::new(middle - half, y, half * 2.0, unit), color);
    }
}

fn embers(ui: &mut Ui, screen: Rect, time: f32, scale: f32) {
    for index in 0..EMBERS {
        let seed = 1000 + index * 5;
        let speed = 0.0016 + 0.0026 * noise(seed);
        let life = (noise(seed + 1) + time * speed).fract();
        let sway = (time * 0.03 + index as f32 * 2.3).sin() * 0.008;
        let side = (scale * (0.8 + 1.2 * noise(seed + 2))).round().max(1.0);
        let ember = Rect::new(
            (screen.x + screen.width * (noise(seed + 3) + sway)).round(),
            (screen.y + screen.height * (1.02 - 0.75 * life)).round(),
            side,
            side,
        );
        let glow = (life * 6.0).min(1.0) * (1.0 - life);
        ui.draw().rect(ember, [1.0, 0.52, 0.20, glow]);
    }
}
