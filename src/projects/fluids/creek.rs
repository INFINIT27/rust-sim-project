//! `experiment_12`, a shallow creek: ankle- to knee-deep water winding down a gravel bed, between
//! pools and riffles, past bars that dry out on the inside of its bends, over a rock step and
//! through a narrows, round boulders that mostly stand out of it.
//!
//! Shallow water is where the solver shows most of what it does: water parting round rocks that
//! stand out of it and closing behind them, wet and dry ground at every bar and stone, flow quick
//! and shallow over a riffle then slow and deep in the pool below, a jump at the foot of the step,
//! ripples over the pebbles. A deep river hides most of that under a smooth surface.
//!
//! [`build_creek`] turns [`CreekSettings`] (from `config/creek.toml`) into a [`ShallowWater`] grid
//! over the whole valley: the channel is carved into the terrain, not walled, so the water finds
//! its own banks. It comes in across the channel's mouth at the top of the valley (an inflow over
//! part of the west side) and leaves freely at the bottom.
//!
//! The module docs of [`super::constants`] work through the flow to expect.
//!
//! # The terrain
//!
//! Along the valley, the floor falls at [`CreekSettings::slope`], and each step drops it by its
//! height over a few cells, with a pool scoured below. The centre line is a sine,
//! `y_c(x) = W/2 + A s(x) sin(2π x / λ)`, the swing `s` easing the bends out at both ends. Across,
//! at a distance `n` from the centre line (measured square to it), the bed is a shallow dish out to
//! half the channel's width; the bank rises from there to its full height over a third of that
//! half-width, and the meadow beyond climbs gently on. On that:
//!
//! - **Pools and riffles.** The bed dips by the riffle height at each bend's apex and rises by it
//!   where the creek crosses from one bend to the next (`cos(2kx)`), as in a natural creek.
//! - **Point bars.** Across each bend the bed tilts up towards the inside, by the bar height at the
//!   inner bank and half that down at the outer, in proportion to the bend's curvature.
//! - **Pebbles.** Smooth seeded noise of the pebble relief over the pebble size, in the channel.
//! - **The narrows.** The channel narrows and its banks rise to rock walls.
//! - **The waterfall.** A cliff across the whole valley, its face running half as far as it drops,
//!   rounded at the brink and the foot, with a plunge pool scoured below, wider than the channel.
//!   The shallow-water equations have no falling sheet, so on the GPU the water leaves the grid at
//!   the brink and falls as parcels into the pool ([`crate::fluid::jet`]). On the CPU it turns
//!   critical at the brink, runs down the face as a thin, supercritical layer that friction holds
//!   well under free fall's speed, and jumps in the pool. Bare, dark rock shows wherever the floor
//!   is steep.
//! - **Boulders**, cos² domes on the bed, placed by a seeded generator.
//!
//! The shape's own proportions (how far the bends ease in, the narrows, the steps' pools, where the
//! boulders lie) scale with the creek's size, so a small creek in a test keeps the shipped one's
//! shape.
//!
//! # Coordinates
//!
//! The solver's, as the stream's: `x` metres down the valley from the top, `y` metres across it,
//! `z` up. The valley floor at the bottom is at `z = 0`.

use crate::fluid::jet::Brink;
use crate::fluid::shallow_water::{Boundaries, Boundary, Physics, ShallowWater};
use crate::physics_utils::physics_constants::STANDARD_GRAVITY_M_S2;
use crate::projects::fluids::constants::{
    CREEK_BANK_HEIGHT_M, CREEK_BAR_HEIGHT_M, CREEK_BOULDERS, CREEK_CAMERA_SPEED_M_S, CREEK_CELL_M,
    CREEK_CHANNEL_WIDTH_M, CREEK_DISCHARGE_M3_S, CREEK_LENGTH_M, CREEK_MANNING,
    CREEK_MEANDER_AMPLITUDE_M, CREEK_MEANDER_WAVELENGTH_M, CREEK_NARROWS,
    CREEK_NARROWS_BANK_HEIGHT_M, CREEK_PEBBLES, CREEK_RIFFLE_HEIGHT_M, CREEK_SLOPE, CREEK_STEPS,
    CREEK_TIME_SCALE, CREEK_TRACERS, CREEK_VALLEY_WIDTH_M, CREEK_WATERFALL, STREAM_MAX_CELLS,
};
use crate::projects::fluids::setup::{mix_colour, FluidSetup};
use crate::projects::fluids::stream::Rock;

