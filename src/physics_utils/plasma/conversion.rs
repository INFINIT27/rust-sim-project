//! From heat to electricity: what carries the heat out of the blanket, and what a turbine makes of it.
//!
//! How much of its heat a plant can turn to electricity hangs on how hot the turbine's gas gets, and that on what the blanket's steel can stand and what is pumped
//! through it. Three [`Route`]s are here:
//!
//! - water under pressure, as in most fission plants, boiling a second water for a steam turbine;
//! - helium, hotter, for hotter steam, but so thin that pumping it takes three times as much of the heat;
//! - molten salt that is blanket and coolant at once, hotter still, for a turbine of carbon dioxide held near its critical point.
//!
//! The efficiency by the temperature `T₂` of what enters the turbine is that of the fits of M. Kovari et al. (2016), "PROCESS: a systems code for fusion power plants. Part 2:
//! Engineering", arXiv:1601.06147, Table 4, `T₂` in kelvins, with `f` the divertor's share of the heat:
//!
//! ```text
//! water and steam        0.3720 ln T₂ − 2.0219                    275 to 310 °C
//! helium and steam       0.1802 ln T₂ − 0.7823 − 0.339 f          384 to 642 °C
//! carbon dioxide         0.4347 ln T₂ − 2.5043                    135 to 750 °C
//! ```
//!
//! They are gross: the pumps, the plasma's heating and the plant's own needs come off after ([`super::plant`]). The tests hold the first two to the EU's DEMO as L. Barucca et al. (2022),
//! "Maturation of Critical Technologies for the DEMO Balance of Plant Systems", has it: `33.9` and `37.6%`. All read 2026-12-27.
//!
//! **Left out:** salt's own trouble with corrosion, the turbine at less than full load, and the store of heat a pulsed plant needs, which one that never stops does not.

/// What turns the heat to work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cycle {
    /// Steam, boiled by water under pressure.
    WaterSteam,
    /// Steam, boiled and made hotter by helium.
    HeliumSteam,
    /// Carbon dioxide above its critical pressure.
    CarbonDioxide,
}

/// A way of taking the heat out and making electricity of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Route {
    /// What turns it to work.
    pub cycle: Cycle,
    /// How hot what enters the turbine is, in °C.
    pub turbine_c: f64,
    /// The share of the heat its pumps take, in electricity.
    pub pumps: f64,
    /// The least room its blanket and shield take before the coils, in metres.
    pub blanket_m: f64,
}

impl Cycle {
    /// The temperatures it is known between, in °C.
    pub fn known_c(self) -> (f64, f64) {
        match self {
            Self::WaterSteam => (275.0, 310.0),
            Self::HeliumSteam => (384.0, 642.0),
            Self::CarbonDioxide => (135.0, 750.0),
        }
    }
}

impl Route {
    /// The share of the heat its turbine makes electricity of, where `divertor` of it comes from the divertor. `None` outside what the fits are for.
    pub fn efficiency(&self, divertor: f64) -> Option<f64> {
        let (least, most) = self.cycle.known_c();
        let logarithm = (self.turbine_c + 273.0).ln();
        (least..=most)
            .contains(&self.turbine_c)
            .then_some(match self.cycle {
                Cycle::WaterSteam => 0.3720 * logarithm - 2.0219,
                Cycle::HeliumSteam => 0.1802 * logarithm - 0.7823 - 0.339 * divertor,
                Cycle::CarbonDioxide => 0.4347 * logarithm - 2.5043,
            })
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/conversion_tests.rs"]
mod tests;
