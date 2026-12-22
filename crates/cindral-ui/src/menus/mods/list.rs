// SPDX-License-Identifier: MIT OR Apache-2.0

//! The scrolling grid of mod cards.

use crate::context::Ui;
use crate::geom::Rect;
use crate::icons::Icon;
use crate::menus::common::wheel_scrolled_by;
use crate::modern::theme::{self, with_opacity};
use crate::modern::{draw_icon, Align};

use super::card::{card, compact_card, CardAction};
use super::layout::{card_rect, columns, content_height, menu_gui};
use super::motion::Motion;
use super::scrollbar::{draw_scroll_bar, scroll_input, BarGrab};
use super::style::Paint;
use super::view::ModsView;

/// GUI units one wheel notch scrolls.
const WHEEL_STEP: f32 = 12.0;
const HEADING: f32 = 15.0;
/// Height of a dense row with the space under it, and the space between two
/// columns of them.
const ROW: f32 = 31.0;
const ROW_SPACE: f32 = 4.0;
/// The narrowest a dense row may be, in GUI units.
const ROW_MIN_WIDTH: f32 = 200.0;

/// How many columns of dense rows fit in an area `width` GUI units wide.
pub(super) fn row_columns(width: f32) -> usize {
    (((width + ROW_SPACE) / (ROW_MIN_WIDTH + ROW_SPACE)) as usize).clamp(1, 2)
}

fn section(view: &ModsView, index: usize, groups: bool) -> usize {
    if groups {
        view.sections.partition_point(|(start, _)| *start <= index)
    } else {
        0
    }
}

fn group_rows(count: usize, columns: usize, compact: bool) -> f32 {
    if compact {
        count.div_ceil(columns.max(1)) as f32 * ROW
    } else {
        content_height(count, columns)
    }
}

/// Keep the first visible mod near the top after a layout change.
pub(super) fn layout_scroll(
    view: &ModsView,
    shown: &[usize],
    groups: bool,
    width: f32,
    offset: f32,
) -> f32 {
    if offset <= 0.0 {
        return 0.0;
    }
    let compact = !view.cards_layout;
    let grid_columns = columns(width);
    let (from, to) = if compact {
        (row_columns(width), grid_columns)
    } else {
        (grid_columns, row_columns(width))
    };
    let mut y = 0.0;
    let mut next = 0.0;
    let step = |is_compact| {
        if is_compact {
            ROW
        } else {
            content_height(2, 1) - content_height(1, 1)
        }
    };
    for items in shown.chunk_by(|a, b| section(view, *a, groups) == section(view, *b, groups)) {
        if section(view, items[0], groups) != 0 {
            if offset < y + HEADING {
                return next;
            }
            y += HEADING;
            next += HEADING;
        }
        let height = group_rows(items.len(), from, compact);
        if offset < y + height {
            let slot =
                (((offset - y).max(0.0) / step(compact)) as usize * from).min(items.len() - 1);
            return next + (slot / to) as f32 * step(!compact);
        }
        y += height;
        next += group_rows(items.len(), to, !compact);
    }
    next
}

/// A click on a card.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ListAction {
    /// Identifier of the mod whose card was clicked.
    pub id: String,
    /// What was clicked on it.
    pub action: CardAction,
}