/// How far a step's lip is smoothed along the valley, either side of it, as a fraction of its
/// drop: a ledge a few cells wide rather than a cliff in one.
const STEP_LIP: f64 = 0.4; // ALGORITHM CONSTANT: the lip's shape
/// The pool below a step: how deep it is scoured, and how long, as fractions of its drop.
const STEP_POOL_DEPTH: f64 = 0.5; // ALGORITHM CONSTANT: the pool's shape
const STEP_POOL_LENGTH: f64 = 6.0; // ALGORITHM CONSTANT: the pool's shape
/// How far along the valley the waterfall's face runs, from its brink to its foot, as a fraction of
/// its drop: a face at `63°` on average and `71°` at its steepest, rounded at the brink and the
/// foot. Steeper, and the face is fewer cells than the CPU's coarser grid can resolve.
const FALL_FACE: f64 = 0.5; // ALGORITHM CONSTANT: the fall's shape
/// The plunge pool at the waterfall's foot: how deep it is scoured, and how long, as fractions of
/// the drop; and how far beyond the channel's edge it reaches, as a fraction of its half-width.
const FALL_POOL_DEPTH: f64 = 0.4; // ALGORITHM CONSTANT: the pool's shape
const FALL_POOL_LENGTH: f64 = 3.0; // ALGORITHM CONSTANT: the pool's shape
const FALL_POOL_REACH: f64 = 0.4; // ALGORITHM CONSTANT: the pool's shape
/// How steep the valley floor must be, rise over run, to show bare rock: the waterfall's face and
/// the steps' (their average slopes are `2` and `1.25`), not the creek's `1%`.
const ROCK_SLOPE: (f64, f64) = (0.4, 0.9); // ALGORITHM CONSTANT: the colours
/// How far the narrows' narrowing is eased in and out, as a fraction of the channel's width.
const NARROWS_EASE: f64 = 0.7; // ALGORITHM CONSTANT: the narrows' shape
/// How far in from each end of the valley the bends grow to their full swing, as a fraction of a
/// meander: so the creek crosses the inlet and the outlet square, and an outlet's eddy is not cut
/// by its side.
const MEANDER_TAPER: f64 = 0.25; // ALGORITHM CONSTANT: the course's shape
/// How much the dish of the channel's bed rises from its middle to the foot of the bank, as a
/// fraction of the bank's height.
const CHANNEL_DISH: f64 = 0.15; // ALGORITHM CONSTANT: the cross-section's shape
/// How wide the bank's rise is, as a fraction of the channel's half-width.
const BANK_RISE: f64 = 0.35; // ALGORITHM CONSTANT: the cross-section's shape
/// How steeply the meadow climbs beyond the banks.
const MEADOW_SLOPE: f64 = 0.05; // ALGORITHM CONSTANT: the cross-section's shape
/// How much of the channel's half-width the boulders keep to, and the inflow comes in across.
const BOULDER_REACH: f64 = 0.85; // ALGORITHM CONSTANT: where boulders lie
const INLET_REACH: f64 = 0.8; // ALGORITHM CONSTANT: how wide the water comes in
/// Where along the valley boulders lie, as fractions of its length; and how far they keep from a
/// step, as a fraction of the channel's width.
const BOULDER_SPAN: (f64, f64) = (0.08, 0.94); // ALGORITHM CONSTANT: where boulders lie
const BOULDER_STEP_CLEAR: f64 = 0.35; // ALGORITHM CONSTANT: where boulders lie
/// A boulder's radius and height, in metres: from pebbles a hand across to rocks a knee high,
/// about half of them standing out of water `0.15 m` deep.
const BOULDER_RADIUS_M: (f64, f64) = (0.15, 0.5); // ALGORITHM CONSTANT: the boulders' sizes
const BOULDER_HEIGHT_M: (f64, f64) = (0.08, 0.45); // ALGORITHM CONSTANT: the boulders' sizes

