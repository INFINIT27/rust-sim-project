//! `experiment_13`, gas past a shape: a wind of real air, at a set temperature and pressure,
//! through a box with a shape in it, solved by the lattice Boltzmann method on the GPU
//! ([`crate::fluid::lattice_boltzmann_3d`], [`crate::compute::lattice_boltzmann`]).
//!
//! [`build_gas`] turns [`GasSettings`] (from `config/gas.toml`) into a [`GasRun`]: the lattice's
//! setup, the air ([`Air`], from [`crate::fluid::air`]) and the [`LatticeUnits`] that turn the
//! lattice's numbers into metres, seconds and newtons. The constants' module docs work through the
//! shipped flow.
//!
//! # Units
//!
//! The lattice has its own units: a node apart, a step long, its gas at rest of density `1`. Three
//! choices fix them against the world, and every other number follows:
//!
//! - the **node spacing** `Δx = L / N`, the shape's size `L` over the nodes across it;
//! - the **step** `Δt = U_lattice Δx / U`, which makes the wind `U` (m/s) the lattice speed
//!   `U_lattice` (nodes a step, [`GasSettings::lattice_speed`]);
//! - the **density**: the lattice's `1` is the air's `ρ`.
//!
//! Then the Reynolds number is the same in both, `U L / ν = U_lattice N / ν_lattice`, which sets the
//! lattice's viscosity `ν_lattice = U_lattice N / Re`; a force is `F = F_lattice ρ Δx⁴ / Δt²`; and a
//! pressure `p − p₀ = c_s² (ρ_lattice − 1) ρ (Δx/Δt)²`. The gas on the lattice is slightly
//! compressible (`Ma_lattice = U_lattice √3`), the air at these winds is not (`Ma = U / C_s`, its
//! own, shown in the panel); the difference is the scheme's error, `Ma_lattice²`.
//!
//! # Coordinates
//!
//! The lattice's: `x` downwind from the inlet, `y` across, `z` up, a node at each whole number. The
//! cylinder stands upright along `z`, a pole in the wind; a wing spans `y` and lifts along `z`; the
//! car stands on the floor, `z = −½` (its wall, half a node below the first row).

use crate::fluid::air::{density_kg_m3, kinematic_viscosity_m2_s, sound_speed_m_s, viscosity_pa_s};
use std::sync::Arc;

use crate::fluid::gas_bodies::Body;
use crate::fluid::gas_mesh::{read_model, MeshField, Triangle};
use crate::fluid::gas_shapes::{AHMED_CLEARANCE, AHMED_HEIGHT, AHMED_WIDTH};
use crate::fluid::lattice_boltzmann::Banks;
use crate::fluid::lattice_boltzmann_3d::{Ends3d, GasSetup3d, Shape3d, SOUND_SPEED_SQ};
use crate::physics_utils::physics_constants::{AIR_HEAT_CAPACITY_RATIO, SEA_LEVEL_PRESSURE_PA};
use crate::projects::fluids::constants::{
    GAS_BOX_SIZES, GAS_CAMERA_SPEED_M_S, GAS_CAR_SLANT_DEG, GAS_CELLS_ACROSS, GAS_LATTICE_SPEED,
    GAS_MAX_NODES, GAS_SHAPE_SIZE_M, GAS_SMAGORINSKY, GAS_SMOKE, GAS_SPONGE_SIZES,
    GAS_STEPS_PER_FRAME, GAS_TEMPERATURE_C, GAS_UPSTREAM_SIZES, GAS_WIND_M_S, GAS_WING,
};

/// Kelvin at `0 °C`.
const CELSIUS_ZERO_K: f64 = 273.15; // ALGORITHM CONSTANT: the Celsius scale's definition
/// The block's edges' radius, as a fraction of its side.
const BLOCK_ROUNDING: f64 = 0.1; // ALGORITHM CONSTANT: the block's shape
/// How hard the wake is nudged at the start, as a fraction of the wind, so a symmetric shape
/// starts shedding in a few passes of its size rather than waiting for round-off to grow.
const WAKE_NUDGE: f64 = 0.1; // ALGORITHM CONSTANT: starting the street
/// How many whole periods the record must hold for [`shedding_frequency`] to name one.
const MIN_PERIODS: f64 = 2.0; // ALGORITHM CONSTANT: a frequency needs two periods
/// How far the spectrum's peak must stand above the median of the band [`shedding_frequency`]
/// searches, in power. The largest of a hundred bins of white noise is about seven times their
/// median (the largest of `K` exponential variables is near `ln K` times their mean, the median
/// `ln 2` times it); a shedding's peak stands hundreds of times above it.
const PEAK_OVER_MEDIAN: f64 = 20.0; // ALGORITHM CONSTANT: a peak, not noise
/// The most samples [`shedding_frequency`] transforms: a longer record is first averaged in blocks,
/// which keeps the band's frequencies (at most a quarter of the blocks' rate) and bounds the cost.
const SPECTRUM_SAMPLES: usize = 8192; // ALGORITHM CONSTANT: bounding the cost a frame

/// The shape in the wind.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum GasShapeKind {
    /// An upright circular cylinder, through the box's whole height.
    Cylinder,
    /// A sphere.
    Sphere,
    /// A cube with rounded edges.
    Block,
    /// A NACA four-digit wing.
    Wing,
    /// Ahmed's car-like body, on the floor.
    Car,
    /// A generic rocket ([`Body::Rocket`]).
    Rocket,
    /// An airliner with the NASA Common Research Model's wing ([`Body::Airliner`]).
    Airliner,
    /// A generic saloon car of a DrivAer's proportions, on the floor ([`Body::Sedan`]).
    Sedan,
    /// A generic open-wheel racing car, on the floor ([`Body::OpenWheeler`]).
    RaceCar,
    /// The CAARC tall building, a sharp-edged block on the floor.
    Building,
    /// The NREL 5-MW wind turbine, on the floor ([`Body::Turbine`]).
    Turbine,
    /// A bridge deck: a sharp rectangle five times as long as it is deep, through the box's whole
    /// height, as the BARC benchmark's.
    Bridge,
    /// A model read from an STL or OBJ file ([`crate::fluid::gas_mesh`]).
    Model,
}

