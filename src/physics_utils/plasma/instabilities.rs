//! The small instabilities a burning plasma has again and again: sawteeth in its core, and bursts at its edge.
//!
//! **Sawteeth.** Where the field's lines go round the ring fewer than once for each time round its cross-section (a safety
//! factor under one), the core turns itself inside out every so often and mixes. Its temperature, peaked just before, falls in
//! the middle and rises further out; then it peaks again. No heat is lost, but less fuses. Here the crash is an instant, and in
//! between the temperature goes back as time does: a straight line, **chosen**. Only the temperature is mixed, as M. Muraca et
//! al. (2025) do for SPARC, arXiv:2502.00187, §2 (they mix the safety factor too). When a crash comes is not worked out but
//! given, as theirs is: P. Rodriguez-Fernandez et al. (2020), "Predictions of core plasma performance for the SPARC tokamak",
//! J. Plasma Phys. 86, 865860503, <https://www.osti.gov/pages/servlets/purl/1705066>, §3, call such predictions "highly
//! uncertain".
//!
//! **Edge-localised modes** (ELMs). In H-mode the edge holds heat back until it can no more, and lets a burst of it and of the
//! plasma go, in under a millisecond. How much is A. Perillo et al. (2026)'s fit to seven tokamaks' large ones, arXiv:2608.21179,
//! §3.2:
//!
//! ```text
//! ΔW/W [%] = 6.8 T^0.03 n^−0.4 κ^−0.4 R^0.4
//! ```
//!
//! `T` in keV and `n` in `10²⁰/m³` at the top of the edge's step (the units are ours: so read, it gives their `4.5%` for SPARC and
//! `12%` for ITER), `κ` the elongation, `R` the major radius. The fit is loose, `R² = 0.66`. Bursts carry a steady share of
//! the power ([`BURST_POWER`]), so the smaller they are the oftener they come.
//!
//! All read 2026-12-27.

use super::constants::{BURST_POWER, CRASH_DEPTH, EDGE_STEP_KEV, MOST_MIXED};
use super::machine::Tokamak;

/// How the core's temperature stands between two crashes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Core {
    /// The share of the volume a crash mixes.
    pub mixed: f64,
    /// How far that is from its usual shape to flat: `1` is flat, `0` as usual, and under `0` steeper.
    pub flattened: f64,
}

/// A core's crashes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sawteeth {
    /// Seconds from one to the next.
    pub period_s: f64,
    /// How far out, over the edge's radius, a crash cools the plasma and does not warm it, times the edge's safety factor.
    pub inversion_q: f64,
}

impl Sawteeth {
    /// The core `since_s` after a crash, `edge_q` being the edge's safety factor.
    ///
    /// The less current, the higher that is, and the smaller the part where it is under one: as its inverse, **chosen**, which is
    /// so for a current spread evenly. A crash mixes twice the volume within the inversion radius, for a profile that falls
    /// about straight with the volume is at its mean half way.
    pub fn core(&self, since_s: f64, edge_q: f64) -> Core {
        let inversion = self.inversion_q / edge_q;
        Core {
            mixed: (2.0 * inversion * inversion).min(MOST_MIXED),
            flattened: CRASH_DEPTH * (0.5 - (since_s / self.period_s).clamp(0.0, 1.0)),
        }
    }
}

/// An edge's bursts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bursts {
    /// The most heat one takes, in joules: what they are held to by coils or pellets that set them off early. Infinite: they are
    /// left to themselves.
    pub most_j: f64,
}

impl Bursts {
    /// The heat one takes from a plasma of `machine` that holds `thermal_j`, with `density_m3` electrons at its edge.
    pub fn heat_j(&self, machine: &Tokamak, density_m3: f64, thermal_j: f64) -> f64 {
        (natural_share(machine, density_m3) * thermal_j).min(self.most_j)
    }
}

/// The bursts of one moment: one, or several alike if they come quicker than the moment is long.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Burst {
    /// The heat each took.
    pub heat_j: f64,
    /// How many.
    pub count: u32,
}

/// The share of its heat a plasma of `machine` loses in one burst left to itself, with `density_m3` electrons at its edge. Under
/// all of it, however thin it is.
pub fn natural_share(machine: &Tokamak, density_m3: f64) -> f64 {
    let percent = 6.8
        * EDGE_STEP_KEV.powf(0.03)
        * (density_m3 * 1.0e-20).powf(-0.4)
        * machine.elongation.powf(-0.4)
        * machine.major_radius_m.powf(0.4);
    (0.01 * percent).min(0.5)
}

/// The share of what leaks across the edge that seeps, and does not burst.
pub(super) const SEEPS: f64 = 1.0 - BURST_POWER; // ALGORITHM CONSTANT: what is left of one

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/instabilities_tests.rs"]
mod tests;