/// A step in the creek's bed: where its lip is, and how far it drops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// Its lip, in metres down the valley.
    pub x_m: f64,
    /// How far the valley floor drops there, in metres.
    pub drop_m: f64,
}

/// The creek's shape, flow and look: `config/creek.toml`. Applies from the next launch.
#[derive(Clone, Debug, PartialEq)]
pub struct CreekSettings {
    /// The valley's length, in metres.
    pub length_m: f64,
    /// The valley's width, in metres.
    pub width_m: f64,
    /// A grid cell's side, in metres.
    pub cell_m: f64,
    /// The water poured in at the top, in `m³/s`.
    pub discharge_m3_s: f64,
    /// Manning's `n` of the bed, `s/m^{1/3}`.
    pub manning: f64,
    /// The valley's fall per metre.
    pub slope: f64,
    /// The channel's width, in metres.
    pub channel_width_m: f64,
    /// The banks' height above the channel's bed, in metres.
    pub bank_height_m: f64,
    /// How far the bends swing either way of the valley's middle, in metres.
    pub meander_amplitude_m: f64,
    /// One full meander's length, in metres.
    pub meander_wavelength_m: f64,
    /// How far the riffles rise above, and the pools dip below, the even bed, in metres.
    pub riffle_height_m: f64,
    /// How far a point bar rises at the inside of a bend, in metres.
    pub bar_height_m: f64,
    /// The pebbles' relief either way, in metres.
    pub pebble_relief_m: f64,
    /// The pebbles' size: the spacing of the relief's bumps, in metres.
    pub pebble_size_m: f64,
    /// Where the waterfall's brink stands, in metres down the valley.
    pub waterfall_x_m: f64,
    /// How far the waterfall drops, in metres: `0` for none.
    pub waterfall_drop_m: f64,
    /// The steps in the bed.
    pub steps: Vec<Step>,
    /// Where the narrows start, in metres down the valley.
    pub narrows_from_m: f64,
    /// Where they end.
    pub narrows_to_m: f64,
    /// The narrows' channel width, in metres.
    pub narrows_width_m: f64,
    /// The narrows' walls' height above their bed, in metres.
    pub narrows_bank_height_m: f64,
    /// How many boulders lie in the channel.
    pub boulders: usize,
    /// The seed that places them, and the pebbles.
    pub boulder_seed: u64,
    /// Whether the run opens on an empty channel, the creek's first flood running down it, rather
    /// than on the creek already flowing.
    pub start_dry: bool,
    /// How much faster than real time it runs at the start.
    pub time_scale: f64,
    /// How many tracers ride it.
    pub tracers: usize,
    /// The free-fly camera's speed, `m/s`.
    pub camera_speed_m_s: f32,
}

impl Default for CreekSettings {
    fn default() -> Self {
        let (narrows_from_m, narrows_to_m, narrows_width_m) = CREEK_NARROWS;
        let (waterfall_x_m, waterfall_drop_m) = CREEK_WATERFALL;
        let (boulders, boulder_seed) = CREEK_BOULDERS;
        let (pebble_relief_m, pebble_size_m) = CREEK_PEBBLES;
        Self {
            length_m: CREEK_LENGTH_M,
            width_m: CREEK_VALLEY_WIDTH_M,
            cell_m: CREEK_CELL_M,
            discharge_m3_s: CREEK_DISCHARGE_M3_S,
            manning: CREEK_MANNING,
            slope: CREEK_SLOPE,
            channel_width_m: CREEK_CHANNEL_WIDTH_M,
            bank_height_m: CREEK_BANK_HEIGHT_M,
            meander_amplitude_m: CREEK_MEANDER_AMPLITUDE_M,
            meander_wavelength_m: CREEK_MEANDER_WAVELENGTH_M,
            riffle_height_m: CREEK_RIFFLE_HEIGHT_M,
            bar_height_m: CREEK_BAR_HEIGHT_M,
            pebble_relief_m,
            pebble_size_m,
            waterfall_x_m,
            waterfall_drop_m,
            steps: CREEK_STEPS
                .iter()
                .map(|&(x_m, drop_m)| Step { x_m, drop_m })
                .collect(),
            narrows_from_m,
            narrows_to_m,
            narrows_width_m,
            narrows_bank_height_m: CREEK_NARROWS_BANK_HEIGHT_M,
            boulders,
            boulder_seed,
            start_dry: false,
            time_scale: CREEK_TIME_SCALE,
            tracers: CREEK_TRACERS,
            camera_speed_m_s: CREEK_CAMERA_SPEED_M_S,
        }
    }
}

