// SPDX-License-Identifier: MIT OR Apache-2.0

//! Where the parts of the panel pages of the mods menu sit: one panel centred
//! on the screen, a bar with the logo and the categories along its top, and the
//! page under it (a search row and the grid of cards, or one mod with its
//! picture on the left and its settings on the right).
//! Everything is computed in GUI units, half the logical pixels of the 1280 x
//! 720 reference of the design, and returned in physical pixels.

use crate::geom::Rect;
use crate::menus::common::Gui;

/// Width of the panel, in GUI units, when the screen is wide enough.
const PANEL_WIDTH: f32 = 560.0;
/// Height of the panel when the screen is tall enough.
const PANEL_HEIGHT: f32 = 304.0;
/// Where the panel's top edge sits when the screen is tall enough.
const PANEL_TOP: f32 = 22.0;
/// Room kept free under the panel for the hotbar and a gap above it, so the
/// panel never covers the hotbar.
const HOTBAR_ROOM: f32 = 28.0;
/// Space kept free between the panel and the other screen edges.
const SCREEN_MARGIN: f32 = 8.0;
/// Space between the panel edge and the page, and under the footer.
const PAGE_PAD_X: f32 = 10.0;
const PAGE_PAD_Y: f32 = 5.0;
/// Space between two rows of the page.
pub(super) const GAP: f32 = 7.0;
/// Space between two cards, in a row and from one row to the next.
const CARD_GAP: f32 = 5.0;
/// Height of the bar with the categories.
const BAR_HEIGHT: f32 = 29.0;
/// Height of the buttons of that bar, and the edge of the square close cross.
const BUTTON_HEIGHT: f32 = 17.0;
/// Edge of the logo at the left of the bar.
const BRAND_SIZE: f32 = 17.0;
/// Widest a category tab gets.
const TAB_WIDTH: f32 = 72.0;
/// Width of the button that opens the HUD editor, and what is left of it (its
/// icon) on a narrow panel.
const EDIT_WIDTH: f32 = 66.0;
const EDIT_NARROW: f32 = 19.0;
/// The page width under which that button only shows its icon.
const NARROW: f32 = 430.0;
/// Height of the search row.
const ROW_HEIGHT: f32 = 19.0;
/// Width of the All / Enabled segmented control.
const FILTER_WIDTH: f32 = 104.0;
/// Width of the List / Cards segmented control.
const MODE_WIDTH: f32 = 82.0;
/// Width of the back button of the settings page.
const BACK_WIDTH: f32 = 46.0;
/// Width of the column with the picture of a mod on its settings page.
const MOD_COLUMN: f32 = 168.0;
/// Height of the footer line.
const FOOTER_HEIGHT: f32 = 13.0;
/// Height of a mod card.
pub(super) const CARD_HEIGHT: f32 = 63.0;
/// The narrowest a card may be, and the most in a row.
const CARD_MIN_WIDTH: f32 = 120.0;
const MAX_COLUMNS: usize = 4;

/// The size the design was drawn for, in pixels, and how far the menu may
/// scale from it.
const REFERENCE: (f32, f32) = (1280.0, 720.0);
const MAX_SCALE_RATIO: f32 = 2.0;
const COMPACT_SCALE_RATIO: f32 = 0.65;
/// Pixels per GUI unit at the reference size: a unit is half a logical pixel
/// of the design.
const REFERENCE_UNIT: f32 = 2.0;

/// The GUI space of the mods menu, with a compact scale floor where there
/// is room for the controls and a smaller scale for very small windows.
#[must_use]
pub(super) fn menu_gui(viewport: Rect) -> Gui {
    let ratio = (viewport.width / REFERENCE.0).min(viewport.height / REFERENCE.1);
    let floor = COMPACT_SCALE_RATIO
        .min(viewport.width / 660.0)
        .min(viewport.height / 420.0);
    let ratio = ratio.clamp(floor, MAX_SCALE_RATIO);
    Gui::with_scale(viewport, REFERENCE_UNIT * ratio)
}

/// The rectangles of the panel pages (list and settings), in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModsLayout {
    /// The panel.
    pub panel: Rect,
    /// The bar along its top.
    pub bar: Rect,
    /// The logo at the left of the bar.
    pub brand: Rect,
    /// The first category tab; the others follow, see [`item_rect`].
    pub items: Rect,
    /// Where the number of enabled mods goes, right of the search row's controls.
    pub count: Rect,
    /// The button of the bar that opens the HUD editor.
    pub edit: Rect,
    /// The cross at the right end of the bar.
    pub close: Rect,
    /// The search box of the list page.
    pub search: Rect,
    /// The All / Enabled control, right of the search box.
    pub filter: Rect,
    /// Switch between compact rows and cards.
    pub mode: Rect,
    /// The back button of the settings page.
    pub back: Rect,
    /// The button that restores the settings defaults.
    pub reset: Rect,
    /// The column of the settings page with the picture, the name and the switch.
    pub mod_header: Rect,
    /// The area of the card grid.
    pub list: Rect,
    /// The area of the settings of a mod, beside its picture.
    pub detail: Rect,
    /// The line at the bottom: what the pointed mod does, or a hint.
    pub footer: Rect,
    /// Physical pixels per GUI unit.
    pub scale: f32,
}