/// The CAARC building's depth along the wind over its height: `30 m` over `180 m` (A. De Alwis et
/// al., arXiv:2202.02795, § 3.1: the CAARC standard tall building, `30 m × 45 m × 180 m`).
pub const CAARC_DEPTH: f64 = 30.0 / 180.0; // ALGORITHM CONSTANT: the CAARC building
/// Its breadth across the wind over its height: `45 m` over `180 m` (the same).
pub const CAARC_BREADTH: f64 = 45.0 / 180.0; // ALGORITHM CONSTANT: the CAARC building
/// The BARC bridge deck's length along the wind over its depth (Bruno et al.'s 2014 benchmark, as
/// A. Chiarini and M. Quadrio, arXiv:2105.00910, Table 1, give it: a `5:1` rectangle with sharp
/// corners, its coefficients on its depth).
pub const BARC_LENGTH: f64 = 5.0; // ALGORITHM CONSTANT: the BARC rectangle
/// How finely a model's distance is sampled, in nodes.
const MODEL_SPACING: f64 = 0.5; // ALGORITHM CONSTANT: the model's field
/// Where the floor is, `z` in nodes: its wall half a node below the first row (the solver's
/// bounce-back), for a shape standing on it.
const FLOOR: f64 = -0.5; // ALGORITHM CONSTANT: halfway bounce-back

/// A box, a distance from the inlet and a resolution a shape fits: what the menu sets when the
/// shape is chosen, and `gas.toml` assumes when it leaves them out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeFit {
    /// The box's length, width and height, in shape sizes.
    pub box_sizes: [f64; 3],
    /// How far the shape's middle stands from the inlet, in shape sizes.
    pub upstream_sizes: f64,
    /// Nodes across the shape's size.
    pub cells_across: f64,
}

impl GasShapeKind {
    /// Every shape, in the menu's order.
    pub const ALL: [Self; 13] = [
        Self::Cylinder,
        Self::Sphere,
        Self::Block,
        Self::Wing,
        Self::Car,
        Self::Rocket,
        Self::Airliner,
        Self::Sedan,
        Self::RaceCar,
        Self::Building,
        Self::Turbine,
        Self::Bridge,
        Self::Model,
    ];

    /// Its name in `gas.toml`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Cylinder => "cylinder",
            Self::Sphere => "sphere",
            Self::Block => "block",
            Self::Wing => "wing",
            Self::Car => "car",
            Self::Rocket => "rocket",
            Self::Airliner => "airliner",
            Self::Sedan => "sedan",
            Self::RaceCar => "racecar",
            Self::Building => "building",
            Self::Turbine => "turbine",
            Self::Bridge => "bridge",
            Self::Model => "model",
        }
    }

    /// Every key, for a message: `"cylinder, sphere, … or model"`.
    pub fn keys() -> String {
        let keys: Vec<&str> = Self::ALL.iter().map(|k| k.key()).collect();
        format!(
            "{} or {}",
            keys[..keys.len() - 1].join(", "),
            keys[keys.len() - 1]
        )
    }

    /// The composite body it is, if it is one.
    pub fn body(self) -> Option<Body> {
        match self {
            Self::Rocket => Some(Body::Rocket),
            Self::Airliner => Some(Body::Airliner),
            Self::Sedan => Some(Body::Sedan),
            Self::RaceCar => Some(Body::OpenWheeler),
            Self::Turbine => Some(Body::Turbine),
            _ => None,
        }
    }

    /// Whether it can be pitched nose up ([`GasSettings::pitch_deg`]).
    pub fn pitches(self) -> bool {
        matches!(self, Self::Rocket | Self::Airliner)
    }

    /// The box, the distance from the inlet and the resolution it fits: room round it to shed,
    /// and its thin parts several nodes across, in at most `10.2` million nodes.
    pub fn fit(self) -> ShapeFit {
        let fit = |box_sizes, upstream_sizes, cells_across| ShapeFit {
            box_sizes,
            upstream_sizes,
            cells_across,
        };
        match self {
            Self::Cylinder | Self::Sphere | Self::Block | Self::Wing | Self::Car => {
                fit(GAS_BOX_SIZES, GAS_UPSTREAM_SIZES, GAS_CELLS_ACROSS)
            }
            // 512 x 77 x 77 nodes: the body 10.7 nodes across.
            Self::Rocket => fit([4.0, 0.6, 0.6], 1.2, 128.0),
            // 448 x 230 x 90: the fuselage 11.6 nodes across, the wing's tip 5.2 nodes long.
            Self::Airliner => fit([4.0, 2.05, 0.8], 1.1, 112.0),
            // 512 x 102 x 64: the car 20 nodes high.
            Self::Sedan | Self::RaceCar => fit([8.0, 1.6, 1.0], 2.5, 64.0),
            // 384 x 128 x 128: the building 16 nodes across.
            Self::Building => fit([6.0, 2.0, 2.0], 2.0, 64.0),
            // 320 x 160 x 200: the blades' roots 2 nodes across; their outer parts are
            // thickened to be seen (gas_bodies::THINNEST_HALF_NODES).
            Self::Turbine => fit([4.0, 2.0, 2.5], 1.5, 80.0),
            // 480 x 160 x 48: the deck 16 nodes deep, a slab of it.
            Self::Bridge => fit([30.0, 10.0, 3.0], 8.0, 16.0),
            // 512 x 128 x 128.
            Self::Model => fit([8.0, 2.0, 2.0], 2.5, 64.0),
        }
    }

    /// The shape `gas.toml`'s `key` names.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    /// Its name in the menu and the panel.
    pub fn label(self) -> &'static str {
        match self {
            Self::Cylinder => "Cylinder",
            Self::Sphere => "Sphere",
            Self::Block => "Block",
            Self::Wing => "Wing",
            Self::Car => "Car (Ahmed body)",
            Self::Rocket => "Rocket",
            Self::Airliner => "Airliner (NASA CRM wing)",
            Self::Sedan => "Saloon car",
            Self::RaceCar => "Open-wheel racing car",
            Self::Building => "Tall building (CAARC)",
            Self::Turbine => "Wind turbine (NREL 5 MW)",
            Self::Bridge => "Bridge deck (5:1)",
            Self::Model => "Model file (STL/OBJ)",
        }
    }

    /// What its size is.
    pub fn size_name(self) -> &'static str {
        match self {
            Self::Cylinder | Self::Sphere => "diameter",
            Self::Block => "side",
            Self::Wing => "chord",
            Self::Car | Self::Rocket | Self::Sedan | Self::RaceCar | Self::Model => "length",
            Self::Airliner => "span",
            Self::Building => "height",
            Self::Turbine => "rotor diameter",
            Self::Bridge => "depth",
        }
    }

    /// The axis its lift is along, `1` (`y`, across) or `2` (`z`, up): across the wind for a bluff
    /// shape, which sheds side to side, and for the building, the turbine and the deck (standing
    /// through the box as the cylinder does); up for the wing, the cars, the rocket, the airliner
    /// and a model.
    pub fn lift_axis(self) -> usize {
        match self {
            Self::Wing
            | Self::Car
            | Self::Rocket
            | Self::Airliner
            | Self::Sedan
            | Self::RaceCar
            | Self::Model => 2,
            _ => 1,
        }
    }
}

