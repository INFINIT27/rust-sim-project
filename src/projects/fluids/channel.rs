//! Water running down a modelled ground: what the stream and the creek share.
//!
//! Each is a [`Ground`] and a flow over it. [`Asked::check`] is what their settings must meet, and
//! [`build`] puts the two into a [`ShallowWater`] grid: the bed, the inflow across the channel at the
//! top, free outflow at the bottom, and the water already running, so a run opens on a stream and not on
//! one filling. What the flow does from there is the solver's ([`crate::fluid::shallow_water`]).
//!
//! # Coordinates
//!
//! The solver's: `x` metres down the water from the inlet, `y` metres across it from the right edge of
//! the ground, `z` up from its lowest place. Drawing maps them onto the world, in `render::stream`.

use crate::fluid::shallow_water::{Boundaries, Boundary, Physics, ShallowWater};
use crate::physics_utils::physics_constants::STANDARD_GRAVITY_M_S2;
use crate::projects::fluids::constants::{
    STREAM_MAX_CELLS, STREAM_MAX_CELL_M, STREAM_MAX_DISCHARGE_M3_S,
};
use crate::projects::fluids::ground::Ground;

/// What a settings file asks for, over the ground it is asked of.
#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    /// The ground the water runs over.
    pub ground: &'a Ground,
    /// A grid cell's side, in metres.
    pub cell_m: f64,
    /// The water poured in, in `m³/s`.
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

impl Asked<'_> {
    /// Whether it can be run, or a message naming the first bad key as the settings file spells it.
    pub fn check(&self) -> Result<(), String> {
        let positive = [
            ("cell_m", self.cell_m),
            ("discharge_m3_s", self.discharge_m3_s),
            ("time_scale", self.time_scale),
            ("camera_speed_m_s", f64::from(self.camera_speed_m_s)),
        ];
        for (key, value) in positive {
            if !(value.is_finite() && value > 0.0) {
                return Err(format!("`{key}` must be above 0, got {value}"));
            }
        }
        for (key, value, (low, high)) in [
            ("cell_m", self.cell_m, (0.0, STREAM_MAX_CELL_M)),
            (
                "discharge_m3_s",
                self.discharge_m3_s,
                (0.0, STREAM_MAX_DISCHARGE_M3_S),
            ),
            ("manning", self.manning, (0.0, 0.2)),
            ("time_scale", self.time_scale, (0.01, 16.0)),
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
        let (length, width) = self.ground.extent();
        let cells = (length / self.cell_m).round() * (width / self.cell_m).round();
        if cells > STREAM_MAX_CELLS as f64 {
            return Err(format!(
                "`cell_m` of {} makes {cells} cells, more than {STREAM_MAX_CELLS}",
                self.cell_m
            ));
        }
        Ok(())
    }

    /// The grid's size in cells, `(along, across)`: the ground's length and width over the cell,
    /// rounded.
    pub fn cells(&self) -> (usize, usize) {
        let count = |metres: f64| ((metres / self.cell_m).round() as usize).max(1);
        let (length, width) = self.ground.extent();
        (count(length), count(width))
    }
}

/// A cut across the water under a level: what it carries water with.
#[derive(Clone, Copy, Debug)]
struct Section {
    /// Its area, `m²`.
    area: f64,
    /// Its width at the surface, `m`.
    top: f64,
    /// `Σ h^{5/3} Δy`, which over Manning's `n` is what it carries at a slope of one.
    carries: f64,
}

impl Section {
    /// Of the bed `heights` across, `dy` apart, filled to `level`.
    fn under(level: f64, heights: impl Iterator<Item = f64>, dy: f64) -> Section {
        let mut all = Section {
            area: 0.0,
            top: 0.0,
            carries: 0.0,
        };
        for depth in heights.map(|z| level - z).filter(|depth| *depth > 0.0) {
            all.area += depth * dy;
            all.top += dy;
            all.carries += depth.powf(5.0 / 3.0) * dy;
        }
        all
    }
}

