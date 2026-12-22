// SPDX-License-Identifier: MIT OR Apache-2.0

//! The video options of `GuiVideoSettings`: render distance, field of view,
//! frame-rate cap, graphics, clouds, particles, smooth lighting, GUI scale,
//! brightness, view bobbing, mipmaps, vsync, fullscreen, block alternatives
//! and entity shadows.
//!
//! Defaults and ranges follow MCP `GameSettings`, except the render distance,
//! which goes up to 32 chunks as in OptiFine (ADR-0089). Which of them drive
//! the renderer and which are only stored is listed in `docs/parity.md`. How
//! each one is shown and applied is described by `video_spec`.

use cindral_render::CloudMode;
use serde::{Deserialize, Deserializer, Serialize};

use super::video_sections::{
    lenient, AnimationOptions, DetailOptions, OffFastFancy, OtherOptions, PerformanceOptions,
    QualityOptions, RainChoice, TreesChoice,
};

/// The render distance range, in chunks. Vanilla stops at 16; OptiFine, and
/// Cindral (ADR-0089), go to 32. A server sends no more than its own view
/// distance, so the extra range only matters where the server allows it.
pub const RENDER_DISTANCE: std::ops::RangeInclusive<u8> = 2..=32;
/// The field-of-view range, in degrees.
pub const FOV: std::ops::RangeInclusive<f32> = 30.0..=110.0;
/// The frame-rate cap range; the top value means "unlimited".
pub const MAX_FPS: std::ops::RangeInclusive<u32> = 10..=260;
/// The frame-rate cap value that disables the limiter.
pub const UNLIMITED_FPS: u32 = 260;
/// The highest `particles` value (minimal).
pub const MAX_PARTICLE_SETTING: u8 = 2;
/// The highest `clouds` value (fancy); `0` is off and `1` fast.
pub const MAX_CLOUD_SETTING: u8 = 2;
/// The highest `smooth_lighting` value (maximum); `0` is off, `1` minimum.
pub const MAX_SMOOTH_LIGHTING: u8 = 2;
/// The highest `gui_scale` value (large); `0` is auto, `1` small, `2` normal.
pub const MAX_GUI_SCALE: u8 = 3;
/// The mipmap level range (`GameSettings.Options.MIPMAP_LEVELS`).
pub const MIPMAP_LEVELS: std::ops::RangeInclusive<u8> = 0..=4;
/// The render distance below which vanilla draws no clouds
/// (`GameSettings.func_181147_e`).
pub const MIN_CLOUD_DISTANCE: u8 = 4;

/// `display` as `(width, height)`, or `None` for the desktop resolution.
#[must_use]
pub fn display_size(display: &str) -> Option<(u32, u32)> {
    let (width, height) = display.split_once('x')?;
    Some((width.trim().parse().ok()?, height.trim().parse().ok()?))
}

/// The render scale range, in percent of the window resolution.
pub const RENDER_SCALE: std::ops::RangeInclusive<u8> = 25..=100;
/// The step of the render scale slider, in percent.
pub const RENDER_SCALE_STEP: u8 = 5;

/// The most mesh threads the options accept.
pub const MAX_MESH_THREADS: u8 = 32;