/// What the coloured slice shows.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum SliceQuantity {
    /// The speed over the wind's.
    Speed,
    /// The pressure coefficient, `C_p = (p − p₀) / (½ ρ U²)`.
    Pressure,
    /// The vorticity about the slice's normal, in wind speeds per shape size.
    Vorticity,
}

impl SliceQuantity {
    /// Every one, in the menu's order.
    pub const ALL: [Self; 3] = [Self::Speed, Self::Pressure, Self::Vorticity];

    /// Its name in `gas.toml`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Speed => "speed",
            Self::Pressure => "pressure",
            Self::Vorticity => "vorticity",
        }
    }

    /// The quantity `gas.toml`'s `key` names.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|q| q.key() == key)
    }

    /// Its name in the menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::Speed => "Speed",
            Self::Pressure => "Pressure",
            Self::Vorticity => "Vorticity",
        }
    }

    /// Its number in the slice's shader.
    pub fn code(self) -> u32 {
        match self {
            Self::Speed => 0,
            Self::Pressure => 1,
            Self::Vorticity => 2,
        }
    }
}

/// The gas, the wind, the shape, the box and the views: `config/gas.toml`.
#[derive(Clone, Debug, PartialEq)]
pub struct GasSettings {
    /// The air's temperature, `°C`.
    pub temperature_c: f64,
    /// Its pressure, `Pa`.
    pub pressure_pa: f64,
    /// The wind's speed, `m/s`.
    pub wind_m_s: f64,
    /// The shape.
    pub shape: GasShapeKind,
    /// Its size ([`GasShapeKind::size_name`]), `m`.
    pub size_m: f64,
    /// Nodes across its size.
    pub cells_across: f64,
    /// The box's length, width and height, in shape sizes.
    pub box_sizes: [f64; 3],
    /// How far the shape stands from the inlet, in shape sizes (to its middle).
    pub upstream_sizes: f64,
    /// Walls on the box's sides, top and bottom, as in a wind tunnel; otherwise they are periodic,
    /// as open air. The car always has its floor.
    pub tunnel_walls: bool,
    /// The wing's NACA four-digit section.
    pub wing_naca: String,
    /// The wing's angle of attack, degrees.
    pub wing_angle_deg: f64,
    /// The wing's span, in chords.
    pub wing_span_sizes: f64,
    /// The car's slant, degrees.
    pub car_slant_deg: f64,
    /// The rocket's or the airliner's pitch, nose up, degrees: its angle of attack.
    pub pitch_deg: f64,
    /// The model's file, an `.stl` or an `.obj`, for the shape [`GasShapeKind::Model`].
    pub model_file: String,
    /// Which of the model's axes points into the wind, at the inlet: `x`, `-x`, `y`, `-y`, `z`
    /// or `-z`.
    pub model_nose: String,
    /// Which of its axes points up; square to `model_nose`.
    pub model_up: String,
    /// Whether the model stands on the floor, as a vehicle; otherwise it floats in the middle.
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
    /// Whether the coloured slice is drawn.
    pub show_slice: bool,
    /// What the slice shows.
    pub slice: SliceQuantity,
    /// The slice's height, as a fraction of the box's.
    pub slice_height: f64,
    /// The camera's speed, `m/s`.
    pub camera_speed_m_s: f32,
}

