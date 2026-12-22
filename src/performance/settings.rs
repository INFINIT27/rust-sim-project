//! The performance switches, parsed once from the environment at startup.

use std::fmt;
use std::time::Duration;

use bevy::prelude::{Msaa, Resource};
use bevy::window::PresentMode;

use crate::performance::constants::{
    ANTI_ALIASING_VAR, BENCH_SECONDS_VAR, BENCH_VAR, BENCH_WARMUP_VAR, BLACK_HOLE_QUALITY_VAR,
    BLACK_HOLE_VAR, DEFAULT_ANTI_ALIASING, DEFAULT_BENCH_SECONDS, DEFAULT_BENCH_WARMUP_SECONDS,
    DEFAULT_BLACK_HOLE, DEFAULT_BLACK_HOLE_QUALITY, DEFAULT_FLOOR_ECLIPSE, DEFAULT_SKY,
    DEFAULT_SKY_DETAIL, DEFAULT_VSYNC, FLOOR_ECLIPSE_VAR, SKY_DETAIL_VAR, SKY_VAR, VSYNC_VAR,
};
use crate::render::constants::{KERR_RAY_MAX_STEPS, KERR_RAY_STEP_FRACTION};
use crate::sky::constants::DETAILS;

/// How edges are smoothed.
///
/// The two families cost differently on a tile-based GPU: MSAA multiplies the size of every render
/// target, so every extra pass (the trails' transparent pass is one) pays for it again, while SMAA
/// and FXAA are single post-processing passes over a single-sampled image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AntiAliasing {
    Msaa4,
    Msaa2,
    Smaa,
    Fxaa,
    Off,
}

impl AntiAliasing {
    /// The global MSAA setting this mode needs. The post-process modes need it off: they run on
    /// the resolved image and MSAA would only add cost under them.
    pub fn msaa(self) -> Msaa {
        match self {
            Self::Msaa4 => Msaa::Sample4,
            Self::Msaa2 => Msaa::Sample2,
            Self::Smaa | Self::Fxaa | Self::Off => Msaa::Off,
        }
    }

    /// Parse a mode by name, case-insensitively: `msaa4` (or `msaa`), `msaa2`, `smaa`, `fxaa`, or
    /// `off` (or `none`). The names [`name`](Self::name) gives, and the ones `config/performance.toml`
    /// and `RGA_AA` take.
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "msaa4" | "msaa" => Some(Self::Msaa4),
            "msaa2" => Some(Self::Msaa2),
            "smaa" => Some(Self::Smaa),
            "fxaa" => Some(Self::Fxaa),
            "off" | "none" => Some(Self::Off),
            _ => None,
        }
    }

    /// The mode's canonical name, the one [`parse`](Self::parse) reads back.
    pub fn name(self) -> &'static str {
        match self {
            Self::Msaa4 => "msaa4",
            Self::Msaa2 => "msaa2",
            Self::Smaa => "smaa",
            Self::Fxaa => "fxaa",
            Self::Off => "off",
        }
    }
}

/// How finely the black hole's light is followed: the ray-marcher's step and step budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlackHoleQuality {
    /// Steps twice as long: about half the cost. Every accuracy test of the shader's twin still
    /// passes.
    Low,
    /// [`KERR_RAY_STEP_FRACTION`] and [`KERR_RAY_MAX_STEPS`].
    Medium,
    /// Steps half as long, and twice the budget: for screenshots.
    High,
}

impl BlackHoleQuality {
    /// Every quality, lowest first.
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    /// Each step, as a fraction of the light's distance from the hole.
    pub fn step_fraction(self) -> f32 {
        match self {
            Self::Low => 2.0 * KERR_RAY_STEP_FRACTION,
            Self::Medium => KERR_RAY_STEP_FRACTION,
            Self::High => 0.5 * KERR_RAY_STEP_FRACTION,
        }
    }

    /// The most steps one ray takes. Shorter steps need more of them for the same path.
    pub fn max_steps(self) -> u32 {
        match self {
            Self::Low => KERR_RAY_MAX_STEPS / 2,
            Self::Medium => KERR_RAY_MAX_STEPS,
            Self::High => KERR_RAY_MAX_STEPS * 2,
        }
    }

