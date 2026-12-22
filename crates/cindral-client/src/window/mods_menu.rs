// SPDX-License-Identifier: MIT OR Apache-2.0

//! Window glue of the mods menu: the key bound to [`Action::Mods`] (right Shift
//! by default) that opens and closes the menu, the keys it takes, the blur it
//! puts over the game and the changes it makes, HUD widgets included.
//!
//! The screen is drawn by `MenuFlow` (see `screens/menu_flow/mods.rs`) and laid out in
//! `cindral_ui::menus::mods`; the blur is applied by the renderer.

use std::time::Instant;

use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{Key, KeyCode};

use cindral_builtin_mods::{CombatInfo, KeyState, MAX_EFFECTS};
use cindral_core::lang::Lang;
use cindral_render::ModWidgetView;
use cindral_ui::menus::{ModsOutcome, ModsView};
use cindral_ui::FontAtlas;

use super::App;
use crate::game::GameEvent;
use crate::mods::hud::mod_widget_views;
use crate::mods::hud_editor;
use crate::mods::icons::ModIcons;
use crate::mods::menu;
use crate::mods::runtime::{FrameInput, ModsRuntime};
use crate::options::{Action, Binding};
use crate::resources::item_icons::ItemView;
use crate::screens::menu_flow::MenuFlow;
use crate::screens::Screen;

/// How blurred the game behind the current screen is, `0.0` to `1.0`: the
/// mods menu blurs it (and the blur fades in while the menu opens).
pub(super) fn background_blur(screen: Screen, menu: &MenuFlow) -> f32 {
    match screen {
        Screen::Mods => menu.mods_blur(),
        _ => 0.0,
    }
}

/// The mod widgets the HUD draws. The mods menu draws them itself, where the
/// player drags them, so the HUD leaves them out while it is open.
pub(super) fn hud_widgets(
    screen: Screen,
    mods: &ModsRuntime,
    font: &FontAtlas,
    display: (u32, u32),
    icons: &ModIcons<'_>,
) -> Vec<ModWidgetView> {
    if screen == Screen::Mods {
        Vec::new()
    } else {
        mod_widget_views(mods.hud_widgets(), font, display, icons)
    }
}

/// What the mods menu lists and the HUD widgets it lets the player move: built
/// only while it is open, because it is rebuilt every frame and no other screen
/// reads it.
pub(super) fn view_for(
    screen: Screen,
    (mods, lang): (&ModsRuntime, &Lang),
    (font, display): (&FontAtlas, (u32, u32)),
    icons: &ModIcons<'_>,
) -> ModsView {
    if screen == Screen::Mods {
        let mut hud = hud_editor::build(mods.registry(), lang, font, display, icons);
        hud.history = mods.history_state();
        let mut view = ModsView {
            hud,
            ..menu::build(mods.registry(), lang)
        };
        mods.pictures().fill(&mut view, mods.registry(), icons);
        view
    } else {
        ModsView::default()
    }
}

