//! Whether a panel on the screen has the mouse or the keyboard, for the systems that would otherwise take
//! them: the camera, which looks round after a click, and an experiment's keys.
//!
//! `ui/` writes it, as only that may ask egui; what reads it takes an `Option<Res<PanelFocus>>`, so it runs
//! without a panel.

use bevy::prelude::Resource;

/// What the panels have hold of, as of the last frame.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelFocus {
    /// The mouse is over one, or dragging something in it: a click is the panel's.
    pub pointer: bool,
    /// Something in one is being typed into.
    pub keyboard: bool,
}
