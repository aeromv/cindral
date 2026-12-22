// SPDX-License-Identifier: MIT OR Apache-2.0

//! The built-in "Cindral PvP" resource pack.
//!
//! It is a part of the program, not a file: the pictures are made in memory
//! from the assets the player downloaded, so nothing of Mojang is shipped and
//! there is nothing in the packs folder to delete. The shapes of the game stay,
//! as in the PvP packs players know; what changes is
//!
//! * short thin swords with a dark swept guard, drawn here,
//! * the diamond set, the pearl and the experience bar in the ember of Cindral,
//!   dark handles on tools, bows and rods,
//! * items with smooth outlines (gear at 64 texels, materials at 32),
//! * calm blocks: less noise, a fine edge on wool and clay, clear glass,
//! * fire that stays on the lowest part of the screen,
//! * a dark hotbar and warm container screens.
//!
//! Blocks keep the 16 texels of the game: the size of the block array follows
//! the largest block, so the pack costs no frame time.

use std::collections::BTreeMap;

use crate::client_jar::ClientJar;
use crate::client_resources::DecodedPng;
use crate::error::AssetsResult;
use crate::pack_discovery::DiscoveredPack;
use crate::resource_pack::{PackMetadata, ResourcePack};

/// The key of the pack in the options. A `:` is refused in the name of a pack
/// on disk, so no file can take its place.
pub const ID: &str = "cindral:pvp";
/// The name the player sees.
pub const TITLE: &str = "Cindral PvP";
const DESCRIPTION: &str = "Short swords, low fire.\n\u{a7}6Built into Cindral";

const TEXTURES: &str = "assets/minecraft/textures/";
/// The side of a sword, in texels.
const SWORD: u32 = 64;

/// A tone curve: brightness from `0.0` to `1.0` and its colour.
type Ramp = &'static [(f32, [u8; 3])];

const EMBER: Ramp = &[
    (0.0, [28, 7, 8]),
    (0.2, [58, 13, 12]),
    (0.45, [163, 42, 24]),
    (0.6, [221, 77, 29]),
    (0.72, [255, 115, 41]),
    (0.86, [255, 163, 71]),
    (1.0, [255, 241, 207]),
];
const GRIP: Ramp = &[
    (0.0, [10, 8, 10]),
    (0.2, [27, 23, 26]),
    (0.35, [46, 40, 44]),
    (0.5, [74, 66, 70]),
    (1.0, [138, 127, 126]),
];
const IRON: Ramp = &[
    (0.0, [21, 22, 29]),
    (0.2, [54, 57, 68]),
    (0.5, [141, 147, 162]),
    (0.72, [201, 206, 216]),
    (0.86, [236, 239, 243]),
    (1.0, [255, 255, 255]),
];
const GOLD: Ramp = &[
    (0.0, [46, 28, 6]),
    (0.2, [94, 59, 11]),
    (0.5, [196, 138, 28]),
    (0.72, [245, 207, 63]),
    (0.86, [255, 233, 122]),
    (1.0, [255, 251, 214]),
];
const STONE: Ramp = &[
    (0.0, [19, 18, 20]),
    (0.2, [45, 43, 47]),
    (0.5, [106, 104, 108]),
    (0.72, [143, 141, 143]),
    (1.0, [208, 205, 201]),
];
const WOOD: Ramp = &[
    (0.0, [29, 16, 10]),
    (0.2, [58, 33, 18]),
    (0.5, [128, 83, 44]),
    (0.72, [171, 122, 67]),
    (1.0, [224, 184, 120]),
];
/// The greys of the container screens, warmed to basalt.
const BASALT: Ramp = &[
    (0.0, [11, 8, 9]),
    (0.13, [29, 22, 24]),
    (0.22, [43, 34, 36]),
    (0.33, [64, 54, 58]),
    (0.545, [117, 104, 106]),
    (0.776, [184, 170, 163]),
    (1.0, [244, 230, 218]),
];

/// The swords and what their blades are made of.
const SWORDS: [(&str, Ramp); 5] = [
    ("diamond", EMBER),
    ("iron", IRON),
    ("gold", GOLD),
    ("stone", STONE),
    ("wood", WOOD),
];

