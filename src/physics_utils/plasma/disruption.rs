//! A disruption: how a tokamak's plasma ends when it is pushed past a limit. In a millisecond or so the field stops
//! holding its heat (the thermal quench); what is left is cold, resists its own current, and that dies in some
//! tens more (the current quench).
//!
//! **Sources**, all read 2026-12-26. R. Sweeney et al. (2020), "MHD stability and disruptions in the SPARC
//! tokamak", J. Plasma Phys. 86, 865860507, doi:10.1017/S0022377820001129, §§3.1 and 3.2: the thermal quench goes roughly
//! as the minor radius; the current's as the cross-section, at least `1.67 ms/m²` (their eq. (3.1), after Eidietis et
//! al. 2017), from full to none in a straight line; it is left at "a few to tens of eV". E. M. Hollmann et al. (2015),
//! "Status of research toward the ITER disruption mitigation system", Phys. Plasmas 22, 021802,
//! doi:10.1063/1.4901251, §II: `1` to `2 ms` for ITER's heat.
//!
//! What is not here: what sets it off, which is only taken to be a limit passed ([`Limit`]); the plasma drifting into
//! the wall, the forces of that, and the beam of runaway electrons that can be left.

use super::constants::{CURRENT_QUENCH_S_M2, DISRUPTED_KEV, DISRUPTED_LEFT, THERMAL_QUENCH_S_M};
use super::machine::Tokamak;
use super::particles::{Contents, Plasma};

/// What a plasma was pushed past.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// Greenwald's density: its edge cools.
    Density,
    /// Troyon's normalised beta: too much pressure for the field.
    Pressure,
    /// The edge's safety factor: it kinks.
    Kink,
    /// No field at all balances its pressure.
    Balance,
}

impl Limit {
    /// What is wrong while it is past this and still whole, for a reader.
    pub fn threatens(self) -> &'static str {
        match self {
            Self::Density => "the plasma is too dense for its current",
            Self::Pressure => "the plasma's pressure is too much for the field",
            Self::Kink => "too much current for the field, the plasma is kinking",
            Self::Balance => "the plasma's current cannot hold its pressure",
        }
    }

    /// What happened, for a reader.
    pub fn told(self) -> &'static str {
        match self {
            Self::Density => "too dense for its current, it cooled at the edge",
            Self::Pressure => "its pressure was too much for the field",
            Self::Kink => "too much current for the field, it kinked",
            Self::Balance => "its current could not hold its pressure",
        }
    }
}

/// A disruption under way, or over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disruption {
    /// Why. Nothing, if it was let go at the end of a pulse.
    pub limit: Option<Limit>,
    /// How long ago it began.
    pub since_s: f64,
    /// How long the heat takes to go.
    pub thermal_s: f64,
    /// How long the current then takes.
    pub current_s: f64,
    /// The plasma as it began.
    pub from: Plasma,
}

impl Disruption {
    /// One beginning now in `machine`'s plasma `from`, of `volume_m3`. The current goes as quickly as it is known to.
    pub fn new(
        limit: impl Into<Option<Limit>>,
        machine: &Tokamak,
        volume_m3: f64,
        from: Plasma,
    ) -> Self {
        let section_m2 = volume_m3 / (2.0 * std::f64::consts::PI * machine.major_radius_m);
        Self {
            limit: limit.into(),
            since_s: 0.0,
            thermal_s: THERMAL_QUENCH_S_M * machine.minor_radius_m,
            current_s: CURRENT_QUENCH_S_M2 * section_m2,
            from,
        }
    }

    /// The share of its heat that is left.
    pub fn heat_left(&self) -> f64 {
        (1.0 - self.since_s / self.thermal_s).max(0.0)
    }

    /// The share of its current that is left.
    pub fn current_left(&self) -> f64 {
        (1.0 - (self.since_s - self.thermal_s) / self.current_s).clamp(0.0, 1.0)
    }

    /// Whether there is nothing left of it.
    pub fn is_over(&self) -> bool {
        self.current_left() <= 0.0
    }

    /// The heat the walls get, in joules.
    pub fn heat_j(&self) -> f64 {
        self.from.thermal_j() + self.from.fast_j
    }

    /// Its power on them, while it lasts.
    pub fn heat_w(&self) -> f64 {
        self.heat_j() / self.thermal_s
    }

    /// The ions still in the plasma: they are lost as the current that holds them is. A trace stays, so there is
    /// always something to ask the temperature of.
    pub fn contents(&self) -> Contents {
        self.from
            .contents
            .times(self.current_left().max(DISRUPTED_LEFT))
    }

    /// The temperature of what was at `kev`, now.
    pub fn kev(&self, kev: f64) -> f64 {
        let cold = DISRUPTED_KEV.min(kev);
        cold + (kev - cold) * self.heat_left()
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/disruption_tests.rs"]
mod tests;