/// The video options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoOptions {
    /// How many chunks around the player are requested and drawn.
    pub render_distance: u8,
    /// The vertical field of view, in degrees.
    pub fov: f32,
    /// The frame-rate cap; [`UNLIMITED_FPS`] means no cap.
    pub max_fps: u32,
    /// Fancy graphics instead of fast (`GameSettings.fancyGraphics`): it
    /// selects the precipitation and the screen overlays.
    pub fancy_graphics: bool,
    /// `GameSettings.clouds`: `0` off, `1` fast, `2` fancy. A file written
    /// before the setting had three states holds a boolean, read as off or
    /// fancy.
    #[serde(deserialize_with = "cloud_setting")]
    pub clouds: u8,
    /// `GameSettings.particleSetting`: 0 all, 1 decreased, 2 minimal.
    pub particles: u8,
    /// `GameSettings.ambientOcclusion` ("Smooth Lighting"): 0 off, 1
    /// minimum, 2 maximum.
    pub smooth_lighting: u8,
    /// `GameSettings.guiScale`: 0 auto, 1 small, 2 normal, 3 large.
    pub gui_scale: u8,
    /// `GameSettings.gammaSetting` ("Brightness"), `0.0` moody to `1.0`
    /// bright.
    pub gamma: f32,
    /// `GameSettings.viewBobbing`.
    pub view_bobbing: bool,
    /// Whether the field of view follows the player: wider while sprinting,
    /// flying or under a speed effect, narrower while drawing a bow
    /// (`EntityRenderer.getFOVModifier` times `AbstractClientPlayer.getFovModifier`).
    /// Off, it stays at the `fov` option. Not in vanilla 1.8, which always
    /// does it.
    pub dynamic_fov: bool,
    /// `GameSettings.mipmapLevels`, `0..=4`.
    pub mipmap_levels: u8,
    /// `GameSettings.enableVsync`.
    pub vsync: bool,
    /// `GameSettings.fullScreen`.
    pub fullscreen: bool,
    /// `GameSettings.allowBlockAlternatives`.
    pub block_alternatives: bool,
    /// `GameSettings.field_181151_V` ("Entity Shadows").
    pub entity_shadows: bool,
    /// Threads that mesh the chunks: `0` picks all cores but one (at least one),
    /// anything else is used as given, up to [`MAX_MESH_THREADS`].
    pub mesh_threads: u8,
    /// Whether the sections hidden behind solid terrain are skipped (the
    /// cave visibility graph of ADR-0062). Off draws every section in the
    /// frustum, which is only useful to compare.
    pub cave_culling: bool,
    /// The resolution of the world, in percent of the window
    /// (`Renderer::set_render_scale`); the hand and the HUD stay sharp. Not
    /// vanilla: OptiFine calls it Render Quality. An integrated GPU spends
    /// most of a frame filling pixels, so this is its biggest FPS lever.
    pub render_scale: u8,
    /// The screen resolution in fullscreen, as `"1600x900"`; empty keeps the
    /// desktop resolution. A lower one switches the monitor to it and
    /// stretches the picture: fewer pixels to fill, more FPS. The window
    /// itself ignores it.
    pub display: String,
    /// Whether Alt+Tab out of a fullscreen game at another resolution
    /// gives the desktop its own resolution back (the game takes its own
    /// again when it comes back).
    pub alt_tab_desktop: bool,
    /// Light carried by entities (OptiFine's Dynamic Lights): a held torch,
    /// a burning mob. Off is vanilla; Fast updates the light less often than
    /// Fancy.
    pub dynamic_lights: OffFastFancy,
    /// `[video.details]`. The subsections come last: TOML writes plain
    /// values before tables.
    #[serde(deserialize_with = "lenient")]
    pub details: DetailOptions,
    /// `[video.quality]`.
    #[serde(deserialize_with = "lenient")]
    pub quality: QualityOptions,
    /// `[video.animations]`.
    #[serde(deserialize_with = "lenient")]
    pub animations: AnimationOptions,
    /// `[video.performance]`.
    #[serde(deserialize_with = "lenient")]
    pub performance: PerformanceOptions,
    /// `[video.other]`.
    #[serde(deserialize_with = "lenient")]
    pub other: OtherOptions,
}

/// Reads the cloud setting as a number, or as the boolean of the files that
/// predate the fast/fancy/off cycle.
fn cloud_setting<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u8, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Flag(bool),
        Level(u8),
    }
    Ok(match Stored::deserialize(deserializer)? {
        Stored::Flag(false) => 0,
        Stored::Flag(true) => MAX_CLOUD_SETTING,
        Stored::Level(level) => level,
    })
}

impl VideoOptions {
    /// The particle setting these options select.
    #[must_use]
    pub fn particle_setting(&self) -> cindral_game::particles::ParticleSetting {
        cindral_game::particles::ParticleSetting::from_index(self.particles)
    }

    /// The cloud version these options select. Like vanilla, a render
    /// distance under [`MIN_CLOUD_DISTANCE`] draws none.
    #[must_use]
    pub fn cloud_mode(&self) -> CloudMode {
        if self.render_distance < MIN_CLOUD_DISTANCE {
            return CloudMode::Off;
        }
        match self.clouds {
            0 => CloudMode::Off,
            1 => CloudMode::Fast,
            _ => CloudMode::Fancy,
        }
    }

    /// Puts the numbers of this section back in their ranges; a value that
    /// is not a number returns to its default.
    pub(super) fn clamp(&mut self) {
        let defaults = Self::default();
        self.render_distance = self
            .render_distance
            .clamp(*RENDER_DISTANCE.start(), *RENDER_DISTANCE.end());
        self.max_fps = self.max_fps.clamp(*MAX_FPS.start(), *MAX_FPS.end());
        self.mesh_threads = self.mesh_threads.min(MAX_MESH_THREADS);
        self.render_scale = self
            .render_scale
            .clamp(*RENDER_SCALE.start(), *RENDER_SCALE.end());
        self.particles = self.particles.min(MAX_PARTICLE_SETTING);
        self.clouds = self.clouds.min(MAX_CLOUD_SETTING);
        self.smooth_lighting = self.smooth_lighting.min(MAX_SMOOTH_LIGHTING);
        self.gui_scale = self.gui_scale.min(MAX_GUI_SCALE);
        self.mipmap_levels = self
            .mipmap_levels
            .clamp(*MIPMAP_LEVELS.start(), *MIPMAP_LEVELS.end());
        self.fov = if self.fov.is_finite() {
            self.fov.clamp(*FOV.start(), *FOV.end())
        } else {
            defaults.fov
        };
        self.gamma = if self.gamma.is_finite() {
            self.gamma.clamp(0.0, 1.0)
        } else {
            defaults.gamma
        };
        self.details.clamp();
        self.performance.clamp();
    }
}

