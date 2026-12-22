// SPDX-License-Identifier: MIT OR Apache-2.0

//! The modern title screen (ADR-0056), Cindral's own design.
//!
//! Over a dusk landscape that drifts by (see `menus::dusk`): one column with the Cindral
//! logo, the "CINDRAL" wordmark in the brand face and a tagline, then **Play**
//! in the ember accent (it opens the server list), **Options** and **Quit**.
//! The version and the non-affiliation credit sit in the bottom corners.
//!
//! When the game starts the screen opens in stages (see [`Stage`]): the dark
//! lifts, the logo grows into place, the letters of the wordmark come in one
//! by one, the three buttons rise in turn, then the tagline and the footer
//! fade in.
//! The opening only runs while the window has the focus, so it is not spent
//! unseen: it starts when the player first comes to the window, and waits
//! again if the focus is lost.

mod animation;
mod footer;
mod layout;
pub(crate) mod wordmark;

pub use layout::{modern_title_layout, ModernTitleLayout};
pub use wordmark::WORDMARK;

pub(crate) use animation::{lowered, scaled, Stage};
use animation::{
    BUTTON_RISE, CHROME, INTRO_TICKS, LOGO, LOGO_RISE, LOGO_START_SCALE, OPTIONS, PLAY, QUIT, VEIL,
    WORD,
};
use footer::draw_footer;

use cindral_core::lang::Lang;

use crate::context::Ui;
use crate::geom::Rect;
use crate::menus::common::Gui;
use crate::menus::dusk::draw_dusk;
use crate::menus::panorama::PanoramaView;
use crate::modern::{draw_text, theme, Align, HoverFade, ModernButton};

use super::{TitleInfo, TitleOutcome};

/// How many vertical strips draw the shade behind the column.
const SHADE_STRIPS: u32 = 64;
/// Opacity of the shade at the left edge.
const SHADE_STRENGTH: f32 = 0.55;

/// The buttons of the screen, in [`ModernTitle::fades`] order.
const BUTTONS: [TitleOutcome; 3] = [
    TitleOutcome::Multiplayer,
    TitleOutcome::Options,
    TitleOutcome::Quit,
];

/// The modern title screen state: the clock of the landscape, the hover fades and the
/// opening animation.
#[derive(Debug, Clone, Default)]
pub struct ModernTitle {
    /// Ticks the landscape has drifted.
    ticks: u32,
    fades: [HoverFade; BUTTONS.len()],
    hovered: [bool; BUTTONS.len()],
    /// Ticks the opening has run, up to [`INTRO_TICKS`]; they only count
    /// while the window has the focus.
    intro_ticks: u8,
    /// True while the window lacks the focus (not so by default).
    unfocused: bool,
}

impl ModernTitle {
    /// Creates the screen at the start of its opening.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Tells the screen whether the window has the focus.
    /// The opening waits for it: nobody sees an animation that plays in a
    /// window the player is not on.
    pub fn set_focused(&mut self, focused: bool) {
        self.unfocused = !focused;
    }

    /// Ends the opening at once: everything is in place on the next frame.
    pub fn settle(&mut self) {
        self.intro_ticks = INTRO_TICKS;
        self.unfocused = false;
    }

