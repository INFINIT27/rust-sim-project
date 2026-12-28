//! What wears out, or runs short, over years of burning, where a pulse is over in minutes.
//!
//! - **The wall.** Fusion's neutrons knock its atoms out of place, and past some count the steel is too brittle to trust. It goes as the energy
//!   that has gone through each square metre, so the years are the damage it bears over the damage a year does.
//! - **The divertor's plates.** What strikes them wears their tungsten off. By how much hangs on how hot the plasma is just before them, which is not
//!   reckoned here: the two answers are for a cool, clean one and a hot, dirty one.
//! - **The tritium.** A plant must be lent some to begin with, and has to breed that again beyond what it burns, while a part of its stock decays:
//!
//! ```text
//! dS/dt = s − λ S        S = 0 at first, so S(t) = s/λ (1 − e^(−λt))
//! ```
//!
//! All are of years at full power without a break. Both the wall and the plates can be changed; how long that takes is not here, nor is how the coils age, which
//! hangs on the shield before them. **Sources** are at the constants. What follows from these formulas is proved in `proofs/Reactor/Wear.lean`.

use super::constants::{
    NEUTRONS_PEAK, PLATES_LOSE_M_YEAR, PLATES_THICK_M, STEEL_BEARS_DPA, STEEL_DPA_MW_YEAR,
    TRITIUM_HALF_LIFE_S, TRITIUM_TO_BEGIN_KG_W,
};
use super::machine::Tokamak;
use super::plant::Yield;
use super::power::PowerFlow;

/// A year, in seconds.
const YEAR_S: f64 = 365.25 * 86_400.0; // ALGORITHM CONSTANT: a Julian year

/// How long a machine lasts that burns like this without a break.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wear {
    /// Atoms out of place a year in its wall, where neutrons are most.
    pub wall_dpa_year: f64,
    /// Years until its wall is too brittle: of today's steel, and of the steel hoped for.
    pub wall_years: [f64; 2],
    /// Years until its plates are worn through: struck by a cool, clean plasma, and by a hot, dirty one.
    pub plates_years: [f64; 2],
    /// Tritium it has to begin with, in kilograms.
    pub begins_with_kg: f64,
    /// Years until it has bred that much beyond what it burned. `None`: never.
    pub restocked_years: Option<f64>,
}

impl Wear {
    /// Of `machine`, whose power goes as `flow`, in a plant that makes and takes `made`.
    pub fn of(flow: &PowerFlow, machine: &Tokamak, made: &Yield) -> Self {
        let neutrons_mw_m2 = 1.0e-6 * (flow.fusion_w - flow.charged_w) / machine.surface_m2();
        let wall_dpa_year = STEEL_DPA_MW_YEAR * NEUTRONS_PEAK * neutrons_mw_m2;
        let begins_with_kg = TRITIUM_TO_BEGIN_KG_W * flow.fusion_w;
        // Of a stock that starts empty, `begins/most` of what it can come to is there when `e^(−λt) = 1 − begins/most`.
        let short = 1.0 - begins_with_kg / made.most_stock_kg();
        Self {
            wall_dpa_year,
            wall_years: STEEL_BEARS_DPA.map(|bears| bears / wall_dpa_year),
            plates_years: PLATES_LOSE_M_YEAR.map(|loses| PLATES_THICK_M / loses),
            begins_with_kg,
            restocked_years: (short > 0.0).then(|| -short.log2() * TRITIUM_HALF_LIFE_S / YEAR_S),
        }
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/endurance_tests.rs"]
mod tests;
