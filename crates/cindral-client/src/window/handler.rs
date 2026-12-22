// SPDX-License-Identifier: MIT OR Apache-2.0

//! The winit event loop handler of the app.

use std::sync::Arc;
use std::time::{Duration, Instant};

use cindral_render::Renderer;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, DeviceEvents};
use winit::window::{Fullscreen, Window};

use super::chat_control::CHAT_WHEEL_ROWS;
use super::startup::upload_sky_textures;
use super::App;
use crate::discord::Status;
use crate::error::ClientError;
use crate::resources::game_files::GameFiles;
use crate::resources::ui_font::{self};
use crate::screens::Screen;

/// The window title: the product name and the crate version, so a
/// screenshot or a bug report tells the build at a glance.
const WINDOW_TITLE: &str = concat!("Cindral ", env!("CARGO_PKG_VERSION"));

impl ApplicationHandler for App {
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(spikes) = &self.spikes {
            tracing::info!(target: "cindral::spikes", "{}", spikes.report());
        }
    }
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.renderer.is_some() {
            return;
        }
        let fullscreen_mode = self
            .options
            .video
            .fullscreen
            .then_some(Fullscreen::Borderless(None));
        let attributes = Window::default_attributes()
            .with_title(if self.recovery_active {
                format!(
                    "{WINDOW_TITLE} — {}",
                    self.lang.tr("cindral.recovery.active")
                )
            } else {
                WINDOW_TITLE.to_owned()
            })
            .with_window_icon(window_icon())
            // Shown by the first drawn frame (the splash), so the GPU start
            // never shows as a black window.
            .with_visible(false)
            .with_fullscreen(fullscreen_mode)
            .with_inner_size(LogicalSize::new(
                f64::from(self.args.width),
                f64::from(self.args.height),
            ));
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                self.exit_error = Some(format!("create window: {error}"));
                event_loop.exit();
                return;
            }
        };
        let surface_size = window.inner_size();
        self.resize(surface_size.width, surface_size.height);
        // The resolutions of the Display page.
        if let Some(monitor) = window.current_monitor() {
            crate::options::display_modes::set(monitor.video_modes().map(|mode| {
                let size = mode.size();
                (size.width, size.height)
            }));
        }

        let backends = match self.args.backend.as_deref() {
            Some("dx12") | Some("directx12") => {
                tracing::info!("Selected graphics backend explicitly: DirectX 12");
                wgpu::Backends::DX12
            }
            Some("vulkan") | Some("vk") => {
                tracing::info!("Selected graphics backend explicitly: Vulkan");
                wgpu::Backends::VULKAN
            }
            Some(other) => {
                tracing::warn!(
                    backend = other,
                    "Unknown backend selection; falling back to all backends"
                );
                wgpu::Backends::all()
            }
            // Direct3D 12 on Windows: the Vulkan driver of Intel's integrated
            // GPUs crashed the client (igvk64.dll) and lost the device on
            // some machines, and GL is slower. Elsewhere every backend.
            None if cfg!(windows) && !self.recovery_active => {
                tracing::info!("Graphics backend selection: DirectX 12 (Windows default)");
                wgpu::Backends::DX12
            }
            None => {
                tracing::info!("Graphics backend selection: auto (all backends enabled)");
                wgpu::Backends::all()
            }
        };

        let mut descriptor = wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(
            event_loop.owned_display_handle(),
        ));
        descriptor.backends = backends;
        descriptor.flags = cindral_render::instance_flags();
        let instance = wgpu::Instance::new(descriptor);
        let mut renderer = match Renderer::new_windowed(instance, window.clone()) {
            Ok(renderer) => renderer,
            Err(error) => {
                if let Some(path) = &self.recovery_marker {
                    if let Err(marker_error) = std::fs::write(path, []) {
                        tracing::warn!(%marker_error, "could not schedule graphics recovery");
                    }
                }
                self.exit_error = Some(error.to_string());
                event_loop.exit();
                return;
            }
        };

        // Upload the initial fallback atlas immediately so the first loading/UI frame can be presented
        match ui_font::install(&mut renderer, &self.assets.font.atlas) {
            Ok(installed) => {
                self.assets.ui_atlas = Some(Arc::new(installed.atlas));
                self.hud_cache.invalidate();
            }
            Err(error) => {
                self.exit_error = Some(ClientError::FontAtlas(error).to_string());
                event_loop.exit();
                return;
            }
        }
        self.assets.brand_atlas = ui_font::install_brand(&mut renderer);
        // The brand art (the logo of the splash) before the game files load.
        let brand_only = crate::resources::official::grow_atlas(None, &[]);
        super::startup::upload_gui_atlas(&mut renderer, Some(&brand_only));
        self.assets.gui_atlas = Some(brand_only);

        // Minimal procedural fallback setup & sky textures for instant responsive frame
        renderer.use_procedural_blocks();
        // The packs are not loaded yet: the jar's sky until they are.
        upload_sky_textures(&mut renderer, &GameFiles::jar_only());

        self.renderer = Some(renderer);
        self.window = Some(window.clone());
        event_loop.listen_device_events(DeviceEvents::Always);
        window.request_redraw();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                self.save_options();
                event_loop.exit();
            }
            WindowEvent::Resized(size) => self.resize(size.width, size.height),
            WindowEvent::KeyboardInput { event, .. } => self.handle_key(event_loop, event),
            WindowEvent::ModifiersChanged(modifiers) => {
                self.input.ctrl_held = modifiers.state().control_key();
                self.input.shift_held = modifiers.state().shift_key();
                self.ui_input.modifiers(modifiers.state());
                let state = modifiers.state();
                self.inventory_input
                    .set_modifiers(state.shift_key(), state.control_key());
                self.creative_input
                    .set_modifiers(state.shift_key(), state.control_key());
            }
            WindowEvent::CursorMoved { position, .. } => {
                // Keep the pointer current even while the UI is closed: a key
                // can open a screen before the next mouse movement, and the
                // first click must use the physical cursor, not the initial
                // origin.
                self.input.pointer = (position.x as f32, position.y as f32);
                self.ui_input.pointer_moved(position);
                self.inventory_pointer(position);
                self.creative_pointer(position);
                if !self.screen().uses_ui()
                    && self.chat.link.is_none()
                    && !self.death_screen_visible()
                {
                    self.ui_input.clear();
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if state == ElementState::Released {
                    self.release_button(button);
                }
                let screen = self.screen();
                if self.capture_mouse_binding(screen, state, button) {
                    // The button became the binding that was waiting for one.
                } else if self.chat.link.is_some() {
                    self.ui_input.pointer_button(state, button);
                } else if screen.uses_ui() || self.death_screen_visible() {
                    self.ui_input.pointer_button(state, button);
                    self.inventory_button(state, button);
                    self.creative_button(state, button);
                } else if screen.blocks_game_input() {
                    if screen == Screen::Chat && button == MouseButton::Left {
                        match state {
                            ElementState::Pressed => self.chat_press(),
                            ElementState::Released => self.chat.input.release(),
                        }
                    }
                } else {
                    self.handle_game_mouse(state, button);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if self.chat.link.is_some() {
                    return;
                }
                if self.screen().uses_ui() || self.death_screen_visible() {
                    self.ui_input.wheel(delta);
                    self.creative_wheel(delta);
                } else if self.screen == Screen::Chat && self.chat.link.is_none() {
                    // A notch scrolls seven rows, one with Shift held
                    // (GuiScreen.handleMouseInput in the reference).
                    let notches = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(position) => position.y as f32 / 20.0,
                    };
                    let rows = if notches > 0.0 {
                        CHAT_WHEEL_ROWS
                    } else if notches < 0.0 {
                        -CHAT_WHEEL_ROWS
                    } else {
                        0
                    };
                    self.scroll_chat(rows);
                } else {
                    // With the zoom key held the wheel changes the zoom; else, in a
                    // running game, it scrolls the hotbar.
                    if !self.scroll_zoom(delta) {
                        self.scroll_hotbar(delta);
                    }
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                if self.screen().uses_ui() {
                    self.ui_input.text(&text);
                } else if self.screen == Screen::Chat && self.chat.link.is_none() {
                    self.chat.input.insert(&text);
                }
            }
            // Coming back to a game with no screen open takes the mouse again,
            // so the player moves at once. The loss of the focus let it go;
            // an open screen (inventory, menu, death screen) keeps the pointer
            // free as before.
            WindowEvent::Focused(true) => {
                self.focused = true;
                self.options_menu.pack_scan.due = None;
                self.options_menu.video_applier.set_focused(
                    true,
                    &self.options.video,
                    self.window.as_deref(),
                );
                if self.session.is_some()
                    && self.screen() == Screen::None
                    && !self.death_screen_visible()
                {
                    self.capture_mouse(true);
                }
            }
            WindowEvent::Focused(false) => {
                self.focused = false;
                self.options_menu.video_applier.set_focused(
                    false,
                    &self.options.video,
                    self.window.as_deref(),
                );
                // A fullscreen game left in the background would show through a
                // transparent taskbar, so it goes to the taskbar instead.
                if let Some(window) = self.window.as_ref().filter(|w| w.fullscreen().is_some()) {
                    window.set_minimized(true);
                }
                self.input.keys.clear();
                self.input.mods_close_pending = false;
                self.input.buttons.clear();
                self.capture_mouse(false);
                self.ui_input.clear();
            }
            WindowEvent::RedrawRequested => {
                self.redraw(event_loop);
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        if let DeviceEvent::MouseMotion { delta } = event {
            if self.input.mouse_captured
                && !self.screen().blocks_game_input()
                && !self.death_screen_visible()
            {
                // A positive delta moves the mouse to the right and down; the
                // game logic turns right and looks down with it. The motion
                // is turned into a look once a frame, in whole pixels.
                self.input.mouse.add(delta);
                self.input.last_time = Instant::now();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.discord
            .show(Status::of(self.screen(), self.session.is_some()));
        self.poll_first_run();
        // A started update closes the game; the new one opens by itself.
        if self
            .updater
            .as_ref()
            .is_some_and(|updater| updater.state() == crate::updater::UpdateState::Restarting)
        {
            self.save_options();
            event_loop.exit();
            return;
        }
        let now = Instant::now();
        self.poll_pack_catalog(now);
        if now + Duration::from_micros(500) >= self.clock.next_frame {
            if !self.window_shown && self.window.is_some() {
                // A hidden window gets no paint message on Windows: the first
                // frame is drawn from here, and it shows the window.
                self.redraw(event_loop);
            } else if let Some(window) = &self.window {
                window.request_redraw();
            }
            event_loop.set_control_flow(ControlFlow::Poll);
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.clock.next_frame));
        }
    }
}

/// The Cindral logo in the title bar and the taskbar.
fn window_icon() -> Option<winit::window::Icon> {
    const PNG: &[u8] = include_bytes!("../../../../packaging/windows/window-icon.png");
    let mut decoder = png::Decoder::new(std::io::Cursor::new(PNG));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut rgba).ok()?;
    rgba.truncate(frame.buffer_size());
    winit::window::Icon::from_rgba(rgba, frame.width, frame.height).ok()
}

#[cfg(test)]
mod tests {
    use super::WINDOW_TITLE;

    #[test]
    fn window_title_is_product_name_and_version() {
        assert_eq!(
            WINDOW_TITLE,
            format!("Cindral {}", env!("CARGO_PKG_VERSION"))
        );
    }
}
