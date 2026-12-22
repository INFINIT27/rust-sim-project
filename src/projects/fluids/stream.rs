//! `experiment_11`, water in a stream: a sloping channel with rocks and a sill.
//!
//! [`build_stream`] turns [`StreamSettings`] (from `config/stream.toml`) into a
//! [`ShallowWater`] grid: the bed, its banks as walls, the inflow at the top, free outflow at the
//! bottom, and the water already running at its normal depth so the run opens on a stream, not an
//! empty channel. What the flow does from there is the solver's (see
//! [`crate::fluid::shallow_water`]); the module docs of [`super::constants`] work through what to
//! expect: the water parting round the rocks, backing up behind the sill, and a hydraulic jump
//! below it.
//!
//! # Coordinates
//!
//! The solver's: `x` metres down the channel from the inlet, `y` metres across it from the right
//! bank, the bed's height `z` up. The bed at the outlet is at `z = 0`, so the inlet's is
//! `slope × length`. Drawing maps them onto the world, in `render::stream`.

use crate::fluid::shallow_water::{Boundaries, Boundary, Physics, ShallowWater};
use crate::physics_utils::physics_constants::STANDARD_GRAVITY_M_S2;
use crate::projects::fluids::constants::{
    STREAM_CAMERA_SPEED_M_S, STREAM_CELL_M, STREAM_DISCHARGE_M3_S, STREAM_LENGTH_M, STREAM_MANNING,
    STREAM_MAX_CELLS, STREAM_ROCKS, STREAM_SILL_HEIGHT_M, STREAM_SILL_LENGTH_M, STREAM_SILL_X_M,
    STREAM_SLOPE, STREAM_TIME_SCALE, STREAM_TRACERS, STREAM_WIDTH_M,
};
use crate::projects::fluids::setup::{mix_colour, FluidSetup};

/// A boulder on the bed: a smooth dome.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rock {
    /// Its centre down the channel, in metres from the inlet.
    pub x_m: f64,
    /// Its centre across the channel, in metres from the right bank.
    pub y_m: f64,
    /// Its radius on the bed, in metres.
    pub radius_m: f64,
    /// Its top above the bed, in metres.
    pub height_m: f64,
}

impl Rock {
    /// How high the rock stands above the bed at `(x, y)`: `height × cos²(π r / 2R)` inside its
    /// radius, a dome with no edge, and `0` outside.
    pub fn rise_at(&self, x: f64, y: f64) -> f64 {
        let r = (x - self.x_m).hypot(y - self.y_m);
        if r >= self.radius_m {
            return 0.0;
        }
        let c = (std::f64::consts::FRAC_PI_2 * r / self.radius_m).cos();
        self.height_m * c * c
    }
}

/// The stream's shape, flow and look: `config/stream.toml`. Applies from the next launch.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamSettings {
    /// The channel's length, in metres.
    pub length_m: f64,
    /// The channel's width between its banks, in metres.
    pub width_m: f64,
    /// A grid cell's side, in metres.
    pub cell_m: f64,
    /// The bed's drop per metre along the channel.
    pub slope: f64,
    /// The water poured in at the inlet, in `m³/s`.
    pub discharge_m3_s: f64,
    /// Manning's roughness of the bed, in `s/m^{1/3}`.
    pub manning: f64,
    /// Where the sill's crest stands, in metres from the inlet.
    pub sill_x_m: f64,
    /// The sill's height, in metres; `0` for none.
    pub sill_height_m: f64,
    /// The sill's length along the flow, in metres.
    pub sill_length_m: f64,
    /// The boulders on the bed.
    pub rocks: Vec<Rock>,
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
            length_m: STREAM_LENGTH_M,
            width_m: STREAM_WIDTH_M,
            cell_m: STREAM_CELL_M,
            slope: STREAM_SLOPE,
            discharge_m3_s: STREAM_DISCHARGE_M3_S,
            manning: STREAM_MANNING,
            sill_x_m: STREAM_SILL_X_M,
            sill_height_m: STREAM_SILL_HEIGHT_M,
            sill_length_m: STREAM_SILL_LENGTH_M,
            rocks: STREAM_ROCKS
                .iter()
                .map(|&(x_m, y_m, radius_m, height_m)| Rock {
                    x_m,
                    y_m,
                    radius_m,
                    height_m,
                })
                .collect(),
            time_scale: STREAM_TIME_SCALE,
            tracers: STREAM_TRACERS,
            camera_speed_m_s: STREAM_CAMERA_SPEED_M_S,
        }
    }
}

impl StreamSettings {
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
    /// let steep = StreamSettings { slope: 0.5, ..StreamSettings::default() };
    /// assert!(steep.check().unwrap_err().contains("slope"));
    /// ```
    pub fn check(&self) -> Result<(), String> {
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
        for (index, rock) in self.rocks.iter().enumerate() {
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
        }
        Ok(())
    }

    /// The grid's size in cells, `(along, across)`: the length and width over the cell, rounded.
    pub fn cells(&self) -> (usize, usize) {
        let count = |metres: f64| ((metres / self.cell_m).round() as usize).max(1);
        (count(self.length_m), count(self.width_m))
    }

    /// The inflow per metre of width, `q`, in `m²/s`.
    pub fn unit_discharge(&self) -> f64 {
        self.discharge_m3_s / self.width_m
    }

    /// The bed of the plain channel at `x`, before the sill and rocks: `slope × (length − x)`.
    pub fn channel_bed(&self, x: f64) -> f64 {
        self.slope * (self.length_m - x)
    }

