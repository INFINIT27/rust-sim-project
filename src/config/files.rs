//! What each configuration file may contain, and how it becomes the resource the app runs on.
//!
//! One `…File` type per file, kept apart from the runtime types it builds so the file format is a
//! choice of this layer rather than of every layer it configures. Each one:
//!
//! - **defaults every field** (`#[serde(default)]`) from the runtime type's own `Default`, so a file
//!   need only list what it changes and an empty file changes nothing;
//! - **rejects unknown keys** (`#[serde(deny_unknown_fields)]`), so a misspelt key is an error
//!   rather than a setting that silently does nothing;
//! - **checks its values** in `into_runtime`, returning a message naming the bad key.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bindings::{key_name, parse_key, Action, KeyMap};

use crate::compute::constants::{MAX_GRAVITY_INTERVAL, MAX_OPENING_ANGLE, MIN_OPENING_ANGLE};
use crate::compute::particles::{GpuSolver, GravitySolver, NeighbourSearch};
use crate::core::constants::{
    MAX_DEBRIS_FRAGMENTS, MAX_PARTICLES_PER_BODY, MIN_PARTICLES_PER_BODY,
};
use crate::core::scene::{CollisionSettings, Color, PlanetModel};
use crate::input::camera::CameraSettings;
use crate::performance::{AntiAliasing, BlackHoleQuality, PerformanceSettings};
use crate::physics_utils::physics_constants::STANDARD_GRAVITY_M_S2;
use crate::projects::fluids::constants::STREAM_MAX_CELLS;
use crate::projects::fluids::creek::{CreekSettings, Step};
use crate::projects::fluids::stream::{Rock, StreamSettings};
use crate::projects::interstellar::constants::{
    WORMHOLE_HALF_LENGTH_RANGE, WORMHOLE_LENSING_WIDTH_RANGE, WORMHOLE_THROAT_RANGE_UNITS,
};
use crate::projects::interstellar::wormhole::{WormholeForm, WormholeSettings};
use crate::render::trail::TrailConfig;
use crate::spacecraft::constants::{CRAFT_COLOR, CRAFT_RADIUS_M, LAUNCH_ALTITUDE_M};
use crate::spacecraft::{Engine, Fleet, Propulsion, Spacecraft, Stage, Trip};
use crate::ui::arrival::ArrivalPopupConfig;
use crate::ui::compass::CompassConfig;
use crate::ui::crosshair::CrosshairConfig;

/// `Ok` when `value` is finite and above zero, otherwise a message naming `key`.
fn positive(key: &str, value: f64) -> Result<(), String> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(format!(
            "`{key}` must be a finite number above zero, got {value}"
        ))
    }
}

/// `Ok` when `value` is finite and at least zero, otherwise a message naming `key`.
fn non_negative(key: &str, value: f64) -> Result<(), String> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(format!(
            "`{key}` must be a finite number, zero or above, got {value}"
        ))
    }
}

/// `Ok` when `value` is in `[0, 1]`, otherwise a message naming `key`.
fn unit_interval(key: &str, value: f64) -> Result<(), String> {
    if (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(format!("`{key}` must be between 0 and 1, got {value}"))
    }
}

// ---------------------------------------------------------------------------------------------
// camera.toml
// ---------------------------------------------------------------------------------------------

/// `camera.toml`: the tuning every new camera starts with.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct CameraFile {
    /// Movement speed, in world units per second.
    pub move_speed_units_s: f32,
    /// What `Shift` multiplies the speed by.
    pub boost_multiplier: f32,
    /// What the precision speed mode (`C`) multiplies the speed by.
    pub precision_multiplier: f32,
    /// Mouse-look sensitivity, in radians per pixel moved.
    pub look_sensitivity_rad_per_px: f32,
}

impl Default for CameraFile {
    fn default() -> Self {
        Self::from_runtime(&CameraSettings::default())
    }
}

impl CameraFile {
    /// The file that describes `settings`, for saving.
    pub fn from_runtime(settings: &CameraSettings) -> Self {
        Self {
            move_speed_units_s: settings.move_speed,
            boost_multiplier: settings.boost_mult,
            precision_multiplier: settings.precision_mult,
            look_sensitivity_rad_per_px: settings.look_sensitivity,
        }
    }
}

impl CameraFile {
    /// The [`CameraSettings`] this file describes, or a message naming the bad key.
    pub fn into_runtime(self) -> Result<CameraSettings, String> {
        positive("move_speed_units_s", self.move_speed_units_s.into())?;
        positive("boost_multiplier", self.boost_multiplier.into())?;
        positive("precision_multiplier", self.precision_multiplier.into())?;
        positive(
            "look_sensitivity_rad_per_px",
            self.look_sensitivity_rad_per_px.into(),
        )?;
        Ok(CameraSettings {
            move_speed: self.move_speed_units_s,
            boost_mult: self.boost_multiplier,
            precision_mult: self.precision_multiplier,
            look_sensitivity: self.look_sensitivity_rad_per_px,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// ui.toml
// ---------------------------------------------------------------------------------------------

/// `ui.toml`: one table per on-screen element.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct UiFile {
    /// `[crosshair]`.
    pub crosshair: CrosshairFile,
    /// `[compass]`.
    pub compass: CompassFile,
    /// `[arrival]`, the pop-up shown when a spacecraft lands.
    pub arrival: ArrivalFile,
}

/// `[crosshair]` in `ui.toml`.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct CrosshairFile {
    /// Length of each of the four strokes, in pixels.
    pub arm_length_px: f32,
    /// Empty gap at the centre, in pixels.
    pub gap_px: f32,
    /// Stroke width, in pixels.
    pub thickness_px: f32,
    /// sRGB colour and opacity, each `0`–`255`.
    pub color_srgba: [u8; 4],
}

impl Default for CrosshairFile {
    fn default() -> Self {
        Self::from_runtime(&CrosshairConfig::default())
    }
}

impl CrosshairFile {
    /// The file that describes `config`, for saving.
    pub fn from_runtime(config: &CrosshairConfig) -> Self {
        Self {
            arm_length_px: config.arm_length_px,
            gap_px: config.gap_px,
            thickness_px: config.thickness_px,
            color_srgba: config.color,
        }
    }
}

/// `[compass]` in `ui.toml`.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct CompassFile {
    /// Length of each axis, in pixels.
    pub radius_px: f32,
    /// Distance from the window's top-right corner, in pixels.
    pub margin_px: f32,
    /// Stroke width, in pixels.
    pub thickness_px: f32,
    /// Axis-label text size, in pixels.
    pub label_size_px: f32,
}

impl Default for CompassFile {
    fn default() -> Self {
        Self::from_runtime(&CompassConfig::default())
    }
}

impl CompassFile {
    /// The file that describes `config`, for saving.
    pub fn from_runtime(config: &CompassConfig) -> Self {
        Self {
            radius_px: config.radius_px,
            margin_px: config.margin_px,
            thickness_px: config.thickness_px,
            label_size_px: config.label_size_px,
        }
    }
}

/// `[arrival]` in `ui.toml`.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct ArrivalFile {
    /// The pop-up's width, in pixels.
    pub width_px: f32,
    /// The width of its label column, in pixels.
    pub label_column_px: f32,
}