impl Default for GasSettings {
    fn default() -> Self {
        Self {
            temperature_c: GAS_TEMPERATURE_C,
            pressure_pa: SEA_LEVEL_PRESSURE_PA,
            wind_m_s: GAS_WIND_M_S,
            shape: GasShapeKind::Cylinder,
            size_m: GAS_SHAPE_SIZE_M,
            cells_across: GAS_CELLS_ACROSS,
            box_sizes: GAS_BOX_SIZES,
            upstream_sizes: GAS_UPSTREAM_SIZES,
            tunnel_walls: false,
            wing_naca: GAS_WING.0.to_string(),
            wing_angle_deg: GAS_WING.1,
            wing_span_sizes: GAS_WING.2,
            car_slant_deg: GAS_CAR_SLANT_DEG,
            pitch_deg: 0.0,
            model_file: String::new(),
            model_nose: "-x".to_string(),
            model_up: "z".to_string(),
            model_on_ground: false,
            lattice_speed: GAS_LATTICE_SPEED,
            smagorinsky: GAS_SMAGORINSKY,
            sponge_sizes: GAS_SPONGE_SIZES,
            steps_per_frame: GAS_STEPS_PER_FRAME,
            smoke: GAS_SMOKE.0,
            flow_lines: GAS_SMOKE.1,
            show_smoke: true,
            show_flow_lines: false,
            show_slice: true,
            slice: SliceQuantity::Vorticity,
            slice_height: 0.5,
            camera_speed_m_s: GAS_CAMERA_SPEED_M_S,
        }
    }
}

/// A NACA four-digit section's `[m, p, t]` (camber, where it is highest, thickness, in chords),
/// from its digits: `"2412"` is `[0.02, 0.4, 0.12]`.
pub fn naca_digits(code: &str) -> Option<[f64; 3]> {
    let digits: Vec<u32> = code
        .trim()
        .chars()
        .map(|c| c.to_digit(10))
        .collect::<Option<_>>()?;
    let [m, p, t1, t2] = digits[..] else {
        return None;
    };
    let section = [
        f64::from(m) / 100.0,
        f64::from(p) / 10.0,
        f64::from(10 * t1 + t2) / 100.0,
    ];
    // Camber needs somewhere to be highest; a thickness of nothing is no wing.
    ((m == 0 || p > 0) && section[2] > 0.0).then_some(section)
}

/// The unit vector a model axis's name gives: `x`, `-x`, `y`, `-y`, `z` or `-z`.
fn model_axis(name: &str) -> Option<[f64; 3]> {
    let name = name.trim();
    let (sign, axis) = match name.strip_prefix('-') {
        Some(axis) => (-1.0, axis),
        None => (1.0, name.strip_prefix('+').unwrap_or(name)),
    };
    let a = ["x", "y", "z"].iter().position(|&n| n == axis)?;
    let mut v = [0.0; 3];
    v[a] = sign;
    Some(v)
}

impl GasSettings {
    /// Whether the shape stands on the floor: the cars, the building, the turbine, and a model if
    /// it is told to.
    pub fn on_ground(&self) -> bool {
        match self.shape {
            GasShapeKind::Car | GasShapeKind::Building => true,
            GasShapeKind::Model => self.model_on_ground,
            kind => kind.body().is_some_and(Body::on_ground),
        }
    }

    /// The model's triangles turned into the lattice's frame (`x` downwind, `z` up) by
    /// `model_nose` and `model_up`, in the file's units.
    pub fn model_triangles(&self) -> Result<Vec<Triangle>, String> {
        let nose = model_axis(&self.model_nose).ok_or_else(|| {
            format!(
                "`model_nose` must be x, -x, y, -y, z or -z, got \"{}\"",
                self.model_nose
            )
        })?;
        let up = model_axis(&self.model_up).ok_or_else(|| {
            format!(
                "`model_up` must be x, -x, y, -y, z or -z, got \"{}\"",
                self.model_up
            )
        })?;
        if nose.iter().zip(&up).any(|(a, b)| a * b != 0.0) {
            return Err(format!(
                "`model_up` (\"{}\") must be square to `model_nose` (\"{}\")",
                self.model_up, self.model_nose
            ));
        }
        if self.model_file.trim().is_empty() {
            return Err("`model_file` must name an .stl or .obj file for the model".to_string());
        }
        let triangles = read_model(&self.model_file)?;
        // The lattice's axes in the model's: downwind is away from the nose, up is up, and
        // across completes them.
        let ex = nose.map(|v| -v);
        let ez = up;
        let ey = [
            ez[1] * ex[2] - ez[2] * ex[1],
            ez[2] * ex[0] - ez[0] * ex[2],
            ez[0] * ex[1] - ez[1] * ex[0],
        ];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        Ok(triangles
            .iter()
            .map(|t| t.map(|c| [dot(c, ex), dot(c, ey), dot(c, ez)]))
            .collect())
    }

    /// The shape's length, width and height in its sizes: what the box must hold. The cylinder
    /// and the bridge deck have no height (they span the box), the wing is given a size each way
    /// (as before its span counted), and a turned body the box its turned bounds fill.
    pub fn extent(&self) -> Result<[f64; 3], String> {
        Ok(match self.shape {
            GasShapeKind::Cylinder => [1.0, 1.0, 0.0],
            GasShapeKind::Sphere | GasShapeKind::Block | GasShapeKind::Wing => [1.0; 3],
            GasShapeKind::Car => [1.0, AHMED_WIDTH, AHMED_HEIGHT + AHMED_CLEARANCE],
            GasShapeKind::Building => [CAARC_DEPTH, CAARC_BREADTH, 1.0],
            GasShapeKind::Bridge => [BARC_LENGTH, 1.0, 0.0],
            GasShapeKind::Model => {
                let (low, high) = triangle_bounds(&self.model_triangles()?);
                let long = high[0] - low[0];
                if long.is_nan() || long <= 0.0 {
                    return Err("the model has no length along the wind".to_string());
                }
                std::array::from_fn(|a| (high[a] - low[a]) / long)
            }
            kind => {
                let body = kind.body().expect("every other shape is a body");
                let pitch = if kind.pitches() {
                    self.pitch_deg.to_radians()
                } else {
                    0.0
                };
                let shape = Shape3d::Body {
                    body,
                    centre: [0.0; 3],
                    size: 1.0,
                    pitch,
                };
                let (low, high) = shape.bounds();
                std::array::from_fn(|a| high[a] - low[a])
            }
        })
    }

