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
//! dimensions need `4` to `10` times less than such models. So a machine is held against ITER, by the same formula. All read 2026-12-27.

use super::constants::{EDGE_DENSITY, VACUUM_PERMEABILITY};
use super::power::Discharge;
use std::f64::consts::PI;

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
