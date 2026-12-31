//! `experiment_12`, a shallow creek: ankle- to knee-deep water winding down a gravel bed, between
//! pools and riffles, past bars that dry out on the inside of its bends, over a waterfall and a step of
//! rock and through a narrows, round boulders that mostly stand out of it.
//!
//! Shallow water is where the solver shows most of what it does: water parting round rocks that
//! stand out of it and closing behind them, wet and dry ground at every bar and stone, flow quick
//! and shallow over a riffle then slow and deep in the pool below, a jump at the foot of the step.
//! A deep river hides most of that under a smooth surface.
//!
//! The ground is modelled in Blender and read from a file ([`Ground::creek`]). [`build_creek`] puts it and
//! [`CreekSettings`] (from `config/creek.toml`) into a [`ShallowWater`] grid, by [`super::channel`],
//! which also says where `x`, `y` and `z` point.
//!
//! # The waterfall
//!
//! A cliff straight across the whole valley, over a pool. The shallow-water equations have no falling
//! sheet, so on the GPU the water leaves the grid at the brink and falls as parcels into the pool
//! ([`crate::fluid::jet`]); where the brink is, [`CREEK_BRINK`] says, and a test holds it to the ground's.
//! On the CPU the water turns critical at the brink, runs down the face as a thin, fast layer that
//! friction holds well under free fall's speed, and jumps in the pool.

use crate::fluid::jet::Brink;
use crate::fluid::shallow_water::ShallowWater;
use crate::projects::fluids::channel::{build, inlet_of, Asked};
use crate::projects::fluids::constants::{
    CREEK_BRINK, CREEK_CAMERA_SPEED_M_S, CREEK_CELL_M, CREEK_CLEAR_M, CREEK_DISCHARGE_M3_S,
    CREEK_EYE_M, CREEK_MANNING, CREEK_TARGET_M, CREEK_TIME_SCALE, CREEK_TRACERS,
};
use crate::projects::fluids::ground::Ground;
use crate::projects::fluids::setup::{FluidSetup, Skin};

/// The creek's flow, grid and look: `config/creek.toml`. Applies from the next launch. Its shape is the
/// ground's.
#[derive(Clone, Debug, PartialEq)]
pub struct CreekSettings {
    /// A grid cell's side, in metres.
    pub cell_m: f64,
    /// The water poured in at the top, in `m³/s`.
    pub discharge_m3_s: f64,
    /// Manning's roughness of the bed, in `s/m^{1/3}`.
    pub manning: f64,
    /// Whether the run opens on an empty channel, the creek's first flood running down it, rather
    /// than on the creek already flowing.
    pub start_dry: bool,
    /// Simulated seconds per real second.
    pub time_scale: f64,
    /// How many tracers float on the water.
    pub tracers: usize,
    /// The camera's speed, in metres per second.
    pub camera_speed_m_s: f32,
}

impl Default for CreekSettings {
    /// The shipped creek, from [`super::constants`].
    fn default() -> Self {
        Self {
            cell_m: CREEK_CELL_M,
            discharge_m3_s: CREEK_DISCHARGE_M3_S,
            manning: CREEK_MANNING,
            start_dry: false,
            time_scale: CREEK_TIME_SCALE,
            tracers: CREEK_TRACERS,
            camera_speed_m_s: CREEK_CAMERA_SPEED_M_S,
        }
    }
}

impl CreekSettings {
    fn asked(&self) -> Asked<'static> {
        Asked {
            ground: Ground::creek(),
            cell_m: self.cell_m,
            discharge_m3_s: self.discharge_m3_s,
            manning: self.manning,
            time_scale: self.time_scale,
            tracers: self.tracers,
            camera_speed_m_s: self.camera_speed_m_s,
        }
    }

    /// Whether these settings build a creek, or a message naming the first bad key as
    /// `creek.toml` spells it. `config` reads the file through this, and the menu checks an edit
    /// with it before applying it.
    ///
    /// # Examples
    ///
    /// ```
    /// use physics_sandbox::CreekSettings;
    ///
    /// assert_eq!(CreekSettings::default().check(), Ok(()));
    /// let slick = CreekSettings { manning: -0.1, ..CreekSettings::default() };
    /// assert!(slick.check().unwrap_err().contains("manning"));
    /// ```
    pub fn check(&self) -> Result<(), String> {
        self.asked().check()
    }

    /// The grid's size in cells, `(along, across)`: the ground's length and width over the cell,
    /// rounded.
    pub fn cells(&self) -> (usize, usize) {
        self.asked().cells()
    }
}

/// The creek as a grid, already running unless [`CreekSettings::start_dry`]: see [`build`].
pub fn build_creek(settings: &CreekSettings) -> ShallowWater {
    build(&settings.asked(), settings.start_dry)
}

/// The waterfall's brink, for its falling sheet.
pub fn creek_brink() -> Brink {
    let (x_m, foot_m, drop_m) = CREEK_BRINK;
    Brink {
        x_m,
        foot_m,
        drop_m,
    }
}

/// The creek ready to run and draw: [`build_creek`]; its waterfall; the pictures its ground is coloured
/// with; and the camera, downstream of the waterfall and looking back up at it.
pub fn creek_setup(settings: &CreekSettings) -> FluidSetup {
    let water = build_creek(settings);
    FluidSetup {
        brink: Some(creek_brink()),
        skin: Skin::of("creek"),
        clear_m: CREEK_CLEAR_M,
        inlet: inlet_of(&water),
        water,
        eye: CREEK_EYE_M,
        target: CREEK_TARGET_M,
        tracers: settings.tracers,
        time_scale: settings.time_scale,
        camera_speed_m_s: settings.camera_speed_m_s,
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/creek_tests.rs"]
mod tests;
