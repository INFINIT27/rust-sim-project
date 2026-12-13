//! The stream's panel: what the water is doing, the keys, and, with `Esc`, the experiments.
//!
//! The fluid app has no `Scene`, clock or spec, so the space experiments' overlay and menu do not
//! apply. [`StreamHudPlugin`] draws a small panel of its own in their place, from the
//! [`Stream`] that `render::stream` runs. `Esc` opens a list of every experiment, as the space
//! experiments' menu does. Picking one asks for a relaunch, through the same [`MenuRequests`]
//! that `config` acts on.

use bevy::app::AppExit;
use bevy::prelude::{App, EventWriter, Plugin, Res, ResMut, Update};
use bevy_egui::{egui, EguiContexts, EguiPlugin};

use crate::bindings::{key_label, keymap_or_default, Action, KeyMap};
use crate::input::menu::MenuState;
use crate::render::stream::Stream;
use crate::render::stream_gpu::StreamBackend;
use crate::ui::constants::MENU_SECTION_GAP_PX;
use crate::ui::menu::{fluid_experiments, interstellar_experiments, MenuRequests};

/// The panel's line on the keys, from the bindings in force (`config/controls.toml`).
pub fn key_hint(keymap: &KeyMap) -> String {
    let key = |action| key_label(keymap.key(action));
    format!(
        "Click to look; {}{}{}{} to fly, {} for speed. {} pauses; {} and {} change the speed, {} \
         resets it. Esc: experiments.",
        key(Action::MoveForward),
        key(Action::MoveLeft),
        key(Action::MoveBack),
        key(Action::MoveRight),
        key(Action::CycleSpeed),
        key(Action::Pause),
        key(Action::TimeFaster),
        key(Action::TimeSlower),
        key(Action::TimeReset),
    )
}

/// Draws the stream's panel, and the experiments list while `Esc` has it open.
pub struct StreamHudPlugin;

impl Plugin for StreamHudPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin);
        }
        app.init_resource::<MenuState>()
            .init_resource::<MenuRequests>()
            .add_systems(Update, stream_hud_system);
    }
}

/// The panel, top left; and the experiments, centred, while the menu is open.
pub fn stream_hud_system(
    mut contexts: EguiContexts,
    stream: Option<Res<Stream>>,
    mut menu: ResMut<MenuState>,
    mut requests: ResMut<MenuRequests>,
    mut exit: EventWriter<AppExit>,
    keymap: Option<Res<KeyMap>>,
    backend: Option<Res<StreamBackend>>,
) {
    let Some(stream) = stream else {
        return;
    };
    let read = stream.readout;
    let context = contexts.ctx_mut();

    egui::Window::new(stream.name)
        .anchor(egui::Align2::LEFT_TOP, [12.0, 12.0])
        .resizable(false)
        .collapsible(true)
        .show(context, |ui| {
            egui::Grid::new("stream_readout")
                .num_columns(2)
                .show(ui, |ui| {
                    let state = if stream.paused { " (paused)" } else { "" };
                    let rows = [
                        ("Time", format!("{:.1} s{state}", read.time_s)),
                        (
                            "Speed",
                            format!("{}× real time", stream.time_scale * stream.speed),
                        ),
                        ("Inflow", format!("{:.2} m³/s", stream.inflow_m3_s)),
                        ("Outflow", format!("{:.2} m³/s", read.outflow_m3_s)),
                        ("Water", format!("{:.1} m³", read.volume_m3)),
                        ("Fastest", format!("{:.2} m/s", read.max_speed_m_s)),
                        ("Highest Froude", format!("{:.2}", read.max_froude)),
                        ("Steps last frame", stream.steps_last_frame.to_string()),
                        (
                            "Solver",
                            backend
                                .as_deref()
                                .map_or_else(|| "CPU".to_string(), StreamBackend::label),
                        ),
                    ];
                    for (label, value) in rows {
                        ui.label(label);
                        ui.label(value);
                        ui.end_row();
                    }
                });
            ui.add_space(MENU_SECTION_GAP_PX);
            ui.label(egui::RichText::new(key_hint(&keymap_or_default(&keymap))).weak());
            ui.label(
                egui::RichText::new(
                    "Blue is slow water (Froude < 1), white is fast (> 1): over sills and falls, \
                     round boulders, and in the jumps below them.",
                )
                .weak(),
            );
        });

    if !menu.is_open() {
        return;
    }
    egui::Window::new("Experiments")
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .resizable(false)
        .collapsible(false)
        .show(context, |ui| {
            egui::ScrollArea::vertical()
                .max_height(560.0)
                .show(ui, |ui| {
                    fluid_experiments(ui, &mut requests);
                    interstellar_experiments(ui, &mut requests);
                });
            ui.add_space(MENU_SECTION_GAP_PX);
            if let Some(status) = requests.status() {
                ui.label(status);
            }
            ui.horizontal(|ui| {
                if ui.button("Close").clicked() {
                    menu.close();
                }
                if ui.button("Exit").clicked() {
                    exit.send(AppExit::Success);
                }
            });
        });
}

#[cfg(test)]
#[path = "../../tst/ui/stream_hud_tests.rs"]
mod tests;