/// Item names that hold gear: drawn at 64 texels, the rest at 32.
const GEAR: [&str; 11] = [
    "_helmet",
    "_chestplate",
    "_leggings",
    "_boots",
    "_pickaxe",
    "_axe",
    "_shovel",
    "_hoe",
    "bow_",
    "fishing_rod",
    "ender_pearl",
];
/// Items whose brown is a handle.
const HANDLES: [&str; 6] = ["_pickaxe", "_axe", "_shovel", "_hoe", "bow_", "fishing_rod"];

/// Blocks drawn calmer: the start of the name, how far the texels move to the
/// mean colour, and the strength of the edge.
const CALM: [(&str, f32, f32); 23] = [
    ("wool_colored_", 0.75, 0.16),
    ("hardened_clay", 0.70, 0.12),
    ("obsidian", 0.40, 0.10),
    ("planks_", 0.50, 0.0),
    ("stonebrick", 0.30, 0.0),
    ("stone", 0.45, 0.0),
    ("cobblestone", 0.30, 0.0),
    ("dirt", 0.40, 0.0),
    ("sandstone_", 0.40, 0.0),
    ("sand", 0.50, 0.0),
    ("red_sand", 0.50, 0.0),
    ("gravel", 0.40, 0.0),
    ("end_stone", 0.40, 0.0),
    ("netherrack", 0.45, 0.0),
    ("nether_brick", 0.30, 0.0),
    ("soul_sand", 0.35, 0.0),
    ("log_", 0.30, 0.0),
    ("brick", 0.30, 0.0),
    ("clay", 0.50, 0.0),
    ("snow", 0.40, 0.0),
    ("grass_top", 0.45, 0.0),
    ("mycelium_top", 0.40, 0.0),
    ("ice", 0.35, 0.0),
];

/// How many texels the flames sink into the ground: on the strip of the block
/// and on the one that also covers the view of a burning player.
const LOW_FIRE: [(&str, u32); 2] = [("fire_layer_0", 5), ("fire_layer_1", 9)];

/// The entry of the pack for the resource pack screen.
#[must_use]
pub fn listing() -> DiscoveredPack {
    DiscoveredPack {
        name: ID.to_string(),
        metadata: Some(metadata()),
        icon: icon().encode(),
    }
}

/// Makes the pack from the pictures of `jar`.
///
/// # Errors
///
/// An [`crate::AssetsError`] when the jar cannot be read. A picture that does
/// not decode is left out, so the one of the game shows.
pub fn build(jar: &ClientJar) -> AssetsResult<ResourcePack> {
    let folders = ["items/", "blocks/", "gui/", "models/armor/"].map(|f| format!("{TEXTURES}{f}"));
    let entries = jar.read_prefixes(&folders.each_ref().map(String::as_str))?;
    Ok(from_entries(&entries))
}