    /// The air's temperature in kelvin.
    pub fn temperature_k(&self) -> f64 {
        self.temperature_c + CELSIUS_ZERO_K
    }

    /// The box in nodes, `[nx, ny, nz]`.
    pub fn nodes(&self) -> [usize; 3] {
        self.box_sizes
            .map(|sizes| ((sizes * self.cells_across).round() as usize).max(3))
    }

    /// Whether these settings make a box the gas can run in: `Err` names the key at fault. The
    /// checks `config` reads `gas.toml` through, and the menu checks an edit with.
    pub fn check(&self) -> Result<(), String> {
        for (key, value, (low, high)) in [
            ("temperature_c", self.temperature_c, (-100.0, 300.0)),
            ("pressure_pa", self.pressure_pa, (1e3, 1e7)),
            ("wind_m_s", self.wind_m_s, (1e-4, 300.0)),
            ("size_m", self.size_m, (1e-4, 100.0)),
            ("cells_across", self.cells_across, (4.0, 128.0)),
            (
                "upstream_sizes",
                self.upstream_sizes,
                (1.0, self.box_sizes[0] - 1.0),
            ),
            ("wing_angle_deg", self.wing_angle_deg, (-30.0, 30.0)),
            ("wing_span_sizes", self.wing_span_sizes, (0.1, 1000.0)),
            ("car_slant_deg", self.car_slant_deg, (0.0, 40.0)),
            ("lattice_speed", self.lattice_speed, (0.005, 0.15)),
            ("smagorinsky", self.smagorinsky, (0.0, 0.2)),
            (
                "sponge_sizes",
                self.sponge_sizes,
                (0.0, self.box_sizes[0] / 2.0),
            ),
            ("slice_height", self.slice_height, (0.0, 1.0)),
            (
                "camera_speed_m_s",
                f64::from(self.camera_speed_m_s),
                (1e-4, 1e3),
            ),
        ] {
            if !(low..=high).contains(&value) {
                return Err(format!("`{key}` must be from {low} to {high}, got {value}"));
            }
        }
        if !(-30.0..=30.0).contains(&self.pitch_deg) {
            return Err(format!(
                "`pitch_deg` must be from -30 to 30, got {}",
                self.pitch_deg
            ));
        }
        // Twice the shape's width and height, room to pass it; half a size of gas before and
        // behind it.
        let [long, wide, high] = self.extent()?;
        let half = 0.5 * long;
        if self.upstream_sizes < half + 0.5 {
            return Err(format!(
                "`upstream_sizes` must be at least {} for the {}, {} sizes long, got {}",
                half + 0.5,
                self.shape.key(),
                long,
                self.upstream_sizes
            ));
        }
        for (key, value, least) in [
            (
                "box_sizes[0] (length)",
                self.box_sizes[0],
                (self.upstream_sizes + half + 0.5).max(4.0),
            ),
            ("box_sizes[1] (width)", self.box_sizes[1], 2.0 * wide),
            ("box_sizes[2] (height)", self.box_sizes[2], 2.0 * high),
        ] {
            if !(value.is_finite() && value >= least) {
                return Err(format!(
                    "`{key}` must be at least {least} {} sizes for the {}, got {value}",
                    self.shape.size_name(),
                    self.shape.key()
                ));
            }
        }
        let nodes: usize = self.nodes().iter().product();
        if nodes > GAS_MAX_NODES {
            return Err(format!(
                "the box is {nodes} nodes, more than {GAS_MAX_NODES}: fewer `cells_across` or a \
                 smaller box"
            ));
        }
        if naca_digits(&self.wing_naca).is_none() {
            return Err(format!(
                "`wing_naca` must be four digits, as \"2412\", got \"{}\"",
                self.wing_naca
            ));
        }
        for (key, value, (low, high)) in [
            ("steps_per_frame", self.steps_per_frame, (1, 256)),
            ("smoke", self.smoke, (0, 1_000_000)),
            ("flow_lines", self.flow_lines, (0, 4096)),
        ] {
            if !(low..=high).contains(&value) {
                return Err(format!("`{key}` must be from {low} to {high}, got {value}"));
            }
        }
        Ok(())
    }
}

/// Air at a temperature and pressure, by the U.S. Standard Atmosphere 1976's equations
/// ([`crate::fluid::air`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// `K`.
    pub temperature_k: f64,
    /// `Pa`.
    pub pressure_pa: f64,
    /// `kg/m³`.
    pub density_kg_m3: f64,
    /// `Pa·s`.
    pub viscosity_pa_s: f64,
    /// `m²/s`.
    pub kinematic_viscosity_m2_s: f64,
    /// `m/s`.
    pub sound_speed_m_s: f64,
}

impl Air {
    /// Air at `temperature_k` and `pressure_pa`.
    pub fn at(temperature_k: f64, pressure_pa: f64) -> Self {
        Self {
            temperature_k,
            pressure_pa,
            density_kg_m3: density_kg_m3(pressure_pa, temperature_k),
            viscosity_pa_s: viscosity_pa_s(temperature_k),
            kinematic_viscosity_m2_s: kinematic_viscosity_m2_s(pressure_pa, temperature_k),
            sound_speed_m_s: sound_speed_m_s(temperature_k),
        }
    }
}