impl Default for ArrivalFile {
    fn default() -> Self {
        Self::from_runtime(&ArrivalPopupConfig::default())
    }
}

impl ArrivalFile {
    /// The file that describes `config`, for saving.
    pub fn from_runtime(config: &ArrivalPopupConfig) -> Self {
        Self {
            width_px: config.width_px,
            label_column_px: config.label_column_px,
        }
    }
}

impl UiFile {
    /// The three UI resources this file describes, or a message naming the bad key.
    pub fn into_runtime(
        self,
    ) -> Result<(CrosshairConfig, CompassConfig, ArrivalPopupConfig), String> {
        let Self {
            crosshair,
            compass,
            arrival,
        } = self;
        non_negative("crosshair.arm_length_px", crosshair.arm_length_px.into())?;
        non_negative("crosshair.gap_px", crosshair.gap_px.into())?;
        positive("crosshair.thickness_px", crosshair.thickness_px.into())?;
        positive("compass.radius_px", compass.radius_px.into())?;
        non_negative("compass.margin_px", compass.margin_px.into())?;
        positive("compass.thickness_px", compass.thickness_px.into())?;
        positive("compass.label_size_px", compass.label_size_px.into())?;
        positive("arrival.width_px", arrival.width_px.into())?;
        positive("arrival.label_column_px", arrival.label_column_px.into())?;
        Ok((
            CrosshairConfig {
                arm_length_px: crosshair.arm_length_px,
                gap_px: crosshair.gap_px,
                thickness_px: crosshair.thickness_px,
                color: crosshair.color_srgba,
            },
            CompassConfig {
                radius_px: compass.radius_px,
                margin_px: compass.margin_px,
                thickness_px: compass.thickness_px,
                label_size_px: compass.label_size_px,
            },
            ArrivalPopupConfig {
                width_px: arrival.width_px,
                label_column_px: arrival.label_column_px,
            },
        ))
    }
}

// ---------------------------------------------------------------------------------------------
// trails.toml
// ---------------------------------------------------------------------------------------------

/// `trails.toml`: the motion trails behind moving bodies.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct TrailsFile {
    /// Whether trails are shown at launch (`T` toggles them).
    pub visible: bool,
    /// Trail length, in world units. An experiment that sets its own length overrides this.
    pub length_units: f32,
    /// The smallest distance between two recorded points, in world units.
    pub min_spacing_units: f32,
    /// The most points one trail keeps.
    pub max_samples: usize,
    /// Opacity at the body, `0`–`1`.
    pub head_alpha: f32,
    /// Opacity at the far end, `0`–`1`.
    pub tail_alpha: f32,
}

impl Default for TrailsFile {
    fn default() -> Self {
        Self::from_runtime(&TrailConfig::default())
    }
}

impl TrailsFile {
    /// The file that describes `config`, for saving.
    pub fn from_runtime(config: &TrailConfig) -> Self {
        Self {
            visible: config.visible,
            length_units: config.length_units,
            min_spacing_units: config.min_spacing_units,
            max_samples: config.max_samples,
            head_alpha: config.head_alpha,
            tail_alpha: config.tail_alpha,
        }
    }
}

