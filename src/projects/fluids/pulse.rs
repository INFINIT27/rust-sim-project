//! A pulse of `experiment_14`'s reactor, from beginning to end: its current brought up, its fuel burned, its current
//! brought down again. No Bevy, as the rest of the project; `render::reactor` runs it.
//!
//! A tokamak cannot run for ever. Its current is pushed by the flux of the coil in the middle of the ring
//! ([`crate::physics_utils::plasma::current`]), and that runs out. [`Pulse`] keeps count of it, and has the machine run as it is
//! run in a pulse: [`Pulse::run`] is the settings with the current, the density and the heating of the moment.
//!
//! - **Up.** The current rises at a steady rate, the fuel with it, with a little heating.
//! - **Into H-mode.** That takes least power at a certain density ([`Discharge::easiest_m3`]). Where the heating installed is not enough at
//!   the density asked for, no more fuel than that is let in until it is there, and then the rest. So SPARC is to do it, at some `1.9e20` a cubic metre: J. W. Hughes et al. (2020), J. Plasma Phys. 86, 865860504, §2.3.
//!   ITER has enough.
//! - **Burn.** At full current the heating is all that is installed until the plasma is in
//!   H-mode, has its fuel, and would stay in it on what is asked for, and then that.
//! - **Down.** When the flux is used up, or when asked to, or when the machine is in danger ([`Ending`]), current and fuel go down together. The heating stays on until half the
//!   current is gone, and so do the pellets and the gas.
//! - **Over.** What is left is let go ([`Burn::let_go`]).
//!
//! With beams and waves driving some of the current ([`Scenario`]) the flux lasts longer: minutes where it was seconds, an hour where it
//! was minutes.
//!
//! It begins where the current is enough for the plasma's shape, with its X-point, as that is all that is drawn: a little over a
//! quarter of it. The flux it took to get there is counted as used. The plasma is drawn full size from then on, where a real one
//! grows.

use super::constants::{
    REACTOR_LIT_DENSITY, REACTOR_LIT_MARGIN, REACTOR_PULSE_ENDS, REACTOR_PULSE_HEATS,
    REACTOR_PULSE_STARTS, REACTOR_PULSE_WATCHED_S, REACTOR_RAMP_HEATING,
};
#[cfg(doc)]
use super::reactor::Scenario;
use super::reactor::{Burn, EdgeChoice, ReactorSettings};
use crate::physics_utils::plasma::constants::H_MODE_KEPT;
use crate::physics_utils::plasma::disruption::Limit;
#[cfg(doc)]
use crate::physics_utils::plasma::power::Discharge;
use crate::physics_utils::plasma::power::Mode;

/// Where a pulse is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Its current is on the way up.
    Rising,
    /// It has it all.
    Burning,
    /// Its current is on the way down.
    Falling,
    /// It has been let go, or lost.
    Over,
}

impl Stage {
    /// Its name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Rising => "current rising",
            Self::Burning => "burning",
            Self::Falling => "current falling",
            Self::Over => "over",
        }
    }
}

/// Why a pulse was brought to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The coils' flux was used up: as long as it can be.
    FluxUsed,
    /// It was asked to.
    Asked,
    /// It was too near this limit ([`protection`](super::protection)).
    Protected(Limit),
}

/// A pulse under way, or over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulse {
    /// Where it is.
    pub stage: Stage,
    /// The current, in megaamperes.
    pub current_ma: f64,
    /// The flux used, in webers.
    pub used_wb: f64,
    /// How long it has had its full current.
    pub burned_s: f64,
    /// Whether it has got into H-mode: the fuel is then as asked.
    pub entered: bool,
    /// Whether it would stay in it on the heating asked for: the heating is then as asked.
    pub lit: bool,
    /// Why its current was brought down, once it is.
    pub ending: Option<Ending>,
    /// The current when it began to fall.
    from_ma: f64,
}

impl Pulse {
    /// One beginning now, as `settings` ask.
    pub fn new(settings: &ReactorSettings) -> Self {
        let current_ma = REACTOR_PULSE_STARTS * settings.current_ma;
        let (_, breakdown_wb) = settings.machine.flux_wb();
        Self {
            stage: Stage::Rising,
            current_ma,
            used_wb: breakdown_wb + settings.tokamak().rise_wb(current_ma * 1.0e6),
            burned_s: 0.0,
            entered: false,
            lit: false,
            ending: None,
            from_ma: current_ma,
        }
    }

    /// One made of a plasma that has been held at full current for as long as wanted, `burned_s` so far, so that it can be brought to an
    /// end. Its flux was not counted, and never runs out.
    pub fn of_held(settings: &ReactorSettings, burned_s: f64) -> Self {
        Self {
            stage: Stage::Burning,
            current_ma: settings.current_ma,
            used_wb: f64::NEG_INFINITY,
            burned_s,
            entered: true,
            lit: true,
            ending: None,
            from_ma: settings.current_ma,
        }
    }

    /// The flux left, in webers.
    pub fn left_wb(&self, settings: &ReactorSettings) -> f64 {
        settings.machine.flux_wb().0 - self.used_wb
    }

    /// How long the flux would last if the current stayed as it is, `burn` being its plasma.
    pub fn lasts_s(&self, settings: &ReactorSettings, burn: &Burn) -> f64 {
        self.left_wb(settings).max(0.0) / burn.flow.driving.loop_v.max(1.0e-9)
    }

