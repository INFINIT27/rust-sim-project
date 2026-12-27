//! `experiment_14`'s panel: what the reactor's plasma is doing, from the [`ReactorView`] that
//! `render::reactor` runs, or why it is not running ([`ReactorProblem`]); and its controls, the ones the menu
//! has that act at once, to change as it runs.

use bevy::prelude::{App, DetectChangesMut, IntoSystemConfigs, Plugin, Res, ResMut, Update};
use bevy_egui::{egui, EguiContexts, EguiPlugin};

use crate::bindings::{keymap_or_default, KeyMap};
use crate::input::panel::PanelFocus;
use crate::physics_utils::plasma::constants::{BOLTZMANN_J_K, JOULES_PER_KEV};
use crate::physics_utils::plasma::particles::{Contents, Lifecycle};
use crate::physics_utils::plasma::power::Discharge;
use crate::projects::fluids::reactor::{
    cautions, choked, normalised_beta, Burn, HeldPlasma, MassHistory, ReactorSettings,
};
use crate::render::reactor::{ReactorProblem, ReactorView};
use crate::ui::constants::{
    MENU_SECTION_GAP_PX, REACTOR_CHART_PX, REACTOR_KEY_SRGB, REACTOR_PANEL_HIGH,
};
use crate::ui::menu::SettingsRow;
use crate::ui::reactor_cutaway::reactor_cutaway_system;
use crate::ui::settings::{draw_controls, reactor_groups, Applies};
use crate::ui::stream_hud::key_hint;

/// `kev` in millions of degrees.
pub fn million_degrees(kev: f64) -> f64 {
    kev * JOULES_PER_KEV / BOLTZMANN_J_K * 1.0e-6
}

/// A power in watts, in megawatts, or kilowatts under one.
pub fn power_text(watts: f64) -> String {
    if watts.abs() >= 1.0e6 {
        format!("{:.0} MW", watts * 1.0e-6)
    } else {
        format!("{:.0} kW", watts * 1.0e-3)
    }
}

/// A mass in kilograms, in the unit that suits it.
pub fn mass_text(kg: f64) -> String {
    let mg = kg * 1.0e6;
    if mg >= 1000.0 {
        format!("{:.2} g", mg * 1.0e-3)
    } else if mg >= 10.0 {
        format!("{mg:.0} mg")
    } else if mg >= 0.1 {
        format!("{mg:.1} mg")
    } else {
        format!("{:.1} µg", mg * 1.0e3)
    }
}

/// The gain, and what it means.
pub fn gain_text(discharge: &Discharge, burn: &Burn, heating_w: f64) -> String {
    let fusion = burn.flow.fusion_w;
    if heating_w + discharge.ohmic_w <= 0.0 {
        return "no heating: it burns alone, or goes out".into();
    }
    let gain = discharge.gain(fusion, heating_w);
    let meaning = if gain < 1.0 {
        "less than it takes"
    } else if burn.flow.charged_w < heating_w {
        "more than it takes"
    } else {
        "it mostly heats itself"
    };
    format!("{gain:.1}: {meaning}")
}

