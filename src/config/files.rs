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
use crate::performance::{AntiAliasing, BlackHoleQuality, PerformanceSettings, SkyDetail, SkyMode};
use crate::physics_utils::physics_constants::STANDARD_GRAVITY_M_S2;
use crate::projects::fluids::creek::{CreekSettings, Step};
use crate::projects::fluids::gas::{GasSettings, GasShapeKind, SliceQuantity};
use crate::projects::fluids::reactor::{
    BurstChoice, CutPage, EdgeChoice, ReactorMachine, ReactorSettings, Scenario, SectionQuantity,
};
use crate::projects::fluids::stream::{Rock, StreamSettings};
use crate::projects::interstellar::binary_black_hole::BinarySettings;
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
// binary.toml
// ---------------------------------------------------------------------------------------------

/// `binary.toml`: the orbit of the two black holes in `experiment_10`. Changing it starts them again.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct BinaryFile {
    /// How far from round the orbit starts: `0`, a circle, to `0.4`.
    pub eccentricity: f64,
}

impl BinaryFile {
    /// The file that describes `settings`, for saving.
    pub fn from_runtime(settings: &BinarySettings) -> Self {
        Self {
            eccentricity: settings.eccentricity,
        }
    }

    /// The [`BinarySettings`] this file describes, or a message naming the bad key.
    pub fn into_runtime(self) -> Result<BinarySettings, String> {
        let settings = BinarySettings {
            eccentricity: self.eccentricity,
        };
        settings.check().map(|()| settings)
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

    /// The [`StreamSettings`] this file describes, or a message naming the bad key: the checks
    /// are [`StreamSettings::check`]'s, which the menu applies to an edit too.
    pub fn into_runtime(self) -> Result<StreamSettings, String> {
        let settings = StreamSettings {
            length_m: self.length_m,
            width_m: self.width_m,
            cell_m: self.cell_m,
            slope: self.slope,
            discharge_m3_s: self.discharge_m3_s,
            manning: self.manning,
            sill_x_m: self.sill_x_m,
            sill_height_m: self.sill_height_m,
            sill_length_m: self.sill_length_m,
            rocks: self
                .rocks
                .into_iter()
                .map(|rock| Rock {
                    x_m: rock.x_m,
                    y_m: rock.y_m,
                    radius_m: rock.radius_m,
                    height_m: rock.height_m,
                })
                .collect(),
            time_scale: self.time_scale,
            tracers: self.tracers,
            camera_speed_m_s: self.camera_speed_m_s,
        };
        settings.check()?;
        Ok(settings)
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

    /// The [`CreekSettings`] this file describes, or a message naming the bad key: the checks
    /// are [`CreekSettings::check`]'s, which the menu applies to an edit too.
    pub fn into_runtime(self) -> Result<CreekSettings, String> {
        let settings = CreekSettings {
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
            steps: self
                .steps
                .into_iter()
                .map(|step| Step {
                    x_m: step.x_m,
                    drop_m: step.drop_m,
                })
                .collect(),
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
        };
        settings.check()?;
        Ok(settings)
    }
}

// ---------------------------------------------------------------------------------------------
// gas.toml
// ---------------------------------------------------------------------------------------------

/// `gas.toml`: `experiment_13`'s air, wind, shape, box and views. The views apply as they are
/// changed; the rest from the next start.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct GasFile {
    /// The air's temperature, `°C`.
    pub temperature_c: f64,
    /// Its pressure, `Pa`.
    pub pressure_pa: f64,
    /// The wind's speed, `m/s`.
    pub wind_m_s: f64,
    /// `cylinder`, `sphere`, `block`, `wing`, `car`, `rocket`, `airliner`, `sedan`, `racecar`,
    /// `building`, `turbine`, `bridge` or `model`.
    pub shape: String,
    /// The shape's size, `m`: a diameter, a side, a chord, a length, a span, a height or a depth.
    pub size_m: f64,
    /// Nodes across the shape's size; left out, the shape's fit's ([`GasShapeKind::fit`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cells_across: Option<f64>,
    /// The box's length, width and height, in shape sizes; left out, the shape's fit's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub box_sizes: Option<[f64; 3]>,
    /// How far the shape's middle stands from the inlet, in shape sizes; left out, the shape's
    /// fit's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upstream_sizes: Option<f64>,
    /// Walls round the box, as a wind tunnel's; otherwise its sides are periodic.
    pub tunnel_walls: bool,
    /// The wing's NACA four-digit section, as `"2412"`.
    pub wing_naca: String,
    /// The wing's angle of attack, degrees.
    pub wing_angle_deg: f64,
    /// The wing's span, in chords.
    pub wing_span_sizes: f64,
    /// The car's slant, degrees.
    pub car_slant_deg: f64,
    /// The rocket's or the airliner's pitch, nose up, degrees.
    pub pitch_deg: f64,
    /// How fast the rocket's engines blow, in winds; `0` for off.
    pub exhaust_winds: f64,
    /// The model's `.stl` or `.obj` file.
    pub model_file: String,
    /// Which of the model's axes points into the wind: `x`, `-x`, `y`, `-y`, `z` or `-z`.
    pub model_nose: String,
    /// Which of its axes points up.
    pub model_up: String,
    /// Whether the model stands on the floor.
    pub model_on_ground: bool,
    /// The wind in lattice units, nodes a step.
    pub lattice_speed: f64,
    /// Smagorinsky's constant.
    pub smagorinsky: f64,
    /// The viscous layer before the outlet, in shape sizes.
    pub sponge_sizes: f64,
    /// Steps a frame.
    pub steps_per_frame: u32,
    /// Smoke particles.
    pub smoke: u32,
    /// Flow lines.
    pub flow_lines: u32,
    /// Whether the smoke is drawn.
    pub show_smoke: bool,
    /// Whether the flow lines are drawn.
    pub show_flow_lines: bool,
    /// Whether the flow lines follow the flow averaged over time, rather than the gas as it is now.
    pub average_flow_lines: bool,
    /// Whether the coloured slice is drawn.
    pub show_slice: bool,
    /// `speed`, `pressure` or `vorticity`.
    pub slice: String,
    /// The slice's height, a fraction of the box's.
    pub slice_height: f64,
    /// The camera's speed, `m/s`.
    pub camera_speed_m_s: f32,
}

impl Default for GasFile {
    /// The default settings, but with the box, the distance from the inlet and the resolution
    /// left to the shape's fit, so a file that names only a shape gets a box that holds it.
    fn default() -> Self {
        Self {
            cells_across: None,
            box_sizes: None,
            upstream_sizes: None,
            ..Self::from_runtime(&GasSettings::default())
        }
    }
}

impl GasFile {
    /// The file that describes `settings`.
    pub fn from_runtime(settings: &GasSettings) -> Self {
        Self {
            temperature_c: settings.temperature_c,
            pressure_pa: settings.pressure_pa,
            wind_m_s: settings.wind_m_s,
            shape: settings.shape.key().to_string(),
            size_m: settings.size_m,
            cells_across: Some(settings.cells_across),
            box_sizes: Some(settings.box_sizes),
            upstream_sizes: Some(settings.upstream_sizes),
            tunnel_walls: settings.tunnel_walls,
            wing_naca: settings.wing_naca.clone(),
            wing_angle_deg: settings.wing_angle_deg,
            wing_span_sizes: settings.wing_span_sizes,
            car_slant_deg: settings.car_slant_deg,
            pitch_deg: settings.pitch_deg,
            exhaust_winds: settings.exhaust_winds,
            model_file: settings.model_file.clone(),
            model_nose: settings.model_nose.clone(),
            model_up: settings.model_up.clone(),
            model_on_ground: settings.model_on_ground,
            lattice_speed: settings.lattice_speed,
            smagorinsky: settings.smagorinsky,
            sponge_sizes: settings.sponge_sizes,
            steps_per_frame: settings.steps_per_frame,
            smoke: settings.smoke,
            flow_lines: settings.flow_lines,
            show_smoke: settings.show_smoke,
            show_flow_lines: settings.show_flow_lines,
            average_flow_lines: settings.average_flow_lines,
            show_slice: settings.show_slice,
            slice: settings.slice.key().to_string(),
            slice_height: settings.slice_height,
            camera_speed_m_s: settings.camera_speed_m_s,
        }
    }

