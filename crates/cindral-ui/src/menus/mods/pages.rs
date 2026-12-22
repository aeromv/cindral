// SPDX-License-Identifier: MIT OR Apache-2.0

//! The panel pages of the mods menu: the list of cards and the settings of one
//! mod, in a panel with the bar of categories and the cross that closes the menu
//! along its top.

use cindral_core::lang::Lang;

use crate::context::Ui;
use crate::geom::Rect;
use crate::icons::Icon;
use crate::modern::theme::{self, with_opacity};
use crate::modern::{
    measure_text, search_field, toggle, Align, ModernButton, SliderDrag, TOGGLE_HEIGHT,
    TOGGLE_WIDTH,
};
use crate::text::FontAtlas;

use super::button::icon_button;
use super::card::CardAction;
use super::layout::{mods_layout, ModsLayout};
use super::list::{layout_scroll, list, wheel_scrolled};
use super::picture::{picture, wrapped};
use super::scrollbar::{draw_scroll_bar, scroll_input, BarGrab};
use super::search::{visible, ALL_TAB};
use super::segmented::segmented;
use super::settings_panel::{content_height, row_count, settings_panel};
use super::style::{
    bordered, hover_level, outline, Paint, DESC_SIZE, FIELD_BORDER, LABEL_SIZE, PANEL, PANEL_RIM,
    SURFACE_1, TITLE_SIZE, TOGGLE_SCALE,
};
use super::topbar::BarAction;
use super::view::{ModCardView, ModsOutcome, ModsView};
use super::{ModsScreen, Page, BLINK_TICKS};

/// Height of the picture on the settings page of a mod, in GUI units, and the
/// most of its column it may take.
const PICTURE_HEIGHT: f32 = 104.0;
const PICTURE_SHARE: f32 = 0.5;
/// Lines the description of a mod may take there.
const ABOUT_LINES: usize = 4;

