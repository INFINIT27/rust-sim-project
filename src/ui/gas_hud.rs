//! `experiment_13`'s panel: the live numbers of the gas past its shape, from the [`GasView`] that
//! `render::gas` runs, or why it is not running ([`GasProblem`]).

use bevy::prelude::{App, IntoSystemConfigs, Plugin, Res, Update};
use bevy_egui::{egui, EguiContexts, EguiPlugin};

use crate::bindings::{key_label, keymap_or_default, Action, KeyMap};
use crate::projects::fluids::gas::{mach_warning, GasSettings};
use crate::render::gas::{expected_strouhal, GasProblem, GasView, GridView};
use crate::ui::constants::{GAS_FRONT_GROWN_SHOWN, MENU_SECTION_GAP_PX};
use crate::ui::menu::SettingsRow;
use crate::ui::stream_hud::key_hint;

/// A force in newtons, in whichever of `N`, `mN` or `µN` reads best.
pub fn newtons(force: f64) -> String {
    let size = force.abs();
    if size >= 1.0 {
        format!("{force:.3} N")
    } else if size >= 1e-3 {
        format!("{:.3} mN", force * 1e3)
    } else {
        format!("{:.3} µN", force * 1e6)
    }
}

/// Which layer of the gas is shown, `height` a fraction of the box's: its height above the floor and
/// its row of nodes, counted from `1`.
pub fn layer_text(grid: &GridView, height: f64) -> String {
    let row = grid.row_at(height);
    format!(
        "{:.2} cm up, row {} of {}",
        (row + 0.5) * grid.cell_m * 1e2,
        row + 1.0,
        grid.size[2]
    )
}

/// What to say of a shape whose front the gas meets is `grown` times the front drawn
/// ([`GasRun::front_grown`](crate::projects::fluids::gas::GasRun::front_grown)): nothing below
/// [`GAS_FRONT_GROWN_SHOWN`].
pub fn thickened_text(grown: f64) -> Option<String> {
    (grown >= GAS_FRONT_GROWN_SHOWN).then(|| {
        format!(
            "thickened for the grid: the front the gas meets is {:.0}% larger than drawn, so the \
             drag likely reads high. More nodes across the shape lessen it.",
            (grown - 1.0) * 100.0
        )
    })
}

/// What the gas is doing, a row a figure: for the panel.
pub fn gas_rows(view: &GasView) -> Vec<SettingsRow> {
    let run = &view.run;
    let read = &view.readout;
    let row = |label: &'static str, value: String| SettingsRow { label, value };
    let state = if view.paused { " (paused)" } else { "" };
    let [nx, ny, nz] = view.grid.size;
    let mut rows = vec![
        row(
            "Shape",
            format!(
                "{}, {:.3} m",
                view.shape.label(),
                run.size_nodes * run.units.cell_m
            ),
        ),
        row(
            "Air",
            format!(
                "{:.1} °C, {:.0} Pa: ρ {:.4} kg/m³, ν {:.3e} m²/s",
                run.air.temperature_k - 273.15,
                run.air.pressure_pa,
                run.air.density_kg_m3,
                run.air.kinematic_viscosity_m2_s
            ),
        ),
        row(
            "Wind",
            format!(
                "{:.3} m/s: Re {:.0}, Mach {:.2e}",
                run.units.speed_m_s(run.lattice_speed),
                run.reynolds,
                run.mach
            ),
        ),
        row(
            "Time",
            format!("{:.3} s, {} steps{state}", read.time_s, read.steps),
        ),
        row(
            "Pace",
            format!(
                "{:.3}× real time, {} steps a frame, {:.0} MLUPS",
                read.pace, view.steps_per_frame, read.mlups
            ),
        ),
        row(
            "Drag",
            format!("{}, C_D {:.3}", newtons(read.drag_n), read.drag_coefficient),
        ),
        row(
            "Lift",
            format!(
                "{}, C_L {:.3} ± {:.3}",
                newtons(read.lift_n),
                read.lift_coefficient,
                read.lift_swing
            ),
        ),
    ];
    if let Some(jet) = run.setup.jets.first() {
        rows.insert(
            3,
            row(
                "Exhaust",
                format!(
                    "{:.2} winds, {:.3} m/s (its thrust is not in the drag)",
                    jet.speed / run.lattice_speed,
                    run.units.speed_m_s(jet.speed)
                ),
            ),
        );
    }
    if let Some(caution) = mach_warning(run.mach) {
        rows.insert(3, row("Caution", caution));
    }
    if let Some(text) = thickened_text(run.front_grown) {
        rows.insert(1, row("Thin parts", text));
    }
    let shedding = match (read.strouhal, expected_strouhal(view)) {
        (Some(st), Some(roshko)) => format!("St {st:.3} (Roshko: {roshko:.3})"),
        (Some(st), None) => format!("St {st:.3}"),
        (None, _) => "not yet".to_string(),
    };
    rows.push(row("Shedding", shedding));
    rows.push(row(
        "Grid",
        format!(
            "{nx} × {ny} × {nz} nodes of {:.2} mm, a step {:.3} ms",
            run.units.cell_m * 1e3,
            run.units.step_s * 1e3
        ),
    ));
    rows.push(row("Solver", format!("GPU: {}", view.gpu.describe())));
    rows
}

