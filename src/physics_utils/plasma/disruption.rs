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
//! One can be made gentler ([`Disruption::mitigated`]): much deuterium and a little neon, shot in as it begins, have the plasma shine
//! its heat away over the whole wall, and its current die more slowly than it would, but not so slowly that it pulls hard on the vessel.
//! Less than `10%` of the heat is then to reach the walls otherwise (E. M. Hollmann et al. (2015), as above, as I. Ekmark et al. (2025),
//! arXiv:2502.19891, §2.3, cite it; read 2026-12-27).
//!
//! What is not here: what sets it off, which is only taken to be a limit passed ([`Limit`]); the plasma drifting into
//! the wall, the forces of that, and the beam of runaway electrons that can be left.

use super::constants::{CURRENT_QUENCH_S_M2, DISRUPTED_KEV, DISRUPTED_LEFT, THERMAL_QUENCH_S_M};
use super::machine::Tokamak;
use super::particles::{Contents, Plasma};

/// What a plasma was pushed past.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// Greenwald's density, or in a stellarator Sudo's: its edge cools.
    Density,
    /// Troyon's normalised beta: too much pressure for the field.
    Pressure,
    /// The edge's safety factor: it kinks.
    Kink,
    /// No field at all balances its pressure.
    Balance,
    /// A coil stopped superconducting: its field is let down.
    Quench,
    /// A coil's steel gave way.
    Steel,
    /// What it touches melted: the metal gets into it, and radiates its heat away.
    Melt,
    /// The plant's cooling water is as warm as it may be: it can take no more heat.
    Cooling,
}

impl Limit {
    /// What is wrong while it is past this and still whole, for a reader.
    pub fn threatens(self) -> &'static str {
        match self {
            Self::Density => "the plasma is too dense",
            Self::Pressure => "the plasma's pressure is too much for the field",
            Self::Kink => "too much current for the field, the plasma is kinking",
            Self::Balance => "the plasma's current cannot hold its pressure",
            Self::Quench => "the magnet coils stop superconducting",
            Self::Steel => "structural stress, the magnet coils' steel gives way",
            Self::Melt => "metal from the melting wall gets into the plasma",
            Self::Cooling => "the cooling water can take no more heat",
        }
    }

    /// What it is a limit to, for a reader.
    pub fn name(self) -> &'static str {
        match self {
            Self::Density => "how dense the plasma may be",
            Self::Pressure => "the plasma's pressure",
            Self::Kink => "the current its field can hold",
            Self::Balance => "the pressure its current can hold",
            Self::Quench => "how warm the coils may be",
            Self::Steel => "the strength of the coils' steel",
            Self::Melt => "where the walls melt",
            Self::Cooling => "the heat the cooling water can take",
        }
    }

    /// What happened, for a reader.
    pub fn told(self) -> &'static str {
        match self {
            Self::Density => "too dense, it cooled at the edge",
            Self::Pressure => "its pressure was too much for the field",
            Self::Kink => "too much current for the field, it kinked",
            Self::Balance => "its current could not hold its pressure",
            Self::Quench => "a magnet coil stopped superconducting, and its field was let down",
            Self::Steel => "a magnet coil's steel gave way",
            Self::Melt => "metal from the melting wall got into it and cooled it",
            Self::Cooling => "the cooling water could take no more heat, and it was cut off",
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
    /// How long the current then takes, or in a stellarator what is left of the plasma.
    pub current_s: f64,
    /// Whether it was made gentler.
    pub is_mitigated: bool,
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
            is_mitigated: false,
            from,
        }
    }

    /// The same, made gentler, so that its current takes `current_s` to go.
    pub fn mitigated(self, current_s: f64) -> Self {
        Self {
            current_s,
            is_mitigated: true,
            ..self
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
