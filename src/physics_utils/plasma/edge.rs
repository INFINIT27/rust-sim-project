//! What streams out of the plasma to the divertor's plates, and what it would take to cool it on the way.
//!
//! What crosses the plasma's edge runs down along the field in a layer less than a millimetre thick. Unless it gives up nearly all its heat before the plates, as light from an impurity let in there,
//! it strikes them hot and wears them away ([`super::endurance`]). Half the power goes each way, so along the field it is
//!
//! ```text
//! q = ½ P / (2π R λ) · B/B_p        λ = 0.63 mm / B_p^1.2
//! ```
//!
//! by D. J. Segal, A. J. Cerfon and J. P. Freidberg (2020), arXiv:2008.10485, eqs. (47) and (48), `λ` after T. Eich. How much neon then keeps the plasma cool before the plates is a fit by
//! T. Body et al. (2024), "Detachment scalings derived from 1D scrape-off-layer simulations", arXiv:2406.16375, eq. (8), to their simulations:
//!
//! ```text
//! n = 10^20.2 (c / 1%)^−0.435 (q / 1 GW/m²)^0.552        so c ∝ q^1.27 / n^2.30
//! ```
//!
//! **Only its ratios are to be trusted.** It lets no heat spread sideways and takes the thinnest layer, so it asks for more neon than there could be, of ITER as of any. By that paper, simulations in two
//! dimensions need `4` to `10` times less than such models. So a machine is held against ITER, by the same formula.
//!
//! # A long leg
//!
//! What crosses the edge may be led further, and further out from the axis, before it meets a plate ([`OuterLeg`]). Out there the field is weaker, so the same heat is spread over more, and there is more of the leg to
//! give it up in. B. Lipschultz, F. I. Parra and I. H. Hutchinson (2016), "Sensitivity of detachment extent to magnetic configuration and external parameters", Nucl. Fusion 56, 056007, eq. (27), have the density at which the plasma
//! turns cool just before the plate:
//!
//! ```text
//! n √f ∝ q^(5/7) b [ (2z/3)(1 + b + b²) + L ]^(−2/7)        b = B_plate/B_X
//! ```
//!
//! with `f` the impurity's share, `z` the way along the field from the X-point to the plate, and `L` the way from there up to the plasma's middle. So at the same density the impurity it takes goes as the square of what is right of `q`.
//! Measured in MAST Upgrade, the heat on the plate of its long leg fell further than its shape alone explains, `18` times and not `6`: K. Verhaegh et al., arXiv:2311.08586, §2.1. For ARC's a simulation found a plasma that stays cool at up to
//! ten times the power (Kuang et al. (2018), arXiv:1809.10555, Fig. 17, for a smaller machine). Neither is counted on here. All read 2026-12-27.

use super::constants::{EDGE_DENSITY, SHORT_LEG, VACUUM_PERMEABILITY};
use super::machine::Tokamak;
use super::power::Discharge;
use std::f64::consts::PI;

/// The outer of the two ways from under the plasma to the divertor's plates, in half widths of the plasma: short, to a plate just under it ([`SHORT_LEG`]), or led further.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OuterLeg {
    /// How long it is, seen in a cut through the machine.
    pub length: f64,
    /// How much further from the axis its end is than its start.
    pub outwards: f64,
}

impl OuterLeg {
    /// How much larger round its end is than its start, and so how much more the heat is spread: `B_X/B_plate`.
    pub fn spreads(&self, machine: &Tokamak) -> f64 {
        let starts_m = machine.major_radius_m - machine.triangularity * machine.minor_radius_m;
        1.0 + self.outwards * machine.minor_radius_m / starts_m
    }

    /// How much longer round its end is than a short one's, in metres.
    pub fn longer_round_m(&self, machine: &Tokamak) -> f64 {
        2.0 * PI * (self.outwards - SHORT_LEG.outwards) * machine.minor_radius_m
    }

    /// The impurity it takes to keep `discharge` cool before the plate, over what it takes with a short leg.
    pub fn relief(&self, discharge: &Discharge) -> f64 {
        let m = &discharge.machine;
        // The way along the field for each metre round the plasma's cross-section, and from the leg up to the plasma's middle.
        let winds = m.field_t / discharge.poloidal_t();
        let up_m = PI * discharge.edge_safety_factor() * m.major_radius_m;
        let needs = |leg: &Self| {
            let b = 1.0 / leg.spreads(m);
            let leg_m = leg.length * m.minor_radius_m * winds;
            b * room_m(leg_m, b, up_m).powf(-2.0 / 7.0)
        };
        (needs(self) / needs(&SHORT_LEG)).powi(2)
    }
}

/// The way along the field in which the heat can be given up: `leg_m` of it in a leg at whose end the field is `b` times that at its start, and `up_m` above. `proofs/Reactor/Leg.lean`.
fn room_m(leg_m: f64, b: f64, up_m: f64) -> f64 {
    2.0 * leg_m / 3.0 * (1.0 + b + b * b) + up_m
}

impl Discharge {
    /// The field round the plasma's cross-section at its edge, in teslas.
    pub fn poloidal_t(&self) -> f64 {
        let m = &self.machine;
        let round_m = (self.volume_m3 / (2.0 * PI * PI * m.major_radius_m)).sqrt();
        VACUUM_PERMEABILITY * m.current_a / (2.0 * PI * round_m)
    }

    /// The power along the field just outside the plasma, in watts a square metre, with `crossing_w` across its edge.
    pub fn streaming_w_m2(&self, crossing_w: f64) -> f64 {
        let m = &self.machine;
        let poloidal_t = self.poloidal_t();
        let layer_m = 6.3e-4 / poloidal_t.powf(1.2);
        0.5 * crossing_w.max(0.0) / (2.0 * PI * m.major_radius_m * layer_m) * m.field_t / poloidal_t
    }

    /// Neon for each electron it takes to keep the plasma cool before the plates, by a formula that asks for far too much: only for holding one plasma against another.
    pub fn neon_asked(&self, crossing_w: f64) -> f64 {
        let streams = 1.0e-9 * self.streaming_w_m2(crossing_w);
        let edge_e20 = 1.0e-20 * EDGE_DENSITY * self.line_density_m3();
        0.01 * (10.0_f64.powf(0.2) * streams.powf(0.552) / edge_e20).powf(1.0 / 0.435)
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/edge_tests.rs"]
mod tests;
