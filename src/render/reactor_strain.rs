//! How hard what holds the reactor together is strained, followed as it runs: [`reactor_strain_system`].
//!
//! What pushes the toroidal coils sideways depends on the plasma and on how much of the solenoid's flux is used. When either has changed enough it is worked out anew, off the frame's own thread, with the picture of it ([`strained_squares`]).

use std::sync::Arc;

use bevy::prelude::*;
use bevy::tasks::{block_on, AsyncComputeTaskPool, Task};

use crate::projects::fluids::reactor::{HeldPlasma, ReactorMachine};
use crate::projects::fluids::reactor_frame::{sway, Sway};
use crate::projects::fluids::reactor_strain::strained_squares;
use crate::render::constants::REACTOR_FLUX_FOLLOWS;
use crate::render::reactor::ReactorView;

/// The loads at a moment.
pub struct Strained {
    /// What pushes on what, and how it is borne.
    pub sway: Sway,
    /// [`strained_squares`], if the machine's cut is known.
    pub squares: Vec<f32>,
}

/// What was last worked out, and what is being.
#[derive(Default)]
pub struct ReactorStrain {
    /// The last, once there is one.
    pub found: Option<Arc<Strained>>,
    /// What it was worked out for: the plasma, and the flux linked with it.
    of: Option<(Arc<HeldPlasma>, f64)>,
    working: Option<Task<Option<Strained>>>,
}

/// The webers the coils have through the plasma: half their swing at first, less what has been used. None, for one that is held without a pulse.
pub fn linked_wb(view: &ReactorView) -> f64 {
    match &view.pulse {
        Some(pulse) if pulse.used_wb.is_finite() => {
            0.5 * view.settings.machine.flux_wb().0 - pulse.used_wb
        }
        _ => 0.0,
    }
}

/// Follow the plasma and the flux.
pub fn reactor_strain_system(view: Option<ResMut<ReactorView>>) {
    let Some(mut view) = view else {
        return;
    };
    // SPARC is drawn in ITER's coils, which are not its own.
    if view.settings.machine == ReactorMachine::Sparc {
        return;
    }
    let linked = linked_wb(&view);
    let (held, cut, lost) = (
        view.held.clone(),
        view.cut.clone(),
        view.burn.disruption.is_some(),
    );
    let strain = &mut view.strain;
    if strain.working.as_ref().is_some_and(Task::is_finished) {
        if let Some(found) = strain.working.take().and_then(block_on) {
            strain.found = Some(Arc::new(found));
        }
    }
    let moved = strain.of.as_ref().is_none_or(|(plasma, flux)| {
        !Arc::ptr_eq(plasma, &held) || (flux - linked).abs() > REACTOR_FLUX_FOLLOWS
    });
    // Of one that is lost, what there was before it is left standing.
    if moved && strain.working.is_none() && !lost {
        strain.of = Some((held.clone(), linked));
        strain.working = Some(AsyncComputeTaskPool::get().spawn(async move {
            let sway = sway(&held.equilibrium, linked)?;
            let squares = cut.map_or_else(Vec::new, |cut| strained_squares(&cut, &sway));
            Some(Strained { sway, squares })
        }));
    }
}