/// Makes the pack from `(path, bytes)` entries of the game.
fn from_entries(entries: &[(String, Vec<u8>)]) -> ResourcePack {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let chunk = entries.len().div_ceil(threads).max(1);
    let mut files: BTreeMap<String, Vec<u8>> = std::thread::scope(|scope| {
        let workers: Vec<_> = entries
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .filter_map(|(path, bytes)| {
                            let name = path.strip_prefix(TEXTURES)?.strip_suffix(".png")?;
                            let picture = restyle(name, bytes)?;
                            Some((path.clone(), picture.encode()?))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .filter_map(|worker| worker.join().ok())
            .flatten()
            .collect()
    });
    for (metal, ramp) in SWORDS {
        if let Some(png) = sword(ramp).encode() {
            files.insert(format!("{TEXTURES}items/{metal}_sword.png"), png);
        }
    }
    ResourcePack::from_parts(ID, Some(metadata()), icon().encode(), files)
}

fn metadata() -> PackMetadata {
    PackMetadata {
        pack_format: 1,
        description: DESCRIPTION.to_string(),
    }
}

/// The new look of the picture `name` (below `textures/`), or `None` to keep
/// the one of the game.
fn restyle(name: &str, bytes: &[u8]) -> Option<Picture> {
    let known = |list: &[&str], item: &str| list.iter().any(|part| item.contains(part));
    if let Some(item) = name.strip_prefix("items/") {
        // The dials are strips the client turns itself, the empty slots belong
        // to the block array, and the swords are drawn below.
        if matches!(item, "clock" | "compass")
            || item.starts_with("empty_armor_slot")
            || item.ends_with("_sword")
        {
            return None;
        }
        let picture = Picture::decode(name, bytes)?;
        if (picture.width, picture.height) != (16, 16) {
            return None;
        }
        let ember = item == "ender_pearl"
            || (item.starts_with("diamond_") && !item.ends_with("horse_armor"));
        let armor = ember
            && ["helmet", "chestplate", "leggings", "boots"]
                .iter()
                .any(|p| item.ends_with(p));
        let mut picture = picture.smooth();
        if known(&GEAR, item) {
            picture = picture.smooth();
        }
        // On a wooden tool the head would turn dark with the handle.
        let handle = known(&HANDLES, item) && !item.starts_with("wood_");
        if ember || handle {
            picture.recolor(
                ember,
                armor,
                if armor || !ember { 0.0 } else { 0.12 },
                handle,
            );
        }
        return Some(picture);
    }
    if let Some(block) = name.strip_prefix("blocks/") {
        if let Some((_, sink)) = LOW_FIRE.iter().find(|(fire, _)| *fire == block) {
            let mut picture = Picture::decode(name, bytes)?;
            picture.sink(*sink);
            return Some(picture);
        }
        let tinted = block.starts_with("glass_") && !block.starts_with("glass_pane");
        if block == "glass" || tinted {
            let mut picture = Picture::decode(name, bytes)?;
            picture.clear_glass(tinted);
            return Some(picture);
        }
        let (_, amount, edge) = CALM.iter().find(|(start, _, _)| {
            block == *start
                || (start.ends_with('_') || *start == "stonebrick" || *start == "hardened_clay")
                    && block.starts_with(start)
        })?;
        let mut picture = Picture::decode(name, bytes)?;
        if (picture.width, picture.height) != (16, 16) {
            return None;
        }
        picture.calm(*amount);
        picture.bevel(*edge);
        return Some(picture);
    }
    if let Some(sheet) = name.strip_prefix("gui/") {
        let mut picture = Picture::decode(name, bytes)?;
        match sheet {
            "icons" => picture.ember_bars(),
            "widgets" => {
                picture.warm();
                picture.hover();
                picture.hotbar();
            }
            _ if sheet.starts_with("container/") && !sheet.contains("stats_icons") => {
                picture.warm();
            }
            _ => return None,
        }
        return Some(picture);
    }
    let worn = name.strip_prefix("models/armor/")?;
    if !worn.starts_with("diamond_layer") {
        return None;
    }
    let mut picture = Picture::decode(name, bytes)?;
    picture.recolor(true, false, 0.0, false);
    Some(picture)
}

/// An RGBA picture being painted.
#[derive(Clone)]
struct Picture {
    width: u32,
    height: u32,
    pixels: Vec<[u8; 4]>,
}

impl Picture {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![[0; 4]; (width * height) as usize],
        }
    }

    fn decode(name: &str, bytes: &[u8]) -> Option<Self> {
        let png = DecodedPng::decode(name, bytes)
            .map_err(|error| tracing::warn!(%error, "kept a picture of the game"))
            .ok()?;
        Some(Self {
            width: png.width,
            height: png.height,
            pixels: png
                .pixels
                .chunks_exact(4)
                .map(|p| [p[0], p[1], p[2], p[3]])
                .collect(),
        })
    }

    /// The PNG of the picture; quick rather than small, it never leaves memory.
    fn encode(&self) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fastest);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(self.pixels.as_flattened()).ok()?;
        writer.finish().ok()?;
        Some(bytes)
    }

    fn get(&self, x: i64, y: i64) -> [u8; 4] {
        let x = x.clamp(0, i64::from(self.width) - 1);
        let y = y.clamp(0, i64::from(self.height) - 1);
        self.pixels[(y * i64::from(self.width) + x) as usize]
    }

    /// Calls `paint` with the place and the texel of everything visible.
    fn each(&mut self, mut paint: impl FnMut(u32, u32, &mut [u8; 4])) {
        let width = self.width;
        for (index, texel) in self.pixels.iter_mut().enumerate() {
            if texel[3] > 0 {
                paint(index as u32 % width, index as u32 / width, texel);
            }
        }
    }

    fn fill(&mut self, (x, y, w, h): (u32, u32, u32, u32), color: [u8; 4]) {
        for row in y..(y + h).min(self.height) {
            for column in x..(x + w).min(self.width) {
                self.pixels[(row * self.width + column) as usize] = color;
            }
        }
    }

    /// Twice the size with rounded steps (the Scale2x rule): no blur and no new
    /// colours, so it still reads as pixel art.
    fn smooth(&self) -> Self {
        let mut out = Self::new(self.width * 2, self.height * 2);
        for y in 0..i64::from(self.height) {
            for x in 0..i64::from(self.width) {
                let same = |a: [u8; 4], b: [u8; 4]| a == b || (a[3] == 0 && b[3] == 0);
                let here = self.get(x, y);
                let (up, down) = (self.get(x, y - 1), self.get(x, y + 1));
                let (left, right) = (self.get(x - 1, y), self.get(x + 1, y));
                let mut quarter = [here; 4];
                if !same(up, down) && !same(left, right) {
                    for (at, (side, across)) in
                        [(left, up), (right, up), (left, down), (right, down)]
                            .into_iter()
                            .enumerate()
                    {
                        if same(side, across) {
                            quarter[at] = side;
                        }
                    }
                }
                for (at, color) in quarter.into_iter().enumerate() {
                    let column = x as u32 * 2 + at as u32 % 2;
                    let row = y as u32 * 2 + at as u32 / 2;
                    out.pixels[(row * out.width + column) as usize] = color;
                }
            }
        }
        out
    }

    /// Turns the teal of diamonds into ember, `lift` lighter, and with `handle` the brown of
    /// sticks into a dark grip. An `armor` piece also gets light from above, a
    /// warm glint and a warm outline.
    fn recolor(&mut self, ember: bool, armor: bool, lift: f32, handle: bool) {
        let rows = self.pixels.chunks(self.width as usize);
        let used: Vec<usize> = rows
            .enumerate()
            .filter(|(_, row)| row.iter().any(|texel| texel[3] > 0))
            .map(|(y, _)| y)
            .collect();
        let (Some(first), Some(last)) = (used.first(), used.last()) else {
            return;
        };
        let (top, span) = (*first as f32, (last - first).max(1) as f32);
        self.each(|_, y, texel| {
            let color = [texel[0], texel[1], texel[2]];
            let (hue, saturation, value) = hsv(color);
            let light = luma(color);
            let teal = (0.40..0.56).contains(&hue) && saturation > 0.2;
            let glint = armor && saturation < 0.2 && value > 0.9;
            let new = if ember && (teal || glint) {
                let slope = if armor { 0.22 } else { 0.0 };
                let shade = slope * (0.5 - (y as f32 - top) / span) + lift;
                tone(EMBER, if light < 0.95 { light + shade } else { light })
            } else if handle && (0.03..0.14).contains(&hue) && saturation > 0.35 {
                tone(GRIP, light)
            } else if armor && saturation < 0.2 && value < 0.35 {
                [28, 10, 10]
            } else {
                return;
            };
            texel[..3].copy_from_slice(&new);
        });
    }

    /// Moves every texel towards the mean colour.
    fn calm(&mut self, amount: f32) {
        let mut sum = [0_u32; 3];
        let mut count = 0_u32;
        self.each(|_, _, texel| {
            for (total, channel) in sum.iter_mut().zip(texel.iter()) {
                *total += u32::from(*channel);
            }
            count += 1;
        });
        let mean = sum.map(|total| (total / count.max(1)) as u8);
        self.each(|_, _, texel| {
            let color = mix([texel[0], texel[1], texel[2]], mean, amount);
            texel[..3].copy_from_slice(&color);
        });
    }

    /// A light line above and to the left, a dark one below and to the right.
    fn bevel(&mut self, strength: f32) {
        let (right, bottom) = (self.width - 1, self.height - 1);
        self.each(|x, y, texel| {
            let (to, amount) = if x == right || y == bottom {
                ([0; 3], strength * 1.4)
            } else if x == 0 || y == 0 {
                ([255; 3], strength)
            } else {
                return;
            };
            let color = mix([texel[0], texel[1], texel[2]], to, amount);
            texel[..3].copy_from_slice(&color);
        });
    }

    /// Moves every square frame of a strip down by `texels`.
    fn sink(&mut self, texels: u32) {
        let old = self.clone();
        let side = self.width;
        // A strip of a larger size sinks by the same share.
        let texels = texels * side / 16;
        for y in 0..self.height {
            for x in 0..side {
                let from = (y % side).checked_sub(texels).map(|row| y - y % side + row);
                self.pixels[(y * side + x) as usize] =
                    from.map_or([0; 4], |row| old.pixels[(row * side + x) as usize]);
            }
        }
    }

    /// Glass one can see through: a frame and nothing on the pane, or a lighter
    /// tint for coloured glass.
    fn clear_glass(&mut self, tinted: bool) {
        let (right, bottom) = (self.width - 1, self.height - 1);
        self.each(|x, y, texel| {
            if x > 0 && y > 0 && x < right && y < bottom {
                texel[3] = if tinted { texel[3] / 5 * 3 } else { 0 };
            }
        });
    }

    /// The greys of a screen in warm basalt; colours stay.
    fn warm(&mut self) {
        self.each(|_, _, texel| {
            let color = [texel[0], texel[1], texel[2]];
            let spread = color.iter().max().zip(color.iter().min());
            if spread.is_some_and(|(high, low)| high - low < 14) {
                texel[..3].copy_from_slice(&tone(BASALT, luma(color)));
            }
        });
    }

    /// The experience bar and the boss bar in ember (`icons.png`, rows 64 to 83).
    fn ember_bars(&mut self) {
        let unit = (self.width / 256).max(1);
        self.each(|x, y, texel| {
            let row = y / unit;
            if x / unit >= 182 || !(64..84).contains(&row) {
                return;
            }
            let color = [texel[0], texel[1], texel[2]];
            let light = luma(color);
            let new = match row {
                // The empty halves of both bars.
                64..69 | 74..79 => tone(GRIP, light * 0.9),
                69..74 => tone(EMBER, light * 0.75 + 0.27),
                _ => tone(EMBER, light * 0.9 + 0.22),
            };
            texel[..3].copy_from_slice(&new);
        });
    }

    /// The pale blue of a button under the pointer in ember.
    fn hover(&mut self) {
        self.each(|_, _, texel| {
            let color = [texel[0], texel[1], texel[2]];
            let (hue, saturation, _) = hsv(color);
            if (0.60..0.68).contains(&hue) && (0.2..0.5).contains(&saturation) {
                texel[..3].copy_from_slice(&tone(EMBER, luma(color) + 0.08));
            }
        });
    }

    /// The hotbar as dark glass with fine lines, and the selected slot as an
    /// ember frame (`widgets.png`).
    fn hotbar(&mut self) {
        if self.width != 256 {
            return;
        }
        self.fill((0, 0, 182, 22), [12, 9, 10, 215]);
        self.fill((1, 1, 180, 20), [74, 64, 66, 200]);
        for slot in 0..9 {
            self.fill((2 + slot * 20, 2, 18, 18), [22, 17, 19, 150]);
        }
        self.fill((0, 22, 24, 24), [28, 7, 8, 255]);
        self.fill((1, 23, 22, 22), [255, 115, 41, 255]);
        self.fill((1, 23, 22, 1), [255, 183, 104, 255]);
        self.fill((1, 23, 1, 22), [255, 183, 104, 255]);
        self.fill((3, 25, 18, 18), [28, 7, 8, 255]);
        self.fill((4, 26, 16, 16), [0; 4]);
    }

    /// Paints `color` over the texels `inside` accepts and a dark line around
    /// them; the shape is given along and across the diagonal of the picture.
    fn shape(
        &mut self,
        inside: impl Fn(f32, f32) -> bool,
        line: [u8; 3],
        color: impl Fn(f32, f32) -> [u8; 3],
    ) {
        let side = self.width as f32 - 1.0;
        let place = |x: i64, y: i64| {
            let (x, y) = (x as f32, side - y as f32);
            ((x + y) * 0.5, (x - y) * 0.5)
        };
        let hit = |x: i64, y: i64| {
            let (along, across) = place(x, y);
            inside(along, across)
        };
        for y in 0..i64::from(self.height) {
            for x in 0..i64::from(self.width) {
                let [r, g, b] = if hit(x, y) {
                    let (along, across) = place(x, y);
                    color(along, across)
                } else if hit(x - 1, y) || hit(x + 1, y) || hit(x, y - 1) || hit(x, y + 1) {
                    line
                } else {
                    continue;
                };
                self.pixels[(y * i64::from(self.width) + x) as usize] = [r, g, b, 255];
            }
        }
    }
}

