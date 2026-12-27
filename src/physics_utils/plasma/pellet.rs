//! Fuel put in frozen: a pellet of deuterium and tritium ice, shot into the plasma, and how far it gets
//! before it has all boiled away.
//!
//! Gas let in at the wall is stopped near the plasma's edge, so a large tokamak is fuelled by ice. The hot
//! electrons round a pellet boil its surface, and the gas that makes shields the rest: it boils just fast
//! enough to keep itself shielded. That is **neutral gas shielding**, and its law
//!
//! ```text
//! G = λ (T_e / 2 keV)^(5/3) (r / 0.2 cm)^(4/3) (n_e / 10¹⁴ cm⁻³)^(1/3)   g/s,   λ = 39.0 for deuterium
//! ```
//!
//! is here as given by Hu et al. (2021), "Radiation asymmetry and MHD destabilization during the thermal
//! quench after impurity Shattered Pellet Injection", arXiv:2009.02856, eqs. (13) and (17), who take it from
//! P. Parks (read 2026-12-26 in arXiv's HTML; Parks's own papers were not).
//!
//! # What is left out
//!
//! What boils off is pushed outwards, away from the machine's axis, by the field's slope, and carried
//! further in when the pellet comes from the inner side: why ITER's do. Here it stays where it boiled off.
//! Tritium's ice is taken to boil atom for atom as deuterium's.

use super::constants::{DEUTERON, PELLET_ABLATION_G_S, SOLID_FUEL_ATOMS_M3};

/// A pellet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pellet {
    /// How big it is.
    pub volume_m3: f64,
    /// The share of its atoms that is tritium.
    pub tritium_share: f64,
}

impl Pellet {
    /// Its atoms.
    pub fn atoms(&self) -> f64 {
        self.volume_m3 * SOLID_FUEL_ATOMS_M3
    }
}

/// The radius of a ball of ice of `atoms`.
pub fn radius_m(atoms: f64) -> f64 {
    (3.0 * atoms / (4.0 * std::f64::consts::PI * SOLID_FUEL_ATOMS_M3)).cbrt()
}

/// Atoms a second that boil off a pellet of `radius_m` among `electrons_m3` electrons at `kev`: see the
/// module docs.
pub fn ablation_per_s(radius_m: f64, electrons_m3: f64, kev: f64) -> f64 {
    let grams = PELLET_ABLATION_G_S
        * (kev / 2.0).powf(5.0 / 3.0)
        * (radius_m / 0.002).powf(4.0 / 3.0)
        * (electrons_m3 / 1.0e20).cbrt();
    grams * 1.0e-3 / DEUTERON.mass_kg
}

/// The way of a pellet of `atoms` from `start`, straight on along `heading` (of length 1) at `speed_m_s`,
/// `step_m` at a time: at each step its `(R, Z)` and the share of it left. `plasma` gives the electrons per
/// cubic metre and their keV at a place, or `None` outside it.
///
/// The last point is where nothing is left, or where it leaves the plasma or has gone `reach_m`.
pub fn track(
    atoms: f64,
    start: (f64, f64),
    heading: (f64, f64),
    speed_m_s: f64,
    step_m: f64,
    reach_m: f64,
    plasma: impl Fn(f64, f64) -> Option<(f64, f64)>,
) -> Vec<((f64, f64), f64)> {
    let mut left = atoms;
    let mut points = vec![(start, 1.0)];
    let mut been_in = false;
    let steps = (reach_m / step_m) as usize;
    for k in 1..=steps {
        let gone = k as f64 * step_m;
        let (r, z) = (start.0 + gone * heading.0, start.1 + gone * heading.1);
        match plasma(r, z) {
            Some((electrons_m3, kev)) => {
                been_in = true;
                // Boiling as r^(4/3), so as N^(4/9), an even plasma takes evenly from N^(5/9): exact in each step.
                let rate = ablation_per_s(radius_m(left), electrons_m3, kev);
                let taken = 5.0 / 9.0 * rate / left * step_m / speed_m_s;
                left *= (1.0 - taken).max(0.0).powf(9.0 / 5.0);
            }
            None if been_in => {
                points.push(((r, z), left / atoms));
                break;
            }
            None => {}
        }
        points.push(((r, z), left / atoms));
        if left == 0.0 {
            break;
        }
    }
    points
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/pellet_tests.rs"]
mod tests;