/// Draws the gas's panel.
pub struct GasHudPlugin;

impl Plugin for GasHudPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin);
        }
        app.add_systems(Update, gas_hud_system.run_if(crate::ui::hud::hud_shown));
    }
}

/// The panel, top left, while the gas runs or has failed to start.
pub fn gas_hud_system(
    mut contexts: EguiContexts,
    view: Option<Res<GasView>>,
    problem: Option<Res<GasProblem>>,
    settings: Option<Res<GasSettings>>,
    keymap: Option<Res<KeyMap>>,
) {
    if view.is_none() && problem.is_none() {
        return;
    }
    let context = contexts.ctx_mut();
    egui::Window::new("Gas past a shape")
        .anchor(egui::Align2::LEFT_TOP, [12.0, 12.0])
        .resizable(false)
        .collapsible(true)
        .show(context, |ui| {
            if let Some(problem) = &problem {
                ui.label(egui::RichText::new(&problem.0).color(egui::Color32::LIGHT_RED));
            }
            let Some(view) = &view else {
                return;
            };
            egui::Grid::new("gas_readout")
                .num_columns(2)
                .show(ui, |ui| {
                    for row in gas_rows(view) {
                        ui.label(row.label);
                        ui.label(row.value);
                        ui.end_row();
                    }
                    if let Some(settings) = &settings {
                        ui.label("Layer");
                        ui.label(layer_text(&view.grid, settings.slice_height));
                        ui.end_row();
                    }
                });
            if view.readout.blown_up {
                ui.label(
                    egui::RichText::new(
                        "The gas has blown up: the wind is too fast for the grid. Raise \
                         Smagorinsky's C, the nodes across the shape, or lower the lattice speed.",
                    )
                    .color(egui::Color32::LIGHT_RED),
                );
            }
            ui.add_space(MENU_SECTION_GAP_PX);
            let keymap = keymap_or_default(&keymap);
            ui.label(egui::RichText::new(key_hint(&keymap)).weak());
            ui.label(
                egui::RichText::new(format!(
                    "{} and {} raise and lower the layer shown; hold to sweep.",
                    key_label(keymap.key(Action::LayerUp)),
                    key_label(keymap.key(Action::LayerDown)),
                ))
                .weak(),
            );
            ui.label(
                egui::RichText::new(
                    "Faster and slower take more or fewer steps a frame. Esc > Settings > Gas: the \
                     shape, the air, and the views (smoke, flow lines, the slice and what it shows).",
                )
                .weak(),
            );
        });
}

#[cfg(test)]
#[path = "../../tst/ui/gas_hud_tests.rs"]
mod tests;
