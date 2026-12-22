//! A waterfall's falling sheet: the water that leaves the grid at a [`Brink`], falls as parcels, and
//! rejoins the grid where it lands.
//!
//! The shallow-water equations average over the depth, so they have no water in the air: left to
//! them, a waterfall is a thin layer held to its face by the hydrostatic pressure and slowed by the
//! bed's friction. Here the face of the brink is taken out of the grid instead, after Chentanez, N.
//! & Müller, M. (2010), "Real-time Simulation of Large Bodies of Water with Small Scale Details",
//! *Eurographics/ACM SIGGRAPH Symposium on Computer Animation*, 197–206, §2.4.3 (read from
//! <https://matthias-research.github.io/pages/publications/hfFluid.pdf>, 2026-12-19): the cell at
//! the bottom treats the face as a reflecting boundary, the volume that would flow across it is
//! carried by particles that do not interact, and a particle that falls back gives its mass and
//! momentum to the cell it lands in (§2.4.1). The face goes back to the grid where the water below
//! has filled to the brink, their second condition.
//!
//! Where this differs from them: the parcels carry exactly the finite-volume flux through the face,
//! its mass and its momentum, rather than a number of droplets of a chosen size at the cell's
//! velocity. So none is made or lost, but for the fixed-point rounding of a landing
//! ([`JET_LANDED_SCALE`](crate::fluid::constants::JET_LANDED_SCALE)).
//!
//! # The flux over the brink, and the speed it leaves at
//!
//! The flux is the solver's own HLL flux into a dry cell, a free overfall. With `c = √(gh)` in the
//! last cell and `0 ≤ u ≤ c`, HLL's wave speeds against a dry cell are `u − c` and `u + c`, and its
//! mass and momentum fluxes come to `F₀ = h(u + c)/2` and `F₁ = F₀(u + c/2)`. A parcel launched with
//! all of both leaves at `F₁/F₀ = u + c/2`.
//!
//! In critical flow (`u = c`) that is [`launch_speed`], `3/2` of the critical speed: the momentum
//! balance between a critical section, its pressure hydrostatic, and the jet, in the air's pressure
//! throughout, `ρq²/h_c + ρgh_c²/2 = ρqV`. The sheet is then `2/3` of the critical depth thick. At
//! the brink itself the measured depth is `0.715` of it (Rouse 1936, *Civil Engineering* 6, as
//! quoted by Nakagawa, H. (1969), "Flow Behaviours Near the Brink of Free Overfall", *Bull. Disas.
//! Prev. Res. Inst., Kyoto Univ.* 18(4), no. 149, 65–76, §4, read 2026-12-19; Rouse not read): a
//! little thicker, as it should be where the pressure inside has not yet fallen to the air's.
//!
//! # What is left out
//!
//! The air's drag, the sheet's break-up and the spray; and, on landing, the downward momentum,
//! which the equations have no place for: it is taken to go to turbulence in the pool.
//!
//! # Where it runs
//!
//! On the GPU only (`compute/shallow_water.wgsl`), as the particle simulations do. On the CPU the
//! grid carries the water down the face.

use crate::fluid::constants::JET_SLOTS;
use crate::fluid::twin::Params;

/// A cliff straight across the grid that water falls from, towards `+x`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brink {
    /// Where the water leaves the bed, `m` along `x`.
    pub x_m: f64,
    /// Where the cliff's foot is, `m` along `x`: the water there decides whether the fall is drowned.
    pub foot_m: f64,
    /// How far it drops, `m`.
    pub drop_m: f64,
}

/// A [`Brink`] on a grid, as the shader's `Params` has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JetParams {
    /// The column whose west face is the brink; `0` for no brink.
    pub brink: u32,
    /// The column at the cliff's foot.
    pub foot: u32,
    /// How many parcels each row has, launched in turn.
    pub slots: u32,
    /// How long a parcel gathers water at the brink before it is launched, `s`.
    pub interval: f32,
}

impl JetParams {
    /// A grid without a brink.
    pub const NONE: Self = Self {
        brink: 0,
        foot: 0,
        slots: 1,
        interval: 1.0,
    };

    /// `brink` on the grid `params`, at the nearest face between two columns.
    ///
    /// The interval is such that a row's parcels, launched in turn, come round again only after
    /// `1.5` times the time to fall the drop, long enough to fall `2.25` drops: a parcel has landed
    /// before its turn comes again. (One that has not is landed where it is.)
    ///
    /// # Panics
    ///
    /// If the brink or the foot is not inside the grid, or the drop is not positive.
    pub fn of(brink: &Brink, params: &Params) -> Self {
        assert!(brink.drop_m > 0.0 && brink.foot_m >= brink.x_m);
        let dx = f64::from(params.dx);
        let column = (brink.x_m / dx).round() as u32;
        let foot = ((brink.foot_m / dx).ceil() as u32).max(column);
        assert!(
            column > 0 && foot < params.nx,
            "the brink must be in the grid"
        );
        let fall = fall_time(brink.drop_m, f64::from(params.gravity));
        Self {
            brink: column,
            foot,
            slots: JET_SLOTS,
            interval: (1.5 * fall / f64::from(JET_SLOTS - 1)) as f32,
        }
    }

    /// How many parcels a grid of `rows` rows needs: `0` without a brink.
    pub fn parcels(&self, rows: u32) -> u32 {
        if self.brink == 0 {
            0
        } else {
            rows * self.slots
        }
    }
}

/// The time to fall `drop` metres from rest, `s`.
pub fn fall_time(drop: f64, gravity: f64) -> f64 {
    (2.0 * drop / gravity).sqrt()
}

/// The speed at which a critical flow of `discharge` per unit width (`m²/s`) leaves a brink, `m/s`:
/// `3/2` of the critical speed `(g q)^{1/3}` (see the module docs).
pub fn launch_speed(discharge: f64, gravity: f64) -> f64 {
    1.5 * (gravity * discharge).cbrt()
}

/// What a parcel is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParcelState {
    /// Nothing: landed, or never launched.
    Empty,
    /// Gathering water at the brink.
    Filling,
    /// In the air.
    Flying,
}

/// A parcel of falling water. Eight floats on the GPU: `[x, y, z, volume]` and `[u, v, w, state]`.
///
/// While [`Filling`](ParcelState::Filling), `at[0]` is how long it has been, and `velocity`'s first
/// two its momentum over the water's density, `m⁴/s`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parcel {
    /// Where it is, `m` in the solver's frame, `z` up.
    pub at: [f32; 3],
    /// The water in it, `m³`.
    pub volume: f32,
    /// Its velocity, `m/s`.
    pub velocity: [f32; 3],
    /// What it is doing.
    pub state: ParcelState,
}

impl Parcel {
    /// Its eight floats, as the GPU keeps it.
    pub fn to_floats(&self) -> [f32; 8] {
        let state = match self.state {
            ParcelState::Empty => 0.0,
            ParcelState::Filling => 1.0,
            ParcelState::Flying => 2.0,
        };
        let ([x, y, z], [u, v, w]) = (self.at, self.velocity);
        [x, y, z, self.volume, u, v, w, state]
    }

    /// A parcel from its eight floats.
    pub fn from_floats(f: &[f32]) -> Self {
        Self {
            at: [f[0], f[1], f[2]],
            volume: f[3],
            velocity: [f[4], f[5], f[6]],
            state: if f[7] > 1.5 {
                ParcelState::Flying
            } else if f[7] > 0.5 {
                ParcelState::Filling
            } else {
                ParcelState::Empty
            },
        }
    }
}

#[cfg(test)]
#[path = "../../tst/fluid/jet_tests.rs"]
mod tests;