/// `0` below `edge0`, `1` above `edge1`, and a smooth `3t² − 2t³` between.
fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `cos²(π u / 2)` for `|u| < 1`, `0` beyond: a bump with no edge.
fn bump(u: f64) -> f64 {
    if u.abs() >= 1.0 {
        return 0.0;
    }
    let c = (std::f64::consts::FRAC_PI_2 * u).cos();
    c * c
}

/// SplitMix64, constant for constant as `projects::interstellar::random::Rng` has it (see its docs):
/// a seeded stream of well-mixed 64-bit numbers, as uniform `f64`s in `0..1`. A copy, as one project
/// does not import another.
struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }
}

/// A number in `−1..1` for the lattice point `(i, j)` and `seed`, the same every time: the
/// pebbles' height there.
fn lattice(i: i64, j: i64, seed: u64) -> f64 {
    let key = seed
        ^ (i as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (j as u64).wrapping_mul(0xA076_1D64_78BD_642F);
    2.0 * SplitMix(key).next() - 1.0
}

impl CreekSettings {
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
    /// let swinging = CreekSettings { meander_amplitude_m: 30.0, ..CreekSettings::default() };
    /// assert!(swinging.check().unwrap_err().contains("meander_amplitude_m"));
    /// ```
    pub fn check(&self) -> Result<(), String> {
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
        for (index, step) in self.steps.iter().enumerate() {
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
        }
        Ok(())
    }

    /// The grid's cells along and across: the valley over the cell side, rounded.
    pub fn cells(&self) -> (usize, usize) {
        (
            (self.length_m / self.cell_m).round().max(1.0) as usize,
            (self.width_m / self.cell_m).round().max(1.0) as usize,
        )
    }

    /// The meander's wavenumber, `2π / λ`.
    fn wavenumber(&self) -> f64 {
        std::f64::consts::TAU / self.meander_wavelength_m
    }

    /// How much of the bends' swing there is at `x`: none at the valley's ends, all of it a quarter
    /// of a meander in, eased between; and its rate of change along the valley.
    fn swing(&self, x: f64) -> (f64, f64) {
        let taper = MEANDER_TAPER * self.meander_wavelength_m;
        let ramp = |from: f64, x: f64| {
            let t = ((x - from) / taper).clamp(0.0, 1.0);
            (t * t * (3.0 - 2.0 * t), 6.0 * t * (1.0 - t) / taper)
        };
        let (rise, rise_rate) = ramp(0.0, x);
        let (fall, fall_rate) = ramp(self.length_m - taper, x);
        (
            rise * (1.0 - fall),
            rise_rate * (1.0 - fall) - rise * fall_rate,
        )
    }

    /// The channel's centre line across the valley at `x`, in metres:
    /// `W/2 + A s(x) sin(2π x / λ)`, the swing `s` easing the bends out at the valley's ends so the
    /// creek meets its inlet and outlet square.
    pub fn centre_line(&self, x: f64) -> f64 {
        let (swing, _) = self.swing(x);
        0.5 * self.width_m + self.meander_amplitude_m * swing * (self.wavenumber() * x).sin()
    }

    /// The centre line's slope across the valley, `dy_c/dx`, at `x`.
    pub fn centre_line_slope(&self, x: f64) -> f64 {
        let k = self.wavenumber();
        let (swing, swing_rate) = self.swing(x);
        self.meander_amplitude_m * (swing_rate * (k * x).sin() + swing * k * (k * x).cos())
    }

    /// How sharply the creek bends at `x`, from `−1` to `1`: the centre line's curvature over its
    /// greatest, positive where it bends to the left (`+y`). The inside of the bend is the side the
    /// sign points to.
    pub fn bend(&self, x: f64) -> f64 {
        let (swing, _) = self.swing(x);
        -swing * (self.wavenumber() * x).sin()
    }

    /// How far into the narrows `x` is: `0` outside, `1` inside, eased over `0.7` channel widths
    /// either side.
    pub fn narrows(&self, x: f64) -> f64 {
        let ease = NARROWS_EASE * self.channel_width_m;
        smoothstep(self.narrows_from_m - ease, self.narrows_from_m, x)
            * (1.0 - smoothstep(self.narrows_to_m, self.narrows_to_m + ease, x))
    }

    /// The channel's width at `x`, in metres: narrowing to the narrows' in them.
    pub fn channel_width(&self, x: f64) -> f64 {
        let g = self.narrows(x);
        self.channel_width_m + (self.narrows_width_m - self.channel_width_m) * g
    }

    /// The banks' height at `x`, in metres: rising to the narrows' walls in them.
    pub fn bank_height(&self, x: f64) -> f64 {
        let g = self.narrows(x);
        self.bank_height_m + (self.narrows_bank_height_m - self.bank_height_m) * g
    }

    /// The valley floor's height at `x`, the channel's even line: the slope down to `0` at the
    /// bottom, and the waterfall and every step still to come.
    pub fn floor(&self, x: f64) -> f64 {
        let steps: f64 = self
            .steps
            .iter()
            .map(|step| {
                let lip = STEP_LIP * step.drop_m;
                step.drop_m * (1.0 - smoothstep(step.x_m - lip, step.x_m + lip, x))
            })
            .sum();
        let fall = self.waterfall_drop_m * (1.0 - self.fallen(x));
        self.slope * (self.length_m - x) + steps + fall
    }

    /// How much of the waterfall's drop lies upstream of `x`: `0` above its brink, `1` below its
    /// foot, and a smoothstep down its face between, so the brink and the foot are rounded and the
    /// face is steepest at its middle.
    pub fn fallen(&self, x: f64) -> f64 {
        if self.waterfall_drop_m <= 0.0 {
            return 0.0;
        }
        let foot = self.waterfall_x_m + FALL_FACE * self.waterfall_drop_m;
        smoothstep(self.waterfall_x_m, foot, x)
    }

    /// The waterfall's foot, in metres down the valley: where its face meets the pool.
    pub fn waterfall_foot(&self) -> f64 {
        self.waterfall_x_m + FALL_FACE * self.waterfall_drop_m
    }

    /// The waterfall's brink, for its falling sheet: `None` without a waterfall.
    pub fn brink(&self) -> Option<Brink> {
        (self.waterfall_drop_m > 0.0).then(|| Brink {
            x_m: self.waterfall_x_m,
            foot_m: self.waterfall_foot(),
            drop_m: self.waterfall_drop_m,
        })
    }

    /// The plunge pool's depth at `x` below the even floor, in metres, along the channel's middle:
    /// a bowl from just under the face's foot downstream, as long as three drops.
    pub fn plunge_pool(&self, x: f64) -> f64 {
        if self.waterfall_drop_m <= 0.0 {
            return 0.0;
        }
        let half = 0.5 * FALL_POOL_LENGTH * self.waterfall_drop_m;
        let centre = self.waterfall_foot() + 0.5 * half;
        FALL_POOL_DEPTH * self.waterfall_drop_m * bump((x - centre) / half)
    }

    /// How steep the valley floor is at `x`, the drop per metre: the slope, and down the waterfall's
    /// face and the steps' far more.
    pub fn floor_steepness(&self, x: f64) -> f64 {
        let h = 0.01;
        (self.floor(x - h) - self.floor(x + h)) / (2.0 * h)
    }

    /// The pools' depth below each step at `x`, in metres.
    fn step_pools(&self, x: f64) -> f64 {
        self.steps
            .iter()
            .map(|step| {
                let half = 0.5 * STEP_POOL_LENGTH * step.drop_m;
                STEP_POOL_DEPTH * step.drop_m * bump((x - step.x_m - half) / half)
            })
            .sum()
    }

    /// The riffles and pools at `x`, in metres: up by the riffle height where the creek crosses
    /// between bends, down by it at each bend's apex; flat in the narrows.
    pub fn riffles(&self, x: f64) -> f64 {
        let (swing, _) = self.swing(x);
        self.riffle_height_m * swing * (2.0 * self.wavenumber() * x).cos() * (1.0 - self.narrows(x))
    }

    /// The pebbles' relief at `(x, y)`, in metres: smooth seeded noise, the same every run.
    pub fn pebbles(&self, x: f64, y: f64) -> f64 {
        if self.pebble_relief_m <= 0.0 {
            return 0.0;
        }
        let (u, v) = (x / self.pebble_size_m, y / self.pebble_size_m);
        let (i, j) = (u.floor(), v.floor());
        let ease = |t: f64| t * t * (3.0 - 2.0 * t);
        let (tx, ty) = (ease(u - i), ease(v - j));
        let (i, j) = (i as i64, j as i64);
        let seed = self.boulder_seed;
        let low = lattice(i, j, seed) + (lattice(i + 1, j, seed) - lattice(i, j, seed)) * tx;
        let high =
            lattice(i, j + 1, seed) + (lattice(i + 1, j + 1, seed) - lattice(i, j + 1, seed)) * tx;
        self.pebble_relief_m * (low + (high - low) * ty)
    }

    /// How far `(x, y)` is from the channel's centre line, square to it, in metres, to the right
    /// (negative) or left (positive) looking downstream.
    pub fn offset(&self, x: f64, y: f64) -> f64 {
        let slope = self.centre_line_slope(x);
        (y - self.centre_line(x)) / (1.0 + slope * slope).sqrt()
    }

    /// The boulders, the same every run for the same seed: along the channel clear of its ends and
    /// its steps, across most of its width.
    pub fn boulders(&self) -> Vec<Rock> {
        let mut random = SplitMix(self.boulder_seed);
        let mut rocks = Vec::with_capacity(self.boulders);
        let mut tries = 0;
        let clear = BOULDER_STEP_CLEAR * self.channel_width_m;
        while rocks.len() < self.boulders && tries < 100 * self.boulders.max(1) {
            tries += 1;
            let x = random.between(
                BOULDER_SPAN.0 * self.length_m,
                BOULDER_SPAN.1 * self.length_m,
            );
            let across = random.between(-1.0, 1.0);
            let radius_m = random.between(BOULDER_RADIUS_M.0, BOULDER_RADIUS_M.1);
            let height_m = random.between(BOULDER_HEIGHT_M.0, BOULDER_HEIGHT_M.1);
            if self.steps.iter().any(|step| (x - step.x_m).abs() < clear) {
                continue;
            }
            // Off the waterfall's brink and face, and out of its pool.
            let pool_end = self.waterfall_foot() + 0.75 * FALL_POOL_LENGTH * self.waterfall_drop_m;
            if self.waterfall_drop_m > 0.0 && x > self.waterfall_x_m - clear && x < pool_end {
                continue;
            }
            let half = 0.5 * self.channel_width(x);
            let y = self.centre_line(x) + across * BOULDER_REACH * half;
            rocks.push(Rock {
                x_m: x,
                y_m: y,
                radius_m,
                height_m,
            });
        }
        rocks
    }

    /// The terrain at `(x, y)` without the boulders: the floor, the riffles, the channel's dish
    /// tilted into its point bar, its bank, and the meadow; the steps' pools and the pebbles only
    /// in the channel; the waterfall's plunge pool a little wider.
    pub fn terrain(&self, x: f64, y: f64) -> f64 {
        let half = 0.5 * self.channel_width(x);
        let signed = self.offset(x, y) / half;
        let a = signed.abs();
        let bank = self.bank_height(x);
        let dish_height = CHANNEL_DISH * bank;
        let dish = dish_height * a.min(1.0).powi(2);
        let rise = (bank - dish_height) * smoothstep(1.0, 1.0 + BANK_RISE, a);
        let meadow = MEADOW_SLOPE * ((a - 1.0 - BANK_RISE) * half).max(0.0);
        // Up towards the inside of the bend, down towards the outside; none in the narrows.
        let lean = signed.clamp(-1.0, 1.0) * self.bend(x) * (1.0 - self.narrows(x));
        let bar = self.bar_height_m * (lean.max(0.0) - 0.5 * (-lean).max(0.0));
        let in_channel = 1.0 - smoothstep(0.8, 1.2, a);
        // The plunge pool is scoured a little wider than the channel.
        let in_pool = 1.0 - smoothstep(1.0, 1.0 + FALL_POOL_REACH, a);
        self.floor(x) - self.plunge_pool(x) * in_pool
            + self.riffles(x)
            + dish
            + rise
            + meadow
            + bar
            + (self.pebbles(x, y) - self.step_pools(x)) * in_channel
    }

    /// The bed at `(x, y)`: the [`terrain`](Self::terrain) and the highest boulder there.
    pub fn bed(&self, x: f64, y: f64, rocks: &[Rock]) -> f64 {
        let rock = rocks
            .iter()
            .map(|rock| rock.rise_at(x, y))
            .fold(0.0, f64::max);
        self.terrain(x, y) + rock
    }

    /// Manning's normal depth at `x` for the whole discharge across the channel there: where the
    /// creek settles on average between its features.
    pub fn normal_depth(&self, x: f64) -> f64 {
        let q = self.discharge_m3_s / self.channel_width(x);
        (self.manning * q / self.slope.sqrt()).powf(0.6)
    }

    /// Where across the top of the valley the water comes in, `(from, to)` in metres: the middle
    /// `80%` of the channel's mouth.
    pub fn inlet(&self) -> (f64, f64) {
        let half = INLET_REACH * 0.5 * self.channel_width(0.0);
        let centre = self.centre_line(0.0);
        (centre - half, centre + half)
    }
}

/// The bed's colour at `(x, y)`: grey rock on a boulder; gravel in the channel, lighter and
/// darker with the pebbles; earth on the banks, rock on the narrows' walls and down the waterfall's
/// face and the steps'; grass on the meadow.
fn bed_colour(settings: &CreekSettings, x: f64, y: f64, boulder: f64) -> [f32; 4] {
    let gravel = [0.36, 0.32, 0.25, 1.0];
    let pale = [0.52, 0.48, 0.40, 1.0];
    let dark = [0.20, 0.18, 0.15, 1.0];
    let earth = [0.33, 0.24, 0.15, 1.0];
    let grass = [0.16, 0.30, 0.10, 1.0];
    let rock = [0.40, 0.39, 0.38, 1.0];
    let wet_rock = [0.13, 0.12, 0.11, 1.0];
    let half = 0.5 * settings.channel_width(x);
    let a = settings.offset(x, y).abs() / half;
    let bank = mix_colour(earth, rock, settings.narrows(x));
    let shade = if settings.pebble_relief_m > 0.0 {
        settings.pebbles(x, y) / settings.pebble_relief_m
    } else {
        0.0
    };
    let pebbles = if shade >= 0.0 {
        mix_colour(gravel, pale, 0.6 * shade)
    } else {
        mix_colour(gravel, dark, -0.6 * shade)
    };
    let ground = if a < 1.0 {
        pebbles
    } else if a < 1.0 + BANK_RISE {
        mix_colour(pebbles, bank, (a - 1.0) / BANK_RISE * 2.0)
    } else {
        mix_colour(bank, grass, (a - 1.0 - BANK_RISE) * half / 1.0)
    };
    // Bare rock down the waterfall's face and the steps', across the whole valley: dark, wet rock,
    // so the white water falling down it stands out.
    let cliff = smoothstep(ROCK_SLOPE.0, ROCK_SLOPE.1, settings.floor_steepness(x));
    let ground = mix_colour(ground, wet_rock, cliff);
    mix_colour(ground, rock, boulder / 0.05)
}

/// The creek as a grid, ready to run: the valley's bed from `settings`, walls round it but for the
/// inflow across the channel's mouth at the top (west) and free outflow at the bottom (east).
///
/// Unless [`CreekSettings::start_dry`], the water starts level at its normal depth above the
/// channel's even floor (so deeper in the pools, shallower over the riffles and bars, and none on a
/// stone that stands out of it), all of it moving along the centre line at the normal flow's
/// speed. The bars and riffles hold back more water than that, so the shipped creek fills for about
/// three minutes before all it is fed runs out of it (measured on the GPU: `0.78` of its
/// `0.8 m³/s` out at `180 s`, `0.7975` at `240 s`).
///
/// Gravity is the standard `9.80665 m/s²`.
pub fn build_creek(settings: &CreekSettings) -> ShallowWater {
    let (nx, ny) = settings.cells();
    let dx = settings.length_m / nx as f64;
    let dy = settings.width_m / ny as f64;
    // The inlet widened to whole cells, so the discharge spread over it is all of it: the solver
    // feeds each edge cell whose centre lies in the span across its whole width.
    let (from, to) = settings.inlet();
    let inlet = ((from / dy).floor() * dy, (to / dy).ceil() * dy);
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
                discharge: settings.discharge_m3_s / (inlet.1 - inlet.0),
                depth: None,
                span: Some(inlet),
            },
            east: Boundary::Outflow,
            south: Boundary::Wall,
            north: Boundary::Wall,
        },
    );
    let rocks = settings.boulders();
    for j in 0..ny {
        for i in 0..nx {
            let (x, y) = water.centre(i, j);
            let bed = settings.bed(x, y, &rocks);
            water.set_bed(i, j, bed);
            if settings.start_dry {
                continue;
            }
            let half = 0.5 * settings.channel_width(x);
            if settings.offset(x, y).abs() >= half {
                continue;
            }
            let normal = settings.normal_depth(x);
            let depth = (settings.floor(x) + normal - bed).max(0.0);
            if depth <= 0.0 {
                continue;
            }
            let speed = settings.discharge_m3_s / settings.channel_width(x) / normal;
            let slope = settings.centre_line_slope(x);
            let norm = (1.0 + slope * slope).sqrt();
            water.set_water(
                i,
                j,
                depth,
                (depth * speed / norm, depth * speed * slope / norm),
            );
        }
    }
    water
}