    /// The [`GasSettings`] this file describes, or a message naming the bad key: the checks are
    /// [`GasSettings::check`]'s, which the menu applies to an edit too.
    pub fn into_runtime(self) -> Result<GasSettings, String> {
        let shape = GasShapeKind::from_key(&self.shape).ok_or_else(|| {
            format!(
                "`shape` must be {}, got \"{}\"",
                GasShapeKind::keys(),
                self.shape
            )
        })?;
        let fit = shape.fit();
        let slice = SliceQuantity::from_key(&self.slice).ok_or_else(|| {
            format!(
                "`slice` must be speed, pressure or vorticity, got \"{}\"",
                self.slice
            )
        })?;
        let settings = GasSettings {
            temperature_c: self.temperature_c,
            pressure_pa: self.pressure_pa,
            wind_m_s: self.wind_m_s,
            shape,
            size_m: self.size_m,
            cells_across: self.cells_across.unwrap_or(fit.cells_across),
            box_sizes: self.box_sizes.unwrap_or(fit.box_sizes),
            upstream_sizes: self.upstream_sizes.unwrap_or(fit.upstream_sizes),
            tunnel_walls: self.tunnel_walls,
            wing_naca: self.wing_naca,
            wing_angle_deg: self.wing_angle_deg,
            wing_span_sizes: self.wing_span_sizes,
            car_slant_deg: self.car_slant_deg,
            pitch_deg: self.pitch_deg,
            exhaust_winds: self.exhaust_winds,
            model_file: self.model_file,
            model_nose: self.model_nose,
            model_up: self.model_up,
            model_on_ground: self.model_on_ground,
            lattice_speed: self.lattice_speed,
            smagorinsky: self.smagorinsky,
            sponge_sizes: self.sponge_sizes,
            steps_per_frame: self.steps_per_frame,
            smoke: self.smoke,
            flow_lines: self.flow_lines,
            show_smoke: self.show_smoke,
            show_flow_lines: self.show_flow_lines,
            average_flow_lines: self.average_flow_lines,
            show_slice: self.show_slice,
            slice,
            slice_height: self.slice_height,
            camera_speed_m_s: self.camera_speed_m_s,
        };
        settings.check()?;
        Ok(settings)
    }
}

// ---------------------------------------------------------------------------------------------
// reactor.toml
// ---------------------------------------------------------------------------------------------

/// `reactor.toml`: `experiment_14`'s machine, how it is run, and its views. The machine, the number of
/// ions and where the discharge starts apply from the next start; the rest as they are changed.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct ReactorFile {
    /// `iter`, `sparc`, `own` (`7 m`), `own_large` (`10 m`), `own_largest` (`12 m`), `own_slim` (`13 m`, slim), `own_hybrid` (`13 m`, bent main coils) or `own_stellarator` (`13 m`).
    pub machine: String,
    /// `power`, `long` or `longest`: what it is run for.
    pub scenario: String,
    /// The coils' field, `T`; left out, the machine's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_t: Option<f64>,
    /// The plasma's current, `MA`; left out, the machine's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_ma: Option<f64>,
    /// Electrons the pellets are to keep up, `10²⁰` per cubic metre; left out, the machine's run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub density_e20: Option<f64>,
    /// Heating from outside, `MW`; left out, the machine's run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heating_mw: Option<f64>,
    /// A pellet's volume, `mm³`; left out, the machine's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pellet_mm3: Option<f64>,
    /// The most pellets a second; left out, the machine's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pellets_per_s: Option<f64>,
    /// Deuterium let in as gas, `Pa m³/s`; left out, the machine's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gas_pa_m3_s: Option<f64>,
    /// The share of the pellets that is tritium.
    pub tritium_share: f64,
    /// How hard the pumps pull, over what the divertor was designed for.
    pub pumping: f64,
    /// See [`ReactorSettings::wave_drive`].
    pub wave_drive: f64,
    /// How well the plasma holds its heat, over the usual; left out, the scenario's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confinement: Option<f64>,
    /// Whether the heating drives the current too; left out, the scenario's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drives_current: Option<bool>,
    /// How big the cooling towers are, over those the machine is built with; left out, the scenario's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cooling: Option<f64>,
    /// `auto`, `high` or `low`: which mode the plasma is in.
    pub edge: String,
    /// `none`, `controlled` or `natural`: the bursts of its edge in H-mode.
    pub bursts: String,
    /// Whether its core crashes every so often.
    pub sawteeth: bool,
    /// Whether it is run as a pulse, from beginning to end.
    pub pulse: bool,
    /// The average temperature it starts at, `keV`.
    pub start_kev: f64,
    /// The share of the density there at the start.
    pub start_fill: f64,
    /// Seconds of the discharge a real second.
    pub discharge_pace: f64,
    /// Fuel ions followed.
    pub fuel_ions: u32,
    /// Reactions followed at once at `1 GW`.
    pub reactions: u32,
    /// The ions' steps a frame.
    pub steps_per_frame: u32,
    /// Whether the fuel is drawn.
    pub show_fuel: bool,
    /// Whether the helium nuclei fusion makes are drawn.
    pub show_alphas: bool,
    /// Whether its neutrons are drawn.
    pub show_neutrons: bool,
    /// Whether the pellets, the gas and what leaves for the pumps are drawn.
    pub show_exhaust: bool,
    /// Whether field lines are drawn.
    pub show_field_lines: bool,
    /// Whether the magnetic field of the coils is drawn.
    pub show_magnetic_field: bool,
    /// Whether the plasma's glow is drawn.
    pub show_glow: bool,
    /// Whether the vessel and the coils are drawn.
    pub show_machine: bool,
    /// Whether the panel with the cut through the whole machine is shown.
    pub show_cutaway: bool,
    /// Which of its pages: `temperature`, `pressure`, `stress` or `field`.
    pub cut_page: String,
    /// Whether the water that cools the machine is drawn.
    pub show_water: bool,
    /// Whether a plasma past a limit is lost.
    pub disruptions: bool,
    /// Whether the machine is guarded against that.
    pub protection: bool,
    /// Whether the machine is drawn cut open, or whole.
    pub cut_open: bool,
    /// Whether the coloured cut through the plasma is drawn.
    pub show_section: bool,
    /// `temperature`, `density` or `fusion`.
    pub section: String,
    /// The camera's speed, `m/s`.
    pub camera_speed_m_s: f32,
}

