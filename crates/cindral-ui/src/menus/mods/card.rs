// SPDX-License-Identifier: MIT OR Apache-2.0

//! A mod in the list: a card with its picture, or a dense row. Either is one
//! big button that switches the mod, with a gear for its settings.

use crate::context::Ui;
use crate::draw::Color;
use crate::geom::Rect;
use crate::icons::Icon;
use crate::modern::draw_icon;
use crate::modern::theme::{self, mix, with_opacity};

use super::picture::{picture, symbol};
use super::style::{
    hover_level, Paint, CARD, CARD_HOVER, CARD_ON, CARD_ON_HOVER, LABEL_SIZE, MOD_NAME_SIZE,
};
use super::view::ModCardView;

/// Space between the edge of a card and its picture, in GUI units.
const FRAME: f32 = 3.0;
/// Height of the line with the name, under the picture.
const NAME_ROW: f32 = 17.0;
/// Edge of the gear button.
const GEAR: f32 = 13.0;
/// Space between the edge of a dense row and the slot of its item.
const SLOT_PAD: f32 = 3.0;
/// The slot: its lit and its shaded edges, and its bed while off and on.
const SLOT_LIGHT: Color = [1.0, 0.93, 0.88, 0.16];
const SLOT_DARK: Color = [0.045, 0.038, 0.036, 1.0];
const SLOT: Color = [0.115, 0.103, 0.099, 1.0];
const SLOT_ON: Color = [0.420, 0.225, 0.130, 1.0];
/// The size of the switch, in GUI units, and its track while off.
const SWITCH: (f32, f32) = (16.0, 9.0);
const SWITCH_OFF: Color = [0.095, 0.085, 0.082, 1.0];
const SWITCH_OFF_HOVER: Color = [0.075, 0.066, 0.063, 1.0];

/// What the player did on a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CardAction {
    /// The card was clicked; the state asked for.
    Toggle(bool),
    /// The settings button was clicked.
    OpenSettings,
}

/// What a frame of a card reports: the click, and whether the pointer is on it.
pub(super) type CardResponse = (Option<CardAction>, bool);

/// The icon of the mod called `id`; a mod without a picture gets the grid.
pub(super) fn mod_icon(id: &str) -> Icon {
    match id {
        "fps" => Icon::Gauge,
        "coordinates" => Icon::Target,
        "cps" => Icon::Cursor,
        "ping" => Icon::Signal,
        "toggle_sprint" => Icon::Run,
        "motion_blur" => Icon::Blur,
        "color_enhancement" => Icon::Sliders,
        "fullbright" => Icon::Lightbulb,
        "hit_color" | "impact" => Icon::Sword,
        "info_bar" => Icon::Gauge,
        "status_bar" => Icon::Run,
        "small_boss_bar" => Icon::Shield,
        "tablist" => Icon::Keyboard,
        "custom_environment" | "dynamic_lights" => Icon::Lightbulb,
        "low_fire" => Icon::Lightning,
        "no_enchants" => Icon::Blur,
        "zoom" => Icon::Binoculars,
        "no_hurt_cam" | "back_view" => Icon::Camera,
        "keystrokes" => Icon::Keyboard,
        "combo_counter" => Icon::Lightning,
        "fight_summary" => Icon::Sword,
        "armor_status" => Icon::Shield,
        "potion_effects" => Icon::Flask,
        "legacy_animations" => Icon::Sword,
        "direction_hud" => Icon::Compass,
        "capes" => Icon::Cape,
        "item_counter" => Icon::Flask,
        "clock" => Icon::Compass,
        _ => Icon::Grid,
    }
}

/// The picture of a card and its gear, at the right end of the name.
pub(super) fn controls(rect: Rect, scale: f32) -> (Rect, Rect) {
    let picture = Rect::new(
        rect.x + FRAME * scale,
        rect.y + FRAME * scale,
        rect.width - 2.0 * FRAME * scale,
        rect.height - (FRAME + NAME_ROW) * scale,
    );
    let gear = Rect::new(
        rect.right() - (2.0 + GEAR) * scale,
        rect.bottom() - ((NAME_ROW + GEAR) * 0.5) * scale,
        GEAR * scale,
        GEAR * scale,
    );
    (picture, gear)
}

/// The gear of a dense row.
fn row_gear(rect: Rect, scale: f32) -> Rect {
    Rect::new(
        rect.right() - (4.0 + GEAR) * scale,
        rect.y + (rect.height - GEAR * scale) * 0.5,
        GEAR * scale,
        GEAR * scale,
    )
}

/// The fill of a card `on` of the way from off to on.
fn fill(on: f32, hover: f32) -> Color {
    mix(
        mix(CARD, CARD_HOVER, hover),
        mix(CARD_ON, CARD_ON_HOVER, hover),
        on,
    )
}

