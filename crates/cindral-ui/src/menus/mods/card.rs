// SPDX-License-Identifier: MIT OR Apache-2.0

//! A compact mod card with an icon, label, state control and settings gear.

use crate::context::Ui;
use crate::geom::Rect;
use crate::icons::Icon;
use crate::modern::theme::{self, mix, with_opacity};
use crate::modern::{draw_icon, toggle, TOGGLE_HEIGHT, TOGGLE_WIDTH};

use super::button::icon_button;
use super::style::{
    hover_level, Paint, ACCENT_TINT, DESC_SIZE, MOD_NAME_SIZE, SURFACE_1, SURFACE_2,
};
use super::view::ModCardView;

/// Space between the card edge and its content, in GUI units.
const PAD: f32 = 6.0;
/// Edge of a card icon tile.
const ICON: f32 = 15.0;
/// Edge of the gear button.
const GEAR: f32 = 12.0;
/// Size of the switch label.
const STATE_SIZE: f32 = 6.0;
const SWITCH_SCALE: f32 = 1.3;

/// What the player did on a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CardAction {
    /// The switch was clicked; the state asked for.
    Toggle(bool),
    /// The settings button was clicked.
    OpenSettings,
}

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
        "hit_color" => Icon::Sword,
        "no_enchants" => Icon::Blur,
        "zoom" => Icon::Binoculars,
        "no_hurt_cam" => Icon::Camera,
        "keystrokes" => Icon::Keyboard,
        "combo_counter" => Icon::Lightning,
        "armor_status" => Icon::Shield,
        "potion_effects" => Icon::Flask,
        "legacy_animations" => Icon::Sword,
        "direction_hud" => Icon::Compass,
        "capes" => Icon::Cape,
        "reach_display" => Icon::Target,
        "item_counter" => Icon::Flask,
        "clock" => Icon::Compass,
        "memory" => Icon::Sliders,
        _ => Icon::Grid,
    }
}

/// The state control and the settings gear in the bottom row of a card.
pub(super) fn controls(rect: Rect, scale: f32) -> (Rect, Rect) {
    let gear = Rect::new(
        rect.right() - (PAD + GEAR) * scale,
        rect.bottom() - (4.0 + GEAR) * scale,
        GEAR * scale,
        GEAR * scale,
    );
    let (width, height) = (TOGGLE_WIDTH * SWITCH_SCALE, TOGGLE_HEIGHT * SWITCH_SCALE);
    let track = Rect::new(
        rect.x + PAD * scale,
        gear.y + (GEAR - height) * 0.5 * scale,
        width * scale,
        height * scale,
    );
    (track, gear)
}

/// Draws the square tile of a mod in `rect`: filled with the accent and the
/// icon white while the mod is on (`on` is the level, `0.0` to `1.0`), a faint
/// square and a muted icon while it is off.
pub(super) fn icon_tile(ui: &mut Ui, paint: Paint<'_>, rect: Rect, (id, on): (&str, f32)) {
    let radius = 2.0 * paint.scale;
    let fill = mix(SURFACE_2, with_opacity(theme::ACCENT, 0.18), on);
    ui.draw().rounded_rect(rect, radius, fill);
    let icon_colour = mix(with_opacity(theme::TEXT, 0.75), theme::ACCENT, on);
    let centre = (rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
    draw_icon(
        ui,
        paint.brand,
        mod_icon(id),
        centre,
        (rect.width * 0.5, icon_colour),
    );
}

/// Draws one card with separate text and action rows.
pub(super) fn card(
    ui: &mut Ui,
    paint: Paint<'_>,
    rect: Rect,
    card: &ModCardView,
    states: [&str; 2],
) -> Option<CardAction> {
    let scale = paint.scale;
    let on = f32::from(u8::from(card.enabled));
    let hover = hover_level(ui, rect);
    let base = mix(SURFACE_1, ACCENT_TINT, on);
    let fill = mix(base, [1.0, 1.0, 1.0, 0.085], hover * 0.55);
    ui.draw().rounded_rect(rect, 2.0 * scale, fill);

    let tile = Rect::new(
        rect.x + PAD * scale,
        rect.y + 5.0 * scale,
        ICON * scale,
        ICON * scale,
    );
    icon_tile(ui, paint, tile, (&card.id, on));
    let (track, gear) = controls(rect, scale);
    let right = rect.right() - PAD * scale;
    let left = tile.right() + 4.0 * scale;
    paint.fitted(
        ui,
        &card.name,
        (left, tile.y + tile.height * 0.5, right - left),
        (MOD_NAME_SIZE, theme::TEXT),
    );
    paint.fitted(
        ui,
        &card.description,
        (tile.x, rect.y + 25.0 * scale, right - tile.x),
        (DESC_SIZE, theme::TEXT_MUTED),
    );

    let label_x = track.right() + 4.0 * scale;
    let state_color = if card.enabled {
        theme::ACCENT_BRIGHT
    } else {
        theme::TEXT_MUTED
    };
    paint.fitted(
        ui,
        states[usize::from(card.enabled)],
        (
            label_x,
            track.y + track.height * 0.5,
            gear.x - label_x - 4.0 * scale,
        ),
        (STATE_SIZE, state_color),
    );

    ui.push_id(&card.id);
    let settings_id = ui.id("settings");
    let switch_id = ui.id("switch");
    let gear_fade = hover_level(ui, gear);
    let settings = icon_button(
        ui,
        paint.brand,
        (settings_id, gear),
        (Icon::Gear, scale, gear_fade),
    );
    let hover = hover_level(ui, track);
    let flipped = toggle(ui, switch_id, track, card.enabled, (hover, on, 0.0));
    ui.pop_id();
    flipped
        .map(CardAction::Toggle)
        .or(settings.clicked.then_some(CardAction::OpenSettings))
}