/// A short thin sword: a two-tone blade cut at a slant and brighter to the
/// point, a dark guard whose arms sweep forward, a wrapped grip.
fn sword(ramp: Ramp) -> Picture {
    const DARK: [u8; 3] = [11, 9, 11];
    const SHADE: [u8; 3] = [26, 22, 25];
    const BODY: [u8; 3] = [43, 37, 41];
    const LIGHT: [u8; 3] = [74, 66, 71];
    let mut picture = Picture::new(SWORD, SWORD);
    picture.shape(
        |u, v| u >= 21.0 && v.abs() <= 2.6 && u <= 50.4 - v,
        tone(ramp, 0.1),
        |u, v| {
            let side = if v < -0.9 {
                0.12
            } else if v > 0.9 {
                -0.14
            } else {
                0.0
            };
            tone(ramp, (0.50 + 0.34 * (u - 21.0) / 32.0 + side).min(0.97))
        },
    );
    picture.shape(
        |u, v| (5.0..=20.0).contains(&u) && v.abs() <= 1.6,
        DARK,
        |u, v| {
            if u % 4.0 < 1.1 {
                [20, 16, 19]
            } else if v < -0.4 {
                LIGHT
            } else if v > 0.9 {
                SHADE
            } else {
                BODY
            }
        },
    );
    let taper = |v: f32| (v.abs() - 6.0).max(0.0);
    picture.shape(
        |u, v| {
            let a = v.abs();
            a <= 11.0 && u >= 17.5 + a * 0.55 && u <= 22.5 + a * 0.72 - taper(v) * 0.75
        },
        DARK,
        |u, v| {
            let middle = 19.7 + v.abs() * 0.62;
            if v > 0.0 && u < middle {
                SHADE
            } else if u > middle - taper(v) * 0.3 {
                LIGHT
            } else {
                BODY
            }
        },
    );
    picture.shape(
        |u, v| (u - 20.0).abs() + v.abs() <= 2.2,
        DARK,
        |_, v| tone(ramp, if v < 0.0 { 0.95 } else { 0.72 }),
    );
    picture.shape(
        |u, v| (u - 4.0).powi(2) + v * v <= 6.2,
        DARK,
        |u, v| tone(ramp, if v < 0.0 && u >= 4.0 { 0.85 } else { 0.6 }),
    );
    picture
}