impl App {
    /// What the pictures of the mod widgets are made from this frame: the
    /// inventory of the session, the item resources and the GUI textures.
    pub(super) fn mod_icons(&self) -> ModIcons<'_> {
        let world = self.world.as_ref();
        ModIcons {
            slots: world.map(|world| &world.window_view().player_slots[..]),
            selected: world.map_or(0, |world| world.hud().selected_slot),
            items: Some(ItemView::new(
                self.assets.items.as_deref(),
                self.dials.frames(),
            )),
            gui_atlas: self.assets.gui_atlas.as_ref(),
        }
    }

    /// The key bound to [`Action::Mods`] (right Shift by default, the left one
    /// stays the sneak key) opens the mods menu over a game and closes it
    /// again. Sneak takes priority in gameplay if both share a key. A
    /// printable binding remains available to the menu's type-to-search.
    pub(super) fn take_mods_shortcut(&mut self, event: &KeyEvent, code: KeyCode) -> bool {
        let binding = Binding::Key(code);
        let applies = self.options.keys.get(Action::Mods) == binding
            && self.session.is_some()
            && !self.death_screen_visible()
            && mods_shortcut_allowed(
                self.screen(),
                self.options.keys.get(Action::Sneak) == binding,
                matches!(event.logical_key, Key::Character(_) | Key::Dead(_)),
            );
        if !applies {
            return false;
        }
        match (self.screen(), event.state, event.repeat) {
            (Screen::None, ElementState::Pressed, false) => self.toggle_mods_menu(),
            (Screen::Mods, ElementState::Pressed, false) => self.input.mods_close_pending = true,
            (Screen::Mods, ElementState::Released, _)
                if std::mem::take(&mut self.input.mods_close_pending) =>
            {
                self.toggle_mods_menu();
            }
            _ => {}
        }
        true
    }

    /// Feeds the built-in mods once per frame with what the window knows.
    pub(super) fn update_mods(&mut self, now: Instant) {
        let eye = self.camera.eye();
        let (hud, slots) = match self.world.as_ref() {
            Some(world) => (Some(world.hud()), Some(&world.window_view().player_slots)),
            None => (None, None),
        };
        let (armor, held) = slots.map_or(Default::default(), |slots| {
            let selected = hud.map_or(0, |hud| hud.selected_slot);
            crate::mods::facts::equipment(slots, selected)
        });
        let ammo = if self.mods.enabled("item_counter").is_some() {
            slots.map_or(Default::default(), |slots| {
                crate::mods::facts::ammo_context(slots, hud.map_or(0, |hud| hud.selected_slot))
            })
        } else {
            Default::default()
        };
        self.mods.update(&FrameInput {
            now_ms: u64::try_from(now.duration_since(self.clock.started).as_millis())
                .unwrap_or(u64::MAX),
            fps: self.clock.fps.round() as u32,
            frame_ms: self.clock.frame_ms,
            eye: [eye.x, eye.y, eye.z],
            yaw_radians: self.camera.yaw,
            pitch_radians: self.camera.pitch,
            sprinting: self.held(Action::Sprint),
            movement: self
                .world
                .as_ref()
                .map_or([false; 4], |world| world.movement()),
            ping_ms: hud.and_then(|hud| hud.ping_ms),
            keys: KeyState {
                forward: self.held(Action::Forward),
                left: self.held(Action::Left),
                back: self.held(Action::Back),
                right: self.held(Action::Right),
                jump: self.held(Action::Jump),
                attack: self.held(Action::Attack),
                use_item: self.held(Action::Use),
            },
            combat: hud.map_or(CombatInfo::default(), |hud| CombatInfo {
                hits: hud.combat.0,
                hurts: hud.combat.1,
            }),
            armor,
            held,
            effects: hud.map_or([None; MAX_EFFECTS], |hud| {
                crate::mods::facts::effects(&hud.active_effects)
            }),
            local_time: Some(crate::mods::facts::local_time()),
            ammo,
        });
    }

    /// Opens the mods menu over the game, or closes it when it is open.
    fn toggle_mods_menu(&mut self) {
        let next = if self.screen == Screen::Mods {
            Screen::None
        } else {
            // "Cancel" of the HUD editor goes back to the state of now.
            self.mods.begin_edit();
            Screen::Mods
        };
        self.set_screen(next);
    }

    /// Applies a change the player made on the mods menu (a switch, a setting,
    /// a HUD widget dropped, resized or reset) and saves the options when it
    /// went through, never for the frames of a drag. A change the registry
    /// refuses (a mod or setting that does not exist) is logged and dropped.
    pub(super) fn apply_mods_change(&mut self, change: &ModsOutcome) {
        use crate::options::video_sections::OffFastFancy;
        use cindral_ui::menus::ModValue;
        // Video preferences own this value. The menu card mirrors it, including
        // edits made in Video Settings after the Mods menu was last open.
        let current = self.options.video.dynamic_lights;
        let lights = match change {
            ModsOutcome::Toggle { id, enabled } if id == "dynamic_lights" => Some(if *enabled {
                OffFastFancy::Fast
            } else {
                OffFastFancy::Off
            }),
            ModsOutcome::Set {
                id,
                key,
                value: ModValue::Text(value),
            } if id == "dynamic_lights" && key == "quality" => match value.as_str() {
                "off" => Some(OffFastFancy::Off),
                "fast" => Some(OffFastFancy::Fast),
                "fancy" => Some(OffFastFancy::Fancy),
                _ => None,
            },
            ModsOutcome::ResetSettings { id } if id == "dynamic_lights" => Some(OffFastFancy::Off),
            _ => None,
        };
        if let Some(lights) = lights {
            if current != lights {
                self.options.video.dynamic_lights = lights;
                self.save_options();
            }
            return;
        }
        match self.mods.apply_change(change) {
            Ok(true) => {
                self.options.mods = self.mods.config();
                self.save_options();
                self.send_legacy_animations();
                self.send_scene_mods();
            }
            Ok(false) => {}
            Err(error) => tracing::warn!(%error, "ignored a change of the mods menu"),
        }
    }

    pub(super) fn send_scene_mods(&self) {
        let extra = self
            .mods
            .enabled("impact")
            .map(|settings| ((settings.number("density") - 1.0) * 16.0).round() as u8);
        self.send_event(GameEvent::ImpactDensity(extra));
        let clear = self
            .mods
            .enabled("custom_environment")
            .is_some_and(|settings| settings.text("weather") == "clear");
        self.send_event(GameEvent::ClearOverworldWeather(clear));
        self.send_event(GameEvent::WorldEditCui(
            self.mods
                .enabled("worldedit_cui")
                .map(|_| crate::game::cui::CuiPaint {
                    colors: [0xff8a4b, 0xe89b70, 0x54dcdb, 0xf5b25c, 0xd09afc],
                    grid: None,
                }),
        ));
    }

    /// Tells the game thread which 1.7 animations to run (ADR-0079).
    pub(super) fn send_legacy_animations(&self) {
        self.send_event(GameEvent::LegacyAnimations(self.mods.legacy_animations()));
    }

    /// Hands a key to the mods menu. Escape closes it from the list; on the
    /// settings page it goes to the UI, which steps back to the list.
    pub(super) fn handle_mods_key(&mut self, event: &KeyEvent) {
        let Some(code) = self.text_key_code(event) else {
            return;
        };
        if code == KeyCode::Escape {
            let fresh = event.state == ElementState::Pressed && !event.repeat;
            match escape_target(self.menu.mods_can_go_back()) {
                Some(screen) if fresh => self.set_screen(screen),
                Some(_) => {}
                None if fresh => self.ui_input.key(code, event.state, event.text.as_deref()),
                None => {}
            }
            return;
        }
        self.ui_input.key(code, event.state, event.text.as_deref());
    }
}