/// What the plasma is doing, a row a figure.
pub fn plasma_rows(
    settings: &ReactorSettings,
    discharge: &Discharge,
    burn: &Burn,
    held: &HeldPlasma,
) -> Vec<SettingsRow> {
    let row = |label: &'static str, value: String| SettingsRow { label, value };
    let flow = &burn.flow;
    let heating = settings.heating_mw * 1.0e6;
    let middle = discharge.temperature_at_kev(burn.kev, 0.0);
    let balance = flow.charged_w + heating + discharge.ohmic_w - flow.radiated_w - flow.leaked_w;
    let trend = if balance.abs() < 0.01 * (flow.radiated_w + flow.leaked_w) {
        "steady"
    } else if balance > 0.0 {
        "warming"
    } else {
        "cooling"
    };
    vec![
        row(
            "Machine",
            format!(
                "{}: {:.1} T, {:.1} MA, {:.0} m³",
                settings.machine.label(),
                settings.field_t,
                settings.current_ma,
                discharge.volume_m3
            ),
        ),
        row(
            "Temperature",
            format!(
                "{:.0} million °C in the middle ({middle:.1} keV), {trend}",
                million_degrees(middle)
            ),
        ),
        row(
            "Density",
            format!(
                "{:.2} × 10²⁰/m³ of {:.2} asked for, {:.0} % of Greenwald's limit",
                discharge.electron_density_m3 * 1.0e-20,
                settings.density_e20,
                100.0 * discharge.line_density_m3() / discharge.machine.greenwald_density_m3()
            ),
        ),
        row("Fusion power", power_text(flow.fusion_w)),
        row("Gain Q", gain_text(discharge, burn, heating)),
        row(
            "Heating",
            format!(
                "{} from outside, {} from its helium",
                power_text(heating),
                power_text(flow.charged_w)
            ),
        ),
        row(
            "Losses",
            format!(
                "{} leaking, {} radiated",
                power_text(flow.leaked_w),
                power_text(flow.radiated_w)
            ),
        ),
        row("Holds its heat", format!("{:.1} s", flow.confinement_s)),
        row(
            "Limits",
            format!(
                "normalised beta {:.1}, edge safety factor {:.1}",
                normalised_beta(settings, discharge, burn.kev),
                held.q95
            ),
        ),
    ]
}

/// What the plasma weighs, and what has become of the fuel: a row a figure.
pub fn mass_rows(burn: &Burn) -> Vec<SettingsRow> {
    let row = |label: &'static str, value: String| SettingsRow { label, value };
    let masses = burn.contents().masses_kg();
    let all = masses.iter().sum::<f64>().max(f64::MIN_POSITIVE);
    let part = |kg: f64| format!("{}, {:.1} %", mass_text(kg), 100.0 * kg / all);
    let tally = &burn.tally;
    let sum = |masses: [f64; 3]| mass_text(masses.iter().sum());
    let burned = Contents {
        deuterium: tally.fused,
        tritium: tally.fused,
        helium: 0.0,
    };
    let made = Contents {
        helium: tally.fused,
        ..Contents::default()
    };
    let unburned = Contents {
        helium: 0.0,
        ..tally.pumped
    };
    let puffed = Contents::mixed(tally.puffed, 0.0);
    let [.., pumped] = tally.pumped.masses_kg();
    vec![
        row("Deuterium", part(masses[0])),
        row("Tritium", part(masses[1])),
        row("Helium", part(masses[2])),
        row(
            "Fuel so far",
            format!(
                "{} shot, {} let in as gas, {} fused, {} pumped away",
                sum(tally.shot.masses_kg()),
                sum(puffed.masses_kg()),
                sum(burned.masses_kg()),
                sum(unburned.masses_kg())
            ),
        ),
        row(
            "Helium so far",
            format!(
                "{} made, {} pumped away",
                sum(made.masses_kg()),
                mass_text(pumped)
            ),
        ),
        row(
            "Turned to energy",
            format!("{} of mass", mass_text(tally.mass_to_energy_kg())),
        ),
    ]
}

/// What goes in and what is taken out: a row a figure. `depth_m` is how far the last pellet got into the plasma.
pub fn flow_rows(life: &Lifecycle, burn: &Burn, depth_m: Option<f64>) -> Vec<SettingsRow> {
    let row = |label: &'static str, value: String| SettingsRow { label, value };
    let exhaust = &life.exhaust;
    let gas = &burn.plasma.gas;
    let depth = depth_m.map_or(String::new(), |m| {
        format!(", boiled away {:.0} cm into the plasma", 100.0 * m)
    });
    let pressure = exhaust.pressure_pa(gas);
    let atoms = (gas.fuel() + gas.helium).max(1.0);
    vec![
        row(
            "Pellets",
            format!(
                "{} shot, {:.1} a second{depth}",
                burn.pellets,
                burn.pellets_per_s()
            ),
        ),
        row(
            "Divertor",
            format!(
                "gas at {pressure:.1} Pa, {:.1} % of it helium",
                100.0 * gas.helium / atoms
            ),
        ),
        row(
            "Pumps",
            format!(
                "{:.0} m³/s, taking {:.0} Pa m³/s",
                exhaust.speed_m3_s,
                exhaust.speed_m3_s * pressure
            ),
        ),
        row(
            "Tritium burned",
            format!(
                "{:.1} % of what was shot",
                100.0 * burn.tally.tritium_burned()
            ),
        ),
    ]
}

