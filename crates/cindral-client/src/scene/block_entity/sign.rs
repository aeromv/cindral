// SPDX-License-Identifier: MIT OR Apache-2.0

//! Signs (MCP `TileEntitySignRenderer`).
//!
//! The plate and its post are the `SignModel`. The four lines are drawn on a
//! plane in front of the board with the font of the UI: one quad per glyph,
//! laid out in font pixels (x right, y down) as `drawString` does and mapped
//! to the block by [`sign_text_transform`].
//!
//! The reference draws each line as the formatted text of the first line of
//! the component wrapped to 90 pixels (`GuiUtilRenderComponents.func_178908_a`
//! with the colours forced on), centred on the plane's origin, in black unless
//! the component says otherwise; [`sign_text`](super::sign_text) lays the
//! styles out. The reference has no distance of its own for the text: it is
//! drawn with the tile entity, so the cut of `mod.rs` applies to both.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use cindral_game::server::block_entities::Pos;
use cindral_mesh::{BlockEntityKind, BlockEntityRef};
use cindral_model::entity::{
    sign_text_transform, standing_sign_degrees, wall_sign_degrees, ModelVertex, SignModel,
    TextureSlot,
};
use cindral_render::EntityVertex;
use cindral_ui::FontAtlas;
use glam::{Mat4, Vec3};

use super::sign_text::{self, TextQuad};
use super::{light_word, push_at_block, BlockEntityScene};
use crate::hud::chat;

/// The widest a line is drawn, in font pixels (the `90` of the reference).
pub(crate) const MAX_LINE_WIDTH: f32 = 90.0;
/// Pixels between the tops of two lines (`j * 10`).
const LINE_SPACING: f32 = 10.0;
/// Lines of a sign.
const LINES: usize = 4;
/// The light-word bits that colour a vertex with the chat colour of bits
/// 14..=17: the dye and orb bits together (`entity.wgsl`, `CHAT_COLORS`).
const CHAT_COLOR_BITS: u32 = (1 << 13) | (1 << 18);
/// Shift of the chat colour index in the light word.
const CHAT_COLOR_SHIFT: u32 = 14;
/// Client ticks per second, the rate the obfuscated glyphs change at.
const TICKS_PER_SECOND: f32 = 20.0;
/// Frames a cached sign survives unseen before [`SignCache`] forgets it.
const UNSEEN_FRAMES: u64 = 1_200;
/// Frames between two sweeps of the unseen signs.
const SWEEP_EVERY: u64 = 256;

/// What signs drew in earlier frames: their boards by shape, and their text
/// laid out by position.
///
/// Laying a line out parses its chat JSON, wraps it and measures every
/// glyph; a lobby full of signs repeated that every frame for text that only
/// changes when the server sends new lines. The text of a sign is laid out
/// again when its lines or the font change, and every tick while it shows
/// obfuscated glyphs.
#[derive(Default)]
pub(crate) struct SignCache {
    inner: RefCell<SignCacheInner>,
}

#[derive(Default)]
struct SignCacheInner {
    /// The font the text was laid out with: kept alive, so a new atlas can
    /// never take its address.
    font: Option<Arc<FontAtlas>>,
    texts: HashMap<Pos, CachedText>,
    /// The board vertices by `(standing, metadata)`.
    boards: HashMap<(bool, u8), Vec<ModelVertex>>,
    frame: u64,
}

struct CachedText {
    lines: [String; LINES],
    quads: Vec<TextQuad>,
    /// The tick the quads were laid out for, when obfuscated text makes
    /// them change every tick.
    tick: Option<u32>,
    last_seen: u64,
}

impl SignCache {
    /// Starts a frame whose signs use `font`; another font than the last one
    /// drops the text laid out with it. Signs unseen for a while are
    /// forgotten.
    pub(crate) fn begin_frame(&self, font: Option<&Arc<FontAtlas>>) {
        let mut inner = self.inner.borrow_mut();
        let same = match (&inner.font, font) {
            (Some(old), Some(new)) => Arc::ptr_eq(old, new),
            (None, None) => true,
            _ => false,
        };
        if !same {
            inner.texts.clear();
            inner.font = font.cloned();
        }
        inner.frame += 1;
        let frame = inner.frame;
        if frame.is_multiple_of(SWEEP_EVERY) {
            inner
                .texts
                .retain(|_, text| frame.saturating_sub(text.last_seen) < UNSEEN_FRAMES);
        }
    }

    /// Hands the board of a sign of this shape to `draw`, made once.
    fn board(&self, standing: bool, metadata: u8, degrees: f32, draw: impl FnOnce(&[ModelVertex])) {
        let mut inner = self.inner.borrow_mut();
        let board = inner
            .boards
            .entry((standing, metadata))
            .or_insert_with(|| SignModel::emit(standing, degrees));
        draw(board);
    }