impl ModsScreen {
    /// The mod whose settings page is open, if it still exists.
    pub(super) fn open_card<'v>(&self, view: &'v ModsView) -> Option<&'v ModCardView> {
        let Page::Settings(id) = &self.page else {
            return None;
        };
        view.cards.iter().find(|card| card.id == *id)
    }

    /// Opens the settings page of the mod `id`, scrolled to the top.
    pub(super) fn open_settings(&mut self, id: String) {
        self.page = Page::Settings(id);
        self.reset_settings_view();
    }

    /// Puts the settings page back at its top with no drag in progress.
    pub(super) fn reset_settings_view(&mut self) {
        self.settings_scroll = 0.0;
        self.motion.settle("settings_scroll");
        self.drag = SliderDrag::default();
        self.bar = BarGrab::default();
    }

    /// The panel with its bar and cross, and the page inside it.
    /// The cross closes the menu.
    pub(super) fn panel_page(
        &mut self,
        ui: &mut Ui,
        (game, brand): (&FontAtlas, &FontAtlas),
        lang: &Lang,
        view: &ModsView,
    ) -> Option<ModsOutcome> {
        let layout = mods_layout(ui.viewport());
        let paint = Paint {
            brand,
            game,
            scale: layout.scale,
        };
        bordered(ui, layout.panel, paint.scale, (PANEL, PANEL_RIM));
        let open = self.open_card(view);
        let active = open.map_or(self.tab, |card| card.category + 1);
        let action = self.topbar(ui, paint, (lang, view, &layout), active);

        let close_id = ui.id("close");
        let close_fade = hover_level(ui, layout.close);
        let close = icon_button(
            ui,
            brand,
            (close_id, layout.close),
            (Icon::Close, paint.scale, close_fade),
        );
        let page = match open {
            Some(card) => self.settings_page(ui, paint, lang, &layout, card),
            None => self.list_page(ui, paint, lang, view, &layout),
        };
        if close.clicked {
            return Some(ModsOutcome::Close);
        }
        match action {
            Some(BarAction::Select(tab)) => {
                self.tab = tab;
                self.scroll = 0.0;
                self.motion.settle("scroll");
                if matches!(self.page, Page::Settings(_)) {
                    self.page = Page::List;
                    self.reset_settings_view();
                }
                None
            }
            Some(BarAction::EditHud) => {
                self.open_editor();
                None
            }
            None => page,
        }
    }

    /// Draws the line under the page: `text`, or how to leave the page.
    fn footer(ui: &mut Ui, paint: Paint<'_>, layout: &ModsLayout, text: Option<&str>, hint: &str) {
        let line = layout.footer;
        let middle = line.y + line.height * 0.5;
        let hint_width = measure_text(paint.brand, hint, LABEL_SIZE * paint.scale);
        let faint = (
            LABEL_SIZE,
            with_opacity(theme::TEXT_MUTED, 0.8),
            Align::Right,
        );
        paint.text(ui, hint, (line.right(), middle), faint);
        if let Some(text) = text {
            let room = line.width - hint_width - 10.0 * paint.scale;
            paint.fitted(ui, text, (line.x, middle, room), (DESC_SIZE, theme::TEXT));
        }
    }

    /// The search box, the All / Enabled control, the cards, and what the
    /// pointed one does.
    pub(super) fn list_page(
        &mut self,
        ui: &mut Ui,
        paint: Paint<'_>,
        lang: &Lang,
        view: &ModsView,
        layout: &ModsLayout,
    ) -> Option<ModsOutcome> {
        let on = view.cards.iter().filter(|card| card.enabled).count();
        let count = format!("{on} {}", lang.tr("cindral.mods.enabled"));
        if layout.count.width > 0.0 {
            let at = (
                layout.count.right(),
                layout.count.y + layout.count.height * 0.5,
            );
            let muted = (DESC_SIZE, theme::TEXT_MUTED, Align::Right);
            paint.text(ui, &count, at, muted);
        }

        let blink_on = (self.blink / BLINK_TICKS).is_multiple_of(2);
        let placeholder = lang.tr("cindral.mods.search");
        let fields = (&mut self.query, placeholder);
        if search_field(
            ui,
            paint.brand,
            layout.search,
            fields,
            (paint.scale, blink_on),
        ) {
            self.scroll = 0.0;
            self.motion.settle("scroll");
        }
        outline(ui, layout.search, paint.scale, FIELD_BORDER);
        let filters = [
            lang.tr("cindral.mods.filter.all"),
            lang.tr("cindral.mods.filter.enabled"),
        ];
        let selected = usize::from(self.only_enabled);
        if let Some(chosen) = segmented(ui, paint, layout.filter, &filters, selected) {
            self.only_enabled = chosen == 1;
            self.scroll = 0.0;
            self.motion.settle("scroll");
        }

        let shown = visible(view, (&self.query, self.tab), self.only_enabled);
        let modes = [
            lang.tr("cindral.mods.layout.list"),
            lang.tr("cindral.mods.layout.cards"),
        ];
        if let Some(chosen) = segmented(
            ui,
            paint,
            layout.mode,
            &modes,
            usize::from(view.cards_layout),
        ) {
            if (chosen == 1) != view.cards_layout {
                self.scroll = layout_scroll(
                    view,
                    &shown,
                    self.tab == ALL_TAB,
                    layout.list.width / paint.scale,
                    self.motion.position("scroll").unwrap_or(self.scroll),
                );
                self.motion.settle("scroll");
                self.bar = BarGrab::default();
                return Some(ModsOutcome::Layout(chosen == 1));
            }
        }

        let empty = lang.tr("cindral.mods.empty");
        let (clicked, pointed) = list(
            ui,
            paint,
            layout.list,
            (view, &shown, self.tab == ALL_TAB),
            (&mut self.scroll, empty),
            (&mut self.motion, &mut self.bar),
        );
        let about = pointed
            .and_then(|index| view.cards.get(index))
            .map(|card| card.description.as_str())
            .filter(|_| view.cards_layout);
        Self::footer(ui, paint, layout, about, lang.tr("cindral.mods.hint"));
        let clicked = clicked?;
        match clicked.action {
            CardAction::Toggle(enabled) => Some(ModsOutcome::Toggle {
                id: clicked.id,
                enabled,
            }),
            CardAction::OpenSettings => {
                self.open_settings(clicked.id);
                None
            }
        }
    }

    /// The back button, the mod with its picture, and its settings rows.
    pub(super) fn settings_page(
        &mut self,
        ui: &mut Ui,
        paint: Paint<'_>,
        lang: &Lang,
        layout: &ModsLayout,
        card: &ModCardView,
    ) -> Option<ModsOutcome> {
        let back = back_button(ui, paint, lang, layout);
        let flipped = self.mod_column(ui, paint, lang, layout, card);
        Self::footer(
            ui,
            paint,
            layout,
            None,
            lang.tr("cindral.mods.settings.hint"),
        );

        let area = layout.detail;
        let reset = if card.settings.is_empty() {
            false
        } else {
            let id = ui.id("reset_settings");
            let rect = layout.reset;
            let label = lang.tr("cindral.mods.settings.reset");
            ModernButton::new(id, rect, label)
                .show(ui, paint.brand, paint.scale, hover_level(ui, rect))
                .clicked
        };
        let edit = if card.settings.is_empty() {
            let empty = lang.tr("cindral.mods.no_settings");
            let at = (area.x + area.width * 0.5, area.y + 12.0 * paint.scale);
            let muted = (theme::TEXT_SIZE_BODY, theme::TEXT_MUTED, Align::Center);
            paint.text(ui, empty, at, muted);
            None
        } else {
            let height = content_height(row_count(&card.settings));
            self.settings_scroll = wheel_scrolled(ui, area, height, self.settings_scroll);
            self.settings_scroll =
                scroll_input(ui, area, height, self.settings_scroll, &mut self.bar);
            // The page glides to where the wheel sent it, and follows the thumb at once.
            let max_offset = (height - area.height / paint.scale).max(0.0);
            let shown = self
                .motion
                .glide(
                    "settings_scroll",
                    self.settings_scroll,
                    self.bar.is_active(),
                )
                .clamp(0.0, max_offset);
            let drag = (&mut self.drag, shown);
            let scope = (card.id.as_str(), &mut self.motion);
            let edit = settings_panel(ui, paint, area, &card.settings, drag, scope);
            draw_scroll_bar(ui, area, height, shown, (self.bar, &mut self.motion));
            edit
        };
        if back {
            self.page = Page::List;
            self.reset_settings_view();
            return None;
        }
        if let Some(enabled) = flipped {
            return Some(ModsOutcome::Toggle {
                id: card.id.clone(),
                enabled,
            });
        }
        if reset {
            self.drag = SliderDrag::default();
            return Some(ModsOutcome::ResetSettings {
                id: card.id.clone(),
            });
        }
        edit.map(|(key, value)| ModsOutcome::Set {
            id: card.id.clone(),
            key,
            value,
        })
    }

    /// The column of the mod: its picture, which follows the settings beside
    /// it, its name, what it does and its switch. Returns the state the switch
    /// asks for.
    fn mod_column(
        &mut self,
        ui: &mut Ui,
        paint: Paint<'_>,
        lang: &Lang,
        layout: &ModsLayout,
        card: &ModCardView,
    ) -> Option<bool> {
        let scale = paint.scale;
        let column = layout.mod_header;
        let (level, speed) = self
            .motion
            .level(&format!("switch/{}", card.id), card.enabled);
        let on = self.motion.hover(&format!("on/{}", card.id), card.enabled);
        ui.draw().notched_rect(column, scale, SURFACE_1);
        let pad = 3.0 * scale;
        let frame = Rect::new(
            column.x + pad,
            column.y + pad,
            column.width - 2.0 * pad,
            (PICTURE_HEIGHT * scale).min(column.height * PICTURE_SHARE),
        );
        picture(ui, paint, frame, card, on);

        let left = column.x + 8.0 * scale;
        let room = column.right() - 8.0 * scale - left;
        let name_y = frame.bottom() + 12.0 * scale;
        let name = (TITLE_SIZE, theme::TEXT);
        paint.fitted(ui, &card.name, (left, name_y, room), name);
        let about = (DESC_SIZE, theme::TEXT_MUTED, ABOUT_LINES);
        let about_at = (left, name_y + 13.0 * scale, room);
        wrapped(ui, paint, &card.description, about_at, about);

        let height = TOGGLE_HEIGHT * TOGGLE_SCALE * scale;
        let switch = Rect::new(
            left,
            column.bottom() - height - 8.0 * scale,
            TOGGLE_WIDTH * TOGGLE_SCALE * scale,
            height,
        );
        let state = if card.enabled {
            ("cindral.mods.state.enabled", theme::TEXT)
        } else {
            ("cindral.mods.state.disabled", theme::TEXT_MUTED)
        };
        let state_at = (switch.right() + 6.0 * scale, switch.y + switch.height * 0.5);
        let state_ink = (theme::TEXT_SIZE_BODY, state.1, Align::Left);
        paint.text(ui, lang.tr(state.0), state_at, state_ink);

        ui.push_id("mod");
        let switch_id = ui.id("switch");
        let look = (hover_level(ui, switch), level, speed);
        let flipped = toggle(ui, switch_id, switch, card.enabled, look);
        ui.pop_id();
        flipped
    }
}

/// The button that leads back to the list; whether it was clicked.
fn back_button(ui: &mut Ui, paint: Paint<'_>, lang: &Lang, layout: &ModsLayout) -> bool {
    let id = ui.id("back");
    let rect = layout.back;
    ModernButton::new(id, rect, lang.tr("cindral.mods.back"))
        .show(ui, paint.brand, paint.scale, hover_level(ui, rect))
        .clicked
}
