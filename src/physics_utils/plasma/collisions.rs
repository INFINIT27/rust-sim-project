//! How a plasma's particles share their heat by colliding: electrons with ions, and a fast helium nucleus
//! with both, until it is no faster than the rest.
//!
//! ```text
//! τ_e = 12 π^{3/2} ε₀² √(m_e/2) T_e^{3/2} / (n_e e⁴ ln Λ)          ln Λ = 31.3 − ½ ln n_e + ln T_e[eV]
//! electrons to ions       3 n_e (m_e/m_i) (T_e − T_i)/τ_e            for ions of charge 1
//! a fast ion              dE/dt = −(2E/τ_s)(1 + (E_c/E)^{3/2})        τ_s = (m_f/m_e) τ_e/Z_f²
//! ```
//!
//! The first term slows it on electrons and the second on ions, alike at the energy `E_c`.
//!
//! **Sources.** `τ_e`, `ln Λ` and the exchange are Wesson, *Tokamaks*, 3rd ed., pp. 727 and 729, as coded in
//! DeepMind's TORAX, `torax/_src/physics/collisions.py`; so are `E_c = 10 A T_e` and the share that goes to the ions
//! ([`share_to_ions`]), Mikkelsen, Nucl. Tech. Fusion 4, 237 (1983), eqs. (5) and (26), with a term TORAX's authors say is
//! missing in print (<https://github.com/google-deepmind/torax>, Apache-2.0, read 2026-12-26). Neither the book nor the
//! paper was read. `τ_s` is not printed there: it is the exchange again. Ions of
//! mass `m` and charge `Z` far hotter than the electrons lose heat to them at the rate `2 Z² m_e/(m τ_e)`, and so does
//! one fast ion. The tests hold it to the time Vitela (2004), arXiv:physics/0410118, gives.

use super::constants::{
    ATOMIC_MASS_KG, ELECTRON_REST_KEV, ELEMENTARY_CHARGE_C, JOULES_PER_KEV, VACUUM_PERMEABILITY,
};
use super::orbit::Species;
use crate::physics_utils::relativity::constants::SPEED_OF_LIGHT_M_S;

/// An electron's mass.
fn electron_kg() -> f64 {
    ELECTRON_REST_KEV * JOULES_PER_KEV / SPEED_OF_LIGHT_M_S.powi(2)
}

/// `ln Λ` for electrons on ions, at `density_m3` electrons at `kev`. Never under `1`, where the theory ends.
pub fn coulomb_logarithm(density_m3: f64, kev: f64) -> f64 {
    (31.3 - 0.5 * density_m3.ln() + (kev * 1.0e3).ln()).max(1.0)
}

/// `τ_e`: how long an electron goes between collisions with ions of charge `1`, as many as the electrons.
pub fn electron_collision_s(density_m3: f64, kev: f64) -> f64 {
    let permittivity = 1.0 / (VACUUM_PERMEABILITY * SPEED_OF_LIGHT_M_S.powi(2));
    let charge = ELEMENTARY_CHARGE_C.powi(2) / permittivity;
    12.0 * std::f64::consts::PI.powf(1.5)
        * (0.5 * electron_kg()).sqrt()
        * (kev * JOULES_PER_KEV).powf(1.5)
        / (density_m3 * charge * charge * coulomb_logarithm(density_m3, kev))
}

/// `τ_s`: how long a fast `ion` takes to lose its speed to electrons alone. Its energy goes twice as fast.
pub fn slowing_s(ion: Species, density_m3: f64, kev: f64) -> f64 {
    let charges = ion.charge_c / ELEMENTARY_CHARGE_C;
    ion.mass_kg / electron_kg() * electron_collision_s(density_m3, kev) / (charges * charges)
}

/// `E_c`, in keV: under it a fast `ion` heats ions more than electrons at `electrons_kev`.
pub fn critical_energy_kev(ion: Species, electrons_kev: f64) -> f64 {
    10.0 * ion.mass_kg / ATOMIC_MASS_KG * electrons_kev
}

/// The share of its energy a fast ion gives to ions on its way from `over_critical` times [`critical_energy_kev`]
/// to rest: the mean of `1/(1 + (E/E_c)^{3/2})` over that way.
pub fn share_to_ions(over_critical: f64) -> f64 {
    let (y, x) = (over_critical, over_critical.sqrt());
    let root = 3.0_f64.sqrt();
    let turn = ((2.0 * x - 1.0) / root).atan() + std::f64::consts::FRAC_PI_6;
    2.0 / y * (((1.0 - x + y) / (1.0 + 2.0 * x + y)).ln() / 6.0 + turn / root)
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/collisions_tests.rs"]
mod tests;