fn mods_shortcut_allowed(screen: Screen, is_sneak: bool, types_text: bool) -> bool {
    match screen {
        Screen::None => !is_sneak,
        Screen::Mods => !types_text,
        _ => false,
    }
}

/// The screen Escape leads to from the mods menu, or `None` when the key is
/// the UI's: the list and the settings pages handle it themselves, to step back
/// before the menu closes.
fn escape_target(can_go_back: bool) -> Option<Screen> {
    (!can_go_back).then_some(Screen::None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mods_shortcut_preserves_sneaking_and_text_input() {
        assert!(mods_shortcut_allowed(Screen::None, false, false));
        assert!(!mods_shortcut_allowed(Screen::None, true, false));
        assert!(!mods_shortcut_allowed(Screen::Chat, false, false));
        assert!(!mods_shortcut_allowed(Screen::Inventory, false, false));
        assert!(!mods_shortcut_allowed(Screen::Mods, false, true));
        assert!(mods_shortcut_allowed(Screen::Mods, false, false));
    }

    /// Regression: Escape on the settings page closed the whole menu because
    /// the window took it before the UI.
    #[test]
    fn escape_steps_back_inside_the_menu_before_it_closes() {
        assert_eq!(escape_target(true), None, "the UI goes back a page");
        assert_eq!(escape_target(false), Some(Screen::None));
    }

    #[test]
    fn the_hud_leaves_the_mod_widgets_to_the_open_mods_menu() {
        let mut mods = ModsRuntime::new(&crate::options::ModsOptions::default());
        // The mod is on and has run once, so it has a line to draw.
        assert!(mods.registry_mut().set_enabled("fps", true).is_ok());
        mods.update(&FrameInput {
            fps: 60,
            ..FrameInput::default()
        });
        let font = FontAtlas::fallback();
        let on_hud = hud_widgets(Screen::None, &mods, &font, (800, 600), &ModIcons::default());
        assert!(!on_hud.is_empty(), "the HUD draws it in the game");
        assert!(
            hud_widgets(Screen::Mods, &mods, &font, (800, 600), &ModIcons::default()).is_empty()
        );
    }
}