impl Default for ReactorFile {
    /// The default settings, but with how the machine is run left to the machine, so a file that names
    /// only a machine runs it as it should be.
    fn default() -> Self {
        Self {
            field_t: None,
            current_ma: None,
            density_e20: None,
            heating_mw: None,
            pellet_mm3: None,
            pellets_per_s: None,
            gas_pa_m3_s: None,
            confinement: None,
            drives_current: None,
            cooling: None,
            ..Self::from_runtime(&ReactorSettings::default())
        }
    }
}

impl ReactorFile {
    /// The file that describes `settings`.
    pub fn from_runtime(settings: &ReactorSettings) -> Self {
        Self {
            machine: settings.machine.key().to_string(),
            scenario: settings.scenario.key().to_string(),
            field_t: Some(settings.field_t),
            current_ma: Some(settings.current_ma),
            density_e20: Some(settings.density_e20),
            heating_mw: Some(settings.heating_mw),
            pellet_mm3: Some(settings.pellet_mm3),
            pellets_per_s: Some(settings.pellets_per_s),
            gas_pa_m3_s: Some(settings.gas_pa_m3_s),
            tritium_share: settings.tritium_share,
            pumping: settings.pumping,
            wave_drive: settings.wave_drive,
            confinement: Some(settings.confinement),
            drives_current: Some(settings.drives_current),
            cooling: Some(settings.cooling),
            edge: settings.edge.key().to_string(),
            bursts: settings.bursts.key().to_string(),
            sawteeth: settings.sawteeth,
            pulse: settings.pulse,
            start_kev: settings.start_kev,
            start_fill: settings.start_fill,
            discharge_pace: settings.discharge_pace,
            fuel_ions: settings.fuel_ions,
            reactions: settings.reactions,
            steps_per_frame: settings.steps_per_frame,
            show_fuel: settings.show_fuel,
            show_alphas: settings.show_alphas,
            show_neutrons: settings.show_neutrons,
            show_exhaust: settings.show_exhaust,
            show_field_lines: settings.show_field_lines,
            show_magnetic_field: settings.show_magnetic_field,
            show_glow: settings.show_glow,
            show_machine: settings.show_machine,
            show_cutaway: settings.show_cutaway,
            cut_page: settings.cut_page.key().to_string(),
            show_water: settings.show_water,
            disruptions: settings.disruptions,
            protection: settings.protection,
            cut_open: settings.cut_open,
            show_section: settings.show_section,
            section: settings.section.key().to_string(),
            camera_speed_m_s: settings.camera_speed_m_s,
        }
    }

