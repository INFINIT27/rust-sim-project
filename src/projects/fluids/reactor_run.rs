//! A tokamak of `experiment_14` run from cold with no window: its pulse, its guard and its plasma, step by step as `render::reactor` runs them. The stellarator's is [`stellarator_run`](super::stellarator_run).
//!
//! What is not here: its field is not worked out again as the plasma changes, as the view does. Its safety factor goes by the plasma of the moment all the same ([`HeldPlasma::q95_in`]).

use super::constants::REACTOR_RUN_STEP_S;
use super::protection::{nearness, Order, Protection};
use super::pulse::{Ending, Pulse};
use super::reactor::{limit_passed, Burn, HeldPlasma, ReactorSettings};
use super::reactor_parts::{loads, machine_failed, Loads};
use crate::physics_utils::plasma::disruption::Limit;
use crate::physics_utils::plasma::equilibrium::Equilibrium;

/// A guarded tokamak, run as the view runs it, but for its field, which stays as it is.
#[derive(Clone, Debug)]
pub struct Run<'a> {
    /// The settings asked for.
    pub asked: ReactorSettings,
    /// Those it runs by at this moment.
    pub now: ReactorSettings,
    /// Its plasma's volume, in cubic metres.
    pub volume_m3: f64,
    /// Where its pulse is, if it is run as one.
    pub pulse: Option<Pulse>,
    /// Its plasma.
    pub burn: Burn,
    /// Its field at full current.
    pub held: &'a HeldPlasma,
    /// What guards it.
    pub guard: Protection,
    /// What the plasma does to the machine now.
    pub loads: Loads,
    /// The nearest it came to each limit.
    pub most: Vec<(Limit, f64)>,
}

impl<'a> Run<'a> {
    /// One about to begin, in the field `held` ([`hold`](super::reactor::hold)).
    ///
    /// # Panics
    ///
    /// If its plasma has no volume, or is hotter at `2 keV` than its reactivity is known for: neither is so of a machine there is.
    pub fn new(asked: ReactorSettings, held: &'a HeldPlasma) -> Self {
        let volume_m3 = Equilibrium::new(asked.tokamak(), 0.0).unwrap().volume_m3();
        let pulse = asked.pulse.then(|| Pulse::new(&asked));
        let now = pulse.map_or_else(|| asked.clone(), |p| p.run(&asked));
        let life = now.lifecycle(volume_m3);
        let burn = Burn::new(&life, 1.0, 2.0).unwrap();
        let loads = loads(&now, held, &life, &burn);
        Self {
            asked,
            now,
            volume_m3,
            pulse,
            burn,
            held,
            guard: Protection::default(),
            loads,
            most: Vec::new(),
        }
    }

    /// `span_s` on, no longer than [`REACTOR_LOOKED_AT_S`](super::constants::REACTOR_LOOKED_AT_S) for its limits to be seen to.
    pub fn step(&mut self, span_s: f64) {
        let run = self
            .pulse
            .map_or_else(|| self.asked.clone(), |p| p.run(&self.asked));
        self.now = self.guard.hold_back(run, 0.0);
        let life = self.now.lifecycle(self.volume_m3);
        self.burn
            .advance(&life, self.now.heating_mw * 1.0e6, span_s);
        let plant = self.now.cooling_plant();
        self.burn.soak(plant, span_s);
        self.loads = loads(&self.now, self.held, &life, &self.burn);
        if self.burn.disruption.is_none() {
            let near = nearness(&self.now, self.held, &self.burn, &self.loads);
            if self.most.len() != near.len() {
                self.most.clone_from(&near);
            }
            for (most, now) in self.most.iter_mut().zip(&near) {
                most.1 = most.1.max(now.1);
            }
            let limit = limit_passed(&self.now, self.held, &self.burn.discharge, self.burn.heat)
                .or_else(|| machine_failed(&self.now, &self.loads));
            self.guard.ease(&near, &self.burn, plant);
            match self.guard.watch(&near, limit, span_s) {
                Some(Order::ShutDown(limit)) => self
                    .pulse
                    .get_or_insert_with(|| Pulse::of_held(&self.asked, self.burn.time_s))
                    .end(Ending::Protected(limit)),
                Some(Order::Mitigate(limit)) => {
                    self.burn.mitigate(limit, self.asked.machine.mitigated_s());
                }
                None => {}
            }
            self.burn.watch(limit, span_s);
        }
        if let Some(pulse) = &mut self.pulse {
            pulse.advance(&self.asked, &mut self.burn, span_s);
        }
    }

    /// `span_s` more, or until its plasma is gone.
    pub fn go(&mut self, span_s: f64) {
        let until = self.burn.time_s + span_s;
        while self.burn.time_s < until && self.burn.disruption.is_none() {
            self.step(REACTOR_RUN_STEP_S);
        }
    }
}
