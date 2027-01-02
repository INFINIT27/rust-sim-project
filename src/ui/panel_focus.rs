//! Tells the camera and the keys when a click or a key is a panel's ([`PanelFocus`]), in the experiments whose own panel has something to click: the reactor's, and the black hole with more dimensions.
//!
//! Without it a click on a panel also takes the mouse for looking round, as a click anywhere does. So **every panel with something to click adds [`PanelFocusPlugin`] itself**, whichever app it is in, and its experiment is named in [`panel_focus_system`].

use bevy::app::{App, Plugin, Update};
use bevy::ecs::system::{Res, ResMut};
use bevy::prelude::DetectChangesMut;
use bevy_egui::{EguiContexts, EguiPlugin};

use crate::core::scene::Scene;
use crate::input::panel::PanelFocus;
use crate::render::reactor::ReactorView;
use crate::render::stellarator::StellaratorView;

/// Tell the camera and the keys what the panels have hold of ([`PanelFocus`]); nothing, in an experiment whose panel only shows.
pub fn panel_focus_system(
    mut contexts: EguiContexts,
    view: Option<Res<ReactorView>>,
    bent: Option<Res<StellaratorView>>,
    scene: Option<Res<Scene>>,
    mut focus: ResMut<PanelFocus>,
) {
    let hole = scene.is_some_and(|scene| scene.higher_hole.is_some());
    let runs = view.is_some() || bent.is_some() || hole;
    let now = match (runs, contexts.try_ctx_mut()) {
        (true, Some(context)) => PanelFocus {
            pointer: context.is_pointer_over_area() || context.is_using_pointer(),
            keyboard: context.wants_keyboard_input(),
        },
        _ => PanelFocus::default(),
    };
    focus.set_if_neq(now);
}

/// Keeps [`PanelFocus`]. Added by the panels that need it, once.
pub struct PanelFocusPlugin;

impl PanelFocusPlugin {
    /// Add it to `app`, unless it is there.
    pub fn ensure(app: &mut App) {
        if !app.is_plugin_added::<Self>() {
            app.add_plugins(Self);
        }
    }
}

impl Plugin for PanelFocusPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin);
        }
        app.init_resource::<PanelFocus>()
            .add_systems(Update, panel_focus_system);
    }
}

#[cfg(test)]
#[path = "../../tst/ui/panel_focus_tests.rs"]
mod tests;