/// Draws one card, `on` of the way from off to on.
pub(super) fn card(
    ui: &mut Ui,
    paint: Paint<'_>,
    rect: Rect,
    (card, on): (&ModCardView, f32),
) -> CardResponse {
    let scale = paint.scale;
    let hovered = ui.is_hovered(rect);
    let hover = hover_level(ui, rect);
    ui.draw().notched_rect(rect, scale, fill(on, hover));
    let (well, gear) = controls(rect, scale);
    picture(ui, paint, well, card, on);
    let middle = gear.y + gear.height * 0.5;
    let right = state(ui, scale, (on, hover), (gear.x - 3.0 * scale, middle));
    let left = rect.x + (FRAME + 2.0) * scale;
    paint.fitted(
        ui,
        &card.name,
        (left, middle, right - 4.0 * scale - left),
        (
            MOD_NAME_SIZE,
            mix(theme::TEXT_MUTED, theme::TEXT, on.max(hover)),
        ),
    );
    (buttons(ui, paint, card, (rect, gear)), hovered)
}

/// Draws a dense row: the item in its slot, the name with what the mod does,
/// the switch.
pub(super) fn compact_card(
    ui: &mut Ui,
    paint: Paint<'_>,
    rect: Rect,
    (card, on): (&ModCardView, f32),
) -> CardResponse {
    let s = paint.scale;
    let hovered = ui.is_hovered(rect);
    let hover = hover_level(ui, rect);
    let middle = rect.y + rect.height * 0.5;
    ui.draw().notched_rect(rect, s, fill(on, hover));
    // The slot of an inventory, wide enough for a whole number of pixels per
    // texel of the item.
    let slot = Rect::new(
        rect.x + SLOT_PAD * s,
        rect.y + SLOT_PAD * s,
        rect.height - 2.0 * SLOT_PAD * s,
        rect.height - 2.0 * SLOT_PAD * s,
    );
    let edge = s.round().max(1.0);
    ui.draw().rect(slot, SLOT_LIGHT);
    let well = Rect::new(slot.x, slot.y, slot.width - edge, slot.height - edge);
    ui.draw().rect(well, SLOT_DARK);
    let bed = Rect::new(
        slot.x + edge,
        slot.y + edge,
        slot.width - 2.0 * edge,
        slot.height - 2.0 * edge,
    );
    ui.draw().rect(bed, mix(SLOT, SLOT_ON, on));
    let side = ((bed.width / 16.0).floor() * 16.0).max(bed.width.min(16.0));
    let item = Rect::new(
        (bed.x + (bed.width - side) * 0.5).round(),
        (bed.y + (bed.height - side) * 0.5).round(),
        side,
        side,
    );
    symbol(ui, paint, item, card, on);
    let gear = row_gear(rect, s);
    let right = state(ui, s, (on, hover), (gear.x - 4.0 * s, middle));
    let left = slot.right() + 6.0 * s;
    let room = (right - 6.0 * s - left).max(0.0);
    let name = (
        MOD_NAME_SIZE,
        mix(theme::TEXT_MUTED, theme::TEXT, on.max(hover)),
    );
    paint.fitted(ui, &card.name, (left, middle - 4.5 * s, room), name);
    let about = (LABEL_SIZE, theme::TEXT_MUTED);
    paint.fitted(ui, &card.description, (left, middle + 5.5 * s, room), about);
    (buttons(ui, paint, card, (rect, gear)), hovered)
}

/// Draws the switch of a mod, ending at `right`, and returns where it starts.
/// The card around it takes the click.
fn state(ui: &mut Ui, s: f32, (on, hover): (f32, f32), (right, middle): (f32, f32)) -> f32 {
    let (width, height) = (SWITCH.0 * s, SWITCH.1 * s);
    let track = Rect::new(right - width, middle - height * 0.5, width, height);
    let off = mix(SWITCH_OFF, SWITCH_OFF_HOVER, hover);
    ui.draw()
        .notched_rect(track, s, mix(off, theme::ACCENT, on));
    let gap = 1.5 * s;
    let side = height - 2.0 * gap;
    let travel = width - 2.0 * gap - side;
    let knob = Rect::new(track.x + gap + travel * on, track.y + gap, side, side);
    ui.draw()
        .rect(knob, mix(theme::TEXT_MUTED, theme::TEXT, on.max(hover)));
    track.x
}

/// The two buttons of a card: its gear, and the rest of it as the switch. The
/// gear asks first, so a click on it never flips the mod.
fn buttons(
    ui: &mut Ui,
    paint: Paint<'_>,
    card: &ModCardView,
    (rect, gear): (Rect, Rect),
) -> Option<CardAction> {
    ui.push_id(&card.id);
    let settings_id = ui.id("settings");
    let switch_id = ui.id("switch");
    let settings = ui.response(settings_id, gear);
    let switch = ui.response(switch_id, rect);
    ui.pop_id();
    let centre = (gear.x + gear.width * 0.5, gear.y + gear.height * 0.5);
    let ink = if settings.hovered {
        theme::TEXT
    } else {
        with_opacity(theme::TEXT_MUTED, 0.8)
    };
    draw_icon(ui, paint.brand, Icon::Gear, centre, (gear.width * 0.8, ink));
    if settings.clicked || switch.clicked {
        ui.note_button_press();
    }
    if settings.clicked {
        Some(CardAction::OpenSettings)
    } else {
        switch.clicked.then_some(CardAction::Toggle(!card.enabled))
    }
}
