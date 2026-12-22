// SPDX-License-Identifier: MIT OR Apache-2.0

//! The picture of a mod: a small window on a blocky landscape, with the mod's
//! own widget over it (drawn by the code of the HUD, in the font of the game)
//! or the Minecraft item that stands for it. The sun sets behind the hills of a
//! mod that is on; the window of one that is off is grey.

use crate::context::Ui;
use crate::draw::Color;
use crate::geom::Rect;
use crate::mod_widget::{draw_mod_widgets, ModLine, ModWidgetView};
use crate::modern::theme::{self, mix, with_opacity};
use crate::modern::{draw_icon, Align};

use super::card::mod_icon;
use super::style::Paint;
use super::view::ModCardView;

/// The share of the window a widget or an item may take.
const ROOM: (f32, f32) = (0.88, 0.80);
/// The largest and the smallest unit of a widget, relative to the unit of the
/// menu. What does not fit at the smallest is left out: a readable part of a
/// widget says more than all of it in unreadable print.
const MAX_ZOOM: f32 = 1.5;
const MIN_ZOOM: f32 = 0.8;
/// What separates the fields of a one-line widget; a line too wide is broken there.
const FIELD_BREAK: &str = "  |  ";

/// The sky from the top of the window to the horizon, then the far and the near
/// hills: at dusk, and in the grey of a mod that is off.
const DUSK: [Color; 4] = [
    [0.235, 0.215, 0.345, 1.0],
    [0.930, 0.500, 0.265, 1.0],
    [0.400, 0.215, 0.215, 1.0],
    [0.215, 0.125, 0.135, 1.0],
];
const GREY: [Color; 4] = [
    [0.128, 0.120, 0.122, 1.0],
    [0.228, 0.212, 0.206, 1.0],
    [0.165, 0.152, 0.149, 1.0],
    [0.118, 0.108, 0.106, 1.0],
];
/// How much of what stands before the landscape is hidden while the mod is off.
const FADED: f32 = 0.22;
/// The side of a block of the hills, in GUI units.
const BLOCK: f32 = 4.0;
/// The share of its place a sprite takes, about that of an item.
const SPRITE_ROOM: f32 = 0.88;
/// The dark line inside the top and the left edge, as in an inventory slot.
const EDGE_DARK: Color = [0.0, 0.0, 0.0, 0.40];

/// Draws the picture of `card` in `rect`; `on` is how lit it is, `0.0` to `1.0`.
pub(super) fn picture(ui: &mut Ui, paint: Paint<'_>, rect: Rect, card: &ModCardView, on: f32) {
    let colors: [Color; 4] = std::array::from_fn(|i| mix(GREY[i], DUSK[i], on));
    landscape(ui, rect, &card.id, colors, paint.scale);
    ui.push_clip(rect);
    if let Some(widget) = card.picture.widget.as_ref() {
        let shown = fitted(paint, widget, rect);
        draw_mod_widgets(ui.draw(), &[shown], paint.scale, paint.game);
    } else {
        // A whole number of pixels per texel keeps the item crisp.
        let room = (rect.height * ROOM.1).min(rect.width * ROOM.0);
        let side = if room >= 16.0 {
            (room / 16.0).floor() * 16.0
        } else {
            room
        };
        symbol(ui, paint, centred(rect, side, side), card, on);
    }
    ui.pop_clip();
    if on < 1.0 {
        ui.draw()
            .rect(rect, with_opacity(GREY[0], FADED * (1.0 - on)));
    }
    let edge = paint.scale.round().max(1.0);
    let top = Rect::new(rect.x, rect.y, rect.width, edge);
    let left = Rect::new(rect.x, rect.y + edge, edge, rect.height - edge);
    ui.draw().rect(top, EDGE_DARK);
    ui.draw().rect(left, EDGE_DARK);
}