    /// Hands the text quads of the sign at `pos` to `draw`, laid out by
    /// `layout` only when they are not known for these lines (and tick).
    fn text(
        &self,
        pos: Pos,
        lines: &[String; LINES],
        tick: u32,
        layout: impl FnOnce() -> (Vec<TextQuad>, bool),
        draw: impl FnOnce(&[TextQuad]),
    ) {
        let mut inner = self.inner.borrow_mut();
        let frame = inner.frame;
        let fresh = |text: &CachedText| {
            text.lines == *lines && text.tick.is_none_or(|laid_out| laid_out == tick)
        };
        let cached = inner.texts.get_mut(&pos).filter(|text| fresh(text));
        let text = match cached {
            Some(text) => text,
            None => {
                let (quads, animated) = layout();
                let text = CachedText {
                    lines: lines.clone(),
                    quads,
                    tick: animated.then_some(tick),
                    last_seen: frame,
                };
                inner.texts.insert(pos, text);
                inner.texts.get_mut(&pos).expect("just inserted")
            }
        };
        text.last_seen = frame;
        draw(&text.quads);
    }
}

/// Draws the sign at `entry`, with its text when the lines are known.
pub(super) fn add_sign(
    batches: &mut HashMap<TextureSlot, Vec<EntityVertex>>,
    entry: &BlockEntityRef,
    scene: &BlockEntityScene<'_>,
) {
    let standing = BlockEntityKind::of(entry.state) == Some(BlockEntityKind::StandingSign);
    let metadata = entry.state.metadata();
    let degrees = rotation_degrees(standing, metadata);
    let boards = batches.entry(TextureSlot::Sign).or_default();
    match scene.sign_cache {
        Some(cache) => cache.board(standing, metadata, degrees, |board| {
            push_at_block(boards, board.iter().copied(), entry);
        }),
        None => push_at_block(boards, SignModel::emit(standing, degrees), entry),
    }
    let [x, y, z] = scene.world_position(entry);
    let pos: Pos = (x, y, z);
    let (Some(font), Some(lines)) = (scene.font, scene.signs.get(&pos)) else {
        return;
    };
    let tick = (scene.seconds * TICKS_PER_SECOND) as u32;
    let mut draw = |quads: &[TextQuad]| {
        if !quads.is_empty() {
            let out = batches.entry(TextureSlot::SignText).or_default();
            push_text(out, quads, standing, degrees, entry);
        }
    };
    match scene.sign_cache {
        Some(cache) => cache.text(pos, lines, tick, || line_quads(font, lines, tick), draw),
        None => draw(&line_quads(font, lines, tick).0),
    }
}

/// The turn of the sign from its block metadata.
fn rotation_degrees(standing: bool, metadata: u8) -> f32 {
    if standing {
        standing_sign_degrees(metadata)
    } else {
        wall_sign_degrees(metadata)
    }
}

/// The quads of the four lines, in font pixels around the plane's origin,
/// and whether they change with the tick (obfuscated text).
fn line_quads(font: &FontAtlas, lines: &[String; LINES], tick: u32) -> (Vec<TextQuad>, bool) {
    let mut out = Vec::new();
    let mut animated = false;
    for (index, line) in lines.iter().enumerate() {
        let row = sign_text::first_row(font, &chat::parse_runs(line), MAX_LINE_WIDTH);
        animated |= row.iter().any(|run| run.style.obfuscated);
        // `-getStringWidth(s) / 2`, an integer division.
        let left = -(sign_text::width(font, &row) as i32 / 2) as f32;
        let top = index as f32 * LINE_SPACING - (LINES * 5) as f32;
        sign_text::layout(font, &row, (left, top), tick, &mut out);
    }
    (out, animated)
}

/// Maps the quads onto the sign at `entry` and appends their two triangles
/// each, lit like the sign and coloured by their chat colour.
fn push_text(
    out: &mut Vec<EntityVertex>,
    quads: &[TextQuad],
    standing: bool,
    degrees: f32,
    entry: &BlockEntityRef,
) {
    let [x, y, z] = entry.position;
    let plane = Mat4::from_translation(Vec3::new(x as f32, y as f32, z as f32))
        * sign_text_transform(standing, degrees);
    let normal = plane
        .transform_vector3(Vec3::Z)
        .normalize_or_zero()
        .to_array();
    let light = light_word(entry) | CHAT_COLOR_BITS;
    for quad in quads {
        let light = light | (u32::from(quad.color & 15) << CHAT_COLOR_SHIFT);
        let [u0, v0, u1, v1] = quad.uv;
        let uvs = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
        let corner = |index: usize| EntityVertex {
            position: plane
                .transform_point3(Vec3::new(
                    quad.corners[index][0],
                    quad.corners[index][1],
                    0.0,
                ))
                .to_array(),
            normal,
            uv: uvs[index],
            light,
        };
        out.extend([0, 1, 2, 0, 2, 3].map(corner));
    }
}