/// The `pack.png`: the ember sword on dusk.
fn icon() -> Picture {
    let mut picture = Picture::new(SWORD, SWORD);
    for (index, texel) in picture.pixels.iter_mut().enumerate() {
        let down = (index as u32 / SWORD / 4 * 4) as f32 / SWORD as f32;
        let [r, g, b] = mix([44, 34, 58], [150, 62, 44], down);
        *texel = [r, g, b, 255];
    }
    for (texel, over) in picture.pixels.iter_mut().zip(sword(EMBER).pixels) {
        if over[3] > 0 {
            *texel = over;
        }
    }
    picture
}

/// The colour of `ramp` at `light`.
fn tone(ramp: Ramp, light: f32) -> [u8; 3] {
    let light = light.clamp(0.0, 1.0);
    ramp.windows(2)
        .find(|pair| light <= pair[1].0)
        .map_or([0; 3], |pair| {
            let ((from, a), (to, b)) = (pair[0], pair[1]);
            mix(a, b, (light - from) / (to - from))
        })
}

fn mix(a: [u8; 3], b: [u8; 3], amount: f32) -> [u8; 3] {
    std::array::from_fn(|i| {
        let (a, b) = (f32::from(a[i]), f32::from(b[i]));
        (a + (b - a) * amount).round().clamp(0.0, 255.0) as u8
    })
}