/// `history` as lines in a unit square, time to the right and mass up: deuterium, tritium, helium. And
/// the mass at the top, in kilograms.
pub fn chart_lines(history: &MassHistory) -> ([Vec<[f32; 2]>; 3], f64) {
    let points = history.points();
    let most = points
        .iter()
        .flat_map(|p| p.1)
        .fold(f64::MIN_POSITIVE, f64::max);
    let (first, last) = match (points.first(), points.last()) {
        (Some(first), Some(last)) => (first.0, last.0),
        _ => (0.0, 0.0),
    };
    let span = (last - first).max(f64::MIN_POSITIVE);
    let line = |k: usize| {
        points
            .iter()
            .map(|(time, kg)| [((time - first) / span) as f32, (kg[k] / most) as f32])
            .collect()
    };
    ([line(0), line(1), line(2)], most)
}

/// The mass in the plasma since it started.
fn mass_chart(ui: &mut egui::Ui, history: &MassHistory) {
    let (lines, most) = chart_lines(history);
    let [wide, high] = REACTOR_CHART_PX;
    let (response, painter) = ui.allocate_painter(egui::vec2(wide, high), egui::Sense::hover());
    let area = response.rect.shrink(3.0);
    painter.rect_filled(response.rect, 3.0, egui::Color32::from_black_alpha(90));
    for (line, [r, g, b]) in lines.iter().zip(REACTOR_KEY_SRGB) {
        let at = |p: &[f32; 2]| {
            egui::pos2(
                area.left() + p[0] * area.width(),
                area.bottom() - p[1] * area.height(),
            )
        };
        painter.add(egui::Shape::line(
            line.iter().map(at).collect(),
            egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(r, g, b)),
        ));
    }
    let faint = ui.visuals().weak_text_color();
    let font = egui::TextStyle::Small.resolve(ui.style());
    let top = format!("{} at the top", mass_text(most));
    painter.text(area.left_top(), egui::Align2::LEFT_TOP, top, font, faint);
}

/// The two clocks, and what the ions drawn stand for.
pub fn clock_rows(view: &ReactorView) -> Vec<SettingsRow> {
    let row = |label: &'static str, value: String| SettingsRow { label, value };
    let state = if view.paused { " (paused)" } else { "" };
    let slowed = if view.ion_pace > 0.0 {
        format!("{:.0} thousand times slowed", 1.0e-3 / view.ion_pace)
    } else {
        "stopped".into()
    };
    vec![
        row(
            "Plasma's clock",
            format!(
                "{:.1} s, at {:.1}× real time{state}",
                view.burn.time_s, view.settings.discharge_pace
            ),
        ),
        row(
            "Ions' clock",
            format!(
                "{:.1} µs, {slowed}, {} steps a frame",
                view.ions.time_s() * 1.0e6,
                view.steps_per_frame
            ),
        ),
        row(
            "Each drawn",
            format!(
                "stands for {:.0e} ions of the plasma, or {:.0e} just made",
                view.ions_each,
                view.reactions_each()
            ),
        ),
    ]
}

/// Draws the reactor's panel.
pub struct ReactorHudPlugin;

impl Plugin for ReactorHudPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin);
        }
        app.init_resource::<PanelFocus>().add_systems(
            Update,
            (
                reactor_focus_system,
                reactor_hud_system,
                reactor_cutaway_system,
            )
                .chain(),
        );
    }
}

/// Tell the camera and the keys what the panels have hold of ([`PanelFocus`]). Nothing, once the reactor is left.
pub fn reactor_focus_system(
    mut contexts: EguiContexts,
    view: Option<Res<ReactorView>>,
    mut focus: ResMut<PanelFocus>,
) {
    let now = match (view, contexts.try_ctx_mut()) {
        (Some(_), Some(context)) => PanelFocus {
            pointer: context.is_pointer_over_area() || context.is_using_pointer(),
            keyboard: context.wants_keyboard_input(),
        },
        _ => PanelFocus::default(),
    };
    focus.set_if_neq(now);
}