    /// The sill's rise above the channel bed at `x`: `height × cos²(π (x − x_s) / L)` within half
    /// its length `L` of its crest, a rounded weir across the whole width.
    pub fn sill_rise(&self, x: f64) -> f64 {
        let half = 0.5 * self.sill_length_m;
        if self.sill_height_m <= 0.0 || (x - self.sill_x_m).abs() >= half {
            return 0.0;
        }
        let c = (std::f64::consts::FRAC_PI_2 * (x - self.sill_x_m) / half).cos();
        self.sill_height_m * c * c
    }

    /// The bed at `(x, y)`: the channel, the sill, and the highest rock there.
    pub fn bed(&self, x: f64, y: f64) -> f64 {
        let rock = self
            .rocks
            .iter()
            .map(|rock| rock.rise_at(x, y))
            .fold(0.0, f64::max);
        self.channel_bed(x) + self.sill_rise(x).max(rock)
    }

    /// The water level the sill holds the stream to upstream of it, ignoring friction: the crest's
    /// bed plus the critical flow's specific energy `1.5 h_c`, since a choking sill makes the flow
    /// critical on its crest. `None` when there is no sill, or when it does not choke the flow
    /// (when that level is below the normal flow's own).
    pub fn pool_level(&self) -> Option<f64> {
        if self.sill_height_m <= 0.0 {
            return None;
        }
        let q = self.unit_discharge();
        let critical = (q * q / STANDARD_GRAVITY_M_S2).cbrt();
        let level = self.channel_bed(self.sill_x_m) + self.sill_height_m + 1.5 * critical;
        (level > self.channel_bed(self.sill_x_m) + self.normal_depth()).then_some(level)
    }

    /// Manning's normal depth for this flow: where friction balances the slope, `S_f = S₀`, so
    /// `h_n = (n q / √S₀)^{3/5}` (from FullSWOF's Manning law, Delestre et al., arXiv:1401.4125,
    /// eq. 3, `S_f = n² q²/h^{10/3}`). The depth the stream settles to far from the sill and rocks.
    pub fn normal_depth(&self) -> f64 {
        (self.manning * self.unit_discharge() / self.slope.sqrt()).powf(0.6)
    }
}

/// The stream as a grid, ready to run: the bed from `settings`, walls along both banks, the
/// inflow at the inlet (west), and the outlet (east) held at the normal depth.
///
/// The water starts close to its steady flow, so the run opens on a stream rather than on one
/// filling:
/// - downstream of the sill, at its normal depth above the channel bed;
/// - upstream of it, at the level the sill holds it to ([`StreamSettings::pool_level`]), where
///   that is higher;
/// - moving at `q/h` along the channel, but at rest where it is shallower than half the normal
///   depth (over the rocks' flanks and the sill's crest).
///
/// # Why the outlet holds a depth
///
/// A subcritical outlet takes one condition from outside, and the stream beyond it would set its
/// depth. Copying the inside cell (free outflow) leaves the depth to drift: in a test run it rose
/// to `0.72 m`, `30%` over the normal depth, and drowned the jump below the sill. Held at the
/// normal depth, the outlet is a stream that carries on as it was.
///
/// Gravity is the standard `9.80665 m/s²`.
pub fn build_stream(settings: &StreamSettings) -> ShallowWater {
    let (nx, ny) = settings.cells();
    let dx = settings.length_m / nx as f64;
    let dy = settings.width_m / ny as f64;
    let q = settings.unit_discharge();
    let mut water = ShallowWater::new(
        nx,
        ny,
        dx,
        dy,
        Physics {
            gravity: STANDARD_GRAVITY_M_S2,
            manning: settings.manning,
        },
        Boundaries {
            west: Boundary::Inflow {
                discharge: q,
                depth: None,
                span: None,
            },
            east: Boundary::Depth {
                depth: settings.normal_depth(),
            },
            south: Boundary::Wall,
            north: Boundary::Wall,
        },
    );
    let normal = settings.normal_depth();
    let pool = settings.pool_level();
    for j in 0..ny {
        for i in 0..nx {
            let (x, y) = water.centre(i, j);
            let bed = settings.bed(x, y);
            water.set_bed(i, j, bed);
            let mut level = settings.channel_bed(x) + normal;
            if let Some(pool) = pool.filter(|_| x < settings.sill_x_m) {
                level = level.max(pool);
            }
            let depth = (level - bed).max(0.0);
            let flowing = if depth > 0.5 * normal { q } else { 0.0 };
            water.set_water(i, j, depth, (flowing, 0.0));
        }
    }
    water
}

/// The stream ready to run and draw: [`build_stream`]; the bed sand, turning to rock with height
/// above the channel; banks drawn beyond its walls; and the camera above the right bank, under a
/// third of the way down, looking on down at the sill.
pub fn stream_setup(settings: &StreamSettings) -> FluidSetup {
    let water = build_stream(settings);
    let (nx, ny) = water.size();
    let sand = [0.55, 0.47, 0.33, 1.0];
    let rock = [0.36, 0.35, 0.34, 1.0];
    let mut bed_colours = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        for i in 0..nx {
            let (x, _) = water.centre(i, j);
            let relief = (water.bed(i, j) - settings.channel_bed(x)) / 0.3;
            bed_colours.push(mix_colour(sand, rock, relief));
        }
    }
    let (length, width) = (settings.length_m, settings.width_m);
    FluidSetup {
        water,
        brink: None,
        bed_colours,
        banks: true,
        inlet: (0.0, width),
        eye: [0.3 * length, -0.8 * width, 9.0],
        target: [settings.sill_x_m, 0.5 * width, 0.0],
        tracers: settings.tracers,
        time_scale: settings.time_scale,
        camera_speed_m_s: settings.camera_speed_m_s,
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/stream_tests.rs"]
mod tests;
