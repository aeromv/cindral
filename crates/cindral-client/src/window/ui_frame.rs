// SPDX-License-Identifier: MIT OR Apache-2.0

//! The UI of a frame: the HUD, the open screen and the debug overlays as
//! one draw list.

use std::sync::Arc;
use std::time::Instant;

use crate::scene::entity::cull::{self, CullView};
use cindral_game::inventory::HOTBAR_START;
use cindral_render::{
    chat_input_hit, chat_run_at, chat_scroll_after, gui_scale, ChatInputView, HudState,
};
use cindral_render::{HeartsFlashView, HudSheets, TabValueStyle};
use cindral_ui::menus::ConnectStage;
use cindral_ui::widgets::{death_screen, DeathAction};
use cindral_ui::FontAtlas;
use cindral_ui::{Rect, SlotItem, UiOutput};

use super::menu_screens;
use super::mods_menu;
use super::{App, CARET_BLINK_MS};
use crate::options::Action;
use crate::resources::item_icons::{slot_item, ItemView};
use crate::scene::nametag::{draw_tags_into, place_tags_into};
use crate::screens::achievements::java_string_hash;
use crate::screens::creative::draw::{draw_creative_overlay, CreativeScene};
use crate::screens::creative::layout::CreativeLayout;
use crate::screens::inventory::draw::{draw_inventory_overlay, ScreenFacts};
use crate::screens::menu_flow::{MenuContext, MenuFrame};
use crate::screens::text::Done;
use crate::screens::Screen;
use crate::world_view::WorldView;

/// The corner line of the loading screen.
const LOADING_VERSION: &str = concat!("Cindral ", env!("CARGO_PKG_VERSION"));

/// The `HAT` bit of the skin parts (`EnumPlayerModelParts.HAT`).
const HAT_PART: u8 = 0x40;
/// `EnumPlayerModelParts.CAPE` in the skin parts byte.
const CAPE_PART: u8 = 0x01;

/// The widget data of the nine hotbar slots, for the textured HUD.
fn hotbar_slot_items(
    player_slots: &[Option<cindral_protocol::packets::play::ItemStack>; 45],
    items: ItemView<'_>,
) -> [Option<SlotItem>; 9] {
    std::array::from_fn(|index| {
        player_slots[HOTBAR_START + index]
            .as_ref()
            .map(|stack| slot_item(items, stack))
    })
}

impl App {
    /// Builds one UI frame from the render-side snapshot: the textured HUD and
    /// the hotbar items while a world is shown, and the modal screen on top
    /// when one is open. Returns `None` when there is nothing to draw.
    ///
    /// The frame is built on the render thread during redraw, after the HUD
    /// overlay, so the UI never touches the game thread or its state. The
    /// caller recycles the returned output after the renderer consumed the
    /// draw list.
    pub(super) fn build_ui_frame(&mut self, width: u32, height: u32) -> Option<UiOutput> {
        cindral_core::profile_scope!("build_ui_frame");
        self.portrait = None;
        self.frame.nametags.clear();
        // Only the title screen sets it again below; every other frame,
        // in particular a session's, draws the world.
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_panorama(None);
        }
        self.open_text_screen();
        self.sync_server_icons();
        let mut text_done = None;
        let mut respawn_clicked = false;
        let inventory_facts = self.inventory_facts();
        self.sync_ui_font(width, height);
        // An owned handle: the steps below borrow `self` mutably.
        let font = Arc::clone(self.assets.ui_atlas.as_ref()?);
        let atlas = font.as_ref();
        let sheets = crate::resources::official::hud_sheets(self.assets.gui_atlas.as_ref());
        let screen = self.screen();
        // Without the GUI atlas the hotbar and the status rows are not drawn
        // (no sprite sheets); chat, titles, the sidebar and F3 still are.
        let in_game = self.world_visible();
        if !in_game && !screen.uses_ui() {
            return None;
        }

        let viewport = Rect::new(0.0, 0.0, width as f32, height as f32);
        let input = self.ui_input.take();
        self.ui.begin_frame(viewport, input);
        self.ui.set_widgets_sheet(sheets.widgets);
        self.ui.set_theme(self.options.menu.theme().theme());
        self.ui.set_menu_art(crate::resources::official::menu_art(
            self.assets.gui_atlas.as_ref(),
        ));

