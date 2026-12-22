//! What the in-place app shows: the experiment picker, or a fluid experiment, switched without a
//! restart.
//!
//! The program has two apps (see `main.rs`). The interstellar one is built once for one
//! experiment, and switching from it starts the program again (`config::relaunch`). The in-place
//! app holds the picker and the fluid experiments, and switches between them by a Bevy state,
//! [`Showing`]: setting [`NextState<Showing>`] tears down what the last one built and builds the
//! next, in the same window and on the same GPU. Experiments move into it one project at a time;
//! the fluids came first.
//!
//! # Building and tearing down
//!
//! Everything a run spawns carries [`StateScoped`] with the state it was spawned for. On every
//! transition, [`leave_system`] despawns what the state left had spawned, and the systems that
//! build (in [`Switching::Enter`]) then build what the state entered needs: [`enter_picker_system`]
//! the picker's camera, `render::stream` a fluid experiment. A resource a run inserts is removed
//! by the module that inserted it, in [`Switching::Leave`].
//!
//! Bevy's own `StateScoped` clean-up and its `OnEnter`/`OnExit` schedules skip a transition to
//! the state already showing. These systems read the transition event instead, which Bevy sends
//! for that too, so setting the state the app is already in starts that experiment again: that
//! is Restart, in place.

use bevy::core_pipeline::core_3d::Camera3dBundle;
use bevy::prelude::{
    App, AppExtStates, Commands, Entity, EventReader, IntoSystemConfigs, IntoSystemSetConfigs,
    Plugin, Query, StateScoped, SystemSet, Update,
};
use bevy::state::state::{StateTransitionEvent, States};

use crate::projects::catalog::CatalogEntry;
use crate::projects::fluids::catalog::FluidExperimentId;
use crate::projects::launch::Launch;

/// What the in-place app shows.
#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Showing {
    /// The experiment picker: no experiment runs.
    #[default]
    Picker,
    /// A fluid experiment.
    Fluid(FluidExperimentId),
}

impl Showing {
    /// The experiment running, if one is.
    pub fn entry(&self) -> Option<CatalogEntry> {
        match *self {
            Self::Picker => None,
            Self::Fluid(id) => Some(CatalogEntry::Fluids(id)),
        }
    }

    /// What shows `launch` in place, if the in-place app can run it; `None` for a run that needs
    /// the program started again.
    ///
    /// # Examples
    ///
    /// ```
    /// use physics_sandbox::{FluidExperimentId, Launch, Selection, Showing};
    ///
    /// let creek = Launch::Fluids(FluidExperimentId::Creek);
    /// assert_eq!(Showing::of(creek), Some(Showing::Fluid(FluidExperimentId::Creek)));
    /// assert_eq!(Showing::of(Launch::Interstellar(Selection::default())), None);
    /// ```
    pub fn of(launch: Launch) -> Option<Self> {
        match launch {
            Launch::Fluids(id) => Some(Self::Fluid(id)),
            Launch::Interstellar(_) => None,
        }
    }
}

/// The two steps of a switch, in order: tear down what the state left built, then build what the
/// state entered needs.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Switching {
    /// Despawn and remove what the last state built.
    Leave,
    /// Build what the new state needs.
    Enter,
}

/// The transition this frame, if there was one: the last of its events (Bevy sends at most one a
/// frame for a state).
pub fn transition(
    events: &mut EventReader<StateTransitionEvent<Showing>>,
) -> Option<StateTransitionEvent<Showing>> {
    events.read().last().cloned()
}

/// Despawn every entity spawned for the state just left, including on a transition to the same
/// state (a restart in place).
pub fn leave_system(
    mut commands: Commands,
    mut events: EventReader<StateTransitionEvent<Showing>>,
    scoped: Query<(Entity, &StateScoped<Showing>)>,
) {
    let Some(StateTransitionEvent {
        exited: Some(exited),
        ..
    }) = transition(&mut events)
    else {
        return;
    };
    for (entity, scope) in &scoped {
        if scope.0 == exited {
            commands.entity(entity).despawn();
        }
    }
}

/// The picker's camera, when the picker shows: egui draws over a camera's view, and with no
/// experiment there is no other camera.
pub fn enter_picker_system(
    mut commands: Commands,
    mut events: EventReader<StateTransitionEvent<Showing>>,
) {
    if let Some(StateTransitionEvent {
        entered: Some(Showing::Picker),
        ..
    }) = transition(&mut events)
    {
        commands.spawn((Camera3dBundle::default(), StateScoped(Showing::Picker)));
    }
}

/// The [`Showing`] state, starting at `start`, and the systems that switch it. Needs Bevy's
/// `StatesPlugin` (in `DefaultPlugins`).
pub struct ShowingPlugin {
    /// What the app opens on.
    pub start: Showing,
}

impl Plugin for ShowingPlugin {
    fn build(&self, app: &mut App) {
        app.insert_state(self.start)
            .configure_sets(Update, (Switching::Leave, Switching::Enter).chain())
            .add_systems(Update, leave_system.in_set(Switching::Leave))
            .add_systems(Update, enter_picker_system.in_set(Switching::Enter));
    }
}

#[cfg(test)]
#[path = "../../tst/render/showing_tests.rs"]
mod tests;