/// Draws the sky and two rows of hills made of blocks. The hills come from the
/// name of the mod, so every mod keeps its own.
fn landscape(ui: &mut Ui, rect: Rect, id: &str, colors: [Color; 4], scale: f32) {
    ui.draw().vertical_gradient(rect, colors[0], colors[1]);
    let block = (BLOCK * scale).round().max(1.0);
    let seed = id.bytes().fold(0x811C_9DC5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    let phase = (seed % 628) as f32 * 0.01;
    for (row, color) in [(0.0, colors[2]), (1.0, colors[3])] {
        let base = rect.height / block * (0.30 - 0.15 * row);
        let mut x = rect.x;
        let mut column = 0.0;
        while x < rect.right() {
            let wave = (column * (0.31 + 0.13 * row) + phase + row * 2.1).sin()
                + 0.6 * (column * 0.73 + phase * (1.7 + row)).sin();
            let height = (base + wave).round().max(1.0) * block;
            let width = block.min(rect.right() - x);
            let hill = Rect::new(x, rect.bottom() - height, width, height);
            ui.draw().rect(hill, color);
            x += block;
            column += 1.0;
        }
    }
}

/// Draws the sprite or the item of `card` over `rect`, or its pictogram without
/// either.
pub(super) fn symbol(ui: &mut Ui, paint: Paint<'_>, rect: Rect, card: &ModCardView, on: f32) {
    if let Some(sprite) = card.picture.sprite {
        // A sprite fills its rectangle; an item has a margin of its own.
        let side = rect.width.min(rect.height) * SPRITE_ROOM;
        let (width, height) = if sprite.aspect >= 1.0 {
            (side, side / sprite.aspect)
        } else {
            (side * sprite.aspect, side)
        };
        let place = centred(rect, width.round(), height.round());
        ui.draw().image(sprite.src, place, [1.0; 4]);
        return;
    }
    if let Some(key) = card.picture.item {
        ui.draw().item(key, rect, false);
        return;
    }
    let ink = mix(with_opacity(theme::TEXT, 0.75), theme::ACCENT_BRIGHT, on);
    let centre = (rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
    draw_icon(
        ui,
        paint.brand,
        mod_icon(&card.id),
        centre,
        (rect.height * 0.8, ink),
    );
}

/// `widget` at the largest size that fits `rect`, centred. Its unit is a whole
/// number of pixels, so the font stays sharp; see [`MIN_ZOOM`] for one too big.
fn fitted(paint: Paint<'_>, widget: &ModWidgetView, rect: Rect) -> ModWidgetView {
    let mut widget = widget.clone();
    widget.scale = 1.0;
    let least = (MIN_ZOOM * paint.scale).round().max(1.0);
    let room = (rect.width * ROOM.0 / least, rect.height * ROOM.1 / least);
    if widget.size(paint.game).0 > room.0 {
        break_fields(&mut widget);
    }
    let bottom = room.1 - 2.0 * widget.style.padding;
    widget
        .cells
        .retain(|cell| cell.rect[1] + cell.rect[3] <= bottom);
    while widget.lines.len() > 1 && widget.size(paint.game).1 > room.1 {
        widget.lines.pop();
    }
    let (width, height) = widget.size(paint.game);
    let unit = (rect.width * ROOM.0 / width.max(1.0))
        .min(rect.height * ROOM.1 / height.max(1.0))
        .min(MAX_ZOOM * paint.scale)
        .floor()
        .max(least);
    let place = centred(rect, width * unit, height * unit);
    widget.scale = unit / paint.scale;
    widget.position = [place.x / paint.scale, place.y / paint.scale];
    widget
}

/// Puts every field of a line on a line of its own.
fn break_fields(widget: &mut ModWidgetView) {
    widget.lines = std::mem::take(&mut widget.lines)
        .into_iter()
        .flat_map(|line| {
            let fields: Vec<_> = line
                .text
                .split(FIELD_BREAK)
                .map(|field| ModLine {
                    text: field.to_owned(),
                    ..line.clone()
                })
                .collect();
            fields
        })
        .collect();
}

/// A box of `width` by `height` pixels in the middle of `rect`, on whole pixels.
fn centred(rect: Rect, width: f32, height: f32) -> Rect {
    Rect::new(
        (rect.x + (rect.width - width) * 0.5).round(),
        (rect.y + (rect.height - height) * 0.5).round(),
        width,
        height,
    )
}

/// Draws `text` over at most `lines` lines of `width` pixels from the centre of
/// the first one, breaking between words; the last line ends in dots when the
/// text goes on. Returns where the next line would be.
pub(super) fn wrapped(
    ui: &mut Ui,
    paint: Paint<'_>,
    text: &str,
    (x, mut y, width): (f32, f32, f32),
    (size, color, lines): (f32, Color, usize),
) -> f32 {
    let pixels = size * paint.scale;
    let mut rest = text.trim();
    for line in 0..lines {
        if rest.is_empty() {
            break;
        }
        let mut end = 0;
        for (at, _) in rest
            .match_indices(' ')
            .chain(std::iter::once((rest.len(), "")))
        {
            if crate::modern::measure_text(paint.brand, &rest[..at], pixels) > width {
                break;
            }
            end = at;
        }
        if line + 1 == lines || end == 0 {
            paint.fitted(ui, rest, (x, y, width), (size, color));
            y += pixels * 1.35;
            break;
        }
        paint.text(ui, &rest[..end], (x, y), (size, color, Align::Left));
        rest = rest[end..].trim_start();
        y += pixels * 1.35;
    }
    y
}