/// About where the surface stands at each column of cells as `discharge` runs over `bed`, so the
/// water can start there.
///
/// From the outlet up, in the manner of a backwater curve for a stream that cannot be held up by more
/// than the ground does it: at each cut across, the energy the flow needs there at the least (critical
/// flow's, where `Q² T = g A³`, from SWASHES eq. 6 for a cut of any shape), or what the cut below it
/// has and friction adds on the way (FullSWOF's Manning law, eq. 3, over the cut: `S_f = (n Q / Σ h^{5/3}
/// Δy)²`), whichever is more. The surface is taken to stand at that energy, which is too high by the
/// velocity's head where the water is fast. A start and no more: the solver settles it.
fn levels(
    bed: &[f64],
    (nx, ny): (usize, usize),
    (dx, dy): (f64, f64),
    discharge: f64,
    manning: f64,
) -> Vec<f64> {
    let g = STANDARD_GRAVITY_M_S2;
    let across = |i: usize| (0..ny).map(move |j| bed[j * nx + i]);
    let mut levels = vec![0.0; nx];
    let mut below: Option<f64> = None;
    for i in (0..nx).rev() {
        let lowest = across(i).fold(f64::INFINITY, f64::min);
        // Bisected: the higher the level, the slower the flow.
        let (mut low, mut high) = (lowest, lowest + 20.0);
        for _ in 0..30 {
            let middle = 0.5 * (low + high);
            let cut = Section::under(middle, across(i), dy);
            if discharge * discharge * cut.top > g * cut.area.powi(3) {
                low = middle;
            } else {
                high = middle;
            }
        }
        let speed = discharge / Section::under(high, across(i), dy).area;
        let least = high + speed * speed / (2.0 * g);
        let level = match below {
            None => least,
            Some(below) => {
                let cut = Section::under(below.max(least), across(i), dy);
                least.max(below + (manning * discharge / cut.carries).powi(2) * dx)
            }
        };
        levels[i] = level;
        below = Some(level);
    }
    levels
}

/// The water as a grid, ready to run: the ground's bed, the inflow over the channel at the inlet (west),
/// free outflow at the outlet (east), and walls along the two sides, which only a flood over the banks
/// would reach.
///
/// Unless it is to start `dry`, the water starts at about the level it settles to, each cut across it
/// carrying the whole discharge, more of it where it is deeper (Manning's `h^{5/3}`).
///
/// The inlet is where the first cut is at least half as deep as it is at its deepest: poured in evenly
/// over its shallow edges too, the water would shoot in there. The outlet may let go freely because the
/// grounds' last metres are steep enough that the water leaves faster than its waves can travel back
/// up, so nothing beyond it is felt.
///
/// Gravity is the standard `9.80665 m/s²`.
pub fn build(asked: &Asked, dry: bool) -> ShallowWater {
    let ground = asked.ground;
    let (nx, ny) = asked.cells();
    let (length, width) = ground.extent();
    let (dx, dy) = (length / nx as f64, width / ny as f64);
    let bed = ground.over_cells(nx, ny);
    let discharge = asked.discharge_m3_s;
    let levels = levels(&bed, (nx, ny), (dx, dy), discharge, asked.manning);

    let depth_in = |j: usize| (levels[0] - bed[j * nx]).max(0.0);
    let deepest = (0..ny).map(depth_in).fold(0.0, f64::max);
    let deep = |j: &usize| depth_in(*j) >= 0.5 * deepest;
    let first = (0..ny).find(deep).unwrap_or(0);
    let last = (0..ny).rfind(deep).unwrap_or(ny - 1);
    let inlet = (first as f64 * dy, (last + 1) as f64 * dy);

    let mut water = ShallowWater::new(
        nx,
        ny,
        dx,
        dy,
        Physics {
            gravity: STANDARD_GRAVITY_M_S2,
            manning: asked.manning,
        },
        Boundaries {
            west: Boundary::Inflow {
                discharge: discharge / (inlet.1 - inlet.0),
                depth: None,
                span: Some(inlet),
            },
            east: Boundary::Outflow,
            south: Boundary::Wall,
            north: Boundary::Wall,
        },
    );
    for (i, &level) in levels.iter().enumerate() {
        let across = (0..ny).map(|j| bed[j * nx + i]);
        let cut = Section::under(level, across, dy);
        for j in 0..ny {
            let z = bed[j * nx + i];
            water.set_bed(i, j, z);
            if dry {
                continue;
            }
            let depth = (level - z).max(0.0);
            let share = depth.powf(5.0 / 3.0) / cut.carries;
            water.set_water(i, j, depth, (discharge * share, 0.0));
        }
    }
    water
}

/// Where across its west side `water` comes in, `(from, to)` in metres.
pub fn inlet_of(water: &ShallowWater) -> (f64, f64) {
    match water.boundaries().west {
        Boundary::Inflow {
            span: Some(span), ..
        } => span,
        _ => (0.0, water.size().1 as f64 * water.cell().1),
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/channel_tests.rs"]
mod tests;
