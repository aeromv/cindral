// SPDX-License-Identifier: MIT OR Apache-2.0

//! Windowed client: the winit event loop, the player camera, the chunk
//! upload and the HUD.
//!
//! The render thread owns the window, the GPU resources and the
//! [`WorldView`], which interpolates the camera and drives the mesh workers.
//! It never mutates the world and never blocks: the camera, the HUD and the
//! chunk snapshots arrive over the bounded channels of the game thread
//! (ADR-0005, ADR-0013).

use std::sync::Arc;
use std::time::Instant;

use cindral_core::lang::Lang;
use cindral_render::{Camera, Overlay, Renderer};
use cindral_ui::game_menu::{GameMenu, GameMenuAction};
use cindral_ui::menus::PanoramaTextures;
use cindral_ui::Ui;
use winit::event_loop::{ControlFlow, EventLoop};
use winit::window::Window;

use crate::args::Args;
use crate::audio_bridge::AudioBridge;
use crate::debug::cpu_split::CpuSplit;
use crate::debug::spike_ring::SpikeRing;
use crate::discord::Presence;
use crate::error::ClientError;
use crate::game::Session;
use crate::hud::cache::HudCache;
use crate::hud::dials::DialAnimator;
use crate::input::ui::UiInputTranslator;
use crate::language;
use crate::mods::runtime::ModsRuntime;
use crate::mods::zoom::Zoom;
use crate::options::{self, Options};
use crate::resources::entity_icons::EntityIcons;
use crate::scene::item_world::WorldItems;
use crate::screens::anvil_field::AnvilField;
use crate::screens::creative::input::CreativeInput;
use crate::screens::enchant_book::BookClock;
use crate::screens::inventory::input::InventoryInput;
use crate::screens::menu_flow::{MenuCommand, MenuFlow};
use crate::screens::portrait::Spot;
use crate::screens::text::TextScreens;
use crate::screens::Screen;
use crate::world_view::WorldView;

mod state;
use state::{Assets, ChatUi, FrameClock, FrameScratch, InputTracking, OptionsMenu, PendingPresses};

mod binding_input;
mod chat_control;
mod creative_window;
mod death;
mod debug_chords;
mod font_sync;
mod handler;
mod hotbar_scroll;
mod inventory_control;
mod keyboard;
mod menu_screens;
mod mods_menu;
mod options_control;
mod player_input;
mod redraw;
mod screen_state;
mod server_pack;
mod server_pack_control;
mod session_control;
mod startup;
#[cfg(test)]
mod tests;
mod ui_frame;

/// The render distance `--view-distance` has when it is not given. Any other
/// value on the command line overrides the saved option.
const CLI_DEFAULT_VIEW_DISTANCE: u8 = 8;

/// How long the chat caret stays on, then off, in milliseconds (6 ticks).
const CARET_BLINK_MS: u128 = 300;

