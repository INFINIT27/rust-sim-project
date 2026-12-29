//! What guards `experiment_14`'s reactor: it watches how near the plasma and the machine are to each limit, and acts
//! before one is passed. No Bevy, as the rest of the project; `render::reactor` does what it orders.
//!
//! In three steps, each when the one before was not enough:
//!
//! 1. **Hold back** ([`Protection::hold_back`]). No more fuel is asked for than [`REACTOR_HOLDS_AT`] of the density limit, and the
//!    heating is off while the pressure, or how hot the walls are, is past that share of its own. A plasma that mostly heats itself takes no notice of that, so near its pressure
//!    limit, or with the cooling plant's basin nearly full, its fuel is let run down until it fuses little enough ([`Protection::ease`]).
//! 2. **Shut down** ([`Order::ShutDown`]). Past [`REACTOR_SHUTS_AT`] of any limit for [`REACTOR_ACTS_AFTER_S`], the current is brought down
//!    early, as at the end of a pulse.
//! 3. **Mitigate** ([`Order::Mitigate`]). Past the limit itself for as long, the plasma cannot be saved: it is shot full of deuterium
//!    and neon, which has it shine its heat away over the whole wall, and its current die more slowly
//!    ([`Disruption::mitigated`](crate::physics_utils::plasma::disruption::Disruption::mitigated)).
//!
//! **Source** of the steps: T. Vu et al. (2020), "Integrated real-time supervisory management for off-normal-event handling and
//! feedback control of tokamak plasmas", arXiv:2010.16145, §III.C (read 2026-12-27): "normal, recovery, backup, soft-shutdown, and
//! disruption-mitigation" in the TCV tokamak. When each is taken is there set from shot to shot; here it is chosen.
//!
//! What is not here: what sees the danger, which is taken to be seen at once and rightly; the some hundredths of a second the
//! injected ice takes to arrive; and the beam of runaway electrons it is also to prevent.

use super::constants::{
    REACTOR_ACTS_AFTER_S, REACTOR_BETA_CAUTION, REACTOR_COIL_MARGIN, REACTOR_EASES_AT,
    REACTOR_HOLDS_AT, REACTOR_Q_CAUTION, REACTOR_SHUTS_AT, REACTOR_TUNGSTEN_MELTS_C,
    REACTOR_TURNS_DOWN_TO,
};
use super::reactor::{normalised_beta, Burn, Cooling, HeldPlasma, ReactorSettings};
use super::reactor_parts::{pushed, Loads, Part};
use crate::physics_utils::plasma::disruption::Limit;

/// What is to be done now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Bring the current down.
    ShutDown(Limit),
    /// End the plasma at once, as gently as can be.
    Mitigate(Limit),
}

/// The guard, and what it is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Protection {
    /// Whether it keeps fuel back.
    pub holds_fuel: bool,
    /// Why it keeps the heating off, if it does.
    pub holds_heat: Option<Limit>,
    /// Why it turns the plasma down, if it does.
    pub turns_down: Option<Limit>,
    /// What it shut the reactor down for.
    pub shut_down: Option<Limit>,
    /// The most fuel it lets there be meanwhile, as [`ReactorSettings::density_e20`].
    most_e20: Option<f64>,
    /// How long it has been too near a limit.
    near_s: f64,
    /// How long past one.
    past_s: f64,
}

/// How near each limit is: `0` far off, `1` there.
pub fn nearness(
    settings: &ReactorSettings,
    held: &HeldPlasma,
    burn: &Burn,
    loads: &Loads,
) -> Vec<(Limit, f64)> {
    let d = &burn.discharge;
    let hottest_c = [Part::FirstWall, Part::Target]
        .iter()
        .filter_map(|&part| loads.state(part).temperature_c)
        .chain(loads.burst.map(|hit| hit.peak_c))
        .fold(0.0, f64::max);
    let mut all = vec![
        (
            Limit::Density,
            d.line_density_m3() / d.machine.greenwald_density_m3(),
        ),
        (
            Limit::Pressure,
            normalised_beta(settings, d, burn.heat) / REACTOR_BETA_CAUTION,
        ),
        (Limit::Kink, REACTOR_Q_CAUTION / held.q95_in(d)),
        (Limit::Steel, pushed(settings) / REACTOR_COIL_MARGIN),
        (Limit::Melt, hottest_c / REACTOR_TUNGSTEN_MELTS_C),
    ];
    if let (Some(left_k), Some(designed_k)) = (loads.coil_margin_k, loads.designed_margin_k) {
        all.push((Limit::Quench, (1.0 - left_k / designed_k).max(0.0)));
    }
    if let Some(full) = loads.basin {
        all.push((Limit::Cooling, full));
    }
    all
}

