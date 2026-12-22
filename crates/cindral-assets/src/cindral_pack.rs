// SPDX-License-Identifier: MIT OR Apache-2.0

//! The built-in "Cindral PvP" resource pack.
//!
//! It is a part of the program, not a file: the pictures are made in memory
//! from the assets the player downloaded, so nothing of Mojang is shipped and
//! there is nothing in the packs folder to delete. It is drawn the way PvP packs
//! are, for a fight that is easy to read:
//!
//! * short broad swords behind a crossed guard, drawn here,
//! * gear in few clean tones; the diamond set and the pearl in the ember of
//!   Cindral, and worn diamond armor dark with an ember edge,
//! * flat blocks with an edge, ores one can tell apart from afar, short grass,
//!   clear glass,
//! * fire that stays on the lowest part of the screen and a quiet glint,
//! * see-through containers and a hotbar that is only an outline.
//!
//! Every picture keeps the 16 texels of the game: no second texture array for
//! larger ones, so the pack costs no frame time.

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
const DESCRIPTION: &str = "Clean blocks, low fire.\n\u{a7}6Built into Cindral";

const TEXTURES: &str = "assets/minecraft/textures/";
/// The side of a sword, in texels.
const SWORD: u32 = 16;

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

/// The sword, a letter a texel (see [`sword`]).
const SWORD_ART: [&str; 16] = [
    "................",
    "................",
    "................",
    "..........KKKK..",
    ".........KwshK..",
    "........KhshK...",
    "..GG...KhshK....",
    "..GgG.KhshK.....",
    "...GgGhshK......",
    "...GgGsbK.......",
    "....GgGG........",
    "...RrGggG.......",
    "..Rlq.GGgG......",
    "EErq....GG......",
    "EeE.............",
    "EEE.............",
];

/// The gear whose outline and tones are cleaned up.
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
    "apple_golden",
];
const ARMOR: [&str; 4] = ["_helmet", "_chestplate", "_leggings", "_boots"];

/// How a flat block is drawn over its mean colour.
#[derive(Clone, Copy)]
enum Pattern {
    /// Only the edge.
    Plain,
    /// Four boards.
    Boards,
    /// Upright strips of bark.
    Bark,
    /// The rings of a cut trunk.
    Rings,
    /// Large stones, offset by row.
    Setts,
    /// Long bricks, offset by row.
    Bricks,
    /// A lighter panel inside the edge.
    Panel,
    /// Light falling from above.
    Sheen,
    /// A few loose grains.
    Grains,
}

/// The flat blocks: their name (or its start, with a `*`) and their pattern.
const FLAT: [(&str, Pattern); 41] = [
    ("stone", Pattern::Plain),
    ("stone_*", Pattern::Plain),
    ("cobblestone", Pattern::Setts),
    ("cobblestone_mossy", Pattern::Setts),
    ("dirt", Pattern::Plain),
    ("coarse_dirt", Pattern::Grains),
    ("grass_top", Pattern::Plain),
    ("mycelium_top", Pattern::Plain),
    ("sand", Pattern::Plain),
    ("red_sand", Pattern::Plain),
    ("gravel", Pattern::Grains),
    ("obsidian", Pattern::Plain),
    ("clay", Pattern::Plain),
    ("snow", Pattern::Plain),
    ("soul_sand", Pattern::Grains),
    ("netherrack", Pattern::Grains),
    ("end_stone", Pattern::Grains),
    ("ice", Pattern::Plain),
    ("ice_packed", Pattern::Plain),
    ("bedrock", Pattern::Setts),
    ("planks_*", Pattern::Boards),
    ("log_oak_top", Pattern::Rings),
    ("log_spruce_top", Pattern::Rings),
    ("log_birch_top", Pattern::Rings),
    ("log_jungle_top", Pattern::Rings),
    ("log_acacia_top", Pattern::Rings),
    ("log_big_oak_top", Pattern::Rings),
    ("log_*", Pattern::Bark),
    ("brick", Pattern::Bricks),
    ("stonebrick", Pattern::Bricks),
    ("stonebrick_mossy", Pattern::Bricks),
    ("nether_brick", Pattern::Bricks),
    ("wool_colored_*", Pattern::Panel),
    ("hardened_clay", Pattern::Plain),
    ("hardened_clay_stained_*", Pattern::Plain),
    ("quartz_block_*", Pattern::Plain),
    ("iron_block", Pattern::Sheen),
    ("gold_block", Pattern::Sheen),
    ("diamond_block", Pattern::Sheen),
    ("emerald_block", Pattern::Sheen),
    ("redstone_block", Pattern::Sheen),
];