#[cfg(test)]
mod tests {
    use cindral_game::server::block_entities::SignTable;
    use cindral_world::{BlockState, LightLevel};

    use super::*;

    const STANDING_SIGN: u16 = 63;
    const WALL_SIGN: u16 = 68;

    fn entry(id: u16, metadata: u8) -> BlockEntityRef {
        BlockEntityRef {
            position: [4, 70, 9],
            state: BlockState::new(id, metadata),
            same_neighbour: cindral_mesh::SameNeighbours::default(),
            light: LightLevel { block: 0, sky: 15 },
        }
    }

    fn lines(texts: [&str; 4]) -> SignTable {
        SignTable::from([((4, 70, 9), texts.map(|text| format!("\"{text}\"")))])
    }

    fn draw(
        entry: &BlockEntityRef,
        signs: &SignTable,
        font: Option<&FontAtlas>,
    ) -> HashMap<TextureSlot, Vec<EntityVertex>> {
        draw_at(entry, signs, font, (0.0, None))
    }

    fn draw_at(
        entry: &BlockEntityRef,
        signs: &SignTable,
        font: Option<&FontAtlas>,
        (seconds, sign_cache): (f32, Option<&SignCache>),
    ) -> HashMap<TextureSlot, Vec<EntityVertex>> {
        let lids = cindral_game::server::chest_lids::ChestLids::default();
        let scene = BlockEntityScene {
            data: &cindral_game::server::block_entities::EntityTable::new(),
            seconds,
            skins: &crate::scene::entity::NoSkins,
            lids: &lids,
            signs,
            font,
            partial_tick: 0.0,
            camera: Vec3::ZERO,
            origin: [0; 3],
            cull: None,
            sign_cache,
        };
        let mut batches = HashMap::new();
        add_sign(&mut batches, entry, &scene);
        batches
    }

    /// The batches in a comparable form (the vertices have no `==`).
    fn listed(batches: &HashMap<TextureSlot, Vec<EntityVertex>>) -> Vec<String> {
        let mut listed: Vec<String> = batches
            .iter()
            .map(|(slot, vertices)| format!("{slot:?} {vertices:?}"))
            .collect();
        listed.sort();
        listed
    }

    #[test]
    fn the_cache_draws_what_a_fresh_layout_draws() {
        let font = Arc::new(FontAtlas::fallback());
        let cache = SignCache::default();
        let signs = lines(["Hi a", "§cRed", "", "last"]);
        for (id, metadata) in [(STANDING_SIGN, 5), (WALL_SIGN, 3)] {
            let fresh = draw(&entry(id, metadata), &signs, Some(&font));
            for _ in 0..3 {
                cache.begin_frame(Some(&font));
                let cached = draw_at(
                    &entry(id, metadata),
                    &signs,
                    Some(&font),
                    (0.0, Some(&cache)),
                );
                assert_eq!(listed(&cached), listed(&fresh));
            }
        }
    }

    #[test]
    fn the_cache_lays_text_out_again_only_when_it_changes() {
        let cache = SignCache::default();
        let font = Arc::new(FontAtlas::fallback());
        let layouts = std::cell::Cell::new(0);
        let text = |lines: &[String; LINES], tick: u32, animated: bool| {
            cache.text(
                (1, 2, 3),
                lines,
                tick,
                || {
                    layouts.set(layouts.get() + 1);
                    (Vec::new(), animated)
                },
                |_| {},
            );
        };
        let plain: [String; LINES] = ["\"a\"".into(), "".into(), "".into(), "".into()];
        cache.begin_frame(Some(&font));
        text(&plain, 0, false);
        text(&plain, 1, false);
        assert_eq!(layouts.get(), 1, "same lines, no obfuscated text");
        let mut other = plain.clone();
        other[1] = "\"b\"".into();
        text(&other, 1, false);
        assert_eq!(layouts.get(), 2, "new lines");
        text(&other, 2, true);
        assert_eq!(layouts.get(), 2, "the cached text was not obfuscated");
        let mut magic = plain.clone();
        magic[0] = "\"§kx\"".into();
        text(&magic, 3, true);
        text(&magic, 3, true);
        assert_eq!(layouts.get(), 3, "obfuscated text, same tick");
        text(&magic, 4, true);
        assert_eq!(layouts.get(), 4, "obfuscated text, next tick");
        cache.begin_frame(Some(&Arc::new(FontAtlas::fallback())));
        text(&magic, 4, true);
        assert_eq!(layouts.get(), 5, "another font");
    }