/// The limit that is nearest.
pub fn nearest(all: &[(Limit, f64)]) -> Option<(Limit, f64)> {
    all.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1))
}

impl Protection {
    /// `asked` as it lets it be run: with no more fuel than is safe for the current, or in a stellarator for the `into_w` that heat its plasma, and without heating while that is held off.
    pub fn hold_back(&mut self, asked: ReactorSettings, into_w: f64) -> ReactorSettings {
        let d = asked.lifecycle(1.0).discharge;
        // What is asked for is the average of the volume, and the limit is a line's.
        let mean = d.electron_density_m3 / d.line_density_m3();
        let most_e20 = REACTOR_HOLDS_AT * mean * d.machine.density_limit_m3(into_w) * 1.0e-20;
        self.holds_fuel = asked.density_e20 > most_e20;
        ReactorSettings {
            density_e20: asked
                .density_e20
                .min(most_e20)
                .min(self.most_e20.unwrap_or(f64::INFINITY)),
            heating_mw: if self.holds_heat.is_some() {
                0.0
            } else {
                asked.heating_mw
            },
            ..asked
        }
    }

    /// Turn the plasma down while its pressure or the cooling plant's basin is `near` its limit: let its fuel run down from what is in `burn` until
    /// it is at [`REACTOR_TURNS_DOWN_TO`] of the pressure, or of the power `plant` can cool for ever. Fusion goes as the density squared.
    pub fn ease(&mut self, near: &[(Limit, f64)], burn: &Burn, plant: Option<Cooling>) {
        let from = if self.turns_down.is_some() {
            REACTOR_EASES_AT
        } else {
            REACTOR_HOLDS_AT
        };
        let slow = near
            .iter()
            .copied()
            .filter(|&(limit, share)| {
                matches!(limit, Limit::Pressure | Limit::Cooling) && share > from
            })
            .collect::<Vec<_>>();
        self.turns_down = nearest(&slow).map(|(limit, _)| limit);
        let share = slow.iter().map(|&(limit, share)| match (limit, plant) {
            (Limit::Cooling, Some(plant)) => {
                (REACTOR_TURNS_DOWN_TO * plant.steady_w() / burn.flow.fusion_w.max(1.0)).sqrt()
            }
            _ => REACTOR_TURNS_DOWN_TO / share,
        });
        let share = share.fold(f64::INFINITY, f64::min);
        self.most_e20 = share
            .is_finite()
            .then(|| (1.0e-20 * share * burn.discharge.electron_density_m3).max(0.05));
    }

    /// `span_s` on, as `near` each limit as that, and past `passed` if past one that ends the plasma: what is to be done.
    pub fn watch(
        &mut self,
        near: &[(Limit, f64)],
        passed: Option<Limit>,
        span_s: f64,
    ) -> Option<Order> {
        // What heating can do something about.
        let hot = near
            .iter()
            .copied()
            .filter(|(limit, _)| matches!(limit, Limit::Pressure | Limit::Melt));
        let hottest = nearest(&hot.collect::<Vec<_>>());
        self.holds_heat = hottest.and_then(|(limit, share)| {
            let from = if self.holds_heat.is_some() {
                REACTOR_EASES_AT
            } else {
                REACTOR_HOLDS_AT
            };
            (share > from).then_some(limit)
        });

        self.past_s = if passed.is_some() {
            self.past_s + span_s
        } else {
            0.0
        };
        if let Some(limit) = passed.filter(|_| self.past_s > REACTOR_ACTS_AFTER_S) {
            return Some(Order::Mitigate(limit));
        }
        let worst = nearest(near).filter(|&(_, share)| share > REACTOR_SHUTS_AT);
        self.near_s = if worst.is_some() {
            self.near_s + span_s
        } else {
            0.0
        };
        let (limit, _) = worst?;
        if self.shut_down.is_some() || self.near_s <= REACTOR_ACTS_AFTER_S {
            return None;
        }
        self.shut_down = Some(limit);
        Some(Order::ShutDown(limit))
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/protection_tests.rs"]
mod tests;
