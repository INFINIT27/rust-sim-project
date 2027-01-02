//! UI layer: the on-screen debug overlay.
//!
//! - [`overlay`] — the `Debug` panel: FPS, body count, camera pose.
//! - [`crosshair`] — a small centre-screen crosshair marking the point the
//!   camera is looking at.
//! - [`compass`] — the three world axes, drawn top-right as an orientation gizmo.
//! - [`higher_hole_hud`] — the panel of the black hole with more dimensions, bottom-right.
//! - [`wormhole_map`] — the geometry view of the wormhole, bottom-right.
//! - [`menu`] — the `Esc` panel, the same for every experiment: Restart, the experiments of
//!   every project, and every setting. With [`settings`] (the settings as data, and the renderer
//!   that draws them) and [`picker`] (the experiment picker the program opens on), the only
//!   modules here with interactive widgets; see the menu's docs for why that does not break
//!   Requirement 11.4.
//! - [`panel_focus`] — keeps a click on a panel from the camera.
//! - [`stream_hud`] — the fluid experiments' panel.
//!
//! This directory is deliberately the only place in the crate that imports
//! `bevy_egui`, so swapping the UI toolkit is a one-directory change. Both
//! modules are read-only with respect to simulation state, and neither may
//! consume input the camera needs (Requirement 11.4).

pub mod arrival;
pub mod compass;
pub mod constants;
pub mod crosshair;
pub mod demo;
pub mod gas_hud;
pub mod higher_hole_hud;
pub mod hud;
pub mod menu;
pub mod overlay;
pub mod panel_focus;
pub mod picker;
pub mod placement;
pub mod reactor_banner;
pub mod reactor_charts;
pub mod reactor_cutaway;
pub mod reactor_hud;
pub mod settings;
pub mod stellarator_hud;
pub mod stream_hud;
pub mod wormhole_map;