    /// Advances the landscape, the hover fades and the opening by one game tick.
    pub fn tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        if !self.unfocused {
            self.intro_ticks = (self.intro_ticks + 1).min(INTRO_TICKS);
        }
        for (fade, hovered) in self.fades.iter_mut().zip(self.hovered) {
            fade.tick(hovered);
        }
    }

    /// Ticks since the opening began, `partial_tick` of the way into the
    /// current one. It stands still while the window lacks the focus.
    fn intro_elapsed(&self, partial_tick: f32) -> f32 {
        let running = self.intro_ticks < INTRO_TICKS && !self.unfocused;
        let partial = if running {
            partial_tick.clamp(0.0, 1.0)
        } else {
            0.0
        };
        f32::from(self.intro_ticks) + partial
    }

    /// The hover level button `index` reaches at the end of this tick.
    #[cfg(test)]
    pub(super) fn fade_level(&self, index: usize) -> f32 {
        self.fades[index].level(1.0)
    }

    /// Draws one frame and returns the entry the player chose. This
    /// screen covers the window itself, so there is never a panorama to draw.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        lang: &Lang,
        info: &TitleInfo<'_>,
    ) -> (Option<TitleOutcome>, Option<PanoramaView>) {
        let viewport = ui.viewport();
        let gui = Gui::new(viewport);
        let layout = modern_title_layout(viewport);
        let brand = info.brand_font;
        let time = self.ticks as f32 + info.partial_tick;
        draw_dusk(ui, time, gui.scale);
        left_shade(ui, viewport);

        let elapsed = self.intro_elapsed(info.partial_tick);
        let logo = LOGO.at(elapsed);
        let (play_in, options_in, quit_in, chrome) = (
            PLAY.at(elapsed),
            OPTIONS.at(elapsed),
            QUIT.at(elapsed),
            CHROME.at(elapsed),
        );
        let art = ui.menu_art().brand;
        let logo_box = lowered(layout.logo, LOGO_RISE, gui.scale, logo);
        let logo_box = scaled(logo_box, LOGO_START_SCALE + (1.0 - LOGO_START_SCALE) * logo);
        wordmark::draw_logo(ui, art.logo, logo_box, logo);
        wordmark::draw_wordmark(ui, brand, layout.wordmark, gui.scale, WORD.at(elapsed));
        draw_text(
            ui,
            brand,
            lang.tr("cindral.title.tagline"),
            (
                layout.tagline.x,
                layout.tagline.y + layout.tagline.height * 0.5,
            ),
            (
                theme::TEXT_SIZE_SMALL * gui.scale,
                theme::with_opacity(theme::TEXT_MUTED, chrome),
                Align::Left,
            ),
        );
        draw_footer(ui, brand, &gui, lang, info.version, chrome);

        ui.push_id("modern_title");
        let levels = self.fades.map(|fade| fade.level(info.partial_tick));
        let play_rect = lowered(layout.play, BUTTON_RISE, gui.scale, play_in);
        let options_rect = lowered(layout.options, BUTTON_RISE, gui.scale, options_in);
        let quit_rect = lowered(layout.quit, BUTTON_RISE, gui.scale, quit_in);
        let play = ModernButton::new(ui.id("play"), play_rect, lang.tr("cindral.title.play"))
            .primary()
            .with_alpha(play_in);
        let options_id = ui.id("options");
        let options = ModernButton::new(options_id, options_rect, lang.tr("cindral.title.options"))
            .with_alpha(options_in);
        let quit =
            ModernButton::new(ui.id("quit"), quit_rect, lang.tr("menu.quit")).with_alpha(quit_in);
        let responses = [
            play.show(ui, brand, gui.scale, levels[0]),
            options.show(ui, brand, gui.scale, levels[1]),
            quit.show(ui, brand, gui.scale, levels[2]),
        ];
        ui.pop_id();

        // The black sheet goes over everything and lifts first.
        let veil = 1.0 - VEIL.at(elapsed);
        if veil > 0.0 {
            ui.draw().rect(viewport, [0.0, 0.0, 0.0, veil]);
        }

        self.hovered = responses.map(|response| response.hovered);
        let outcome = BUTTONS
            .into_iter()
            .zip(responses)
            .find_map(|(outcome, response)| response.clicked.then_some(outcome));
        (outcome, None)
    }
}

/// Darkens the left part of `viewport`, strongest at the edge and fading to
/// nothing, so the column reads over the sky.
fn left_shade(ui: &mut Ui, viewport: Rect) {
    let width = viewport.width * layout::SHADE_SHARE;
    let strip = width / SHADE_STRIPS as f32;
    for index in 0..SHADE_STRIPS {
        let t = (index as f32 + 0.5) / SHADE_STRIPS as f32;
        // Ease out, so the shade does not end on a visible edge.
        let alpha = SHADE_STRENGTH * (1.0 - t) * (1.0 - t);
        // Whole-pixel edges that meet exactly: overlapping strips would
        // draw darker seams.
        let left = (viewport.x + index as f32 * strip).round();
        let right = (viewport.x + (index + 1) as f32 * strip).round();
        let rect = Rect::new(left, viewport.y, right - left, viewport.height);
        ui.draw().rect(rect, [0.0, 0.0, 0.0, alpha]);
    }
}