/// The lattice's units against the world's: see the module docs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatticeUnits {
    /// A node's spacing, `m`.
    pub cell_m: f64,
    /// A step, `s`.
    pub step_s: f64,
    /// The air's density, `kg/m³`: the lattice's `1`.
    pub density_kg_m3: f64,
}

impl LatticeUnits {
    /// A lattice velocity in `m/s`.
    pub fn speed_m_s(&self, lattice: f64) -> f64 {
        lattice * self.cell_m / self.step_s
    }

    /// A lattice force in newtons.
    pub fn force_n(&self, lattice: f64) -> f64 {
        lattice * self.density_kg_m3 * self.cell_m.powi(4) / self.step_s.powi(2)
    }

    /// A lattice density's pressure above the gas at rest's, `Pa`.
    pub fn pressure_pa(&self, density: f64) -> f64 {
        SOUND_SPEED_SQ * (density - 1.0) * self.density_kg_m3 * (self.cell_m / self.step_s).powi(2)
    }
}

/// Everything the view needs to run one gas: the lattice, the air, the units and the shape's
/// figures.
#[derive(Clone, Debug, PartialEq)]
pub struct GasRun {
    /// The lattice's setup.
    pub setup: GasSetup3d,
    /// The shape, as the settings name it.
    pub kind: GasShapeKind,
    /// The air.
    pub air: Air,
    /// The units.
    pub units: LatticeUnits,
    /// The wind in lattice units.
    pub lattice_speed: f64,
    /// The shape's size in nodes.
    pub size_nodes: f64,
    /// The area its forces are measured against, in nodes²: its frontal area, or a wing's
    /// planform.
    pub reference_area_nodes: f64,
    /// The axis its lift is along ([`GasShapeKind::lift_axis`]).
    pub lift_axis: usize,
    /// `U L / ν`.
    pub reynolds: f64,
    /// `U / C_s`, the air's.
    pub mach: f64,
    /// Where the shape's middle is, in nodes: where the wake is nudged.
    pub centre: [f64; 3],
}

impl GasRun {
    /// The velocity to start node `(x, y, z)` at: the wind, nudged sideways along the lift's axis
    /// in a patch behind the shape so the wake starts swinging at once.
    pub fn initial_velocity(&self, x: usize, y: usize, z: usize) -> [f64; 3] {
        let u = self.lattice_speed;
        let d = self.size_nodes;
        let [cx, cy, cz] = self.centre;
        let behind = (x as f64 - cx - d) / d;
        let across = (y as f64 - cy) / d;
        let up = (z as f64 - cz) / d;
        let mut velocity = [u, 0.0, 0.0];
        let patch = (-(behind * behind + across * across + up * up)).exp();
        velocity[self.lift_axis] = WAKE_NUDGE * u * patch;
        velocity
    }

    /// A drag or lift in the lattice's units as a coefficient, `F / (½ ρ U² A)`.
    pub fn coefficient(&self, lattice_force: f64) -> f64 {
        lattice_force / (0.5 * self.lattice_speed.powi(2) * self.reference_area_nodes)
    }

    /// The Strouhal number of a shedding frequency in cycles per step: `f L / U`.
    pub fn strouhal(&self, per_step: f64) -> f64 {
        per_step * self.size_nodes / self.lattice_speed
    }
}

/// The air's Mach number past which the menu and the panel warn that it is squeezed.
///
/// **Why this value.** Where the air stops against the shape it is then `4.6 %` denser than in the
/// wind ([`stagnation_density_rise`]), and the solver, whose gas stands in for an incompressible
/// one (its own Mach number held at `U_lattice √3`, whatever the wind), leaves that out. The
/// user chose to warn here (2026-12-22).
///
/// **Used by.** [`mach_warning`]: the menu's Air and wind group (`ui::settings`) and the panel
/// (`ui::gas_hud`).
///
/// **If you change it.** The caution appears at another wind; nothing the solver does changes.
pub const COMPRESSIBLE_MACH: f64 = 0.3; // ALGORITHM CONSTANT: where to warn

/// How much denser air at Mach `mach` is where it is brought to rest, over its density in the
/// wind: `(1 + (γ − 1) M² / 2)^(1/(γ − 1)) − 1`, with `γ` air's
/// ([`AIR_HEAT_CAPACITY_RATIO`]). It follows for a perfect gas brought to rest without heat or
/// friction, from the energy equation `c_p T + u² / 2 = c_p T₀` and `ρ ∝ T^(1/(γ − 1))` along an
/// isentrope.
pub fn stagnation_density_rise(mach: f64) -> f64 {
    let g = AIR_HEAT_CAPACITY_RATIO;
    (1.0 + 0.5 * (g - 1.0) * mach * mach).powf(1.0 / (g - 1.0)) - 1.0
}

/// The warning for a wind of Mach `mach`, if it is past [`COMPRESSIBLE_MACH`].
pub fn mach_warning(mach: f64) -> Option<String> {
    (mach > COMPRESSIBLE_MACH).then(|| {
        format!(
            "Mach {mach:.2}: past {COMPRESSIBLE_MACH} the air is squeezed ({:.1} % denser where it \
             stops), which this solver leaves out; it runs, but less faithfully.",
            100.0 * stagnation_density_rise(mach)
        )
    })
}

impl GasSettings {
    /// The wind's Mach number in this air.
    pub fn mach(&self) -> f64 {
        self.wind_m_s / Air::at(self.temperature_k(), self.pressure_pa).sound_speed_m_s
    }

    /// [`mach_warning`] for these settings: the menu's caution.
    pub fn mach_warning(&self) -> Option<String> {
        mach_warning(self.mach())
    }
}