impl Default for VideoOptions {
    fn default() -> Self {
        Self {
            render_distance: 8,
            fov: 70.0,
            max_fps: 120,
            fancy_graphics: true,
            clouds: MAX_CLOUD_SETTING,
            particles: 0,
            smooth_lighting: MAX_SMOOTH_LIGHTING,
            gui_scale: 2,
            gamma: 0.0,
            view_bobbing: true,
            dynamic_fov: true,
            mipmap_levels: *MIPMAP_LEVELS.end(),
            vsync: true,
            fullscreen: false,
            block_alternatives: true,
            entity_shadows: true,
            mesh_threads: 0,
            cave_culling: true,
            render_scale: *RENDER_SCALE.end(),
            display: String::new(),
            alt_tab_desktop: true,
            dynamic_lights: OffFastFancy::Off,
            details: DetailOptions::default(),
            quality: QualityOptions::default(),
            animations: AnimationOptions::default(),
            performance: PerformanceOptions::default(),
            other: OtherOptions::default(),
        }
    }
}

/// A set of video options for a kind of machine, picked on the first start
/// from the graphics device or asked for with `--preset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoPreset {
    /// For a machine without a GPU (software rasterizer) or a very weak one:
    /// render distance 6, flat lighting, no clouds, minimal particles, fast
    /// graphics, no entity shadows.
    Low,
    /// For an integrated GPU: render distance 8, minimum smooth lighting,
    /// fast clouds, decreased particles.
    Medium,
    /// The reference defaults.
    High,
    /// For PvP on any machine: render distance 4, no frame cap and no vsync,
    /// flat lighting, no clouds, decreased particles.
    Pvp,
}

impl VideoPreset {
    /// The preset a first start picks for a machine with a GPU of `kind`,
    /// `threads` CPU threads and `ram_gb` gigabytes of memory (`None` when
    /// unknown). A weak machine gets the PvP preset, which keeps the frame
    /// rate high where it matters; a strong one keeps the reference look.
    #[must_use]
    pub fn for_machine(
        kind: cindral_render::AdapterKind,
        threads: usize,
        ram_gb: Option<u32>,
    ) -> Self {
        use cindral_render::AdapterKind;
        let weak_cpu = threads <= 4;
        let little_ram = ram_gb.is_some_and(|gb| gb < 8);
        match kind {
            AdapterKind::Software => Self::Low,
            AdapterKind::Integrated if weak_cpu || little_ram => Self::Pvp,
            AdapterKind::Integrated => Self::Medium,
            AdapterKind::Discrete | AdapterKind::Other if weak_cpu || little_ram => Self::Medium,
            AdapterKind::Discrete | AdapterKind::Other => Self::High,
        }
    }