fn luma([r, g, b]: [u8; 3]) -> f32 {
    (0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)) / 255.0
}

/// Hue, saturation and value, each from `0.0` to `1.0`.
fn hsv(color: [u8; 3]) -> (f32, f32, f32) {
    let [r, g, b] = color.map(|channel| f32::from(channel) / 255.0);
    let high = r.max(g).max(b);
    let spread = high - r.min(g).min(b);
    if spread <= 0.0 {
        return (0.0, 0.0, high);
    }
    let sixth = if high <= r {
        ((g - b) / spread).rem_euclid(6.0)
    } else if high <= g {
        (b - r) / spread + 2.0
    } else {
        (r - g) / spread + 4.0
    };
    (sixth / 6.0, spread / high, high)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of one colour as a PNG entry of the game.
    fn entry(name: &str, side: (u32, u32), color: [u8; 4]) -> (String, Vec<u8>) {
        let mut picture = Picture::new(side.0, side.1);
        picture.pixels.fill(color);
        (format!("{TEXTURES}{name}.png"), picture.encode().unwrap())
    }

    fn picture(pack: &ResourcePack, name: &str) -> Option<Picture> {
        Picture::decode(name, pack.get(&format!("{TEXTURES}{name}.png"))?)
    }

    #[test]
    fn the_swords_are_there_without_any_file_of_the_game() {
        let pack = from_entries(&[]);
        assert_eq!(pack.file_count(), SWORDS.len());
        for (metal, _) in SWORDS {
            let sword = picture(&pack, &format!("items/{metal}_sword")).unwrap();
            let used = sword.pixels.iter().filter(|texel| texel[3] > 0).count();
            assert!((400..1200).contains(&used), "{metal} covers {used} texels");
            // Shorter than the one of the game: the corner stays free.
            assert_eq!(sword.get(63, 0)[3], 0);
        }
    }

    #[test]
    fn a_burning_player_sees_over_the_fire() {
        let pack = from_entries(&[entry("blocks/fire_layer_1", (16, 64), [255, 150, 0, 255])]);
        let fire = picture(&pack, "blocks/fire_layer_1").unwrap();
        for y in 0..64 {
            assert_eq!(fire.get(5, y)[3] > 0, y % 16 >= 9, "row {y}");
        }
    }

    #[test]
    fn blocks_keep_the_size_of_the_game_and_gear_gets_smooth() {
        let teal = [51, 235, 203, 255];
        let pack = from_entries(&[
            entry("blocks/wool_colored_red", (16, 16), [150, 40, 40, 255]),
            entry("blocks/planks_oak", (16, 16), [150, 120, 70, 255]),
            entry("items/diamond_helmet", (16, 16), teal),
            entry("items/diamond", (16, 16), teal),
            entry("items/clock", (16, 1024), teal),
        ]);
        assert_eq!(picture(&pack, "blocks/wool_colored_red").unwrap().width, 16);
        assert_eq!(picture(&pack, "blocks/planks_oak").unwrap().width, 16);
        let helmet = picture(&pack, "items/diamond_helmet").unwrap();
        assert_eq!(helmet.width, 64);
        let [r, g, b, _] = helmet.get(32, 32);
        assert!(r > g && g > b, "the helmet is ember: {r} {g} {b}");
        // The gem stays a diamond: it is told apart from the gear.
        let gem = picture(&pack, "items/diamond").unwrap();
        assert_eq!((gem.width, gem.get(8, 8)), (32, teal));
        assert!(picture(&pack, "items/clock").is_none());
    }

    #[test]
    fn glass_is_clear_and_what_the_pack_does_not_know_is_left_alone() {
        let pack = from_entries(&[
            entry("blocks/glass", (16, 16), [200, 220, 230, 255]),
            entry("blocks/glass_red", (16, 16), [150, 40, 40, 100]),
            entry("blocks/stone_slab_top", (16, 16), [120, 120, 120, 255]),
            entry("gui/title/minecraft", (16, 16), [120, 120, 120, 255]),
        ]);
        let glass = picture(&pack, "blocks/glass").unwrap();
        assert_eq!((glass.get(0, 0)[3], glass.get(8, 8)[3]), (255, 0));
        assert_eq!(picture(&pack, "blocks/glass_red").unwrap().get(8, 8)[3], 60);
        assert!(picture(&pack, "blocks/stone_slab_top").is_none());
        assert!(picture(&pack, "gui/title/minecraft").is_none());
    }

    #[test]
    fn a_broken_picture_keeps_the_one_of_the_game() {
        let pack = from_entries(&[(format!("{TEXTURES}items/arrow.png"), b"no png".to_vec())]);
        assert!(pack.get(&format!("{TEXTURES}items/arrow.png")).is_none());
    }

    #[test]
    fn the_listing_has_a_picture_and_the_format_of_1_8() {
        let listing = listing();
        assert_eq!(listing.name, ID);
        assert_eq!(listing.metadata.unwrap().pack_format, 1);
        assert!(listing.icon.is_some());
    }

    #[test]
    fn curves_go_through_their_colours() {
        assert_eq!(tone(EMBER, 0.72), [255, 115, 41]);
        assert_eq!(tone(EMBER, 2.0), [255, 241, 207]);
        assert_eq!(tone(EMBER, -1.0), [28, 7, 8]);
    }
}