/// The box the triangles lie in, `(lowest, highest)`.
fn triangle_bounds(triangles: &[Triangle]) -> ([f64; 3], [f64; 3]) {
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for corner in triangles.iter().flatten() {
        for a in 0..3 {
            low[a] = low[a].min(corner[a]);
            high[a] = high[a].max(corner[a]);
        }
    }
    (low, high)
}

/// The run `settings` describe. Call [`GasSettings::check`] first: this assumes they pass.
///
/// # Panics
///
/// If a model's file can no longer be read: [`try_build_gas`] says so instead.
pub fn build_gas(settings: &GasSettings) -> GasRun {
    try_build_gas(settings).expect("the settings were checked")
}

/// The run `settings` describe, or why a model's file could not be read.
pub fn try_build_gas(settings: &GasSettings) -> Result<GasRun, String> {
    let air = Air::at(settings.temperature_k(), settings.pressure_pa);
    let n = settings.cells_across;
    let size = settings.size_m;
    let speed = settings.lattice_speed;
    let units = LatticeUnits {
        cell_m: size / n,
        step_s: speed * (size / n) / settings.wind_m_s,
        density_kg_m3: air.density_kg_m3,
    };
    let reynolds = settings.wind_m_s * size / air.kinematic_viscosity_m2_s;
    let [nx, ny, nz] = settings.nodes();
    // Between nodes across, so a symmetric shape sits on a symmetric grid.
    let middle = |nodes: usize| nodes as f64 / 2.0 - 0.5;
    let x0 = settings.upstream_sizes * n;
    let (y0, z0) = (middle(ny), middle(nz));
    let side = if settings.tunnel_walls {
        Banks::Walls
    } else {
        Banks::Periodic
    };
    let mut lids = side;
    let (shape, area, centre) = match settings.shape {
        GasShapeKind::Cylinder => (
            Shape3d::Cylinder {
                axis: [x0, y0],
                radius: n / 2.0,
            },
            n * nz as f64,
            [x0, y0, z0],
        ),
        GasShapeKind::Sphere => (
            Shape3d::Sphere {
                centre: [x0, y0, z0],
                radius: n / 2.0,
            },
            std::f64::consts::PI * n * n / 4.0,
            [x0, y0, z0],
        ),
        GasShapeKind::Block => (
            Shape3d::Block {
                centre: [x0, y0, z0],
                half: [n / 2.0; 3],
                rounding: BLOCK_ROUNDING * n,
            },
            n * n,
            [x0, y0, z0],
        ),
        GasShapeKind::Wing => {
            let [camber, camber_at, thickness] =
                naca_digits(&settings.wing_naca).unwrap_or([0.0, 0.0, 0.12]);
            let span = (settings.wing_span_sizes * n).min(ny as f64);
            // As wide as the box, with periodic sides, it is endless.
            let endless = span >= ny as f64 && side == Banks::Periodic;
            (
                Shape3d::Wing {
                    leading: [x0 - n / 2.0, y0, z0],
                    chord: n,
                    span: if endless { f64::INFINITY } else { span },
                    camber,
                    camber_at,
                    thickness,
                    angle: settings.wing_angle_deg.to_radians(),
                },
                n * span,
                [x0, y0, z0],
            )
        }
        GasShapeKind::Car => {
            lids = Banks::Walls;
            let floor = FLOOR;
            (
                Shape3d::Ahmed {
                    nose: [x0 - n / 2.0, y0, floor + AHMED_CLEARANCE * n],
                    length: n,
                    slant: settings.car_slant_deg.to_radians(),
                },
                AHMED_WIDTH * AHMED_HEIGHT * n * n,
                [x0, y0, floor + (AHMED_CLEARANCE + 0.5 * AHMED_HEIGHT) * n],
            )
        }
        GasShapeKind::Building => {
            lids = Banks::Walls;
            let centre = [x0, y0, FLOOR + 0.5 * n];
            (
                Shape3d::Block {
                    centre,
                    half: [0.5 * CAARC_DEPTH * n, 0.5 * CAARC_BREADTH * n, 0.5 * n],
                    rounding: 0.0,
                },
                CAARC_BREADTH * n * n,
                centre,
            )
        }
        GasShapeKind::Bridge => (
            Shape3d::Block {
                centre: [x0, y0, z0],
                half: [0.5 * BARC_LENGTH * n, 0.5 * n, f64::INFINITY],
                rounding: 0.0,
            },
            n * nz as f64,
            [x0, y0, z0],
        ),
        GasShapeKind::Model => {
            let triangles = settings.model_triangles()?;
            let (low, high) = triangle_bounds(&triangles);
            let scale = n / (high[0] - low[0]);
            let on_ground = settings.on_ground();
            if on_ground {
                lids = Banks::Walls;
            }
            // Its bounds' middle at the shape's place; on the floor, its foot on it.
            let middle: [f64; 3] = std::array::from_fn(|a| 0.5 * (low[a] + high[a]));
            let centre = [
                x0,
                y0,
                if on_ground {
                    FLOOR + 0.5 * (high[2] - low[2]) * scale
                } else {
                    z0
                },
            ];
            let placed: Vec<Triangle> = triangles
                .iter()
                .map(|t| t.map(|c| std::array::from_fn(|a| centre[a] + (c[a] - middle[a]) * scale)))
                .collect();
            let field = MeshField::new(&placed, MODEL_SPACING);
            let area = field.frontal_area();
            (Shape3d::Mesh(Arc::new(field)), area, centre)
        }
        kind => {
            let body = kind.body().expect("every other shape is a body");
            let pitch = if kind.pitches() {
                settings.pitch_deg.to_radians()
            } else {
                0.0
            };
            let centre = if body.on_ground() {
                lids = Banks::Walls;
                let (low, high) = body.bounds();
                [
                    x0,
                    y0,
                    FLOOR + 0.5 * (high[2] - low[2]) / body.per_size() * n,
                ]
            } else {
                [x0, y0, z0]
            };
            (
                Shape3d::Body {
                    body,
                    centre,
                    size: n,
                    pitch,
                },
                body.reference_area() * n * n,
                centre,
            )
        }
    };
    let setup = GasSetup3d {
        nx,
        ny,
        nz,
        viscosity: speed * n / reynolds,
        smagorinsky: settings.smagorinsky,
        ends: Ends3d::Open {
            inflow: vec![[speed, 0.0, 0.0]; ny * nz],
            outflow_density: 1.0,
            sponge: (settings.sponge_sizes * n).round() as usize,
        },
        banks: side,
        lids,
        shape: Some(shape),
    };
    Ok(GasRun {
        setup,
        kind: settings.shape,
        air,
        units,
        lattice_speed: speed,
        size_nodes: n,
        reference_area_nodes: area,
        lift_axis: settings.shape.lift_axis(),
        reynolds,
        mach: settings.wind_m_s / air.sound_speed_m_s,
        centre,
    })
}