    /// The [`ReactorSettings`] this file describes, or a message naming the bad key: the checks are
    /// [`ReactorSettings::check`]'s, which the menu applies to an edit too.
    pub fn into_runtime(self) -> Result<ReactorSettings, String> {
        let machine = ReactorMachine::from_key(&self.machine).ok_or_else(|| {
            format!(
                "`machine` must be iter, sparc or own, got \"{}\"",
                self.machine
            )
        })?;
        let section = SectionQuantity::from_key(&self.section).ok_or_else(|| {
            format!(
                "`section` must be temperature, density or fusion, got \"{}\"",
                self.section
            )
        })?;
        let cut_page = CutPage::from_key(&self.cut_page).ok_or_else(|| {
            format!(
                "`cut_page` must be temperature, pressure, stress or field, got \"{}\"",
                self.cut_page
            )
        })?;
        let edge = EdgeChoice::from_key(&self.edge)
            .ok_or_else(|| format!("`edge` must be auto, high or low, got \"{}\"", self.edge))?;
        let bursts = BurstChoice::from_key(&self.bursts).ok_or_else(|| {
            format!(
                "`bursts` must be none, controlled or natural, got \"{}\"",
                self.bursts
            )
        })?;
        let scenario = Scenario::from_key(&self.scenario).ok_or_else(|| {
            format!(
                "`scenario` must be power, long or longest, got \"{}\"",
                self.scenario
            )
        })?;
        let run = machine.run_in(scenario);
        let settings = ReactorSettings {
            machine,
            scenario,
            field_t: self.field_t.unwrap_or(run.field_t),
            current_ma: self.current_ma.unwrap_or(run.current_ma),
            density_e20: self.density_e20.unwrap_or(run.density_e20),
            heating_mw: self.heating_mw.unwrap_or(run.heating_mw),
            pellet_mm3: self.pellet_mm3.unwrap_or(run.pellet_mm3),
            pellets_per_s: self.pellets_per_s.unwrap_or(run.pellets_per_s),
            gas_pa_m3_s: self.gas_pa_m3_s.unwrap_or(run.gas_pa_m3_s),
            tritium_share: self.tritium_share,
            pumping: self.pumping,
            wave_drive: self.wave_drive,
            confinement: self.confinement.unwrap_or(run.confinement),
            drives_current: self.drives_current.unwrap_or(run.drives_current),
            cooling: self.cooling.unwrap_or(run.cooling),
            edge,
            bursts,
            sawteeth: self.sawteeth,
            pulse: self.pulse,
            start_kev: self.start_kev,
            start_fill: self.start_fill,
            discharge_pace: self.discharge_pace,
            fuel_ions: self.fuel_ions,
            reactions: self.reactions,
            steps_per_frame: self.steps_per_frame,
            show_fuel: self.show_fuel,
            show_alphas: self.show_alphas,
            show_neutrons: self.show_neutrons,
            show_exhaust: self.show_exhaust,
            show_field_lines: self.show_field_lines,
            show_magnetic_field: self.show_magnetic_field,
            show_glow: self.show_glow,
            show_machine: self.show_machine,
            show_cutaway: self.show_cutaway,
            cut_page,
            show_water: self.show_water,
            disruptions: self.disruptions,
            protection: self.protection,
            cut_open: self.cut_open,
            show_section: self.show_section,
            section,
            camera_speed_m_s: self.camera_speed_m_s,
        };
        settings.check()?;
        Ok(settings)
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
    /// `off`, `generated`, or `real`: the sky behind the black holes and the wormhole.
    pub sky: String,
    /// `4k`, `8k`, or `16k`: the real sky's Milky Way detail.
    pub sky_detail: String,
    /// The switch `sky` replaced, still read so older files load: `false` is `sky = "off"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub black_hole_stars: Option<bool>,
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
            sky: settings.sky.name().to_string(),
            sky_detail: settings.sky_detail.name().to_string(),
            black_hole_stars: None,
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
        let mut sky = SkyMode::parse(&self.sky)
            .ok_or_else(|| format!("`sky` must be off, generated, or real, got {:?}", self.sky))?;
        if self.black_hole_stars == Some(false) {
            sky = SkyMode::Off;
        }
        let sky_detail = SkyDetail::parse(&self.sky_detail).ok_or_else(|| {
            format!(
                "`sky_detail` must be 4k, 8k, or 16k, got {:?}",
                self.sky_detail
            )
        })?;
        Ok(PerformanceSettings {
            anti_aliasing,
            floor_eclipse: self.floor_eclipse,
            vsync: self.vsync,
            black_hole: self.black_hole,
            black_hole_quality,
            sky,
            sky_detail,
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