    /// Parse a quality by name, case-insensitively: `low`, `medium`, or `high`.
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    /// The quality's name, the one [`parse`](Self::parse) reads back.
    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// What the sky behind the black holes and the wormhole shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SkyMode {
    /// Nothing: the scene's background colour.
    Off,
    /// The generated stars ([`crate::render::kerr_ray::star_field`]).
    Generated,
    /// NASA's Milky Way and the Hipparcos and Tycho-2 stars ([`crate::render::sky`]), when
    /// `fetch-sky` has made their files; the generated stars otherwise.
    Real,
}

impl SkyMode {
    /// The modes, in the order the menu lists them and `N` steps through them.
    pub const ALL: [Self; 3] = [Self::Off, Self::Generated, Self::Real];

    /// The number the shaders read: `0`, `1`, `2`.
    pub fn code(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::Generated => 1,
            Self::Real => 2,
        }
    }

    /// The mode after this one, round to the first.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Generated,
            Self::Generated => Self::Real,
            Self::Real => Self::Off,
        }
    }

    /// Whether any sky is drawn.
    pub fn shows_sky(self) -> bool {
        self != Self::Off
    }

    /// Parse a mode by name, case-insensitively: `off`, `generated`, or `real`.
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "off" => Some(Self::Off),
            "generated" => Some(Self::Generated),
            "real" => Some(Self::Real),
            _ => None,
        }
    }

    /// The mode's name, the one [`parse`](Self::parse) reads back.
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Generated => "generated",
            Self::Real => "real",
        }
    }

    /// The mode's name in the menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Generated => "Generated stars",
            Self::Real => "Real sky (NASA, Hipparcos, Tycho-2)",
        }
    }
}

/// How detailed the real sky's Milky Way is: which of NASA's maps `fetch-sky` made it from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SkyDetail {
    /// The 4k map: a cube of 1024-texel faces, 34 MB on the GPU.
    K4,
    /// The 8k map: 2048 texels, 134 MB.
    K8,
    /// The 16k map: 4096 texels, 537 MB.
    K16,
}

impl SkyDetail {
    /// The levels, smallest first.
    pub const ALL: [Self; 3] = [Self::K4, Self::K8, Self::K16];

    /// Its name, `fetch-sky`'s: `4k`, `8k`, `16k`.
    pub fn name(self) -> &'static str {
        match self {
            Self::K4 => DETAILS[0].name,
            Self::K8 => DETAILS[1].name,
            Self::K16 => DETAILS[2].name,
        }
    }

    /// Parse a level by name, case-insensitively: `4k`, `8k`, or `16k`.
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.to_ascii_lowercase();
        Self::ALL.into_iter().find(|detail| detail.name() == value)
    }
}

/// How long the frame-time benchmark warms up and records.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BenchConfig {
    pub warmup: Duration,
    pub window: Duration,
}

/// Every performance switch the app reads, as one ECS resource.
///
/// Built by [`PerformanceSettings::from_env`] before the `App` exists, because vsync has to be
/// known when the window is created. [`Default`] is the shipped configuration.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct PerformanceSettings {
    pub anti_aliasing: AntiAliasing,
    /// Whether the floor slab computes eclipse shadows. Spheres always do.
    pub floor_eclipse: bool,
    pub vsync: bool,
    /// Whether the black hole is ray-marched on the GPU; off draws its plain body.
    pub black_hole: bool,
    /// How finely the black hole's light is followed.
    pub black_hole_quality: BlackHoleQuality,
    /// What the sky behind the black holes and the wormhole shows.
    pub sky: SkyMode,
    /// How detailed the real sky's Milky Way is.
    pub sky_detail: SkyDetail,
    /// `Some` when the frame-time benchmark is on.
    pub bench: Option<BenchConfig>,
}

impl Default for PerformanceSettings {
    fn default() -> Self {
        Self {
            anti_aliasing: DEFAULT_ANTI_ALIASING,
            floor_eclipse: DEFAULT_FLOOR_ECLIPSE,
            vsync: DEFAULT_VSYNC,
            black_hole: DEFAULT_BLACK_HOLE,
            black_hole_quality: DEFAULT_BLACK_HOLE_QUALITY,
            sky: DEFAULT_SKY,
            sky_detail: DEFAULT_SKY_DETAIL,
            bench: None,
        }
    }
}

/// An environment variable set to a value the app does not understand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsError {
    pub variable: &'static str,
    pub value: String,
    pub expected: &'static str,
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}={:?} is not valid; expected {}",
            self.variable, self.value, self.expected
        )
    }
}

impl std::error::Error for SettingsError {}

impl PerformanceSettings {
    /// Read the process environment. An unset variable takes its default; a misspelt value is an
    /// error rather than a silent default, because a benchmark that quietly ran the wrong
    /// configuration is worse than one that refused to start.
    pub fn from_env() -> Result<Self, SettingsError> {
        Self::from_env_over(Self::default())
    }