/// Computes the layout for `viewport`.
#[must_use]
pub fn mods_layout(viewport: Rect) -> ModsLayout {
    let gui = menu_gui(viewport);
    let width = PANEL_WIDTH.min(gui.width - 2.0 * SCREEN_MARGIN);
    let height = PANEL_HEIGHT.min(gui.height - SCREEN_MARGIN - HOTBAR_ROOM);
    let left = ((gui.width - width) * 0.5).floor();
    let top = PANEL_TOP
        .min(gui.height - HOTBAR_ROOM - height)
        .max(SCREEN_MARGIN)
        .floor();
    let x = left + PAGE_PAD_X;
    let inner = width - 2.0 * PAGE_PAD_X;
    let right = x + inner;

    let button_y = top + (BAR_HEIGHT - BUTTON_HEIGHT) * 0.5;
    let close_x = right - BUTTON_HEIGHT;
    let edit_width = if inner < NARROW {
        EDIT_NARROW
    } else {
        EDIT_WIDTH
    };
    let edit_x = close_x - 5.0 - edit_width;
    let tabs_x = x + BRAND_SIZE + 9.0;
    let tab_width = TAB_WIDTH.min((edit_x - 5.0 - tabs_x) * 0.25);

    let row_y = top + BAR_HEIGHT + GAP;
    let list_y = row_y + ROW_HEIGHT + GAP;
    let footer_y = top + height - PAGE_PAD_Y - FOOTER_HEIGHT;
    let bottom = footer_y - PAGE_PAD_Y;
    let filter_width = FILTER_WIDTH.min(inner * 0.3);
    let mode_width = MODE_WIDTH.min(inner * 0.24);
    let mode_x = right - mode_width;
    let filter_x = mode_x - 5.0 - filter_width;
    let count_width = if inner < NARROW { 0.0 } else { 56.0 };
    let count_x = filter_x - 6.0 - count_width;
    let mod_width = MOD_COLUMN.min(inner * 0.36);
    let detail_x = x + mod_width + 9.0;
    ModsLayout {
        panel: gui.rect(left, top, width, height),
        bar: gui.rect(left, top, width, BAR_HEIGHT),
        brand: gui.rect(
            x,
            top + (BAR_HEIGHT - BRAND_SIZE) * 0.5,
            BRAND_SIZE,
            BRAND_SIZE,
        ),
        items: gui.rect(tabs_x, top, tab_width, BAR_HEIGHT),
        count: gui.rect(count_x, row_y, count_width, ROW_HEIGHT),
        edit: gui.rect(edit_x, button_y, edit_width, BUTTON_HEIGHT),
        close: gui.rect(close_x, button_y, BUTTON_HEIGHT, BUTTON_HEIGHT),
        search: gui.rect(x, row_y, (count_x - x).max(0.0), ROW_HEIGHT),
        filter: gui.rect(filter_x, row_y, filter_width, ROW_HEIGHT),
        mode: gui.rect(mode_x, row_y, mode_width, ROW_HEIGHT),
        back: gui.rect(x, row_y, BACK_WIDTH.min(mod_width), ROW_HEIGHT),
        reset: gui.rect(right - 78.0, row_y, 78.0, ROW_HEIGHT),
        mod_header: gui.rect(x, list_y, mod_width, bottom - list_y),
        list: gui.rect(x, list_y, inner, bottom - list_y),
        detail: gui.rect(detail_x, list_y, right - detail_x, bottom - list_y),
        footer: gui.rect(x, footer_y, inner, FOOTER_HEIGHT),
        scale: gui.scale,
    }
}

/// The rectangle of category tab number `index`, right of the first one `items`.
#[must_use]
pub(super) fn item_rect(items: Rect, index: usize) -> Rect {
    Rect {
        x: items.x + index as f32 * items.width,
        ..items
    }
}

/// How many columns of cards fit in an area `width_units` wide.
#[must_use]
pub(super) fn columns(width_units: f32) -> usize {
    (((width_units + CARD_GAP) / (CARD_MIN_WIDTH + CARD_GAP)) as usize).clamp(1, MAX_COLUMNS)
}

/// The height in GUI units of `count` cards in `columns` columns.
#[must_use]
pub(super) fn content_height(count: usize, columns: usize) -> f32 {
    let rows = count.div_ceil(columns.max(1));
    if rows == 0 {
        0.0
    } else {
        rows as f32 * (CARD_HEIGHT + CARD_GAP) - CARD_GAP
    }
}

/// The rectangle of card number `index` in an area `list`, scrolled down by
/// `offset` GUI units.
#[must_use]
pub(super) fn card_rect(
    list: Rect,
    scale: f32,
    index: usize,
    (columns, offset): (usize, f32),
) -> Rect {
    let columns = columns.max(1);
    let gap = CARD_GAP * scale;
    let width = (list.width - gap * (columns - 1) as f32) / columns as f32;
    let (row, column) = (index / columns, index % columns);
    Rect::new(
        list.x + column as f32 * (width + gap),
        list.y + (row as f32 * (CARD_HEIGHT + CARD_GAP) - offset) * scale,
        width,
        CARD_HEIGHT * scale,
    )
}