/// The ores and the colour of what is in them.
const ORES: [(&str, [u8; 3]); 9] = [
    ("coal_ore", [36, 35, 40]),
    ("iron_ore", [226, 178, 142]),
    ("gold_ore", [255, 211, 58]),
    ("diamond_ore", [88, 234, 226]),
    ("emerald_ore", [40, 222, 104]),
    ("redstone_ore", [238, 34, 28]),
    ("lit_redstone_ore", [255, 74, 60]),
    ("lapis_ore", [48, 92, 226]),
    ("quartz_ore", [244, 236, 226]),
];
const STONE_GREY: [u8; 3] = [124, 122, 125];
const NETHER_RED: [u8; 3] = [112, 52, 50];

/// Where the lumps of an ore lie: column, row and side.
const LUMPS: [(u32, u32, u32); 4] = [(3, 3, 4), (10, 4, 3), (4, 10, 3), (9, 9, 4)];

/// How many texels a strip sinks into the ground: the flames of a block, the
/// ones that also cover the view of a burning player, and grass, over which an
/// opponent stays in sight.
const LOW: [(&str, u32); 5] = [
    ("fire_layer_0", 5),
    ("fire_layer_1", 9),
    ("tallgrass", 8),
    ("fern", 6),
    ("double_plant_grass_top", 8),
];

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
    let folders =
        ["items/", "blocks/", "gui/", "misc/", "models/armor/"].map(|f| format!("{TEXTURES}{f}"));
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
    if let Some(png) = pearl().encode() {
        files.insert(format!("{TEXTURES}items/ender_pearl.png"), png);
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
    if let Some(item) = name.strip_prefix("items/") {
        let gear = GEAR.iter().any(|part| item.contains(part));
        // The empty slots belong to the block array.
        if !gear || item.starts_with("empty_armor_slot") || item.ends_with("horse_armor") {
            return None;
        }
        let mut picture = Picture::decode(name, bytes)?;
        let ember = item.starts_with("diamond_");
        let metal = if ember {
            Some(EMBER)
        } else if item.starts_with("gold_") || item == "apple_golden" {
            Some(GOLD)
        } else {
            None
        };
        picture.clean(metal, ARMOR.iter().any(|part| item.ends_with(part)));
        return Some(picture);
    }
    if let Some(block) = name.strip_prefix("blocks/") {
        return restyle_block(name, block, bytes);
    }
    let mut picture = Picture::decode(name, bytes)?;
    match name {
        "gui/icons" => picture.ember_bars(),
        "gui/widgets" => {
            picture.dim();
            picture.hover();
            picture.hotbar();
        }
        "misc/enchanted_item_glint" => picture.quiet(0.55),
        "models/armor/diamond_layer_1" | "models/armor/diamond_layer_2" => {
            picture.plate([[34, 30, 34], [22, 19, 22]], [232, 84, 28]);
        }
        "models/armor/iron_layer_1" | "models/armor/iron_layer_2" => {
            picture.plate([[222, 224, 230], [190, 193, 202]], [142, 146, 158]);
        }
        "models/armor/gold_layer_1" | "models/armor/gold_layer_2" => {
            picture.plate([[255, 224, 74], [240, 196, 44]], [186, 124, 16]);
        }
        _ => {
            let screen = name.strip_prefix("gui/container/")?;
            if screen.contains("stats_icons") {
                return None;
            }
            picture.glass_screen();
        }
    }
    Some(picture)
}