    /// [`Self::from_env`], with the variables that are unset taking their values from `base`
    /// rather than from [`Default`]. `main.rs` passes `config/performance.toml` here, so an
    /// environment variable overrides the file for one run.
    pub fn from_env_over(base: Self) -> Result<Self, SettingsError> {
        Self::from_lookup_over(base, |key| std::env::var(key).ok())
    }

    /// [`Self::from_env`] against any lookup, so the parsing is testable without touching the
    /// process environment.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, SettingsError> {
        Self::from_lookup_over(Self::default(), lookup)
    }

    /// [`Self::from_env_over`] against any lookup.
    pub fn from_lookup_over(
        base: Self,
        lookup: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, SettingsError> {
        let mut settings = base;

        if let Some(value) = lookup(ANTI_ALIASING_VAR) {
            settings.anti_aliasing = AntiAliasing::parse(&value).ok_or(SettingsError {
                variable: ANTI_ALIASING_VAR,
                value,
                expected: "msaa4, msaa2, smaa, fxaa, or off",
            })?;
        }
        if let Some(value) = lookup(FLOOR_ECLIPSE_VAR) {
            settings.floor_eclipse = parse_switch(FLOOR_ECLIPSE_VAR, value)?;
        }
        if let Some(value) = lookup(VSYNC_VAR) {
            settings.vsync = parse_switch(VSYNC_VAR, value)?;
        }
        if let Some(value) = lookup(BLACK_HOLE_VAR) {
            settings.black_hole = parse_switch(BLACK_HOLE_VAR, value)?;
        }
        if let Some(value) = lookup(BLACK_HOLE_QUALITY_VAR) {
            settings.black_hole_quality = BlackHoleQuality::parse(&value).ok_or(SettingsError {
                variable: BLACK_HOLE_QUALITY_VAR,
                value,
                expected: "low, medium, or high",
            })?;
        }
        if let Some(value) = lookup(SKY_VAR) {
            settings.sky = SkyMode::parse(&value).ok_or(SettingsError {
                variable: SKY_VAR,
                value,
                expected: "off, generated, or real",
            })?;
        }
        if let Some(value) = lookup(SKY_DETAIL_VAR) {
            settings.sky_detail = SkyDetail::parse(&value).ok_or(SettingsError {
                variable: SKY_DETAIL_VAR,
                value,
                expected: "4k, 8k, or 16k",
            })?;
        }
        if let Some(value) = lookup(BENCH_VAR) {
            if parse_switch(BENCH_VAR, value)? {
                settings.bench = Some(BenchConfig {
                    warmup: parse_seconds(
                        BENCH_WARMUP_VAR,
                        lookup(BENCH_WARMUP_VAR),
                        DEFAULT_BENCH_WARMUP_SECONDS,
                    )?,
                    window: parse_seconds(
                        BENCH_SECONDS_VAR,
                        lookup(BENCH_SECONDS_VAR),
                        DEFAULT_BENCH_SECONDS,
                    )?,
                });
            }
        }

        Ok(settings)
    }

    /// The window's present mode. The benchmark overrides vsync: a frame rate capped at the
    /// display's refresh measures the display.
    pub fn present_mode(&self) -> PresentMode {
        if self.vsync && self.bench.is_none() {
            PresentMode::AutoVsync
        } else {
            PresentMode::AutoNoVsync
        }
    }
}

fn parse_switch(variable: &'static str, value: String) -> Result<bool, SettingsError> {
    match value.to_ascii_lowercase().as_str() {
        "on" | "1" | "true" | "yes" => Ok(true),
        "off" | "0" | "false" | "no" => Ok(false),
        _ => Err(SettingsError {
            variable,
            value,
            expected: "on or off",
        }),
    }
}

fn parse_seconds(
    variable: &'static str,
    value: Option<String>,
    default: f64,
) -> Result<Duration, SettingsError> {
    let Some(value) = value else {
        return Ok(Duration::from_secs_f64(default));
    };
    match value.parse::<f64>() {
        Ok(seconds) if seconds.is_finite() && seconds > 0.0 => Ok(Duration::from_secs_f64(seconds)),
        _ => Err(SettingsError {
            variable,
            value,
            expected: "a positive number of seconds",
        }),
    }
}

#[cfg(test)]
#[path = "../../tst/performance/settings_tests.rs"]
mod tests;
