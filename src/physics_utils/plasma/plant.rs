//! What a plant built round the plasma would give and use up: electricity, and tritium.
//!
//! All the plasma's heat ends in what surrounds it: a fifth of fusion's at the wall and the divertor, the rest carried by neutrons into the
//! blanket. There each neutron makes tritium of lithium, `⁶Li + n → ⁴He + T + 4.78 MeV`, which adds heat of its own. A turbine makes
//! electricity of some of it, and the plant takes some of that back:
//!
//! ```text
//! P_heat = P_radiated + P_leaked + P_neutrons + (P_fusion / E_DT) 4.78 MeV
//! P_grid = η P_heat − P_pumps − P_heating / η_heating − P_own
//! ```
//!
//! The heat and the first two terms are eq. (27) of D. J. Segal, A. J. Cerfon and J. P. Freidberg (2020), "Steady State versus Pulsed
//! Tokamak Reactors", arXiv:2008.10485 (read 2026-12-27), which adds `4.8 MeV` for each reaction, however much tritium is bred: what makes more
//! neutrons of one takes about the energy the further tritium gives. The tests hold it to the ARC design's heat (Sorbom et al. (2015),
//! arXiv:1409.3540, Table 1).
//!
//! **What is not here:** the time between pulses, when a plant makes nothing; the turbine's lag; the energy to bring the plasma's current and
//! the coils up, most of which comes back; tritium lost on its way from the blanket to the plasma, and the stock that keeps it going meanwhile.

use super::constants::{BREEDING_KEV, JOULES_PER_KEV, TRITIUM_HALF_LIFE_S, TRITON};
use super::fusion::Reaction;
use super::power::PowerFlow;

/// A plant round a plasma.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plant {
    /// The share of the heat its turbine makes electricity of.
    pub turbine: f64,
    /// The share of the heat it takes, in electricity, to pump the coolants that carry it. `0` where that is in `own_w`.
    pub pumps: f64,
    /// The share of the electricity its heating takes that reaches the plasma.
    pub heating: f64,
    /// What it takes itself, plasma or not: cooling, the cold for the coils, buildings. `None`: not known.
    pub own_w: Option<f64>,
    /// Tritium nuclei its blanket makes for each that fuses.
    pub breeding: f64,
}

/// What a [`Plant`] makes and takes at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Yield {
    /// The heat its coolants carry off.
    pub heat_w: f64,
    /// Of that, made electricity.
    pub electric_w: f64,
    /// Electricity its coolants' pumps take. It ends as heat in them, which is left out.
    pub pumps_w: f64,
    /// Electricity the plasma's heating takes.
    pub heating_w: f64,
    /// Electricity the rest takes, where it is known.
    pub own_w: Option<f64>,
    /// Tritium fused, in kilograms a second.
    pub burned_kg_s: f64,
    /// Tritium its blanket makes, likewise.
    pub bred_kg_s: f64,
}

impl Yield {
    /// What is left for the grid; under nought, what it takes from it. What the plant takes itself is left out where it is not known.
    pub fn grid_w(&self) -> f64 {
        self.electric_w - self.pumps_w - self.heating_w - self.own_w.unwrap_or(0.0)
    }

    /// The heat left over, which goes to the air or a river.
    pub fn waste_w(&self) -> f64 {
        self.heat_w - self.electric_w
    }

    /// The stock of tritium of which as much decays as is bred over what is burned, in kilograms: the most that burning like this for
    /// ever could build up. `0` if none is left over.
    pub fn most_stock_kg(&self) -> f64 {
        let over = (self.bred_kg_s - self.burned_kg_s).max(0.0);
        over * TRITIUM_HALF_LIFE_S / std::f64::consts::LN_2
    }
}

impl Plant {
    /// What it makes and takes of a plasma whose power goes as `flow`, heated with `heating_w` from outside.
    pub fn yields(&self, flow: &PowerFlow, heating_w: f64) -> Yield {
        let fuses = Reaction::DeuteriumTritium;
        let reactions_s = flow.fusion_w / fuses.energy_j();
        let heat_w = flow.radiated_w
            + flow.leaked_w
            + flow.escaped_w
            + (flow.fusion_w - flow.charged_w)
            + reactions_s * BREEDING_KEV * JOULES_PER_KEV;
        let burned_kg_s = reactions_s * TRITON.mass_kg;
        Yield {
            heat_w,
            electric_w: self.turbine * heat_w,
            pumps_w: self.pumps * heat_w,
            heating_w: heating_w / self.heating,
            own_w: self.own_w,
            burned_kg_s,
            bred_kg_s: self.breeding * burned_kg_s,
        }
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/plant_tests.rs"]
mod tests;
