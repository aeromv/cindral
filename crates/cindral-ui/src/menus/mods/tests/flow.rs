// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests of the page flow: landing, list, settings, and the way back.

use super::*;
use crate::menus::common::testing::click_at;

fn escape() -> UiInput {
    UiInput::new(vec![InputEvent::KeyPressed(Key::Escape)])
}

#[test]
fn the_menu_opens_on_the_landing_page_not_the_list() {
    let mut screen = ModsScreen::new();
    assert!(
        !screen.can_go_back(),
        "the landing is the root: Escape closes"
    );
    let names = texts(&mut screen, &view());
    assert!(!has_text(&names, "FPS"), "the cards are not shown yet");
}

#[test]
fn the_mods_button_opens_the_list() {
    let mut screen = ModsScreen::new();
    let button = landing_layout(VIEWPORT).mods;
    assert_eq!(show(&mut screen, click_at(button)), None);
    assert!(!screen.can_go_back());
    assert!(has_text(&texts(&mut screen, &view()), "Coordinates"));
}

#[test]
fn the_cross_of_the_landing_closes_the_menu() {
    let cross = landing_layout(VIEWPORT).close;
    assert_eq!(
        show(&mut ModsScreen::new(), click_at(cross)),
        Some(ModsOutcome::Close)
    );
}

#[test]
fn the_cross_of_the_panel_closes_the_menu() {
    let cross = mods_layout(VIEWPORT).close;
    assert_eq!(
        show(&mut on_list(), click_at(cross)),
        Some(ModsOutcome::Close)
    );
}

#[test]
fn escape_walks_back_one_page_at_a_time() {
    let mut screen = on_settings_page();
    assert_eq!(show(&mut screen, escape()), None);
    assert_eq!(screen.page, Page::List);
    assert!(has_text(&texts(&mut screen, &view()), "Coordinates"));
    // On the list the window handles Escape and closes the menu.
    assert!(!screen.can_go_back());
}

/// Regression: Escape on the settings page closed the whole menu because the
/// window took it before the UI.
#[test]
fn a_page_whose_mod_vanished_goes_back_to_the_list() {
    let mut screen = on_settings_page();
    let mut gone = view();
    gone.cards.remove(0);
    assert_eq!(show_view(&mut screen, &gone, escape()), None);
    assert_eq!(screen.page, Page::List);
}

#[test]
fn reopening_restores_the_displayed_navigation_without_replaying_it() {
    let mut screen = on_settings_page();
    screen.tab = 1;
    screen.query = "fps".into();
    screen.only_enabled = true;
    screen.scroll = 64.0;
    screen.settings_scroll = 16.0;
    screen.motion.glide("scroll", 48.0, true);
    screen.motion.glide("settings_scroll", 12.0, true);

    screen.suspend();
    screen.resume();

    assert_eq!(screen.page, Page::Settings("fps".into()));
    assert_eq!(screen.entered, screen.page);
    assert_eq!(screen.query, "fps");
    assert_eq!(screen.tab, 1);
    assert!(screen.only_enabled);
    assert_eq!((screen.scroll, screen.settings_scroll), (48.0, 12.0));
    assert_eq!(screen.motion.row(8), (1.0, 0.0));
    assert_eq!(screen.motion.glide("scroll", screen.scroll, false), 48.0);
}