fn restyle_block(name: &str, block: &str, bytes: &[u8]) -> Option<Picture> {
    let mut picture = Picture::decode(name, bytes)?;
    if let Some((_, sink)) = LOW.iter().find(|(low, _)| *low == block) {
        picture.sink(*sink);
        return Some(picture);
    }
    if block == "glass" || block.starts_with("glass_") && !block.starts_with("glass_pane") {
        picture.clear_glass(block != "glass");
        return Some(picture);
    }
    if block.starts_with("water_") {
        picture.calm(0.6);
        return Some(picture);
    }
    if (picture.width, picture.height) != (16, 16) {
        return None;
    }
    if let Some((_, lump)) = ORES.iter().find(|(ore, _)| *ore == block) {
        let nether = block == "quartz_ore";
        picture.flat(if nether { NETHER_RED } else { STONE_GREY }, Pattern::Plain);
        picture.lumps(*lump);
        return Some(picture);
    }
    match block {
        "grass_side" => {
            picture = Picture::new(16, 16);
            picture.pixels.fill([255; 4]);
            picture.flat([133, 95, 66], Pattern::Plain);
            picture.fill((0, 0, 16, 5), [116, 172, 74, 255]);
        }
        "grass_side_overlay" => {
            picture = Picture::new(16, 16);
            picture.fill((0, 0, 16, 5), [150, 150, 150, 255]);
            picture.fill((0, 0, 16, 1), [116, 116, 116, 255]);
            picture.fill((0, 4, 16, 1), [104, 104, 104, 255]);
        }
        _ => {
            let (_, pattern) = FLAT.iter().find(|(flat, _)| {
                flat.strip_suffix('*')
                    .map_or(*flat == block, |start| block.starts_with(start))
            })?;
            // Slabs share the name of stone, not its look.
            if block.starts_with("stone_slab") {
                return None;
            }
            let mean = picture.mean();
            picture.flat(mean, *pattern);
        }
    }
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

    /// The mean colour of everything visible.
    fn mean(&mut self) -> [u8; 3] {
        let mut sum = [0_u32; 3];
        let mut count = 0_u32;
        self.each(|_, _, texel| {
            for (total, channel) in sum.iter_mut().zip(texel.iter()) {
                *total += u32::from(*channel);
            }
            count += 1;
        });
        sum.map(|total| (total / count.max(1)) as u8)
    }

    /// Whether a texel next to `(x, y)` is empty or outside the picture.
    fn at_edge(&self, x: u32, y: u32) -> bool {
        let clear = |x: Option<u32>, y: Option<u32>| match (x, y) {
            (Some(x), Some(y)) if x < self.width && y < self.height => {
                self.pixels[(y * self.width + x) as usize][3] == 0
            }
            _ => true,
        };
        clear(x.checked_sub(1), Some(y))
            || clear(Some(x + 1), Some(y))
            || clear(Some(x), y.checked_sub(1))
            || clear(Some(x), Some(y + 1))
    }

    /// Gear in few tones behind a dark outline. The teal of diamonds and the
    /// yellow of gold take the colours of `metal`, and such `armor` is lit from
    /// the top left.
    fn clean(&mut self, metal: Option<Ramp>, armor: bool) {
        let old = self.clone();
        let side = self.width.max(1) as f32;
        self.each(|x, y, texel| {
            let color = [texel[0], texel[1], texel[2]];
            let (hue, saturation, _) = hsv(color);
            // Four steps between dark and light.
            let light = (luma(color) * 5.0).round() / 5.0;
            // The brown of a handle lies below.
            let head = hue > 0.125 && saturation > 0.2;
            let metal = metal.filter(|_| armor || head);
            let new = if let Some(ramp) = metal {
                let slope = if armor {
                    0.16 - 0.3 * (x + y) as f32 / (2.0 * side)
                } else {
                    0.04
                };
                tone(ramp, 0.3 + light * 0.6 + slope)
            } else {
                let step = light / luma(color).max(0.04);
                color.map(|channel| (f32::from(channel) * step).round().min(255.0) as u8)
            };
            let new = if old.at_edge(x, y) {
                mix(new, [12, 9, 12], if metal.is_some() { 0.72 } else { 0.6 })
            } else {
                new
            };
            texel[..3].copy_from_slice(&new);
        });
    }

    /// One colour with an edge, and `pattern` in tones of it. The opacity of
    /// the picture stays.
    fn flat(&mut self, color: [u8; 3], pattern: Pattern) {
        let shade = |by: f32| {
            if by < 0.0 {
                mix(color, [0; 3], -by)
            } else {
                mix(color, [255; 3], by)
            }
        };
        self.each(|x, y, texel| {
            let rim = x == 0 || y == 0 || x == 15 || y == 15;
            let light = match pattern {
                Pattern::Plain if rim => -0.1,
                Pattern::Plain => 0.02,
                Pattern::Boards if y % 4 == 3 => -0.28,
                Pattern::Boards if y % 8 < 4 => 0.07,
                Pattern::Boards => -0.04,
                Pattern::Bark if x % 4 == 3 => -0.26,
                Pattern::Bark if x % 8 < 4 => 0.06,
                Pattern::Bark => -0.05,
                Pattern::Rings => {
                    let ring = x.min(y).min(15 - x).min(15 - y);
                    [-0.34, 0.1, 0.1, -0.12, 0.1, 0.1, -0.12, 0.02][ring as usize]
                }
                Pattern::Setts => {
                    let shift = if y < 8 { x } else { (x + 4) % 16 };
                    if y % 8 == 7 || shift % 8 == 7 {
                        -0.3
                    } else if y % 8 == 0 || shift % 8 == 0 {
                        0.13
                    } else {
                        0.03
                    }
                }
                Pattern::Bricks => {
                    let shift = if y < 8 { x } else { (x + 8) % 16 };
                    if y % 8 == 7 || shift == 15 {
                        -0.26
                    } else if y % 8 == 0 || shift == 0 {
                        0.1
                    } else {
                        0.02
                    }
                }
                Pattern::Panel if rim => -0.14,
                Pattern::Panel if x.min(y).min(15 - x).min(15 - y) == 1 => 0.02,
                Pattern::Panel => 0.07,
                Pattern::Sheen if rim => -0.24,
                Pattern::Sheen => 0.36 - (y / 3) as f32 * 0.1,
                Pattern::Grains if rim => -0.17,
                Pattern::Grains if (x * 5 + y * 3) % 11 == 0 => -0.13,
                Pattern::Grains if (x * 3 + y * 7) % 13 == 0 => 0.1,
                Pattern::Grains => 0.0,
            };
            texel[..3].copy_from_slice(&shade(light));
        });
    }

    /// The lumps of an ore: lit from the top left, on a dark foot.
    fn lumps(&mut self, color: [u8; 3]) {
        let solid = |[r, g, b]: [u8; 3]| [r, g, b, 255];
        for (x, y, side) in LUMPS {
            self.fill((x, y, side, side), solid(mix(color, [0; 3], 0.38)));
            self.fill((x, y, side - 1, side - 1), solid(color));
            self.fill((x, y, 2, 1), solid(mix(color, [255; 3], 0.6)));
        }
    }

    /// Worn armor: `tones` from the top to the bottom of each plate, and `edge`
    /// around it. A plate is a face of the model, cut as the game cuts it.
    fn plate(&mut self, tones: [[u8; 3]; 2], edge: [u8; 3]) {
        // A pack of another size keeps its armor.
        if (self.width, self.height) != (64, 32) {
            return;
        }
        // The head, a leg, the body and an arm: place, width, height, depth.
        const BOXES: [(u32, u32, u32, u32, u32); 4] = [
            (0, 0, 8, 8, 8),
            (0, 16, 4, 12, 4),
            (16, 16, 8, 12, 4),
            (40, 16, 4, 12, 4),
        ];
        let old = self.clone();
        for (u, v, w, h, d) in BOXES {
            let faces = [
                (u + d, v, w, d),
                (u + d + w, v, w, d),
                (u, v + d, d, h),
                (u + d, v + d, w, h),
                (u + d + w, v + d, d, h),
                (u + d * 2 + w, v + d, w, h),
            ];
            for (left, top, width, height) in faces {
                let filled = |x: i64, y: i64| {
                    (0..i64::from(width)).contains(&x)
                        && (0..i64::from(height)).contains(&y)
                        && old.get(i64::from(left) + x, i64::from(top) + y)[3] > 0
                };
                for y in 0..i64::from(height) {
                    for x in 0..i64::from(width) {
                        if !filled(x, y) {
                            continue;
                        }
                        // The sides of a face meet the next one: only the ends
                        // of the plate are drawn as its edge.
                        let end = !filled(x, y - 1) || !filled(x, y + 1);
                        let hole = x > 0 && !filled(x - 1, y)
                            || x + 1 < i64::from(width) && !filled(x + 1, y);
                        let color = if end || hole {
                            edge
                        } else {
                            mix(tones[0], tones[1], y as f32 / height as f32)
                        };
                        let at = (i64::from(top) + y) * 64 + i64::from(left) + x;
                        self.pixels[at as usize][..3].copy_from_slice(&color);
                    }
                }
            }
        }
    }

    /// Less of a light that is added to what is under it.
    fn quiet(&mut self, amount: f32) {
        self.each(|_, _, texel| {
            let color = mix([0; 3], [texel[0], texel[1], texel[2]], amount);
            texel[..3].copy_from_slice(&color);
        });
    }

    /// Moves every texel towards the mean colour.
    fn calm(&mut self, amount: f32) {
        let mean = self.mean();
        self.each(|_, _, texel| {
            let color = mix([texel[0], texel[1], texel[2]], mean, amount);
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

    /// A container one can see the fight through: the grey panel becomes dark
    /// glass, the slots a little darker, and the outline light.
    fn glass_screen(&mut self) {
        let old = self.clone();
        self.each(|x, y, texel| {
            let color = [texel[0], texel[1], texel[2]];
            let spread = color.iter().max().zip(color.iter().min());
            if texel[3] < 255 || spread.is_none_or(|(high, low)| high - low > 13) {
                return;
            }
            *texel = match color[0] {
                _ if old.at_edge(x, y) => [255, 206, 170, 235],
                // The fill, and the light bevel of the panel and the slots.
                180..=255 => [17, 13, 15, 178],
                // The inside of a slot.
                130..=150 => [0, 0, 0, 196],
                // Its dark bevel, and the one of the panel.
                40..=100 => [92, 74, 70, 190],
                _ => [17, 13, 15, 178],
            };
        });
    }

    /// The greys of the buttons in basalt.
    fn dim(&mut self) {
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
                64..69 | 74..79 => tone(BASALT, light * 0.5),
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

    /// The hotbar as an outline around a hint of shade, and the selected slot
    /// as an ember frame (`widgets.png`).
    fn hotbar(&mut self) {
        if self.width != 256 {
            return;
        }
        self.fill((0, 0, 182, 22), [255, 206, 170, 235]);
        self.fill((1, 1, 180, 20), [10, 8, 9, 96]);
        for corner in [(0, 0), (181, 0), (0, 21), (181, 21)] {
            self.fill((corner.0, corner.1, 1, 1), [0; 4]);
        }
        self.fill((0, 22, 24, 24), [28, 7, 8, 255]);
        self.fill((1, 23, 22, 22), [255, 115, 41, 255]);
        self.fill((1, 23, 22, 1), [255, 183, 104, 255]);
        self.fill((1, 23, 1, 22), [255, 183, 104, 255]);
        self.fill((3, 25, 18, 18), [0; 4]);
    }
}

/// A sword with a blade of `ramp`: [`SWORD_ART`] in colour. The guard and the
/// grip are the same on all of them, so a hand is told apart by its blade.
fn sword(ramp: Ramp) -> Picture {
    let mut picture = Picture::new(SWORD, SWORD);
    let letters = SWORD_ART.iter().flat_map(|row| row.bytes());
    for (texel, letter) in picture.pixels.iter_mut().zip(letters) {
        let [r, g, b] = match letter {
            b'K' => tone(ramp, 0.12),
            b's' => tone(ramp, 0.56),
            b'b' => tone(ramp, 0.66),
            b'h' => tone(ramp, 0.74),
            b'w' => tone(ramp, 1.0),
            b'G' => [48, 13, 10],
            b'g' => [150, 42, 26],
            b'R' => [44, 36, 62],
            b'r' => [62, 56, 78],
            b'E' => [58, 13, 12],
            b'e' => [255, 115, 41],
            b'l' => [104, 94, 124],
            b'q' => [28, 22, 40],
            _ => continue,
        };
        *texel = [r, g, b, 255];
    }
    picture
}

/// The pearl: a ring of embers around the dark.
fn pearl() -> Picture {
    let mut picture = Picture::new(16, 16);
    for (index, texel) in picture.pixels.iter_mut().enumerate() {
        let (x, y) = (index as f32 % 16.0 - 7.5, (index / 16) as f32 - 7.5);
        let away = (x * x + y * y).sqrt();
        // Lit from the top left.
        let light = -(x + y) / 22.0;
        let [r, g, b] = if away > 7.3 {
            continue;
        } else if away > 6.2 {
            tone(EMBER, 0.14)
        } else if away > 4.4 {
            tone(EMBER, 0.62 + light * 0.9)
        } else {
            tone(EMBER, 0.02 + away * 0.055)
        };
        *texel = [r, g, b, 255];
    }
    picture
}

/// The `pack.png`: the ember sword on dusk, each texel a block of four by
/// four so the list shows it sharp at its icon size.
fn icon() -> Picture {
    const TEXEL: u32 = 4;
    let sword = sword(EMBER);
    let mut picture = Picture::new(SWORD * TEXEL, SWORD * TEXEL);
    for (index, texel) in picture.pixels.iter_mut().enumerate() {
        let index = index as u32;
        let (x, y) = (
            index % (SWORD * TEXEL) / TEXEL,
            index / (SWORD * TEXEL) / TEXEL,
        );
        let [r, g, b] = mix([44, 34, 58], [150, 62, 44], y as f32 / SWORD as f32);
        let over = sword.pixels[(y * SWORD + x) as usize];
        *texel = if over[3] > 0 { over } else { [r, g, b, 255] };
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
        assert_eq!(pack.file_count(), SWORDS.len() + 1, "and the pearl");
        assert!(SWORD_ART.iter().all(|row| row.len() == 16));
        for (metal, _) in SWORDS {
            let sword = picture(&pack, &format!("items/{metal}_sword")).unwrap();
            assert_eq!(sword.width, 16);
            // Shorter than the one of the game: the top row stays free.
            assert!((0..16).all(|x| sword.get(x, 0)[3] == 0));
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
    fn pictures_keep_their_size_and_blocks_are_flat() {
        let teal = [51, 235, 203, 255];
        let pack = from_entries(&[
            entry("blocks/wool_colored_red", (16, 16), [150, 40, 40, 255]),
            entry("blocks/sand", (16, 16), [220, 210, 160, 255]),
            entry("blocks/diamond_ore", (16, 16), [120, 120, 120, 255]),
            entry("items/diamond_helmet", (16, 16), teal),
            entry("items/diamond", (16, 16), teal),
            entry("items/clock", (16, 1024), teal),
        ]);
        let wool = picture(&pack, "blocks/wool_colored_red").unwrap();
        assert_eq!(wool.width, 16);
        assert!(wool.get(0, 0)[0] < wool.get(8, 8)[0], "an edge");
        let sand = picture(&pack, "blocks/sand").unwrap();
        assert_eq!(sand.get(4, 4), sand.get(10, 9), "one colour inside");
        let ore = picture(&pack, "blocks/diamond_ore").unwrap();
        assert_eq!(ore.get(4, 4), [88, 234, 226, 255]);
        let helmet = picture(&pack, "items/diamond_helmet").unwrap();
        assert_eq!(helmet.width, 16);
        let [r, g, b, _] = helmet.get(8, 8);
        assert!(r > g && g > b, "the helmet is ember: {r} {g} {b}");
        // The gem stays a diamond: it is told apart from the gear.
        assert!(picture(&pack, "items/diamond").is_none());
        assert!(picture(&pack, "items/clock").is_none());
    }

    #[test]
    fn worn_diamond_is_dark_with_an_ember_edge_and_keeps_its_cut() {
        let mut layer = Picture::new(64, 32);
        layer.fill((16, 20, 24, 10), [51, 235, 203, 255]);
        let name = "models/armor/diamond_layer_1";
        let pack = from_entries(&[(format!("{TEXTURES}{name}.png"), layer.encode().unwrap())]);
        let worn = picture(&pack, name).unwrap();
        assert_eq!(worn.get(24, 20), [232, 84, 28, 255]);
        assert!(worn.get(24, 25)[0] < 40);
        assert_eq!(worn.get(24, 31)[3], 0);
    }

    #[test]
    fn a_container_is_see_through() {
        let pack = from_entries(&[entry(
            "gui/container/generic_54",
            (256, 256),
            [198, 198, 198, 255],
        )]);
        let screen = picture(&pack, "gui/container/generic_54").unwrap();
        assert_eq!(screen.get(90, 90)[3], 178);
        assert_eq!(screen.get(0, 90)[3], 235, "the outline");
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