/// The panel, top left, while the reactor runs or has failed to start.
pub fn reactor_hud_system(
    mut contexts: EguiContexts,
    view: Option<Res<ReactorView>>,
    problem: Option<Res<ReactorProblem>>,
    keymap: Option<Res<KeyMap>>,
    mut settings: Option<ResMut<ReactorSettings>>,
) {
    if view.is_none() && problem.is_none() {
        return;
    }
    let context = contexts.ctx_mut();
    let high = REACTOR_PANEL_HIGH * context.screen_rect().height();
    egui::Window::new("A fusion reactor")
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
            egui::ScrollArea::vertical()
                .max_height(high)
                // The window alone would stop it at some four hundred.
                .min_scrolled_height(high)
                .show(ui, |ui| readings(ui, view, settings.as_mut(), &keymap));
        });
}

/// `rows` as a grid.
fn grid(ui: &mut egui::Ui, name: &str, rows: Vec<SettingsRow>) {
    egui::Grid::new(name).num_columns(2).show(ui, |ui| {
        for row in rows {
            ui.label(row.label);
            ui.label(row.value);
            ui.end_row();
        }
    });
}

/// All that is in the panel of a running reactor.
fn readings(
    ui: &mut egui::Ui,
    view: &ReactorView,
    controls: Option<&mut ResMut<ReactorSettings>>,
    keymap: &Option<Res<KeyMap>>,
) {
    let (settings, discharge) = (&view.settings, &view.burn.discharge);
    grid(
        ui,
        "reactor_plasma",
        plasma_rows(settings, discharge, &view.burn, &view.held),
    );
    let mut said = cautions(settings, &view.held, discharge, view.burn.kev);
    let life = settings.lifecycle(discharge.volume_m3);
    said.extend(choked(&life, &view.burn.plasma.gas));
    said.extend(view.refused.clone());
    if view.beyond {
        said.push("Hotter than fusion's rate is known for: held here.".into());
    }
    for caution in said {
        ui.colored_label(egui::Color32::from_rgb(255, 190, 90), caution);
    }
    if let Some(controls) = controls {
        // The menu has the same tables, and the machine and what waits for the next start.
        for group in reactor_groups()
            .iter()
            .filter(|group| group.fields.iter().all(|f| f.applies == Applies::Now))
        {
            egui::CollapsingHeader::new(group.title)
                .default_open(true)
                .show(ui, |ui| draw_controls(ui, controls, group));
        }
    }
    egui::CollapsingHeader::new("In and out")
        .default_open(true)
        .show(ui, |ui| {
            grid(
                ui,
                "reactor_flow",
                flow_rows(&life, &view.burn, view.pellet_depth_m),
            );
        });
    egui::CollapsingHeader::new("In the plasma").show(ui, |ui| {
        mass_chart(ui, &view.history);
        grid(ui, "reactor_mass", mass_rows(&view.burn));
    });
    egui::CollapsingHeader::new("Clocks and colours").show(ui, |ui| {
        grid(ui, "reactor_clocks", clock_rows(view));
        ui.add_space(MENU_SECTION_GAP_PX);
        for ([r, g, b], text) in REACTOR_KEY_SRGB.into_iter().zip([
            "Deuterium",
            "Tritium",
            "Helium: bright just made (a real one flies a hundred thousand times longer), faint spent",
            "Neutrons, which leave with four fifths of the energy",
        ]) {
            ui.colored_label(egui::Color32::from_rgb(r, g, b), text);
        }
        ui.label(
            "Pellets (white) and what streams to the pumps are drawn far slower than they go, and slower \
             still once it is gas. Fuel just off a pellet is white till it has warmed.",
        );
    });
    ui.add_space(MENU_SECTION_GAP_PX);
    let keymap = keymap_or_default(keymap);
    ui.label(egui::RichText::new(key_hint(&keymap)).weak());
    ui.label(
        egui::RichText::new(
            "Right-click to have the mouse back. Esc > Settings > Reactor saves these, and has the machine.",
        )
        .weak(),
    );
}

#[cfg(test)]
#[path = "../../tst/ui/reactor_hud_tests.rs"]
mod tests;
