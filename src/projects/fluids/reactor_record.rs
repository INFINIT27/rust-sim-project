//! What each of our reactors does over time, written down alike: the same moments, the same measures, and the same things happening to it. For comparing them; the app does not use it.
//!
//! A tokamak and a stellarator are lit and guarded in ways of their own, and those are theirs here too. What is alike is what is done to them ([`Happening`]), when, and what is noted ([`Sample`]): each number is the mean of the steps since the last.

use super::constants::REACTOR_RUN_STEP_S;
use super::protection::nearness;
use super::pulse;
use super::reactor::{Burn, ReactorSettings};
use super::reactor_design::plates_w_m2;
use super::reactor_run::Run as Tokamak;
use super::stellarator_parts::plates_w_m2 as stellarators_plates_w_m2;
use super::stellarator_run::{nearness as stellarators_nearness, Run as Stellarator, Stage};
use crate::physics_utils::plasma::disruption::Limit;

/// Something that happens to a running reactor, the same to each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Happening {
    /// Nothing.
    Nothing,
    /// From then on its plasma holds its heat so many times as well.
    HoldsHeat(f64),
    /// Its plasma holds its heat `share` times as well, and `after_s` later it is run otherwise for it.
    Answered {
        /// How many times as well.
        share: f64,
        /// When it is answered.
        after_s: f64,
        /// The current it then has, in megaamperes: a stellarator none.
        current_ma: f64,
        /// The density it is then kept at, in `10²⁰` electrons a cubic metre.
        density_e20: f64,
        /// The heating it then has.
        heating_mw: f64,
    },
    /// All its heating from outside is off for so many seconds.
    HeatingOff(f64),
    /// From then on it has only this share of its heating.
    HeatingShare(f64),
    /// No pellet is shot for so many seconds.
    NoPellets(f64),
    /// It is asked to stop.
    Stop,
}

/// One moment of a run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    /// Seconds since what happened did.
    pub time_s: f64,
    /// The power it fuses, in watts.
    pub fusion_w: f64,
    /// The heating from outside that reaches its plasma.
    pub heating_w: f64,
    /// What it gives the grid; under nought, what it takes.
    pub grid_w: f64,
    /// The ions' average temperature.
    pub kev: f64,
    /// Electrons in a cubic metre.
    pub density_m3: f64,
    /// Helium nuclei over electrons.
    pub helium: f64,
    /// The heat its plasma holds, in joules.
    pub held_j: f64,
    /// The heat on its plates where it is most, in watts a square metre.
    pub plates_w_m2: f64,
    /// The volts round its ring that its current has to be kept going by; none in a stellarator.
    pub loop_v: f64,
    /// The flux its solenoid has given, in webers.
    pub used_wb: f64,
    /// How near its nearest limit is: `1` there.
    pub nearest: f64,
}

impl Sample {
    /// Their names, in the order of [`each`](Self::each).
    pub const NAMES: [&'static str; 12] = [
        "time_s",
        "fusion_mw",
        "heating_mw",
        "grid_mw",
        "ions_kev",
        "density_e20",
        "helium_share",
        "held_mj",
        "plates_mw_m2",
        "loop_v",
        "used_wb",
        "nearest_limit",
    ];

    /// Each of them, in the units its name says.
    pub fn each(&self) -> [f64; 12] {
        [
            self.time_s,
            self.fusion_w * 1.0e-6,
            self.heating_w * 1.0e-6,
            self.grid_w * 1.0e-6,
            self.kev,
            self.density_m3 * 1.0e-20,
            self.helium,
            self.held_j * 1.0e-6,
            self.plates_w_m2 * 1.0e-6,
            self.loop_v,
            self.used_wb,
            self.nearest,
        ]
    }

    /// The mean of `all`, at the time of the last.
    fn mean(all: &[Self]) -> Self {
        let of = |get: fn(&Self) -> f64| all.iter().map(get).sum::<f64>() / all.len() as f64;
        Self {
            time_s: all.last().map_or(0.0, |s| s.time_s),
            fusion_w: of(|s| s.fusion_w),
            heating_w: of(|s| s.heating_w),
            grid_w: of(|s| s.grid_w),
            kev: of(|s| s.kev),
            density_m3: of(|s| s.density_m3),
            helium: of(|s| s.helium),
            held_j: of(|s| s.held_j),
            plates_w_m2: of(|s| s.plates_w_m2),
            loop_v: of(|s| s.loop_v),
            used_wb: of(|s| s.used_wb),
            nearest: of(|s| s.nearest),
        }
    }
}

/// A reactor of either kind, running.
#[derive(Clone, Debug)]
pub enum Running<'a> {
    /// A tokamak, or the hybrid.
    Tokamak(Box<Tokamak<'a>>),
    /// The stellarator.
    Stellarator(Box<Stellarator>),
}