/// Draws the cards `shown` (indices in `view.cards`) in `area`, scrolled by
/// `offset` GUI units (updated from the wheel), and reports a click. `empty`
/// is the text shown when no card is left. Also returns the index in
/// `view.cards` of the card under the pointer.
pub(super) fn list(
    ui: &mut Ui,
    paint: Paint<'_>,
    area: Rect,
    (view, shown, groups): (&ModsView, &[usize], bool),
    (offset, empty): (&mut f32, &str),
    (motion, bar): (&mut Motion, &mut BarGrab),
) -> (Option<ListAction>, Option<usize>) {
    if shown.is_empty() {
        let centre = (area.x + area.width * 0.5, area.y + area.height * 0.4);
        let size = theme::TEXT_SIZE_BODY * 1.1;
        let muted = with_opacity(theme::TEXT, 0.65);
        draw_icon(
            ui,
            paint.brand,
            Icon::Search,
            centre,
            (14.0 * paint.scale, muted),
        );
        let text_at = (centre.0, centre.1 + 14.0 * paint.scale);
        paint.text(ui, empty, text_at, (size, muted, Align::Center));
        return (None, None);
    }
    let compact = !view.cards_layout;
    let width = area.width / paint.scale;
    let columns = if compact {
        row_columns(width)
    } else {
        columns(width)
    };
    let section = |index| section(view, index, groups);
    let chunks = || shown.chunk_by(|a, b| section(*a) == section(*b));
    let height = chunks()
        .map(|items| {
            group_rows(items.len(), columns, compact)
                + if section(items[0]) != 0 { HEADING } else { 0.0 }
        })
        .sum();
    *offset = wheel_scrolled(ui, area, height, *offset);
    *offset = scroll_input(ui, area, height, *offset, bar);
    // The list glides to where the wheel sent it, and follows the thumb at once.
    let max_offset = (height - area.height / paint.scale).max(0.0);
    let glided = motion
        .glide("scroll", *offset, bar.is_active())
        .clamp(0.0, max_offset);
    let mut result = None;
    let mut pointed = None;
    ui.push_clip(area);
    let mut y = area.y - glided * paint.scale;
    for items in chunks() {
        let group = section(items[0]);
        if let Some((_, title)) = group
            .checked_sub(1)
            .and_then(|index| view.sections.get(index))
        {
            if y + HEADING * paint.scale > area.y && y < area.bottom() {
                paint.text(
                    ui,
                    title,
                    (area.x + paint.scale, y + 6.5 * paint.scale),
                    (theme::TEXT_SIZE_BODY, theme::TEXT_MUTED, Align::Left),
                );
            }
            y += HEADING * paint.scale;
        }
        let band = Rect::new(area.x, y, area.width, area.height);
        for (slot, &index) in items.iter().enumerate() {
            let (opacity, rise) = motion.row(slot);
            let mut rect = if compact {
                let space = ROW_SPACE * paint.scale;
                let width = (band.width - space * (columns - 1) as f32) / columns as f32;
                Rect::new(
                    band.x + (slot % columns) as f32 * (width + space),
                    y + (slot / columns) as f32 * ROW * paint.scale,
                    width,
                    (ROW - ROW_SPACE) * paint.scale,
                )
            } else {
                card_rect(band, paint.scale, slot, (columns, 0.0))
            };
            rect.y += rise * paint.scale;
            if rect.bottom() < area.y || rect.y > area.bottom() {
                continue;
            }
            let item = &view.cards[index];
            ui.draw().set_opacity(opacity);
            let on = motion.hover(&format!("on/{}", item.id), item.enabled);
            let (action, hovered) = if compact {
                compact_card(ui, paint, rect, (item, on))
            } else {
                card(ui, paint, rect, (item, on))
            };
            if hovered {
                pointed = Some(index);
            }
            if let Some(action) = action {
                result = Some(ListAction {
                    id: item.id.clone(),
                    action,
                });
            }
        }
        ui.draw().set_opacity(motion.panel_opacity());
        y += group_rows(items.len(), columns, compact) * paint.scale;
    }
    ui.draw().set_opacity(motion.panel_opacity());
    ui.pop_clip();
    draw_scroll_bar(ui, area, height, glided, (*bar, motion));
    (result, pointed)
}

/// Applies this frame's wheel input to the scroll `offset` of a list whose
/// content is `height` GUI units tall and shown in `area`. The settings page
/// scrolls with the same step and bounds as the card list.
pub(super) fn wheel_scrolled(ui: &Ui, area: Rect, height: f32, offset: f32) -> f32 {
    wheel_scrolled_by(
        ui,
        &menu_gui(ui.viewport()),
        area,
        height,
        offset,
        WHEEL_STEP,
    )
}