/// Runs the windowed client until the user closes the window.
///
/// # Errors
/// Window/event-loop creation, network thread startup, or renderer
/// initialization failure. Runtime draw failures are surfaced the same way
/// after the event loop returns.
pub fn run(mut args: Args) -> Result<(), ClientError> {
    let options_path = options::default_path();
    let recovery_marker = options_path
        .as_deref()
        .map(|path| path.with_file_name("renderer-recovery"));
    let recovery = recovery_marker
        .as_ref()
        .is_some_and(|path| std::fs::remove_file(path).is_ok());
    let mut options = options_path
        .as_deref()
        .map(Options::load)
        .unwrap_or_default();
    // The first start (no options file yet) tunes the video settings to the
    // machine and keeps them, so the player starts on a smooth game.
    let first_start = options_path.as_deref().is_some_and(|path| !path.exists());
    if first_start && args.preset.is_none() {
        options::machine::tuned_preset().apply(&mut options.video);
        if let Some(path) = options_path.as_deref() {
            if let Err(error) = options.save(path) {
                tracing::warn!(%error, "could not save the tuned options");
            }
        }
    }
    // A preset named on the command line wins over the saved options.
    if let Some(preset) = args.preset {
        preset.apply(&mut options.video);
    }
    if let Some(percent) = args.render_scale {
        options.video.render_scale = percent;
    }
    // A render distance typed on the command line wins over the saved one.
    if args.view_distance != CLI_DEFAULT_VIEW_DISTANCE {
        options.video.render_distance = args.view_distance;
        options.clamp();
    }
    // Before anything else is built: the asset thread is the longest chain of
    // the start-up, so every millisecond it starts earlier is one the title
    // screen appears earlier.
    if recovery {
        options::VideoPreset::Low.apply(&mut options.video);
        options.video.fullscreen = false;
        args.width = args.width.min(960);
        args.height = args.height.min(540);
        args.backend = None;
    }
    let loader = startup::AssetLoader::spawn(&args, &options);
    let lang = Arc::new(language::load(&options.language.code));
    language::install(Arc::clone(&lang));
    let event_loop = EventLoop::new().map_err(|error| ClientError::Window(error.to_string()))?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new(
        args,
        options,
        if recovery { None } else { options_path },
        lang,
        loader,
    )?;
    app.recovery_marker = if recovery { None } else { recovery_marker };
    app.recovery_active = recovery;
    if recovery {
        app.menu.set_splash(app.lang.tr("cindral.recovery.active"));
    }
    event_loop
        .run_app(&mut app)
        .map_err(|error| ClientError::Window(error.to_string()))?;
    if let Some(error) = app.exit_error {
        return Err(ClientError::Window(error));
    }
    Ok(())
}

