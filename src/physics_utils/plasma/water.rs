//! At what temperature water boils under pressure: whether what cools a reactor stays liquid.
//!
//! **Source.** "Revised Release on the IAPWS Industrial Formulation 1997 for the Thermodynamic Properties of Water and Steam", IAPWS R7-97(2012),
//! §8.2, eq. (31) with the coefficients of table 34 (<https://iapws.org/technical-guidance/release/IF97-Rev.download>, read 2026-12-28). The tests hold it to the release's own check values, table 36.

use crate::physics_utils::plasma::constants::{BOILS_FROM_TO_PA, BOILS_N};

/// The temperature at which water of pressure `pascals` boils, in `°C`. `None` where it does not: under the triple point's pressure there is no liquid, and over the critical one no boiling.
pub fn boils_c(pascals: f64) -> Option<f64> {
    if !(BOILS_FROM_TO_PA.0..=BOILS_FROM_TO_PA.1).contains(&pascals) {
        return None;
    }
    let [n1, n2, n3, n4, n5, n6, n7, n8, n9, n10] = BOILS_N;
    let beta = (pascals * 1.0e-6).powf(0.25);
    let e = beta * beta + n3 * beta + n6;
    let f = n1 * beta * beta + n4 * beta + n7;
    let g = n2 * beta * beta + n5 * beta + n8;
    let d = 2.0 * g / (-f - (f * f - 4.0 * e * g).sqrt());
    let kelvin = 0.5 * (n10 + d - ((n10 + d).powi(2) - 4.0 * (n9 + n10 * d)).sqrt());
    Some(kelvin - 273.15)
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/water_tests.rs"]
mod tests;