impl TrailsFile {
    /// The [`TrailConfig`] this file describes, or a message naming the bad key.
    pub fn into_runtime(self) -> Result<TrailConfig, String> {
        positive("length_units", self.length_units.into())?;
        positive("min_spacing_units", self.min_spacing_units.into())?;
        if self.max_samples < 2 {
            return Err(format!(
                "`max_samples` must be at least 2 to draw a line, got {}",
                self.max_samples
            ));
        }
        unit_interval("head_alpha", self.head_alpha.into())?;
        unit_interval("tail_alpha", self.tail_alpha.into())?;
        Ok(TrailConfig {
            visible: self.visible,
            length_units: self.length_units,
            min_spacing_units: self.min_spacing_units,
            max_samples: self.max_samples,
            head_alpha: self.head_alpha,
            tail_alpha: self.tail_alpha,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// collision.toml
// ---------------------------------------------------------------------------------------------

/// `collision.toml`: how much detail collisions are simulated in.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct CollisionFile {
    /// How many particles the larger planet of a particle-built scene is made of, `1` to `200000`.
    /// Read when the scene is built, so it applies from the next launch.
    pub particles_per_body: u32,
    /// How many bodies the debris of one instant merge is split into, `0` to `512`. `0` makes every
    /// instant merge perfect.
    pub debris_fragments: u32,
    /// How the GPU sums gravity between particles: `"direct"` (every pair) or `"barnes-hut"` (a
    /// tree). Applies at once.
    pub gravity: String,
    /// How the GPU finds each particle's neighbours: `"all-pairs"`, `"tree"` or `"grid"`. Applies
    /// at once.
    pub neighbours: String,
    /// Barnes–Hut's opening angle `θ`, `0.1` to `1.0`. Applies at once.
    pub opening_angle: f32,
    /// Ticks between gravity evaluations with Barnes–Hut, `1`, `2`, `4`, `8` or `16`; between them
    /// gravity is predicted. `1` is every tick; `8` for big runs. Applies at once.
    pub gravity_interval: u32,
    /// What planets built from particles are made of: `"fluid"` (smoothed-particle hydrodynamics,
    /// an iron core under a basalt mantle) or `"rubble"` (basalt particles held by springs). Read when
    /// the scene is built, so it applies from the next launch.
    pub planet_model: String,
}

impl Default for CollisionFile {
    fn default() -> Self {
        Self::from_runtime(&CollisionSettings::default(), &GpuSolver::DEFAULT)
    }
}

impl CollisionFile {
    /// The file that describes `settings` and `solver`, for saving.
    pub fn from_runtime(settings: &CollisionSettings, solver: &GpuSolver) -> Self {
        Self {
            particles_per_body: settings.particles_per_body,
            debris_fragments: settings.debris_fragments,
            gravity: solver.gravity.name().to_string(),
            neighbours: solver.neighbours.name().to_string(),
            opening_angle: solver.opening_angle,
            gravity_interval: solver.gravity_interval,
            planet_model: settings.planet_model.name().to_string(),
        }
    }

    /// The [`CollisionSettings`] and [`GpuSolver`] this file describes, or a message naming the bad
    /// key.
    pub fn into_runtime(self) -> Result<(CollisionSettings, GpuSolver), String> {
        let Some(planet_model) = PlanetModel::from_name(&self.planet_model) else {
            return Err(format!(
                "`planet_model` must be \"fluid\" or \"rubble\", got {:?}",
                self.planet_model
            ));
        };
        let Some(gravity) = GravitySolver::from_name(&self.gravity) else {
            return Err(format!(
                "`gravity` must be \"direct\" or \"barnes-hut\", got {:?}",
                self.gravity
            ));
        };
        let Some(neighbours) = NeighbourSearch::from_name(&self.neighbours) else {
            return Err(format!(
                "`neighbours` must be \"all-pairs\", \"tree\" or \"grid\", got {:?}",
                self.neighbours
            ));
        };
        let solver = GpuSolver {
            gravity,
            neighbours,
            opening_angle: self.opening_angle,
            gravity_interval: self.gravity_interval,
        };
        if !(MIN_OPENING_ANGLE..=MAX_OPENING_ANGLE).contains(&self.opening_angle) {
            return Err(format!(
                "`opening_angle` must be from {MIN_OPENING_ANGLE} to {MAX_OPENING_ANGLE}, got {}",
                self.opening_angle
            ));
        }
        if !solver.is_valid() {
            return Err(format!(
                "`gravity_interval` must be 1, 2, 4, 8 or 16 (a power of two up to \n                 {MAX_GRAVITY_INTERVAL}), got {}",
                self.gravity_interval
            ));
        }
        if !(MIN_PARTICLES_PER_BODY..=MAX_PARTICLES_PER_BODY).contains(&self.particles_per_body) {
            return Err(format!(
                "`particles_per_body` must be from {MIN_PARTICLES_PER_BODY} to \
                 {MAX_PARTICLES_PER_BODY}, got {}",
                self.particles_per_body
            ));
        }
        if self.debris_fragments > MAX_DEBRIS_FRAGMENTS {
            return Err(format!(
                "`debris_fragments` must be at most {MAX_DEBRIS_FRAGMENTS}, got {}",
                self.debris_fragments
            ));
        }
        Ok((
            CollisionSettings {
                particles_per_body: self.particles_per_body,
                debris_fragments: self.debris_fragments,
                planet_model,
            },
            solver,
        ))
    }
}

// ---------------------------------------------------------------------------------------------
// wormhole.toml
// ---------------------------------------------------------------------------------------------

/// `wormhole.toml`: the shape of the wormhole in `experiment_9`. Applies at once.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct WormholeFile {
    /// `dneg` (a tunnel with flaring mouths, the film's) or `ellis` (`r² = ρ² + ℓ²`, which ignores
    /// the two lengths below).
    pub form: String,
    /// The throat radius `ρ`, in world units (`10⁹ m`), `0.1` to `100`.
    pub throat_units: f32,
    /// Half the tunnel length over the throat radius, `a/ρ`, `0.005` to `5`.
    pub half_length: f32,
    /// The lensing width over the throat radius, `𝒲/ρ`, `0.014` to `0.43`: how gradually the
    /// mouths flare.
    pub lensing_width: f32,
}

impl Default for WormholeFile {
    fn default() -> Self {
        Self::from_runtime(&WormholeSettings::default())
    }
}

impl WormholeFile {
    /// The file that describes `settings`, for saving.
    pub fn from_runtime(settings: &WormholeSettings) -> Self {
        Self {
            form: settings.form.name().to_string(),
            throat_units: settings.throat_units,
            half_length: settings.half_length,
            lensing_width: settings.lensing_width,
        }
    }

    /// The [`WormholeSettings`] this file describes, or a message naming the bad key.
    pub fn into_runtime(self) -> Result<WormholeSettings, String> {
        let Some(form) = WormholeForm::from_name(&self.form) else {
            return Err(format!(
                "`form` must be \"dneg\" or \"ellis\", got {:?}",
                self.form
            ));
        };
        for (key, value, (low, high)) in [
            (
                "throat_units",
                self.throat_units,
                WORMHOLE_THROAT_RANGE_UNITS,
            ),
            ("half_length", self.half_length, WORMHOLE_HALF_LENGTH_RANGE),
            (
                "lensing_width",
                self.lensing_width,
                WORMHOLE_LENSING_WIDTH_RANGE,
            ),
        ] {
            if !(low..=high).contains(&value) {
                return Err(format!("`{key}` must be from {low} to {high}, got {value}"));
            }
        }
        Ok(WormholeSettings {
            form,
            throat_units: self.throat_units,
            half_length: self.half_length,
            lensing_width: self.lensing_width,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// stream.toml
// ---------------------------------------------------------------------------------------------

/// One `[[rocks]]` table of `stream.toml`.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RockFile {
    /// Its centre down the channel, in metres from the inlet.
    pub x_m: f64,
    /// Its centre across the channel, in metres from the right bank.
    pub y_m: f64,
    /// Its radius on the bed, in metres.
    pub radius_m: f64,
    /// Its top above the bed, in metres.
    pub height_m: f64,
}

/// `stream.toml`: `experiment_11`'s channel, flow and look. Applies from the next launch.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct StreamFile {
    /// The channel's length, in metres.
    pub length_m: f64,
    /// The channel's width, in metres.
    pub width_m: f64,
    /// A grid cell's side, in metres.
    pub cell_m: f64,
    /// The bed's drop per metre along the channel, `0` to `0.1`.
    pub slope: f64,
    /// The water poured in at the inlet, in `m³/s`.
    pub discharge_m3_s: f64,
    /// Manning's roughness of the bed, in `s/m^{1/3}`, `0` to `0.2`.
    pub manning: f64,
    /// Where the sill's crest stands, in metres from the inlet.
    pub sill_x_m: f64,
    /// The sill's height, in metres; `0` for none.
    pub sill_height_m: f64,
    /// The sill's length along the flow, in metres.
    pub sill_length_m: f64,
    /// Simulated seconds per real second, `0.01` to `16`.
    pub time_scale: f64,
    /// How many tracers float on the water, up to `10 000`.
    pub tracers: usize,
    /// The camera's speed, in metres per second.
    pub camera_speed_m_s: f32,
    /// The boulders on the bed.
    pub rocks: Vec<RockFile>,
}

impl Default for StreamFile {
    fn default() -> Self {
        Self::from_runtime(&StreamSettings::default())
    }
}

impl StreamFile {
    /// The file that describes `settings`.
    pub fn from_runtime(settings: &StreamSettings) -> Self {
        Self {
            length_m: settings.length_m,
            width_m: settings.width_m,
            cell_m: settings.cell_m,
            slope: settings.slope,
            discharge_m3_s: settings.discharge_m3_s,
            manning: settings.manning,
            sill_x_m: settings.sill_x_m,
            sill_height_m: settings.sill_height_m,
            sill_length_m: settings.sill_length_m,
            time_scale: settings.time_scale,
            tracers: settings.tracers,
            camera_speed_m_s: settings.camera_speed_m_s,
            rocks: settings
                .rocks
                .iter()
                .map(|rock| RockFile {
                    x_m: rock.x_m,
                    y_m: rock.y_m,
                    radius_m: rock.radius_m,
                    height_m: rock.height_m,
                })
                .collect(),
        }
    }

    /// The [`StreamSettings`] this file describes, or a message naming the bad key.
    pub fn into_runtime(self) -> Result<StreamSettings, String> {
        let positive = [
            ("length_m", self.length_m),
            ("width_m", self.width_m),
            ("cell_m", self.cell_m),
            ("slope", self.slope),
            ("discharge_m3_s", self.discharge_m3_s),
            ("sill_length_m", self.sill_length_m),
            ("time_scale", self.time_scale),
            ("camera_speed_m_s", f64::from(self.camera_speed_m_s)),
        ];
        for (key, value) in positive {
            if !(value.is_finite() && value > 0.0) {
                return Err(format!("`{key}` must be above 0, got {value}"));
            }
        }
        for (key, value, (low, high)) in [
            ("slope", self.slope, (0.0, 0.1)),
            ("manning", self.manning, (0.0, 0.2)),
            ("time_scale", self.time_scale, (0.01, 16.0)),
            ("sill_x_m", self.sill_x_m, (0.0, self.length_m)),
            ("sill_height_m", self.sill_height_m, (0.0, 10.0)),
        ] {
            if !(low..=high).contains(&value) {
                return Err(format!("`{key}` must be from {low} to {high}, got {value}"));
            }
        }
        if self.tracers > 10_000 {
            return Err(format!(
                "`tracers` must be at most 10000, got {}",
                self.tracers
            ));
        }
        let cells = (self.length_m / self.cell_m).round() * (self.width_m / self.cell_m).round();
        if cells > STREAM_MAX_CELLS as f64 {
            return Err(format!(
                "`cell_m` of {} makes {cells} cells, more than {STREAM_MAX_CELLS}",
                self.cell_m
            ));
        }
        if (self.width_m / self.cell_m).round() < 1.0 || (self.length_m / self.cell_m).round() < 3.0
        {
            return Err(format!(
                "`cell_m` of {} is too coarse for the channel",
                self.cell_m
            ));
        }
        let mut rocks = Vec::with_capacity(self.rocks.len());
        for (index, rock) in self.rocks.into_iter().enumerate() {
            let inside = (0.0..=self.length_m).contains(&rock.x_m)
                && (0.0..=self.width_m).contains(&rock.y_m)
                && rock.radius_m > 0.0
                && (0.0..=10.0).contains(&rock.height_m);
            if !inside {
                return Err(format!(
                    "rock {} must stand in the channel, with a radius above 0 and a height of 0 \
                     to 10 m, got {rock:?}",
                    index + 1
                ));
            }
            rocks.push(Rock {
                x_m: rock.x_m,
                y_m: rock.y_m,
                radius_m: rock.radius_m,
                height_m: rock.height_m,
            });
        }
        Ok(StreamSettings {
            length_m: self.length_m,
            width_m: self.width_m,
            cell_m: self.cell_m,
            slope: self.slope,
            discharge_m3_s: self.discharge_m3_s,
            manning: self.manning,
            sill_x_m: self.sill_x_m,
            sill_height_m: self.sill_height_m,
            sill_length_m: self.sill_length_m,
            rocks,
            time_scale: self.time_scale,
            tracers: self.tracers,
            camera_speed_m_s: self.camera_speed_m_s,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// creek.toml
// ---------------------------------------------------------------------------------------------

/// One `[[steps]]` table of `creek.toml`.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StepFile {
    /// Its lip, in metres down the valley.
    pub x_m: f64,
    /// How far the valley floor drops there, in metres.
    pub drop_m: f64,
}

/// `creek.toml`: `experiment_12`'s valley, creek and look. Applies from the next launch.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct CreekFile {
    /// The valley's length, in metres.
    pub length_m: f64,
    /// The valley's width, in metres.
    pub width_m: f64,
    /// A grid cell's side, in metres.
    pub cell_m: f64,
    /// The water poured in at the top, in `m³/s`.
    pub discharge_m3_s: f64,
    /// Manning's roughness of the bed, in `s/m^{1/3}`, above `0` and at most `0.2`.
    pub manning: f64,
    /// The valley's fall per metre, above `0` and at most `0.1`.
    pub slope: f64,
    /// The channel's width, in metres.
    pub channel_width_m: f64,
    /// The banks' height above the channel's bed, in metres.
    pub bank_height_m: f64,
    /// How far the bends swing either way of the valley's middle, in metres.
    pub meander_amplitude_m: f64,
    /// One full meander's length, in metres.
    pub meander_wavelength_m: f64,
    /// How far the riffles rise and the pools dip, in metres, `0` to the bank's height.
    pub riffle_height_m: f64,
    /// How far a point bar rises inside a bend, in metres, `0` to the bank's height.
    pub bar_height_m: f64,
    /// The pebbles' relief either way, in metres, `0` to the bank's height.
    pub pebble_relief_m: f64,
    /// The pebbles' size, in metres.
    pub pebble_size_m: f64,
    /// Where the narrows start, in metres down the valley.
    pub narrows_from_m: f64,
    /// Where they end.
    pub narrows_to_m: f64,
    /// The narrows' channel width, in metres.
    pub narrows_width_m: f64,
    /// The narrows' walls' height above their bed, in metres.
    pub narrows_bank_height_m: f64,
    /// How many boulders lie in the channel, up to `1000`.
    pub boulders: usize,
    /// The seed that places them, and the pebbles.
    pub boulder_seed: u64,
    /// Whether the run opens on an empty channel and the creek's first flood.
    pub start_dry: bool,
    /// Simulated seconds per real second, `0.01` to `16`.
    pub time_scale: f64,
    /// How many tracers ride the water, up to `10 000`.
    pub tracers: usize,
    /// The camera's speed, in metres per second.
    pub camera_speed_m_s: f32,
    /// Where the waterfall's brink stands, in metres down the valley.
    pub waterfall_x_m: f64,
    /// How far the waterfall drops, in metres, `0` (none) to `10`.
    pub waterfall_drop_m: f64,
    /// The steps in the bed.
    pub steps: Vec<StepFile>,
}

impl Default for CreekFile {
    fn default() -> Self {
        Self::from_runtime(&CreekSettings::default())
    }
}

impl CreekFile {
    /// The file that describes `settings`.
    pub fn from_runtime(settings: &CreekSettings) -> Self {
        Self {
            length_m: settings.length_m,
            width_m: settings.width_m,
            cell_m: settings.cell_m,
            discharge_m3_s: settings.discharge_m3_s,
            manning: settings.manning,
            slope: settings.slope,
            channel_width_m: settings.channel_width_m,
            bank_height_m: settings.bank_height_m,
            meander_amplitude_m: settings.meander_amplitude_m,
            meander_wavelength_m: settings.meander_wavelength_m,
            riffle_height_m: settings.riffle_height_m,
            bar_height_m: settings.bar_height_m,
            pebble_relief_m: settings.pebble_relief_m,
            pebble_size_m: settings.pebble_size_m,
            narrows_from_m: settings.narrows_from_m,
            narrows_to_m: settings.narrows_to_m,
            narrows_width_m: settings.narrows_width_m,
            narrows_bank_height_m: settings.narrows_bank_height_m,
            boulders: settings.boulders,
            boulder_seed: settings.boulder_seed,
            start_dry: settings.start_dry,
            time_scale: settings.time_scale,
            tracers: settings.tracers,
            camera_speed_m_s: settings.camera_speed_m_s,
            waterfall_x_m: settings.waterfall_x_m,
            waterfall_drop_m: settings.waterfall_drop_m,
            steps: settings
                .steps
                .iter()
                .map(|step| StepFile {
                    x_m: step.x_m,
                    drop_m: step.drop_m,
                })
                .collect(),
        }
    }

    /// The [`CreekSettings`] this file describes, or a message naming the bad key.
    pub fn into_runtime(self) -> Result<CreekSettings, String> {
        let positive = [
            ("length_m", self.length_m),
            ("width_m", self.width_m),
            ("cell_m", self.cell_m),
            ("discharge_m3_s", self.discharge_m3_s),
            ("manning", self.manning),
            ("slope", self.slope),
            ("channel_width_m", self.channel_width_m),
            ("bank_height_m", self.bank_height_m),
            ("meander_wavelength_m", self.meander_wavelength_m),
            ("pebble_size_m", self.pebble_size_m),
            ("narrows_width_m", self.narrows_width_m),
            ("narrows_bank_height_m", self.narrows_bank_height_m),
            ("time_scale", self.time_scale),
            ("camera_speed_m_s", f64::from(self.camera_speed_m_s)),
        ];
        for (key, value) in positive {
            if !(value.is_finite() && value > 0.0) {
                return Err(format!("`{key}` must be above 0, got {value}"));
            }
        }
        for (key, value, (low, high)) in [
            ("slope", self.slope, (0.0, 0.1)),
            ("manning", self.manning, (0.0, 0.2)),
            ("time_scale", self.time_scale, (0.01, 16.0)),
            (
                "meander_amplitude_m",
                self.meander_amplitude_m,
                (0.0, self.width_m),
            ),
            (
                "riffle_height_m",
                self.riffle_height_m,
                (0.0, self.bank_height_m),
            ),
            ("bar_height_m", self.bar_height_m, (0.0, self.bank_height_m)),
            (
                "pebble_relief_m",
                self.pebble_relief_m,
                (0.0, self.bank_height_m),
            ),
            ("narrows_from_m", self.narrows_from_m, (0.0, self.length_m)),
            (
                "narrows_to_m",
                self.narrows_to_m,
                (self.narrows_from_m, self.length_m),
            ),
            ("waterfall_x_m", self.waterfall_x_m, (0.0, self.length_m)),
            ("waterfall_drop_m", self.waterfall_drop_m, (0.0, 10.0)),
        ] {
            if !(low..=high).contains(&value) {
                return Err(format!("`{key}` must be from {low} to {high}, got {value}"));
            }
        }
        // The channel and its banks must stay inside the valley at the bends' furthest swing.
        let widest = self.channel_width_m.max(self.narrows_width_m);
        if self.meander_amplitude_m + widest > 0.5 * self.width_m {
            return Err(format!(
                "`meander_amplitude_m` ({}) and the widest channel ({widest}) leave the creek \
                 no room in a valley {} wide: keep their sum under half the valley",
                self.meander_amplitude_m, self.width_m
            ));
        }
        if self.tracers > 10_000 {
            return Err(format!(
                "`tracers` must be at most 10000, got {}",
                self.tracers
            ));
        }
        if self.boulders > 1000 {
            return Err(format!(
                "`boulders` must be at most 1000, got {}",
                self.boulders
            ));
        }
        let cells = (self.length_m / self.cell_m).round() * (self.width_m / self.cell_m).round();
        if cells > STREAM_MAX_CELLS as f64 {
            return Err(format!(
                "`cell_m` of {} makes {cells} cells, more than {STREAM_MAX_CELLS}",
                self.cell_m
            ));
        }
        if self.cell_m > 0.25 * self.channel_width_m.min(self.narrows_width_m) {
            return Err(format!(
                "`cell_m` of {} is too coarse for the channel: keep it under a quarter of its \
                 narrowest width",
                self.cell_m
            ));
        }
        let mut steps = Vec::with_capacity(self.steps.len());
        for (index, step) in self.steps.into_iter().enumerate() {
            let inside = step.x_m > 0.0
                && step.x_m < self.length_m
                && step.drop_m.is_finite()
                && (0.0..=10.0).contains(&step.drop_m);
            if !inside {
                return Err(format!(
                    "step {} must stand in the valley with a drop of 0 to 10 m, got {step:?}",
                    index + 1
                ));
            }
            steps.push(Step {
                x_m: step.x_m,
                drop_m: step.drop_m,
            });
        }
        Ok(CreekSettings {
            length_m: self.length_m,
            width_m: self.width_m,
            cell_m: self.cell_m,
            discharge_m3_s: self.discharge_m3_s,
            manning: self.manning,
            slope: self.slope,
            channel_width_m: self.channel_width_m,
            bank_height_m: self.bank_height_m,
            meander_amplitude_m: self.meander_amplitude_m,
            meander_wavelength_m: self.meander_wavelength_m,
            riffle_height_m: self.riffle_height_m,
            bar_height_m: self.bar_height_m,
            pebble_relief_m: self.pebble_relief_m,
            pebble_size_m: self.pebble_size_m,
            waterfall_x_m: self.waterfall_x_m,
            waterfall_drop_m: self.waterfall_drop_m,
            steps,
            narrows_from_m: self.narrows_from_m,
            narrows_to_m: self.narrows_to_m,
            narrows_width_m: self.narrows_width_m,
            narrows_bank_height_m: self.narrows_bank_height_m,
            boulders: self.boulders,
            boulder_seed: self.boulder_seed,
            start_dry: self.start_dry,
            time_scale: self.time_scale,
            tracers: self.tracers,
            camera_speed_m_s: self.camera_speed_m_s,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// performance.toml
// ---------------------------------------------------------------------------------------------

/// `performance.toml`: the quality-versus-frame-time switches. The `RGA_*`
/// environment variables override it for one run. The benchmark is environment-only, since it is
/// something you run, not something you configure.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct PerformanceFile {
    /// `msaa4`, `msaa2`, `smaa`, `fxaa`, or `off`.
    pub anti_aliasing: String,
    /// Whether the floor shows eclipse shadows.
    pub floor_eclipse: bool,
    /// Whether frames wait for the display's refresh.
    pub vsync: bool,
    /// Whether the black hole is ray-marched on the GPU; off draws its plain body.
    pub black_hole: bool,
    /// `low`, `medium`, or `high`: how finely the black hole's light is followed.
    pub black_hole_quality: String,
    /// Whether the black hole's sky has stars.
    pub black_hole_stars: bool,
}

impl Default for PerformanceFile {
    fn default() -> Self {
        Self::from_runtime(&PerformanceSettings::default())
    }
}

impl PerformanceFile {
    /// The file that describes `settings`, for saving.
    pub fn from_runtime(settings: &PerformanceSettings) -> Self {
        Self {
            anti_aliasing: settings.anti_aliasing.name().to_string(),
            floor_eclipse: settings.floor_eclipse,
            vsync: settings.vsync,
            black_hole: settings.black_hole,
            black_hole_quality: settings.black_hole_quality.name().to_string(),
            black_hole_stars: settings.black_hole_stars,
        }
    }
}

impl PerformanceFile {
    /// The [`PerformanceSettings`] this file describes, before the environment overrides it, or a
    /// message naming the bad key.
    pub fn into_runtime(self) -> Result<PerformanceSettings, String> {
        let anti_aliasing = AntiAliasing::parse(&self.anti_aliasing).ok_or_else(|| {
            format!(
                "`anti_aliasing` must be msaa4, msaa2, smaa, fxaa, or off, got {:?}",
                self.anti_aliasing
            )
        })?;
        let black_hole_quality =
            BlackHoleQuality::parse(&self.black_hole_quality).ok_or_else(|| {
                format!(
                    "`black_hole_quality` must be low, medium, or high, got {:?}",
                    self.black_hole_quality
                )
            })?;
        Ok(PerformanceSettings {
            anti_aliasing,
            floor_eclipse: self.floor_eclipse,
            vsync: self.vsync,
            black_hole: self.black_hole,
            black_hole_quality,
            black_hole_stars: self.black_hole_stars,
            bench: None,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// spacecraft.toml
// ---------------------------------------------------------------------------------------------

/// `spacecraft.toml`: the fleet, in the order the menu lists it, which craft `R` launches, and
/// what kind of trip it flies. A file with no `[[craft]]` entries keeps the built-in fleet.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct SpacecraftFile {
    /// The name of the craft `R` launches. Optional: the first craft when left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected: Option<String>,
    /// What a flight does at its destination: `"land"`, or `"return"` to swing round it and come
    /// back. Optional: `"land"` when left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trip: Option<String>,
    /// One `[[craft]]` table per spacecraft.
    pub craft: Vec<CraftFile>,
}

/// One `[[craft]]` in `spacecraft.toml`.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CraftFile {
    /// The name shown in the HUD and the arrival pop-up.
    pub name: String,
    /// Mass, in kilograms.
    pub mass_kg: f64,
    /// Radius, in metres. Optional.
    #[serde(default = "default_radius_m")]
    pub radius_m: f64,
    /// Linear colour and opacity, each `0`–`1`. Optional.
    #[serde(default = "default_color")]
    pub color: [f32; 4],
    /// Height above the origin's surface it launches from, in metres. Optional.
    #[serde(default = "default_launch_altitude_m")]
    pub launch_altitude_m: f64,
    /// How it flies: `[craft.propulsion]`.
    pub propulsion: PropulsionFile,
}

fn default_radius_m() -> f64 {
    CRAFT_RADIUS_M
}

fn default_color() -> [f32; 4] {
    let Color { r, g, b, a } = CRAFT_COLOR;
    [r, g, b, a]
}

fn default_launch_altitude_m() -> f64 {
    LAUNCH_ALTITUDE_M
}

/// `[craft.propulsion]`: which way the craft flies, picked by `kind`.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum PropulsionFile {
    /// No engine: launched at up to a speed, then coasts with correction burns.
    Coasting {
        /// The fastest launch it may be given, in m/s.
        max_departure_speed_m_s: f64,
    },
    /// Burns straight at the target.
    Direct {
        /// `[craft.propulsion.engine]`.
        engine: EngineFile,
        /// Acceleration limit, in g. Optional: the engine's full thrust when left out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_acceleration_g: Option<f64>,
    },
    /// Flies the least-energy transfer.
    Transfer {
        /// `[craft.propulsion.engine]`.
        engine: EngineFile,
        /// Acceleration limit, in g. Optional: the engine's full thrust when left out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_acceleration_g: Option<f64>,
    },
    /// A rocket that carries its propellant, flying the least-energy transfer. The craft's
    /// `mass_kg` is its payload.
    Staged {
        /// Acceleration limit, in g.
        max_acceleration_g: f64,
        /// `[[craft.propulsion.stages]]`, in the order they burn.
        stages: Vec<StageFile>,
    },
}

/// One `[[craft.propulsion.stages]]`.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StageFile {
    /// The stage's name.
    pub name: String,
    /// The stage with its tank empty, in kilograms.
    pub dry_mass_kg: f64,
    /// The propellant it starts with, in kilograms.
    pub propellant_kg: f64,
    /// `[craft.propulsion.stages.engine]`.
    pub engine: EngineFile,
}

/// `[craft.propulsion.engine]`.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EngineFile {
    /// The engine's name.
    pub name: String,
    /// Thrust, in newtons.
    pub thrust_n: f64,
    /// Specific impulse, in seconds; the exhaust speed is this times standard gravity.
    pub specific_impulse_s: f64,
}

impl EngineFile {
    fn into_runtime(self) -> Engine {
        Engine {
            name: self.name,
            thrust_n: self.thrust_n,
            exhaust_speed_m_s: self.specific_impulse_s * STANDARD_GRAVITY_M_S2,
        }
    }
}

impl CraftFile {
    fn into_runtime(self) -> Spacecraft {
        let mass_kg = self.mass_kg;
        // An unset limit is the engine's own: full thrust on this mass.
        let limit = |engine: &Engine, g: Option<f64>| {
            g.map_or(engine.thrust_n / mass_kg, |g| g * STANDARD_GRAVITY_M_S2)
        };
        let propulsion = match self.propulsion {
            PropulsionFile::Coasting {
                max_departure_speed_m_s,
            } => Propulsion::Coasting {
                max_departure_speed_m_s,
            },
            PropulsionFile::Direct {
                engine,
                max_acceleration_g,
            } => {
                let engine = engine.into_runtime();
                Propulsion::Direct {
                    max_acceleration_m_s2: limit(&engine, max_acceleration_g),
                    engine,
                }
            }
            PropulsionFile::Transfer {
                engine,
                max_acceleration_g,
            } => {
                let engine = engine.into_runtime();
                Propulsion::Transfer {
                    max_acceleration_m_s2: limit(&engine, max_acceleration_g),
                    engine,
                }
            }
            PropulsionFile::Staged {
                max_acceleration_g,
                stages,
            } => Propulsion::Staged {
                stages: stages
                    .into_iter()
                    .map(|stage| Stage {
                        name: stage.name,
                        dry_mass_kg: stage.dry_mass_kg,
                        propellant_kg: stage.propellant_kg,
                        engine: stage.engine.into_runtime(),
                    })
                    .collect(),
                max_acceleration_m_s2: max_acceleration_g * STANDARD_GRAVITY_M_S2,
            },
        };
        let [r, g, b, a] = self.color;
        Spacecraft {
            name: self.name,
            mass_kg,
            radius_m: self.radius_m,
            color: Color { r, g, b, a },
            launch_altitude_m: self.launch_altitude_m,
            propulsion,
        }
    }
}

impl SpacecraftFile {
    /// The [`Fleet`] this file describes (the built-in one when it lists no craft), or a message
    /// naming the craft that is not valid.
    pub fn into_runtime(self) -> Result<Fleet, String> {
        let trip = match &self.trip {
            None => Trip::default(),
            Some(name) => Trip::from_name(name)
                .ok_or_else(|| format!("`trip` must be \"land\" or \"return\", not {name:?}"))?,
        };
        let selected = self.selected.clone();
        let mut fleet = self.fleet()?;
        fleet.set_trip(trip);
        if let Some(name) = selected {
            let index = fleet
                .craft()
                .iter()
                .position(|craft| craft.name == name)
                .ok_or_else(|| format!("`selected` names no craft in the fleet: {name:?}"))?;
            fleet.select(index);
        }
        Ok(fleet)
    }

    /// The craft this file lists, as a fleet with its first craft selected.
    fn fleet(self) -> Result<Fleet, String> {
        if self.craft.is_empty() {
            return Ok(Fleet::default());
        }
        let craft: Vec<Spacecraft> = self
            .craft
            .into_iter()
            .map(CraftFile::into_runtime)
            .collect();
        for one in &craft {
            if !one.color.is_valid() {
                return Err(format!(
                    "craft {:?}: `color` values must each be between 0 and 1",
                    one.name
                ));
            }
            if !one.is_valid() {
                return Err(format!(
                    "craft {:?}: mass, radius, thrust, specific impulse, acceleration limit and \
                     departure speed must be above zero, and launch altitude zero or above; a \
                     staged craft needs at least one stage, each with a dry mass above zero, and \
                     some propellant",
                    one.name
                ));
            }
        }
        Fleet::new(craft).ok_or_else(|| "the fleet is not valid".to_string())
    }
}

impl UiFile {
    /// The file that describes the three UI resources, for saving.
    pub fn from_runtime(
        crosshair: &CrosshairConfig,
        compass: &CompassConfig,
        arrival: &ArrivalPopupConfig,
    ) -> Self {
        Self {
            crosshair: CrosshairFile::from_runtime(crosshair),
            compass: CompassFile::from_runtime(compass),
            arrival: ArrivalFile::from_runtime(arrival),
        }
    }
}

/// `value` to nine significant digits, for a number the file states in other units than the
/// runtime holds (g, specific impulse): `263 s` saves as `263`, not as the `262.99999999999997`
/// that dividing it back out of an exhaust speed can give.
fn tidy(value: f64) -> f64 {
    format!("{value:.8e}").parse().unwrap_or(value)
}

impl EngineFile {
    fn from_runtime(engine: &Engine) -> Self {
        Self {
            name: engine.name.clone(),
            thrust_n: engine.thrust_n,
            specific_impulse_s: tidy(engine.exhaust_speed_m_s / STANDARD_GRAVITY_M_S2),
        }
    }
}

impl CraftFile {
    fn from_runtime(craft: &Spacecraft) -> Self {
        // A limit equal to the engine's full thrust on this mass is the one left out of the file.
        let limit = |engine: &Engine, max_acceleration_m_s2: f64| {
            (max_acceleration_m_s2 != engine.thrust_n / craft.mass_kg)
                .then(|| tidy(max_acceleration_m_s2 / STANDARD_GRAVITY_M_S2))
        };
        let propulsion = match &craft.propulsion {
            Propulsion::Coasting {
                max_departure_speed_m_s,
            } => PropulsionFile::Coasting {
                max_departure_speed_m_s: *max_departure_speed_m_s,
            },
            Propulsion::Direct {
                engine,
                max_acceleration_m_s2,
            } => PropulsionFile::Direct {
                engine: EngineFile::from_runtime(engine),
                max_acceleration_g: limit(engine, *max_acceleration_m_s2),
            },
            Propulsion::Transfer {
                engine,
                max_acceleration_m_s2,
            } => PropulsionFile::Transfer {
                engine: EngineFile::from_runtime(engine),
                max_acceleration_g: limit(engine, *max_acceleration_m_s2),
            },
            Propulsion::Staged {
                stages,
                max_acceleration_m_s2,
            } => PropulsionFile::Staged {
                max_acceleration_g: tidy(*max_acceleration_m_s2 / STANDARD_GRAVITY_M_S2),
                stages: stages
                    .iter()
                    .map(|stage| StageFile {
                        name: stage.name.clone(),
                        dry_mass_kg: stage.dry_mass_kg,
                        propellant_kg: stage.propellant_kg,
                        engine: EngineFile::from_runtime(&stage.engine),
                    })
                    .collect(),
            },
        };
        let Color { r, g, b, a } = craft.color;
        Self {
            name: craft.name.clone(),
            mass_kg: craft.mass_kg,
            radius_m: craft.radius_m,
            color: [r, g, b, a],
            launch_altitude_m: craft.launch_altitude_m,
            propulsion,
        }
    }
}

impl SpacecraftFile {
    /// The file that describes `fleet`, for saving.
    pub fn from_runtime(fleet: &Fleet) -> Self {
        Self {
            selected: Some(fleet.selected().name.clone()),
            trip: Some(fleet.trip().name().to_string()),
            craft: fleet.craft().iter().map(CraftFile::from_runtime).collect(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// controls.toml
// ---------------------------------------------------------------------------------------------

/// `controls.toml`: `[keys]`, an entry per action (one left out keeps its default key), by its name in
/// [`crate::constants::ACTIONS`], with Bevy's name for the key (`pause = "KeyK"`).
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct ControlsFile {
    /// Action name to key name.
    pub keys: BTreeMap<String, String>,
}

impl ControlsFile {
    /// The file that describes `keymap`, for saving. Every action is written, so the saved file
    /// is a complete list of what each key does.
    pub fn from_runtime(keymap: &KeyMap) -> Self {
        Self {
            keys: Action::ALL
                .into_iter()
                .map(|action| (action.info().name.to_string(), key_name(keymap.key(action))))
                .collect(),
        }
    }

    /// The [`KeyMap`] this file describes, or a message naming the bad entry.
    pub fn into_runtime(self) -> Result<KeyMap, String> {
        let overrides = self
            .keys
            .iter()
            .map(|(name, key)| {
                let action = Action::from_name(name)
                    .ok_or_else(|| format!("`keys.{name}` is not an action that can be bound"))?;
                let key = parse_key(key).ok_or_else(|| {
                    format!("`keys.{name}`: {key:?} is not a key that can be bound")
                })?;
                Ok((action, key))
            })
            .collect::<Result<Vec<_>, String>>()?;
        KeyMap::with_overrides(overrides)
    }
}