struct App {
    args: Args,
    /// The Discord Rich Presence, kept in line with the screen every loop turn.
    discord: Presence,
    /// What the last frame gathered from the world, kept to reuse its buffers.
    frame: FrameScratch,
    /// Where the CPU time of a frame goes, for F3.
    cpu: CpuSplit,
    /// The slow frames, kept when `CINDRAL_SPIKES` is set (perf 3, P3-0c).
    spikes: Option<SpikeRing>,
    /// The zoom of the Zoom mod.
    zoom: Zoom,
    /// Whether the window has the focus; without it the frame rate is capped low.
    focused: bool,
    /// The built HUD, kept while it does not change.
    hud_cache: HudCache,
    /// The user's options: video, mouse, chat and the key bindings.
    options: Options,
    /// The language every UI text comes from (ADR-0039); also installed as
    /// the shared current language for the other threads.
    lang: Arc<Lang>,
    /// The options screen, where it was opened from and how its edits are saved.
    options_menu: OptionsMenu,
    /// The audio thread and its handle; silent with `--no-audio` or without
    /// downloaded assets (P11-E).
    audio: AudioBridge,
    /// Whether the window was made visible (after its first frame).
    window_shown: bool,
    /// The loading screen's progress and its fade into the title screen.
    splash: crate::resources::load_progress::Splash,
    /// The frame times of the minute, summed up in the log.
    stutters: crate::debug::stutter::StutterLog,
    /// One line per frame over 100 ms, with the stage that took the time.
    hitches: crate::debug::stutter::HitchLog,
    /// The download of the game files on the first launch, while it runs.
    first_run: Option<crate::first_run::FirstRun>,
    /// The check for a newer Cindral and its install; `None` in scripted
    /// runs (`--no-audio`).
    updater: Option<crate::updater::Updater>,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    /// The uploaded title panorama, when the user's assets provide it.
    panorama: Option<PanoramaTextures>,
    camera: Camera,
    overlay: Overlay,
    show_overlay: bool,
    /// What the keyboard and the mouse hold now, and the last input sent.
    input: InputTracking,
    /// The camera, clock, chunk meshing and HUD of the game; created with
    /// the renderer, once the terrain textures are bound (ADR-0012, ADR-0013).
    world: Option<WorldView>,
    /// The play session; `None` on the title screen and the server list
    /// (ADR-0044). Started by `connect`, dropped by `disconnect`.
    session: Option<Session>,
    /// The menu screens and their data: the server book, the pings, the
    /// dialogs (ADR-0044).
    menu: MenuFlow,
    /// The presses not handed to the game thread yet.
    presses: PendingPresses,
    /// When the death screen opened; `None` while the player lives.
    death_started: Option<Instant>,
    /// The screen that owns the keyboard and the mouse (ADR-0017). A server
    /// container shows the inventory screen without setting this field, see
    /// [`App::screen`].
    screen: Screen,
    /// The chat line: what is typed, the history, the scroll and the hover.
    chat: ChatUi,
    /// Turns the mouse and keys on the creative screen into game events.
    creative_input: CreativeInput,
    /// Whether a server container was displayed on the previous frame.
    container_was_open: bool,
    /// The immediate-mode context, owned by the render thread.
    ui: Ui,
    /// Whether the vanilla F3 text screen is shown (toggled by F3).
    show_f3: bool,
    /// The slide of the Better F3 screen.
    f3_slide: crate::debug::better_f3::F3Slide,
    /// Whether a chord was used since F3 went down; then its release leaves
    /// the text screen as it is.
    f3_chord_used: bool,
    /// Whether the entity hitboxes are drawn (F3 + B).
    show_hitboxes: bool,
    /// Whether the chunk borders are drawn (F3 + G).
    show_chunk_borders: bool,
    /// The menu shown while [`Screen::GameMenu`] is current.
    game_menu: GameMenu,
    /// The entry the player clicked in the last UI frame, applied by `redraw`.
    menu_action: Option<GameMenuAction>,
    /// What the player did on a menu screen in the last UI frame, applied by
    /// `redraw`.
    menu_command: Option<MenuCommand>,
    /// The winit events waiting for the next UI frame.
    ui_input: UiInputTranslator,
    /// Turns the mouse and keys on the inventory screen into slot clicks.
    inventory_input: InventoryInput,
    /// The fonts, atlases and textures loaded for the session.
    assets: Assets,
    /// The favicon revision of the menus the GUI atlas was last grown for
    /// (`u64::MAX` after the atlas was replaced).
    server_icons_revision: u64,
    /// The compass and clock frames of the bound block array.
    dials: DialAnimator,
    /// The dropped-item geometry of the frame, kept for its buffers.
    world_items: WorldItems,
    /// The held item of the inventory portrait, kept for its buffers.
    portrait_items: WorldItems,
    /// The sign boards and text laid out in earlier frames.
    sign_cache: crate::scene::block_entity::SignCache,
    /// The resource packs a background reload is reading.
    pack_reload: Option<PackReload>,
    /// The skull and banner icons drawn into the icon atlas.
    entity_icons: EntityIcons,
    /// Where the inventory screen put the player model in the last frame.
    portrait: Option<Spot>,
    /// The book of the enchanting table screen while it is open.
    screen_book: Option<BookClock>,
    /// The name field of the anvil screen.
    anvil_field: AnvilField,
    /// The open book or sign screen.
    text_screens: TextScreens,
    /// The resource pack the connected server offered (NET-11).
    server_pack: server_pack_control::ServerPackRuntime,
    /// The timing of the displayed frames.
    clock: FrameClock,
    /// The Crowd Mode option at work.
    crowd: crate::scene::crowd::CrowdMode,
    /// The built-in mods (ADR-0065).
    mods: ModsRuntime,
    /// When the memory shown by the Memory mod was read (milliseconds since
    exit_error: Option<String>,
    recovery_marker: Option<std::path::PathBuf>,
    recovery_active: bool,
    pending_account_join: Option<crate::servers::ServerAddress>,
}

/// A resource reload reading the packs on its own thread.
struct PackReload {
    loaded: std::sync::mpsc::Receiver<(
        crate::resources::terrain::TerrainTextures,
        crate::resources::game_files::GameFiles,
        Vec<crate::resources::custom_animations::CustomAnimation>,
    )>,
    /// Another reload was asked for meanwhile; it starts once this one lands.
    again: bool,
}