/// How often `lift` swings, in cycles per sample: the strongest frequency of its spectrum up to
/// `highest` cycles per sample, if it stands out as a peak.
///
/// The record, less its mean, is averaged in blocks (so at most `SPECTRUM_SAMPLES` are left,
/// and the band stays under a quarter of their rate), windowed by Hann's window, and its power
/// found at each whole number of cycles from two up to `highest`; the strongest is refined between
/// its neighbours by golden-section search of the windowed transform's power. `None` if the record
/// holds fewer than `MIN_PERIODS` of it, or its power is under `PEAK_OVER_MEDIAN` times the
/// band's median: noise, or a turbulent wake with no frequency of its own.
///
/// A spectrum rather than the crossings of the mean: past `Re ≈ 1000` the wake's turbulence
/// crosses the mean many times a period (measured: the crossings gave `St 0.58` and `0.70` for a
/// cylinder at `Re 1400` and `137 000`, whose street sheds near `0.2`).
pub fn shedding_frequency(lift: &[f64], highest: f64) -> Option<f64> {
    let highest = highest.min(0.5);
    if lift.len() < 8 || highest.is_nan() || highest <= 0.0 {
        return None;
    }
    // Blocks short enough to keep the band under a quarter of their rate, long enough to leave at
    // most SPECTRUM_SAMPLES of them.
    let block = lift
        .len()
        .div_ceil(SPECTRUM_SAMPLES)
        .min(((0.25 / highest) as usize).max(1))
        .max(1);
    let mean = lift.iter().sum::<f64>() / lift.len() as f64;
    let samples: Vec<f64> = lift
        .chunks_exact(block)
        .map(|c| c.iter().sum::<f64>() / block as f64 - mean)
        .collect();
    let n = samples.len();
    let windowed: Vec<f64> = samples
        .iter()
        .enumerate()
        .map(|(k, v)| {
            let hann = 0.5 - 0.5 * (std::f64::consts::TAU * k as f64 / n as f64).cos();
            v * hann
        })
        .collect();
    // The power at `cycles` cycles over the record (any real number of them).
    // A phasor turned by the step's rotation each sample, rather than a sine and a cosine each.
    let power = |cycles: f64| {
        let (sin, cos) = (std::f64::consts::TAU * cycles / n as f64).sin_cos();
        let (mut c, mut s) = (1.0, 0.0);
        let (mut re, mut im) = (0.0, 0.0);
        for v in &windowed {
            re += v * c;
            im -= v * s;
            (c, s) = (c * cos - s * sin, s * cos + c * sin);
        }
        re * re + im * im
    };
    let top = (highest * block as f64 * n as f64).floor() as usize;
    if top < 4 {
        return None;
    }
    let band: Vec<f64> = (2..=top).map(|k| power(k as f64)).collect();
    let (peak, &strongest) = band.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
    let mut sorted = band.clone();
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    // A peak in the top bin is the edge of one above the band, leaking in.
    if strongest.is_nan() || strongest <= PEAK_OVER_MEDIAN * median || peak + 2 == top {
        return None;
    }
    // Golden-section search for the maximum between the neighbouring bins.
    let centre = (peak + 2) as f64;
    let (mut low, mut high) = (centre - 1.0, centre + 1.0);
    let ratio = (5f64.sqrt() - 1.0) / 2.0;
    for _ in 0..40 {
        let a = high - ratio * (high - low);
        let b = low + ratio * (high - low);
        if power(a) < power(b) {
            low = a;
        } else {
            high = b;
        }
    }
    let cycles = 0.5 * (low + high);
    if cycles < MIN_PERIODS {
        return None;
    }
    Some(cycles / (n * block) as f64)
}

/// Roshko's Strouhal number for a circular cylinder at Reynolds number `re` (A. Roshko, "On the
/// development of turbulent wakes from vortex streets", NACA Report 1191, Eqs. 2a and 2b):
/// `0.212 (1 − 21.2/R)` in the stable range `50 < R < 150`, `0.212 (1 − 12.7/R)` in the irregular
/// `300 < R < 2000`; `None` between and beyond, where the report fits none.
pub fn roshko_strouhal(re: f64) -> Option<f64> {
    if re > 50.0 && re < 150.0 {
        Some(0.212 * (1.0 - 21.2 / re))
    } else if re > 300.0 && re < 2000.0 {
        Some(0.212 * (1.0 - 12.7 / re))
    } else {
        None
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/gas_tests.rs"]
mod tests;
