//! `experiment_11`, water in a stream: a gravel bed between eroded banks, with boulders in it and a
//! ledge of rock across it.
//!
//! The ground is modelled in Blender and read from a file ([`Ground::stream`]). [`build_stream`] puts it
//! and [`StreamSettings`] (from `config/stream.toml`) into a [`ShallowWater`] grid, by
//! [`super::channel`], which also says where `x`, `y` and `z` point. The module docs of
//! [`super::constants`] say what comes of it.

use crate::fluid::shallow_water::ShallowWater;
use crate::projects::fluids::channel::{build, inlet_of, Asked};
use crate::projects::fluids::constants::{
    STREAM_CAMERA_SPEED_M_S, STREAM_CELL_M, STREAM_CLEAR_M, STREAM_DISCHARGE_M3_S, STREAM_EYE_M,
    STREAM_MANNING, STREAM_TARGET_M, STREAM_TIME_SCALE, STREAM_TRACERS,
};
use crate::projects::fluids::ground::Ground;
use crate::projects::fluids::setup::{FluidSetup, Skin};

/// The stream's flow, grid and look: `config/stream.toml`. Applies from the next launch. Its shape is
/// the ground's.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamSettings {
    /// A grid cell's side, in metres.
    pub cell_m: f64,
    /// The water poured in at the inlet, in `m³/s`.
    pub discharge_m3_s: f64,
    /// Manning's roughness of the bed, in `s/m^{1/3}`.
    pub manning: f64,
    /// Simulated seconds per real second.
    pub time_scale: f64,
    /// How many tracers float on the water.
    pub tracers: usize,
    /// The camera's speed, in metres per second.
    pub camera_speed_m_s: f32,
}

impl Default for StreamSettings {
    /// The shipped stream, from [`super::constants`].
    fn default() -> Self {
        Self {
            cell_m: STREAM_CELL_M,
            discharge_m3_s: STREAM_DISCHARGE_M3_S,
            manning: STREAM_MANNING,
            time_scale: STREAM_TIME_SCALE,
            tracers: STREAM_TRACERS,
            camera_speed_m_s: STREAM_CAMERA_SPEED_M_S,
        }
    }
}

impl StreamSettings {
    fn asked(&self) -> Asked<'static> {
        Asked {
            ground: Ground::stream(),
            cell_m: self.cell_m,
            discharge_m3_s: self.discharge_m3_s,
            manning: self.manning,
            time_scale: self.time_scale,
            tracers: self.tracers,
            camera_speed_m_s: self.camera_speed_m_s,
        }
    }

    /// Whether these settings build a stream, or a message naming the first bad key as
    /// `stream.toml` spells it. `config` reads the file through this, and the menu checks an edit
    /// with it before applying it.
    ///
    /// # Examples
    ///
    /// ```
    /// use physics_sandbox::StreamSettings;
    ///
    /// assert_eq!(StreamSettings::default().check(), Ok(()));
    /// let slick = StreamSettings { manning: -0.1, ..StreamSettings::default() };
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

/// The stream as a grid, already running: see [`build`].
pub fn build_stream(settings: &StreamSettings) -> ShallowWater {
    build(&settings.asked(), false)
}

/// The stream ready to run and draw: [`build_stream`]; the pictures its ground is coloured with; and the
/// camera, over the right bank below the ledge and looking up at it.
pub fn stream_setup(settings: &StreamSettings) -> FluidSetup {
    let water = build_stream(settings);
    FluidSetup {
        brink: None,
        skin: Skin::of("stream"),
        clear_m: STREAM_CLEAR_M,
        inlet: inlet_of(&water),
        water,
        eye: STREAM_EYE_M,
        target: STREAM_TARGET_M,
        tracers: settings.tracers,
        time_scale: settings.time_scale,
        camera_speed_m_s: settings.camera_speed_m_s,
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/stream_tests.rs"]
mod tests;