        if in_game {
            self.build_hud(atlas, &sheets, viewport, (width, height));
        }
        if self.world.is_some() && in_game {
            // The world keeps drawing behind an inventory screen, name tags included.
            let show_own = self.mods.enabled("own_nickname").is_some()
                && self
                    .world
                    .as_ref()
                    .is_some_and(|world| world.third_person_body(Instant::now()).is_some());
            place_tags_into(
                &self.frame.entities,
                &self.camera,
                (width as f32, height as f32),
                show_own,
                &mut self.frame.placed_tags,
            );
            draw_tags_into(
                &font,
                &self.frame.placed_tags,
                &mut self.frame.tag_texts,
                &mut self.frame.nametags,
            );
        }

        if self.death_screen_visible() {
            let score = self.world.as_ref().map_or(0, |world| world.hud().score);
            let enabled = self.death_buttons_enabled(Instant::now());
            respawn_clicked =
                death_screen(&mut self.ui, atlas, viewport, score, enabled, &self.lang)
                    == DeathAction::Respawn;
        } else {
            text_done = self.draw_screen(screen, atlas, viewport, (width, height), inventory_facts);
        }
        let items = ItemView::new(self.assets.items.as_deref(), self.dials.frames());
        menu_screens::draw_achievement_toast(
            &mut self.ui,
            atlas,
            self.world.as_ref(),
            (&self.lang, items),
        );
        let output = self.ui.end_frame();
        // Control+C and Control+X of a text field.
        if let Some(text) = self.ui.take_clipboard() {
            crate::input::clipboard::write(&text);
        }
        self.audio.sync_volumes(&self.options.sound);
        self.audio
            .play_button_presses(self.ui.take_button_presses());
        if respawn_clicked {
            self.respawn();
        }
        if let Some(done) = text_done {
            self.finish_text_screen(done);
        }
        Some(output)
    }

    /// Draws the HUD of a game in progress: the status rows and the hotbar
    /// (through the HUD cache), the mod widgets, the tab list faces, the F3
    /// screen, the chat line with its hover and its tooltip.
    fn build_hud(
        &mut self,
        atlas: &FontAtlas,
        sheets: &HudSheets,
        viewport: Rect,
        (width, height): (u32, u32),
    ) {
        let world_hud_rev = self.world.as_ref().map_or(0, WorldView::hud_revision);
        if world_hud_rev != self.frame.hud_revision
            || self.frame.hud_chat.as_ref() != Some(&self.options.chat)
        {
            if let Some(world) = self.world.as_ref() {
                self.frame.hud.clone_from(world.hud());
            } else {
                self.frame.hud = HudState::default();
            }
            self.options.chat.apply(&mut self.frame.hud);
            self.frame.hud_revision = world_hud_rev;
            self.frame.hud_chat = Some(self.options.chat.clone());
        }
        let show_tab_list = self.screen == Screen::None
            && !self.container_is_open()
            && self.held(Action::PlayerList);
        // The faces of the skins are only looked up while the tab list shows.
        // As in `GuiPlayerTabOverlay`, the hat layer is drawn only for a player
        // that is in the world and wears it.
        let now_ms = self.frame.tab_hearts.1.elapsed().as_millis() as u64;
        self.frame.tab_hearts.0.set_shown(show_tab_list, now_ms);
        if show_tab_list {
            if let (Some(tab), Some(textures), Some(world)) = (
                self.frame.hud.tab_list.as_mut(),
                self.assets.entity_textures.as_ref(),
                self.world.as_ref(),
            ) {
                // The local player is always in the world for the reference, but
                // the entity list leaves it out in the first person.
                let local = world.local_body();
                let wearing = |part: u8| -> std::collections::HashSet<u128> {
                    self.frame
                        .entities
                        .iter()
                        .chain(local.as_ref())
                        .filter(|entity| entity.flags.skin_parts & part != 0)
                        .filter_map(|entity| entity.uuid.map(u128::from_be_bytes))
                        .collect()
                };
                let (hats, capes) = (wearing(HAT_PART), wearing(CAPE_PART));
                let hearts = &mut self.frame.tab_hearts.0;
                for entry in &mut tab.entries {
                    let hat = hats.contains(&entry.uuid);
                    entry.upside_down &= capes.contains(&entry.uuid);
                    entry.hearts = match (tab.value_style, entry.score) {
                        (Some(TabValueStyle::Hearts), Some(score)) => {
                            let flash = hearts.flash(entry.uuid, score, now_ms, now_ms / 50);
                            Some(HeartsFlashView {
                                display: flash.display,
                                blink: flash.blink,
                            })
                        }
                        _ => None,
                    };
                    entry.face = entry
                        .skin_url
                        .as_deref()
                        .and_then(|url| textures.face(url, hat));
                }
            }
        }
        let chatting = self.screen == Screen::Chat;
        let full_f3 = self.show_f3 && !self.options.video.other.match_f3;
        self.frame.hud.match_f3 = (self.show_f3 && self.options.video.other.match_f3).then(|| {
            (
                self.clock.fps.round() as u32,
                self.clock
                    .metrics_window
                    .distribution()
                    .map(|d| d.fps_1_low.round() as u32),
            )
        });
        let better = self.mods.better_f3();
        let slide = self.f3_slide.step(
            full_f3,
            better.and_then(|better| better.animation),
            self.clock.frame_ms / 1000.0,
        );
        let hidden_entities = if slide.is_some() {
            let view = CullView {
                eye: self.camera.relative_eye(),
                forward: self.camera.forward(),
                half_angle: self.camera.view_cone_half_angle(),
            };
            self.frame
                .entities
                .iter()
                .filter(|entity| cull::out_of_view(entity, view))
                .count()
        } else {
            0
        };
        let debug_f3 = slide.map(|slide| {
            let (mean_allocs, mean_bytes) = self.clock.metrics_window.mean_allocs_per_frame();
            let mut debug = crate::debug::f3::build_live(
                self.renderer.as_ref(),
                self.world.as_ref(),
                &crate::debug::f3::Live {
                    fps: self.clock.fps,
                    cpu: self.cpu.reading(),
                    frame_dist: self.clock.metrics_window.distribution(),
                    mean_allocs_per_frame: mean_allocs as f64,
                    mean_alloc_bytes_per_frame: mean_bytes as f64,
                    video: &self.options.video,
                    display: (width, height),
                    camera: &self.camera,
                    input_latency: self.clock.metrics_window.input_latency(),
                    hidden_entities,
                    better: better.as_ref(),
                    slide,
                },
            );
            if self.mods.enabled("hide_coordinates").is_some() {
                // These F3 fields can disclose a location even without XYZ.
                const PRIVATE_PREFIXES: &[&str] = &[
                    "XYZ:",
                    "Block:",
                    "Chunk:",
                    "Looking at:",
                    "Targeted Block:",
                    "Targeted Fluid:",
                ];
                debug.retain(|line| {
                    !PRIVATE_PREFIXES
                        .iter()
                        .any(|prefix| line.starts_with(prefix))
                });
            }
            debug
        });
        let items = ItemView::new(self.assets.items.as_deref(), self.dials.frames());
        self.frame.hud.hotbar_items = self.world.as_ref().map_or_else(Default::default, |world| {
            hotbar_slot_items(&world.window_view().player_slots, items)
        });
        self.frame.hud.debug_f3 = debug_f3;
        self.frame.hud.chat_open = chatting;
        (self.chat.scroll, self.chat.newest_seen) = chat_scroll_after(
            &self.frame.hud,
            atlas,
            self.chat.scroll,
            self.chat.newest_seen,
        );
        self.frame.hud.chat_scroll = self.chat.scroll;
        self.frame.hud.chat_input = chatting.then(|| ChatInputView {
            text: self.chat.input.text(),
            caret: self.chat.input.caret(),
            selection: self.chat.input.selection(),
            caret_visible: (self.chat.opened.elapsed().as_millis() / CARET_BLINK_MS)
                .is_multiple_of(2),
        });
        // The clock of the cached HUD stands still for a tick, so an unchanged
        // HUD compares equal and is not built again (perf 2, B2).
        self.frame.hud.now = Some(self.hud_cache.clock(Instant::now()));
        self.frame.hud.show_tab_list = show_tab_list;
        self.frame.hud.show_health_number = self.mods.enabled("health_display").is_some();
        let sidebar = self.mods.enabled("hide_scoreboard_scores");
        self.frame.hud.hide_sidebar_scores = sidebar.is_some_and(|mods| mods.bool("hide_scores"));
        self.frame.hud.sidebar_scale = sidebar.map_or(1.0, |mods| mods.number("scale"));
        self.frame.hud.small_boss_bar = self.mods.enabled("small_boss_bar").is_some();
        self.frame.hud.tab_style =
            self.mods
                .enabled("tablist")
                .map_or(Default::default(), |settings| {
                    cindral_render::hud::TabStyle {
                        heads: settings.bool("heads"),
                        ping: match settings.text("ping") {
                            "number" => cindral_render::hud::TabPing::Number,
                            "hidden" => cindral_render::hud::TabPing::Hidden,
                            _ => cindral_render::hud::TabPing::Bars,
                        },
                        opacity: settings.number("opacity"),
                        count: settings.bool("count"),
                    }
                });
        // The mod widgets change with the frame (the fps, the position):
        // they are drawn after the cached HUD, in the same place of the order.
        self.frame.hud.mod_widgets.clear();
        let widgets = mods_menu::hud_widgets(
            self.screen(),
            &self.mods,
            atlas,
            (width, height),
            &self.mod_icons(),
        );
        let gui_height = height as f32 / gui_scale(width, height) as f32;
        let chat_bottom = gui_height - 28.0;
        let chat_right = self.frame.hud.chat_style.width_px() as f32 + 6.0;
        self.frame.hud.chat_hud_clearance = widgets
            .iter()
            .filter(|widget| {
                widget.position[0] < chat_right
                    && widget.position[1] < chat_bottom
                    && widget.position[1] + widget.size(atlas).1 > chat_bottom - 12.0
            })
            .map(|widget| {
                (chat_bottom - widget.position[1] + 3.0)
                    .min(gui_height / 3.0)
                    .ceil() as u32
            })
            .max()
            .unwrap_or(0);
        if self.frame.hud.show_health_number {
            self.frame.hud.chat_hud_clearance = self.frame.hud.chat_hud_clearance.max(14);
        }
        if self.frame.hud.match_f3.is_some() {
            // The widget positions already include the player's HUD layout.
            // Stack below any widgets covering the readout's left-hand lane.
            let mut top = 4_u32;
            loop {
                let next = widgets
                    .iter()
                    .filter(|w| w.position[0] < 112.0 && w.position[1] < top as f32 + 36.0)
                    .map(|w| (w.position[1] + w.size(atlas).1).ceil() as u32 + 3)
                    .filter(|&bottom| bottom > top)
                    .max();
                match next {
                    Some(y) if y + 36 < height / gui_scale(width, height) => top = y,
                    _ => break,
                }
            }
            self.frame.hud.match_f3_top = top;
        }
        self.hud_cache.draw(
            self.ui.draw(),
            &self.frame.hud,
            (width, height),
            (atlas, sheets),
        );
        cindral_ui::mod_widget::draw_mod_widgets(
            self.ui.draw(),
            &widgets,
            gui_scale(width, height) as f32,
            atlas,
        );
        self.chat.hover = chatting
            .then(|| chat_run_at(&self.frame.hud, (width, height), atlas, self.input.pointer))
            .flatten();
        self.chat.line = chatting.then(|| {
            chat_input_hit(
                &self.chat.input.text(),
                (width, height),
                atlas,
                self.input.pointer,
            )
        });
        if let Some(hit) = self.chat.line {
            // The selection follows the pointer while the button is held.
            self.chat.input.drag_to(hit.index);
        }
        let inventory_key = self.options.keys.get(Action::Inventory).label(&self.lang);
        let rows = self
            .chat
            .hover
            .as_ref()
            .and_then(|run| run.hover.as_ref())
            .map(|hover| {
                crate::hud::chat::hover_rows(
                    hover,
                    self.options.controls.advanced_tooltips,
                    self.world.as_ref().map(|world| world.maps().as_ref()),
                    (atlas, &inventory_key),
                )
            })
            .unwrap_or_default();
        let pointer = [self.input.pointer.0, self.input.pointer.1];
        let scale = gui_scale(width, height) as f32;
        cindral_ui::widgets::tooltip::tooltip(&mut self.ui, atlas, viewport, scale, pointer, &rows);
    }

    /// Draws the open screen over the world or the menu background, and
    /// returns how a sign or book screen ended, when it did this frame.
    fn draw_screen(
        &mut self,
        screen: Screen,
        atlas: &FontAtlas,
        viewport: Rect,
        (width, height): (u32, u32),
        inventory_facts: ScreenFacts,
    ) -> Option<Done> {
        match screen {
            Screen::GameMenu => {
                self.menu_action = self.game_menu.show(&mut self.ui, atlas, &self.lang)
            }
            Screen::Options => {
                self.options_menu
                    .screen
                    .set_clock(std::time::Instant::now());
                self.options_menu.outcome = self.options_menu.screen.show(
                    &mut self.ui,
                    atlas,
                    &mut self.options,
                    &self.lang,
                );
            }
            Screen::Creative => {
                if let Some((world, creative)) = self
                    .world
                    .as_ref()
                    .and_then(|world| Some((world, world.creative_view()?)))
                {
                    let scene = CreativeScene {
                        window: world.window_view(),
                        creative,
                        gui_atlas: self.assets.gui_atlas.as_ref(),
                        items: ItemView::new(self.assets.items.as_deref(), self.dials.frames()),
                        // Vanilla toggles every 6 ticks (cursorCounter / 6 % 2).
                        caret_visible: (self.clock.started.elapsed().as_millis() / 300)
                            .is_multiple_of(2),
                        effects: &world.hud().effects,
                        maps: Some(world.maps()),
                    };
                    let layout =
                        CreativeLayout::for_effects(width, height, !scene.effects.is_empty());
                    self.portrait =
                        draw_creative_overlay(&mut self.ui, atlas, viewport, &layout, &scene);
                }
            }
            Screen::Inventory => {
                let wv = self.world.as_ref().map(|w| w.window_view().clone());
                if let Some(wv) = wv {
                    let facts = ScreenFacts {
                        drag: self.inventory_drag_preview(&wv),
                        ..inventory_facts
                    };
                    self.portrait = draw_inventory_overlay(
                        &mut self.ui,
                        atlas,
                        viewport,
                        &wv,
                        self.assets.gui_atlas.as_ref(),
                        ItemView::new(self.assets.items.as_deref(), self.dials.frames()),
                        &facts,
                    );
                }
            }
            Screen::Sign | Screen::Book => {
                let caret =
                    (self.clock.started.elapsed().as_millis() / CARET_BLINK_MS).is_multiple_of(2);
                let done = self.text_screens.draw(
                    &mut self.ui,
                    atlas,
                    viewport,
                    self.assets.gui_atlas.as_ref(),
                    caret,
                    &self.lang,
                );
                return done;
            }
            Screen::Title
            | Screen::Loading
            | Screen::ServerList
            | Screen::ServerEdit
            | Screen::ConfirmDelete
            | Screen::Accounts
            | Screen::Connecting
            | Screen::Disconnected
            | Screen::Stats
            | Screen::Achievements
            | Screen::Mods => {
                let stats = self.world.as_ref().map_or(&[][..], WorldView::stats);
                let mut mods_view = mods_menu::view_for(
                    screen,
                    (&self.mods, &self.lang),
                    (atlas, (width, height)),
                    &self.mod_icons(),
                );
                mods_view.cards_layout = self.options.menu.mods_cards;
                if let Some(card) = mods_view
                    .cards
                    .iter_mut()
                    .find(|card| card.id == "dynamic_lights")
                {
                    use crate::options::video_sections::OffFastFancy;
                    let choice = self.options.video.dynamic_lights;
                    card.enabled = choice != OffFastFancy::Off;
                    if let Some(cindral_ui::menus::SettingView {
                        control: cindral_ui::menus::SettingControl::Choice { selected, .. },
                        ..
                    }) = card.settings.first_mut()
                    {
                        *selected = OffFastFancy::ALL
                            .iter()
                            .position(|value| *value == choice)
                            .unwrap_or(0);
                    }
                }
                let inventory_key = self.options.keys.get(Action::Inventory).label(&self.lang);
                let version_line = self.version_line();
                let now = std::time::Instant::now();
                let loading_fraction = self.splash.advance(now);
                let loading_opacity = if screen == Screen::Loading {
                    Some(1.0)
                } else {
                    self.splash.fade(now)
                };
                let loading = loading_opacity.map(|opacity| cindral_ui::menus::LoadingView {
                    fraction: loading_fraction,
                    step: self.splash.progress.step().label(),
                    version: LOADING_VERSION,
                    opacity,
                });
                let update_state = self.updater.as_ref().map(crate::updater::Updater::state);
                let update = update_state.as_ref().and_then(|state| {
                    use crate::updater::UpdateState;
                    match state {
                        UpdateState::Idle => None,
                        UpdateState::Available { version } => {
                            Some(cindral_ui::menus::UpdateView::Available { version })
                        }
                        UpdateState::Downloading(done) => {
                            Some(cindral_ui::menus::UpdateView::Downloading(*done))
                        }
                        UpdateState::Restarting => Some(cindral_ui::menus::UpdateView::Restarting),
                        UpdateState::Failed(_) => Some(cindral_ui::menus::UpdateView::Failed),
                    }
                });
                let context = MenuContext {
                    stats_revision: self.world.as_ref().map_or(0, WorldView::stats_revision),
                    stats_loading: self.world.as_ref().is_some_and(WorldView::stats_loading),
                    items: ItemView::new(self.assets.items.as_deref(), self.dials.frames()),
                    inventory_key: &inventory_key,
                    player_hash: java_string_hash(&self.args.name),
                    version: &version_line,
                    connect_stage: self
                        .world
                        .as_ref()
                        .map_or(ConnectStage::Connecting, WorldView::connect_stage),
                    stats,
                    panorama: self.panorama,
                    title_style: self.title_style(),
                    brand_font: self.assets.brand_atlas.as_ref().unwrap_or(atlas),
                    mods: &mods_view,
                    loading,
                    update,
                };
                self.menu.set_over_world(self.world_visible());
                let shown = self
                    .menu
                    .show(screen, &mut self.ui, atlas, &self.lang, &context);
                let MenuFrame { command, panorama } = shown;
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.set_panorama(panorama);
                }
                self.menu_command = command;
            }
            Screen::PackPrompt => self
                .server_pack
                .show_prompt(&mut self.ui, atlas, &self.lang),
            Screen::Chat if self.chat.link.is_some() => {
                use cindral_ui::menus::{link_prompt, LinkAnswer};
                let url = self.chat.link.as_ref().unwrap();
                if let Some(answer) = link_prompt(
                    &mut self.ui,
                    atlas,
                    self.assets.brand_atlas.as_ref().unwrap_or(atlas),
                    &self.lang,
                    url.host_str().unwrap_or_default(),
                    url.as_str(),
                ) {
                    let url = self.chat.link.take().unwrap();
                    match answer {
                        LinkAnswer::Always => {
                            if !self
                                .options
                                .multiplayer
                                .trusted_links
                                .iter()
                                .any(|link| link == url.as_str())
                            {
                                self.options.multiplayer.trusted_links.push(url.to_string());
                            }
                            self.options.chat.links_prompt = false;
                            self.save_options();
                            Self::visit_chat_link(&url);
                        }
                        LinkAnswer::Open => Self::visit_chat_link(&url),
                        LinkAnswer::Copy => crate::input::clipboard::write(url.as_str()),
                        LinkAnswer::Cancel => {}
                    }
                }
            }
            Screen::None | Screen::Chat => {}
        }
        None
    }
}
