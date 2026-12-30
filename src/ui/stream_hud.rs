//! The fluid experiments' panel: what the water is doing, and the keys.
//!
//! The fluid experiments have no `Scene`, clock or spec, so the space experiments' overlay does
//! not apply. [`StreamHudPlugin`] draws a small panel of its own in its place, from the [`Stream`]
//! that `render::stream` runs. `Esc` opens the one menu every experiment has
//! ([`crate::ui::menu`]), whose first page shows the same figures ([`stream_rows`]).

use bevy::prelude::{App, IntoSystemConfigs, Plugin, Res, Update};
use bevy_egui::{egui, EguiContexts, EguiPlugin};

use crate::bindings::{key_label, keymap_or_default, Action, KeyMap};
use crate::render::stream::Stream;
use crate::render::stream_gpu::StreamBackend;
use crate::ui::constants::MENU_SECTION_GAP_PX;
use crate::ui::menu::SettingsRow;

/// The panel's line on the keys, from the bindings in force (`config/controls.toml`).
pub fn key_hint(keymap: &KeyMap) -> String {
    let key = |action| key_label(keymap.key(action));
    format!(
        "Click to look; {}{}{}{} to fly, {} for speed. {} pauses; {} and {} change the speed, {} \
         resets it. Esc: menu.",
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

/// What the water is doing, a row a figure: for the panel and the menu's "This run".
pub fn stream_rows(stream: &Stream, backend: Option<&StreamBackend>) -> Vec<SettingsRow> {
    let read = stream.readout;
    let state = if stream.paused { " (paused)" } else { "" };
    let row = |label: &'static str, value: String| SettingsRow { label, value };
    vec![
        row("Experiment", stream.name.to_string()),
        row("Time", format!("{:.1} s{state}", read.time_s)),
        row(
            "Speed",
            format!("{}× real time", stream.time_scale * stream.speed),
        ),
        row("Inflow", format!("{:.2} m³/s", stream.inflow_m3_s)),
        row("Outflow", format!("{:.2} m³/s", read.outflow_m3_s)),
        row("Water", format!("{:.1} m³", read.volume_m3)),
        row("Fastest cell", format!("{:.2} m/s", read.max_speed_m_s)),
        row(
            "Highest Froude of a cell",
            format!("{:.2}", read.max_froude),
        ),
        row("Steps last frame", stream.steps_last_frame.to_string()),
        row(
            "Solver",
            backend.map_or_else(|| "CPU".to_string(), StreamBackend::label),
        ),
    ]
}

/// Draws the fluid experiments' panel.
pub struct StreamHudPlugin;

impl Plugin for StreamHudPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin);
        }
        app.add_systems(Update, stream_hud_system.run_if(crate::ui::hud::hud_shown));
    }
}

/// The panel, top left, while a fluid experiment runs.
pub fn stream_hud_system(
    mut contexts: EguiContexts,
    stream: Option<Res<Stream>>,
    keymap: Option<Res<KeyMap>>,
    backend: Option<Res<StreamBackend>>,
) {
    let Some(stream) = stream else {
        return;
    };
    let context = contexts.ctx_mut();

    egui::Window::new(stream.name)
        .anchor(egui::Align2::LEFT_TOP, [12.0, 12.0])
        .resizable(false)
        .collapsible(true)
        .show(context, |ui| {
            egui::Grid::new("stream_readout")
                .num_columns(2)
                .show(ui, |ui| {
                    // The name is the window's title.
                    for row in stream_rows(&stream, backend.as_deref()).into_iter().skip(1) {
                        ui.label(row.label);
                        ui.label(row.value);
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
}

#[cfg(test)]
#[path = "../../tst/ui/stream_hud_tests.rs"]
mod tests;