    /// Reads `low`, `medium`, `high` or `pvp`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "pvp" => Some(Self::Pvp),
            _ => None,
        }
    }

    /// Every preset, from the lightest to the richest, then the PvP one.
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Pvp];

    /// The name [`Self::parse`] reads.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Pvp => "pvp",
        }
    }

    /// The preset `video` is set to, `None` once an option it covers differs.
    #[must_use]
    pub fn of(video: &VideoOptions) -> Option<Self> {
        Self::ALL.into_iter().find(|preset| {
            let mut set = video.clone();
            preset.apply(&mut set);
            set == *video
        })
    }

    /// Sets the options this preset is about; the others (FOV, brightness,
    /// GUI scale, fullscreen) are left as they are.
    pub fn apply(self, video: &mut VideoOptions) {
        let high = VideoOptions::default();
        let (distance, lighting, clouds, particles) = match self {
            Self::Low => (6, 0, 0, MAX_PARTICLE_SETTING),
            Self::Medium => (8, 1, 1, 1),
            Self::Pvp => (4, 0, 0, 1),
            Self::High => (12, high.smooth_lighting, high.clouds, high.particles),
        };
        video.render_distance = distance;
        video.smooth_lighting = lighting;
        video.clouds = clouds;
        video.particles = particles;
        let light = matches!(self, Self::Low | Self::Pvp);
        video.fancy_graphics = !light;
        video.entity_shadows = !light;
        video.block_alternatives = !light;
        video.mipmap_levels = if light { 2 } else { high.mipmap_levels };
        video.render_scale = if self == Self::Low {
            50
        } else {
            high.render_scale
        };
        video.vsync = self != Self::Pvp && high.vsync;
        video.max_fps = if self == Self::Pvp {
            UNLIMITED_FPS
        } else {
            high.max_fps
        };
        video.dynamic_lights = OffFastFancy::Off;
        // What follows the graphics setting follows this preset with it.
        video.details.trees = if light {
            TreesChoice::Fast
        } else {
            TreesChoice::default()
        };
        video.details.rain = if light {
            RainChoice::Fast
        } else {
            RainChoice::default()
        };
        video.details.smooth_biomes = !light;
        video.quality.connected_textures = if light {
            OffFastFancy::Off
        } else {
            OffFastFancy::Fast
        };
        video.animations.void_particles = !light;
        video.animations.rain_splash = !light;
        video.animations.dripping_particles = !light;
        // A weak processor uploads less per frame, so a new chunk costs no
        // visible stutter.
        video.performance.chunk_updates = if light { 2 } else { 4 };
        video.performance.dynamic_updates = true;
        video.performance.smart_animations = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::Options;

    #[test]
    fn the_defaults_match_game_settings() {
        let video = VideoOptions::default();
        assert_eq!(video.smooth_lighting, 2);
        assert_eq!(video.gui_scale, 2, "normal");
        assert_eq!(video.gamma, 0.0);
        assert!(video.view_bobbing && video.vsync && !video.fullscreen);
        assert!(video.dynamic_fov, "vanilla always widens the view");
        assert_eq!(video.mipmap_levels, 4);
        assert!(video.block_alternatives && video.entity_shadows);
    }

    #[test]
    fn the_new_numbers_are_clamped_into_their_ranges() {
        let mut options = Options::default();
        options.video.smooth_lighting = 9;
        options.video.gui_scale = 7;
        options.video.mipmap_levels = 200;
        options.video.clouds = 5;
        options.video.gamma = 3.0;
        options.clamp();
        assert_eq!(options.video.smooth_lighting, MAX_SMOOTH_LIGHTING);
        assert_eq!(options.video.gui_scale, MAX_GUI_SCALE);
        assert_eq!(options.video.mipmap_levels, 4);
        assert_eq!(options.video.clouds, MAX_CLOUD_SETTING);
        assert_eq!(options.video.gamma, 1.0);
        options.video.gamma = f32::NAN;
        options.clamp();
        assert_eq!(options.video.gamma, 0.0);
    }

    #[test]
    fn the_particle_setting_defaults_to_all_and_is_clamped() {
        let mut options = Options::default();
        assert_eq!(
            options.video.particle_setting().lang_key(),
            "options.particles.all"
        );
        options.video.particles = 9;
        options.clamp();
        assert_eq!(options.video.particles, MAX_PARTICLE_SETTING);
        assert_eq!(
            options.video.particle_setting().lang_key(),
            "options.particles.minimal"
        );
    }

    #[test]
    fn a_preset_is_recognised_until_one_of_its_options_changes() {
        for preset in VideoPreset::ALL {
            let mut video = VideoOptions {
                fov: 95.0,
                gui_scale: 3,
                ..VideoOptions::default()
            };
            preset.apply(&mut video);
            assert_eq!(VideoPreset::of(&video), Some(preset));
            assert_eq!((video.fov, video.gui_scale), (95.0, 3), "left alone");
            assert_eq!(VideoPreset::parse(preset.name()), Some(preset));
            video.render_distance = 17;
            assert_eq!(VideoPreset::of(&video), None);
        }
    }

    #[test]
    fn the_clouds_default_to_fancy() {
        assert_eq!(VideoOptions::default().cloud_mode(), CloudMode::Fancy);
    }

    #[test]
    fn the_cloud_mode_follows_the_setting_and_needs_a_render_distance() {
        let mode = |clouds, render_distance| {
            VideoOptions {
                clouds,
                render_distance,
                ..VideoOptions::default()
            }
            .cloud_mode()
        };
        assert_eq!(mode(0, 8), CloudMode::Off);
        assert_eq!(mode(1, 8), CloudMode::Fast);
        assert_eq!(mode(2, 8), CloudMode::Fancy);
        assert_eq!(mode(2, 3), CloudMode::Off);
        assert_eq!(mode(2, 4), CloudMode::Fancy);
    }

    #[test]
    fn a_boolean_cloud_setting_of_an_older_file_is_still_read() {
        let on: VideoOptions = toml::from_str("clouds = true").unwrap();
        let off: VideoOptions = toml::from_str("clouds = false").unwrap();
        let fast: VideoOptions = toml::from_str("clouds = 1").unwrap();
        assert_eq!((on.clouds, off.clouds, fast.clouds), (2, 0, 1));
    }
}