/// The creek ready to run and draw: [`build_creek`], its colours, and the camera: downstream of the
/// waterfall looking back up at it, or, with none, low over the second bend looking down the creek.
pub fn creek_setup(settings: &CreekSettings) -> FluidSetup {
    let water = build_creek(settings);
    let rocks = settings.boulders();
    let (nx, ny) = water.size();
    let mut bed_colours = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        for i in 0..nx {
            let (x, y) = water.centre(i, j);
            let boulder = rocks
                .iter()
                .map(|rock| rock.rise_at(x, y))
                .fold(0.0, f64::max);
            bed_colours.push(bed_colour(settings, x, y, boulder));
        }
    }
    let inlet = match water.boundaries().west {
        Boundary::Inflow {
            span: Some(span), ..
        } => span,
        _ => settings.inlet(),
    };
    let (eye, target) = if settings.waterfall_drop_m > 0.0 {
        // Downstream of the waterfall, off to the side and up above its pool, looking back up at
        // its face.
        let drop = settings.waterfall_drop_m;
        let face_x = settings.waterfall_x_m + 0.5 * FALL_FACE * drop;
        let eye_x = settings.waterfall_foot() + 4.0 * drop + settings.channel_width_m;
        let eye_y = settings.centre_line(eye_x) - 0.8 * settings.channel_width_m;
        (
            [eye_x, eye_y, settings.floor(eye_x) + 0.8 * drop + 0.5],
            [face_x, settings.centre_line(face_x), settings.floor(face_x)],
        )
    } else {
        let target_x = 0.4 * settings.length_m;
        let eye_x = 0.22 * settings.length_m;
        let eye_y = settings.centre_line(eye_x) - 0.9 * settings.channel_width_m;
        (
            [
                eye_x,
                eye_y,
                settings.floor(eye_x) + 0.5 * settings.channel_width_m,
            ],
            [
                target_x,
                settings.centre_line(target_x),
                settings.floor(target_x),
            ],
        )
    };
    FluidSetup {
        water,
        brink: settings.brink(),
        bed_colours,
        banks: false,
        inlet,
        eye,
        target,
        tracers: settings.tracers,
        time_scale: settings.time_scale,
        camera_speed_m_s: settings.camera_speed_m_s,
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/creek_tests.rs"]
mod tests;