    /// Whether its current, on the way down, is still enough for the heating to be on.
    fn is_heated_down(&self) -> bool {
        self.current_ma > REACTOR_PULSE_HEATS * self.from_ma
    }

    /// The heating of the moment, of the `settings`' own.
    fn heating_mw(&self, settings: &ReactorSettings) -> f64 {
        let asked = settings.heating_mw;
        match self.stage {
            Stage::Rising => REACTOR_RAMP_HEATING * asked,
            // With the heating off none is wanted at all.
            Stage::Burning if !self.lit && asked > 0.0 => {
                asked.max(settings.machine.installed_mw(settings.scenario))
            }
            Stage::Burning => asked,
            Stage::Falling if self.is_heated_down() => asked,
            Stage::Falling | Stage::Over => 0.0,
        }
    }

    /// The density of the moment, of the `settings`' own.
    fn density_e20(&self, settings: &ReactorSettings) -> f64 {
        let share = settings.density_e20 * self.current_ma / settings.current_ma;
        // In a mode it is kept in there is nothing to wait for.
        if self.entered || settings.edge != EdgeChoice::Auto {
            return share;
        }
        // What is asked for is the average of the volume, and not of a line.
        let full = settings.lifecycle(1.0).discharge;
        if settings.machine.installed_mw(settings.scenario) * 1.0e6 > full.threshold_w() {
            return share;
        }
        let mean = full.electron_density_m3 / full.line_density_m3();
        share.min(mean * full.easiest_m3() * 1.0e-20)
    }

    /// `settings` as they are run at this moment.
    pub fn run(&self, settings: &ReactorSettings) -> ReactorSettings {
        // A pellet is as large as ever while the density the current allows shrinks: near the end one takes a large plasma a third of the
        // way to its limit, and the gas alone holds it there. With no heating there is nothing left for the gas to cool.
        let fuels = match self.stage {
            Stage::Falling => self.is_heated_down(),
            Stage::Over => false,
            Stage::Rising | Stage::Burning => true,
        };
        ReactorSettings {
            pellets_per_s: if fuels { settings.pellets_per_s } else { 0.0 },
            gas_pa_m3_s: if fuels { settings.gas_pa_m3_s } else { 0.0 },
            current_ma: self.current_ma,
            density_e20: self.density_e20(settings),
            heating_mw: self.heating_mw(settings),
            ..settings.clone()
        }
    }

    /// Begin to bring the current down, if it is not already.
    pub fn end(&mut self, why: Ending) {
        if matches!(self.stage, Stage::Rising | Stage::Burning) {
            self.stage = Stage::Falling;
            self.from_ma = self.current_ma;
            self.ending = Some(why);
        }
    }

    /// `span_s` on, as `settings` ask, `burn` being its plasma. A plasma that disrupts ends it, and when it is over the plasma is
    /// let go.
    pub fn advance(&mut self, settings: &ReactorSettings, burn: &mut Burn, span_s: f64) {
        if burn.disruption.is_some() {
            self.stage = Stage::Over;
        }
        if self.stage == Stage::Over {
            return;
        }
        let (up_ma_s, down_ma_s) = settings.machine.ramps_ma_s();
        let was = self.current_ma;
        self.current_ma = match self.stage {
            Stage::Falling => was - down_ma_s * span_s,
            // A change asked for in the burn takes its time too.
            _ => settings
                .current_ma
                .clamp(was - down_ma_s * span_s, was + up_ma_s * span_s),
        };
        self.current_ma = self.current_ma.max(0.01);
        self.used_wb += burn.flow.driving.loop_v * span_s
            + settings.tokamak().inductance_h() * (self.current_ma - was) * 1.0e6;
        match self.stage {
            Stage::Rising if self.current_ma >= settings.current_ma => self.stage = Stage::Burning,
            Stage::Burning => {
                self.burned_s += span_s;
                let crossing_w = burn.flow.crossing_w(settings.heating_mw * 1.0e6);
                let keeps_w = H_MODE_KEPT * burn.discharge.threshold_w();
                let is_high = burn.plasma.mode == Mode::High;
                let density_e20 = burn.discharge.electron_density_m3 * 1.0e-20;
                self.lit |= is_high
                    && density_e20 > REACTOR_LIT_DENSITY * settings.density_e20
                    && crossing_w > REACTOR_LIT_MARGIN * keeps_w;
                self.entered = is_high || self.lit;
            }
            Stage::Falling if self.current_ma <= REACTOR_PULSE_ENDS * self.from_ma => {
                self.stage = Stage::Over;
                burn.let_go();
            }
            _ => {}
        }
        if self.left_wb(settings) <= 0.0 {
            self.end(Ending::FluxUsed);
        }
    }

    /// How many times quicker than the burn its clock is run in this stage, so that a ramp takes
    /// [`REACTOR_PULSE_WATCHED_S`] to watch. Never slower.
    pub fn quickened(&self, settings: &ReactorSettings) -> f64 {
        let (up_ma_s, down_ma_s) = settings.machine.ramps_ma_s();
        let takes_s = match self.stage {
            Stage::Rising => (1.0 - REACTOR_PULSE_STARTS) * settings.current_ma / up_ma_s,
            Stage::Falling => (1.0 - REACTOR_PULSE_ENDS) * self.from_ma / down_ma_s,
            Stage::Burning | Stage::Over => return 1.0,
        };
        (takes_s / REACTOR_PULSE_WATCHED_S).max(1.0)
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/pulse_tests.rs"]
mod tests;
