//! Our own reactor's designs held against each other: what one comes to, in the figures it was chosen for.
//!
//! The first, of `7 m`, is kept as it was on 2026-12-27 in [`REACTOR_FIRST`](crate::projects::fluids::constants::REACTOR_FIRST), so that a later design is held against what was reached then and not against
//! what the same machine would come to after the physics here has changed. A test says when the two part.

use crate::physics_utils::plasma::endurance::Wear;

use crate::projects::fluids::reactor::{Burn, ReactorSettings};
use crate::projects::fluids::reactor_design::{neon_over_iter, plates_w_m2};

/// What a reactor comes to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figures {
    /// What it fuses, in watts.
    pub fusion_w: f64,
    /// That over what heats it.
    pub gain: f64,
    /// The share of its current that needs no solenoid.
    pub driven: f64,
    /// What it would give the grid, in watts; under nought, what it would take.
    pub grid_w: f64,
    /// The heat on its divertor's plates, in watts a square metre.
    pub plates_w_m2: f64,
    /// The neon it takes to cool what goes there, over ITER's.
    pub neon: f64,
    /// Years until its wall is too brittle, in today's steel.
    pub wall_years: f64,
    /// Years until its plates are worn through, if the plasma there is kept cool.
    pub plates_years: f64,
}

impl Figures {
    /// Those of `burn` as it is now. `None` of a plasma that is lost.
    pub fn of(settings: &ReactorSettings, burn: &Burn) -> Option<Self> {
        let heating_w = settings.heating_mw * 1.0e6;
        let made = burn.yields(settings.machine, heating_w)?;
        let (flow, now) = (&burn.flow, &burn.discharge);
        let wear = Wear::of(flow, &now.machine, &made);
        Some(Self {
            fusion_w: flow.fusion_w,
            gain: flow.fusion_w / heating_w,
            driven: flow.driving.bootstrap + now.driven_a() / now.machine.current_a,
            grid_w: made.grid_w(),
            plates_w_m2: plates_w_m2(flow, &now.machine),
            neon: neon_over_iter(now, flow.crossing_w(heating_w)),
            wall_years: wear.wall_years[0],
            plates_years: wear.plates_years[0],
        })
    }

    /// Each of them, in the order they are declared in.
    pub fn each(&self) -> [f64; 8] {
        [
            self.fusion_w,
            self.gain,
            self.driven,
            self.grid_w,
            self.plates_w_m2,
            self.neon,
            self.wall_years,
            self.plates_years,
        ]
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/fluids/reactor_compare_tests.rs"]
mod tests;