impl Running<'_> {
    /// Its plasma.
    pub fn burn(&self) -> &Burn {
        match self {
            Self::Tokamak(run) => &run.burn,
            Self::Stellarator(run) => &run.burn,
        }
    }

    /// The settings asked of it.
    pub fn asked(&mut self) -> &mut ReactorSettings {
        match self {
            Self::Tokamak(run) => &mut run.asked,
            Self::Stellarator(run) => &mut run.asked,
        }
    }

    /// The limit its guard has shut it down for, if it has.
    pub fn shut_down(&self) -> Option<Limit> {
        match self {
            Self::Tokamak(run) => run.guard.shut_down,
            Self::Stellarator(run) => match run.stage {
                Stage::Stopping(limit) => limit,
                _ => None,
            },
        }
    }

    /// Have it brought down as it is made to be.
    fn stop(&mut self) {
        match self {
            Self::Tokamak(run) => {
                if let Some(pulse) = &mut run.pulse {
                    pulse.end(pulse::Ending::Asked);
                }
            }
            Self::Stellarator(run) => run.stop(),
        }
    }

    fn step(&mut self) {
        match self {
            Self::Tokamak(run) => run.step(REACTOR_RUN_STEP_S),
            Self::Stellarator(run) => {
                run.advance(REACTOR_RUN_STEP_S);
            }
        }
    }

    /// How it is now, `time_s` on.
    fn look(&self, time_s: f64) -> Sample {
        let burn = self.burn();
        let (settings, nearest) = match self {
            Self::Tokamak(run) => (
                &run.now,
                nearness(&run.now, run.held, &run.burn, &run.loads),
            ),
            Self::Stellarator(run) => (
                &run.settings,
                stellarators_nearness(&run.settings, &run.burn, &run.loads, run.into_w()),
            ),
        };
        let plant = settings.machine.plant();
        // Lost or let go it makes nothing, and still takes what it takes itself.
        if burn.disruption.is_some() {
            return Sample {
                time_s,
                grid_w: -plant.own_w.unwrap_or(0.0),
                ..Sample::default()
            };
        }
        let (flow, heating_w) = (&burn.flow, settings.heating_mw * 1.0e6);
        let electrons_m3 = burn.discharge.electron_density_m3;
        let (plates_w_m2, used_wb) = match self {
            Self::Tokamak(run) => (
                plates_w_m2(flow, &burn.discharge.machine),
                run.pulse.map_or(0.0, |p| p.used_wb),
            ),
            Self::Stellarator(_) => (stellarators_plates_w_m2(flow), 0.0),
        };
        Sample {
            time_s,
            fusion_w: flow.fusion_w,
            heating_w,
            grid_w: plant.yields(flow, heating_w).grid_w(),
            kev: burn.kev,
            density_m3: electrons_m3,
            helium: burn.contents().helium / burn.discharge.volume_m3 / electrons_m3,
            held_j: flow.thermal_j,
            plates_w_m2,
            loop_v: flow.driving.loop_v,
            used_wb,
            nearest: nearest.iter().map(|n| n.1).fold(0.0, f64::max),
        }
    }

    /// What it does for `for_s` from when `happens` does, noted every `every_s`.
    pub fn record(&mut self, happens: Happening, for_s: f64, every_s: f64) -> Vec<Sample> {
        let mut then = self.asked().clone();
        match happens {
            Happening::HoldsHeat(share) | Happening::Answered { share, .. } => {
                self.asked().confinement *= share
            }
            Happening::HeatingOff(_) => self.asked().heating_mw = 0.0,
            Happening::HeatingShare(share) => self.asked().heating_mw *= share,
            Happening::NoPellets(_) => self.asked().pellets_per_s = 0.0,
            Happening::Stop => self.stop(),
            Happening::Nothing => {}
        }
        let then_s = match happens {
            Happening::HeatingOff(s) | Happening::NoPellets(s) => s,
            Happening::Answered {
                share,
                after_s,
                current_ma,
                density_e20,
                heating_mw,
            } => {
                then.confinement *= share;
                then.current_ma = current_ma;
                then.density_e20 = density_e20;
                then.heating_mw = heating_mw;
                after_s
            }
            _ => f64::INFINITY,
        };
        let each = (every_s / REACTOR_RUN_STEP_S).round().max(1.0) as usize;
        let count = (for_s / (each as f64 * REACTOR_RUN_STEP_S)).round() as usize;
        let mut time_s = 0.0;
        let mut is_then = false;
        (0..count)
            .map(|_| {
                let since: Vec<Sample> = (0..each)
                    .map(|_| {
                        if !is_then && time_s >= then_s - 0.5 * REACTOR_RUN_STEP_S {
                            *self.asked() = then.clone();
                            is_then = true;
                        }
                        self.step();
                        time_s += REACTOR_RUN_STEP_S;
                        self.look(time_s)
                    })
                    .collect();
                Sample::mean(&since)
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/reactor_record_tests.rs"]
mod tests;
