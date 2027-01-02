//! Dimensions rolled up small, and what would give them away.
//!
//! **Sources.** Z. Demiragli and A. Pomarol, *Extra Dimensions*, in the Particle Data Group's *Review of Particle Physics* (2026), eqs. 84.2 to 84.12. A. Kehagias and K. Sfetsos, *Phys. Lett. B* **472**, 39 (2000),
//! arXiv:hep-ph/9905417, eqs. 6 to 10. E. G. Adelberger, B. R. Heckel and A. E. Nelson, *Annu. Rev. Nucl. Part. Sci.* **53**, 77 (2003), arXiv:hep-ph/0307284, section 2.2.1. Proofs: `proofs/Dimensions/Hidden.lean`.

use super::constants::{HBAR_C_GEV_M, PLANCK_CONSTANT_J_S};
use super::positive;
use crate::physics_utils::physics_constants::GRAVITATIONAL_CONSTANT;
use crate::physics_utils::plasma::constants::ELEMENTARY_CHARGE_C;
use crate::physics_utils::relativity::constants::SPEED_OF_LIGHT_M_S;
use std::f64::consts::PI;

/// The mass squared of the particle that fits round a circle of `radius` `rung` times, with `own` mass, in units where `ħ = c = 1`.
pub fn rung_mass_squared(own: f64, radius: f64, rung: u32) -> Option<f64> {
    (own.is_finite() && positive(radius)).then(|| own * own + (f64::from(rung) / radius).powi(2))
}

/// The step of that ladder, `ħc/R`, in gigaelectronvolts: with less energy than this nothing tells that the circle is there.
pub fn step_gev(radius_m: f64) -> Option<f64> {
    positive(radius_m).then(|| HBAR_C_GEV_M / radius_m)
}

/// `(1 + q)/(1 - q)`, the ladder `1 + 2q + 2q² + …` added up.
fn ladder(fade: f64) -> f64 {
    (1.0 + fade) / (1.0 - fade)
}

/// Newton's potential with one circle hidden, over what it is without, at `radii` radii of it: `coth(r / 2R)` (Kehagias and Sfetsos, eq. 9, added up here). Both bodies are at the same place on the circle.
///
/// Far off it is one. Close by it is `2R/r`, and the potential goes as `1/r²`, as in four dimensions of space.
///
/// ```
/// use physics_sandbox::physics_utils::dimensions::hidden::gravity_gain;
///
/// assert!((gravity_gain(40.0).unwrap() - 1.0).abs() < 1.0e-12);
/// assert!((gravity_gain(0.01).unwrap() - 200.0).abs() < 0.01);
/// ```
pub fn gravity_gain(radii: f64) -> Option<f64> {
    if !positive(radii) {
        return None;
    }
    // `1 - exp(-r)` without losing the small ones.
    let gain = (2.0 + (-radii).exp_m1()) / -(-radii).exp_m1();
    debug_assert!((gain - ladder((-radii).exp())).abs() <= 1.0e-6 * gain || radii < 1.0e-6);
    gain.is_finite().then_some(gain)
}

/// The strength of the Yukawa term with `extra` equal circles hidden, for gravity as Newton has it: `2n`, one for each way round each (Kehagias and Sfetsos, eq. 10).
pub fn newtonian_strength(extra: u32) -> f64 {
    2.0 * f64::from(extra)
}

/// The same for gravity as Einstein has it: `8n/3`. A graviton with mass has a way to shake that one without has not, and matter at rest feels it, by a third as much again (Adelberger et al., section 2.2.1).
/// It is `16/3` for two, as the Particle Data Group has it. It takes the circles' own size to be held fast.
pub fn graviton_strength(extra: u32) -> f64 {
    newtonian_strength(extra) * 4.0 / 3.0
}

/// The square of the Planck mass we see, from the `room` in the `extra` hidden dimensions and gravity's own `scale` (Particle Data Group, eq. 84.10), where `ħ = c = 1`.
pub fn planck_mass_squared(room: f64, scale: f64, extra: u32) -> Option<f64> {
    let squared = room * scale.powi(2 + extra as i32);
    (positive(room) && positive(scale) && squared.is_finite()).then_some(squared)
}

/// The reduced Planck mass `√(ħc / 8πG)`, in gigaelectronvolts.
pub fn reduced_planck_mass_gev() -> f64 {
    let hbar = PLANCK_CONSTANT_J_S / (2.0 * PI);
    let kilograms = (hbar * SPEED_OF_LIGHT_M_S / (8.0 * PI * GRAVITATIONAL_CONSTANT)).sqrt();
    kilograms * SPEED_OF_LIGHT_M_S * SPEED_OF_LIGHT_M_S / (ELEMENTARY_CHARGE_C * 1.0e9)
}

/// Gravity's own scale, in gigaelectronvolts, were `extra` circles of `radius_m` hidden.
///
/// The room is `(2πR)^n`. The Particle Data Group's own figures (eq. 84.11, and `4.0 TeV` for two of `30 µm`) leave the `2π` out, so they are higher.
pub fn own_scale_gev(radius_m: f64, extra: u32) -> Option<f64> {
    if !positive(radius_m) || extra == 0 {
        return None;
    }
    let planck = reduced_planck_mass_gev();
    let around = 2.0 * PI * radius_m / HBAR_C_GEV_M;
    // The logarithms, as the room itself is too large for many dimensions.
    let scale =
        ((2.0 * planck.ln() - f64::from(extra) * around.ln()) / (2.0 + f64::from(extra))).exp();
    positive(scale).then_some(scale)
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/dimensions/hidden_tests.rs"]
mod tests;