    #[test]
    fn obfuscated_text_is_marked_as_changing_with_the_tick() {
        let font = FontAtlas::fallback();
        let none = String::from("\"\"");
        let plain = [
            String::from("\"a\""),
            none.clone(),
            none.clone(),
            none.clone(),
        ];
        assert!(!line_quads(&font, &plain, 0).1);
        let magic = [
            String::from("{\"text\":\"a\",\"obfuscated\":true}"),
            none.clone(),
            none.clone(),
            none,
        ];
        assert!(line_quads(&font, &magic, 0).1);
    }

    #[test]
    fn a_standing_sign_has_a_plate_and_a_post_and_a_wall_sign_only_a_plate() {
        let none = SignTable::new();
        assert_eq!(
            draw(&entry(STANDING_SIGN, 0), &none, None)[&TextureSlot::Sign].len(),
            72
        );
        assert_eq!(
            draw(&entry(WALL_SIGN, 3), &none, None)[&TextureSlot::Sign].len(),
            36
        );
    }

    #[test]
    fn a_line_makes_one_quad_per_visible_glyph_and_an_empty_sign_none() {
        let font = FontAtlas::fallback();
        let hello = lines(["Hi a", "", "", ""]);
        let batches = draw(&entry(STANDING_SIGN, 0), &hello, Some(&font));
        // "Hi a": three glyphs, the space is not drawn.
        assert_eq!(batches[&TextureSlot::SignText].len(), 3 * 6);
        let empty = lines(["", "", "", ""]);
        let batches = draw(&entry(STANDING_SIGN, 0), &empty, Some(&font));
        assert!(!batches.contains_key(&TextureSlot::SignText));
    }

    #[test]
    fn no_text_is_drawn_without_a_font_or_without_lines() {
        let font = FontAtlas::fallback();
        let hello = lines(["Hi", "", "", ""]);
        assert!(!draw(&entry(WALL_SIGN, 2), &hello, None).contains_key(&TextureSlot::SignText));
        let unknown = SignTable::new();
        assert!(
            !draw(&entry(WALL_SIGN, 2), &unknown, Some(&font)).contains_key(&TextureSlot::SignText)
        );
    }

    #[test]
    fn a_long_line_is_cut_to_ninety_pixels() {
        let font = FontAtlas::fallback();
        let long = "a".repeat(100);
        let (quads, _) = line_quads(
            &font,
            &[format!("\"{long}\""), "".into(), "".into(), "".into()],
            0,
        );
        let right = quads
            .iter()
            .flat_map(|quad| quad.corners)
            .map(|[x, _]| x)
            .fold(f32::MIN, f32::max);
        assert!(right <= MAX_LINE_WIDTH / 2.0 + 1.0, "{right}");
    }

    #[test]
    fn coloured_text_carries_its_chat_colour_in_the_light_word() {
        let font = FontAtlas::fallback();
        let red = SignTable::from([(
            (4, 70, 9),
            [
                r#"{"text":"Hi","color":"red"}"#.to_owned(),
                r#""\u00a79a""#.to_owned(),
                String::new(),
                String::new(),
            ],
        )]);
        let batches = draw(&entry(STANDING_SIGN, 0), &red, Some(&font));
        let colours: Vec<u32> = batches[&TextureSlot::SignText]
            .iter()
            .map(|vertex| {
                assert_eq!(vertex.light & CHAT_COLOR_BITS, CHAT_COLOR_BITS);
                (vertex.light >> CHAT_COLOR_SHIFT) & 15
            })
            .collect();
        // "Hi" in red (12), then "a" in blue (9).
        assert_eq!(colours, [[12; 6], [12; 6], [9; 6]].concat());
    }

    #[test]
    fn the_text_lies_in_front_of_the_board_within_the_block() {
        let font = FontAtlas::fallback();
        let long = "W".repeat(40);
        let wide = lines([long.as_str(); 4]);
        let batches = draw(&entry(STANDING_SIGN, 0), &wide, Some(&font));
        for vertex in &batches[&TextureSlot::SignText] {
            let [x, _, z] = vertex.position;
            assert!((4.0..=5.0).contains(&x), "{x}");
            // In front of the board (z 9.5 + 0.047), not behind it.
            assert!(z > 9.5, "{z}");
        }
    }

    #[test]
    fn the_rotation_follows_the_kind() {
        assert_eq!(rotation_degrees(true, 4), 90.0);
        assert_eq!(rotation_degrees(false, 4), 90.0);
        assert_eq!(rotation_degrees(true, 2), 45.0);
        assert_eq!(rotation_degrees(false, 2), 180.0);
    }
}
