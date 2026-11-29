// SPDX-License-Identifier: MIT OR Apache-2.0

//! The look of the mods menu: colours, text sizes and the helpers every part
//! draws with. Where things go is in [`layout`](super::layout).

use crate::context::Ui;
use crate::draw::Color;
use crate::geom::Rect;
use crate::modern::{draw_text, measure_text, Align};
use crate::text::FontAtlas;

/// A light dark sheet over the blurred game, so the menu reads well on bright
/// worlds.
pub(super) const BACKDROP: Color = [0.0, 0.0, 0.0, 0.25];
/// The panel behind everything (`#101014` at 94 %: the design asks for 78 %, but
/// the game showed through too much).
pub(super) const PANEL: Color = [0.063, 0.065, 0.077, 0.985];
/// The one-pixel line around the panel.
pub(super) const PANEL_RIM: Color = [1.0, 1.0, 1.0, 0.09];
/// The sidebar, a faint veil over the panel.
pub(super) const SIDEBAR: Color = [1.0, 1.0, 1.0, 0.02];
/// Lines between the sidebar and the page, and around cards and groups.
pub(super) const DIVIDER: Color = [1.0, 1.0, 1.0, 0.07];
/// Lines between the rows of a settings group.
pub(super) const ROW_DIVIDER: Color = [1.0, 1.0, 1.0, 0.06];
/// Cards and settings groups.
pub(super) const SURFACE_1: Color = [1.0, 1.0, 1.0, 0.035];
/// Small buttons, tags and the icon tile of a mod that is off.
pub(super) const SURFACE_2: Color = [1.0, 1.0, 1.0, 0.06];
/// The active segment of a segmented control.
pub(super) const SURFACE_3: Color = [1.0, 1.0, 1.0, 0.12];
/// The search field and the segmented control: their border.
pub(super) const FIELD_BORDER: Color = [1.0, 1.0, 1.0, 0.10];
/// A sidebar item under the pointer.
pub(super) const ITEM_HOVER: Color = [1.0, 1.0, 1.0, 0.04];
/// The active sidebar item: the accent at 22 %.
pub(super) const ACCENT_SOFT: Color = [1.0, 0.45, 0.16, 0.12];
/// A restrained accent fill for an enabled card.
pub(super) const ACCENT_TINT: Color = [1.0, 0.45, 0.16, 0.06];
/// The accent of a button under the pointer (`#8B5CF6`).
pub(super) const ACCENT_HOVER: Color = [1.0, 0.58, 0.30, 1.0];
/// Width of the rim of the Mods button, in GUI units.
pub(super) const RIM_WIDTH: f32 = 0.5;
/// The rim of the Mods button at rest and under the pointer (the accent).
pub(super) const RIM: Color = [1.0, 1.0, 1.0, 0.14];
pub(super) const RIM_HOVER: Color = [1.0, 0.45, 0.16, 0.70];
/// How much larger than the shared switch the switches of this menu are: the
/// design's is 40 x 24 px, 20 x 12 units.
pub(super) const TOGGLE_SCALE: f32 = 1.5;
/// Size of a name in the HUD editor, in GUI units.
pub(super) const NAME_SIZE: f32 = 6.0;
/// Size of a mod name on a card and of a page title (15 and 20 px at the
/// reference size of the design).
pub(super) const MOD_NAME_SIZE: f32 = 7.5;
pub(super) const TITLE_SIZE: f32 = 10.0;
/// Edge of the gear icon of the Mods button, in GUI units.
pub(super) const ICON_SIZE: f32 = 7.0;
/// Gap between that icon and the label.
pub(super) const ICON_GAP: f32 = 5.0;
/// Space between the capitals of the label, as a share of their size.
pub(super) const LABEL_TRACKING: f32 = 0.25;
/// Size of a description (12.5 px).
pub(super) const DESC_SIZE: f32 = 6.25;
/// Size of a section label, a tag and a count (11 px).
pub(super) const LABEL_SIZE: f32 = 5.5;

/// What every part needs to draw: the brand atlas and the pixels per GUI unit.
#[derive(Debug, Clone, Copy)]
pub(super) struct Paint<'a> {
    /// The atlas of the brand face.
    pub brand: &'a FontAtlas,
    /// Physical pixels per GUI unit.
    pub scale: f32,
}

impl Paint<'_> {
    /// Draws a single line with an ellipsis when it exceeds its reserved width.
    pub(super) fn fitted(
        self,
        ui: &mut Ui,
        text: &str,
        (x, y, width): (f32, f32, f32),
        (size, color): (f32, Color),
    ) {
        let text = text.lines().next().unwrap_or_default();
        let pixels = size * self.scale;
        if measure_text(self.brand, text, pixels) <= width {
            self.text(ui, text, (x, y), (size, color, Align::Left));
            return;
        }

        let ellipsis = "...";
        let remaining = width - measure_text(self.brand, ellipsis, pixels);
        if remaining <= 0.0 {
            return;
        }
        let mut advance = 0.0;
        let mut end = 0;
        for (i, character) in text.char_indices() {
            let mut encoded = [0; 4];
            advance += measure_text(self.brand, character.encode_utf8(&mut encoded), pixels);
            if advance > remaining {
                break;
            }
            end = i + character.len_utf8();
        }
        let mut fitted = String::with_capacity(end + ellipsis.len());
        fitted.push_str(text[..end].trim_end());
        fitted.push_str(ellipsis);
        self.text(ui, &fitted, (x, y), (size, color, Align::Left));
    }

    /// Draws one line of text; `at` is the left (or aligned) edge and the
    /// vertical centre of the line, `size` is in GUI units.
    pub(super) fn text(
        self,
        ui: &mut Ui,
        text: &str,
        at: (f32, f32),
        (size, color, align): (f32, Color, Align),
    ) {
        draw_text(ui, self.brand, text, at, (size * self.scale, color, align));
    }
}

/// The hover level of a widget in `rect`: `1.0` under the pointer, else `0.0`.
/// The screen keeps no fade per widget, the menu is mostly static.
pub(super) fn hover_level(ui: &Ui, rect: Rect) -> f32 {
    f32::from(u8::from(ui.is_hovered(rect)))
}

/// Draws `rect` with `fill`, then a one-pixel `border` along its edge.
///
/// The border is a stroke, not a rectangle laid under the fill: both are
/// translucent, so a border laid under the fill would add to it and make every
/// card and field lighter than the design.
pub(super) fn bordered(ui: &mut Ui, rect: Rect, radius: f32, (fill, border): (Color, Color)) {
    ui.draw().rounded_rect(rect, radius, fill);
    outline(ui, rect, radius, border);
}

/// Draws a one-pixel `border` along the edge of a rounded `rect`.
pub(super) fn outline(ui: &mut Ui, rect: Rect, radius: f32, border: Color) {
    ui.draw().rounded_ring(rect, radius, 1.0, border);
}
