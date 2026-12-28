//! `experiment_14`'s panel: what the reactor's plasma is doing, from the [`ReactorView`] that
//! `render::reactor` runs, or why it is not running ([`ReactorProblem`]); and its controls, the ones the menu
//! has that act at once, to change as it runs.

use bevy::prelude::{App, DetectChangesMut, IntoSystemConfigs, Plugin, Res, ResMut, Update};
use bevy_egui::{egui, EguiContexts, EguiPlugin};

use crate::bindings::{keymap_or_default, KeyMap};
use crate::input::panel::PanelFocus;
use crate::physics_utils::plasma::constants::{BOLTZMANN_J_K, JOULES_PER_KEV};
use crate::physics_utils::plasma::disruption::{Disruption, Limit};
use crate::physics_utils::plasma::endurance::Wear;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::particles::{Contents, Lifecycle};
use crate::physics_utils::plasma::power::{Discharge, Mode};
use crate::projects::fluids::constants::{
    REACTOR_DISRUPTION_SLOWED, REACTOR_FIRST, REACTOR_ITER_NEON, REACTOR_OWN,
};
use crate::projects::fluids::protection::{nearest, nearness, Protection};
use crate::projects::fluids::pulse::{Ending, Pulse, Stage};
use crate::projects::fluids::reactor::{
    choked, normalised_beta, starved, Burn, BurstChoice, Cooling, HeldPlasma, History, Moment,
    ReactorMachine, ReactorSettings,
};
use crate::projects::fluids::reactor_compare::Figures;
use crate::projects::fluids::reactor_parts::{Harm, Loads};
use crate::render::reactor::{ReactorProblem, ReactorView};
use crate::ui::constants::{
    MENU_SECTION_GAP_PX, REACTOR_CHART_PX, REACTOR_GAIN_TOP, REACTOR_KEY_SRGB, REACTOR_LINE_SRGB,
    REACTOR_PANEL_HIGH,
};
use crate::ui::menu::SettingsRow;
use crate::ui::reactor_banner::reactor_banner_system;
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
pub fn gain_text(burn: &Burn, heating_w: f64) -> String {
    if heating_w <= 0.0 {
        return "no heating: it burns alone, or goes out".into();
    }
    let gain = burn.flow.gain(heating_w);
    let meaning = if gain < 1.0 {
        "less than it takes"
    } else if burn.flow.charged_w < heating_w {
        "more than it takes"
    } else {
        "it mostly heats itself"
    };
    format!("{gain:.1}: {meaning}")
}

/// How fast the ring turns.
fn turning_text(burn: &Burn) -> String {
    let turning = burn.turning_rad_s();
    let speed = turning * burn.discharge.machine.major_radius_m;
    format!(
        "{:.1} thousand rad/s, {:.0} km/s round the ring",
        turning * 1.0e-3,
        speed * 1.0e-3
    )
}

/// What has become of a plasma that disrupted, or was let go.
pub fn disruption_text(disruption: &Disruption) -> String {
    let Some(limit) = disruption.limit else {
        return format!(
            "The pulse is over: with its current brought down, what was left was let go, and its {:.1} MJ of heat went to the \
             walls.",
            disruption.heat_j() * 1.0e-6
        );
    };
    if disruption.is_mitigated {
        let gone = if disruption.is_over() {
            "died in"
        } else {
            "dies in"
        };
        return format!(
            "Ended by the protection: {}. Shot full of deuterium and neon, it shone most of its {:.0} MJ of heat away over the \
             whole wall, and its current {gone} {:.0} ms.",
            limit.threatens(),
            disruption.heat_j() * 1.0e-6,
            disruption.current_s * 1.0e3
        );
    }
    let lost = format!(
        "Disrupted: {}. Its {:.0} MJ of heat struck the walls in {:.2} ms, at {:.0} GW",
        limit.told(),
        disruption.heat_j() * 1.0e-6,
        disruption.thermal_s * 1.0e3,
        disruption.heat_w() * 1.0e-9
    );
    let current_ms = disruption.current_s * 1.0e3;
    if disruption.is_over() {
        format!("{lost}, and its current died in {current_ms:.0} ms.")
    } else {
        format!(
            "{lost}; {:.0} % of its current is left, of {current_ms:.0} ms. Its clock runs {REACTOR_DISRUPTION_SLOWED:.0} \
             times slower meanwhile.",
            100.0 * disruption.current_left()
        )
    }
}

/// Which way heat goes between electrons and ions, and how much.
fn passing_text(exchanged_w: f64) -> String {
    let way = if exchanged_w < 0.0 { "from" } else { "to" };
    format!("passing {} {way} the ions", power_text(exchanged_w.abs()))
}

/// Where `pulse` is, what is left to drive it, and what its current takes, a row a figure: `asked` are the settings asked for.
pub fn pulse_rows(pulse: &Pulse, asked: &ReactorSettings, burn: &Burn) -> Vec<SettingsRow> {
    let row = |label: &'static str, value: String| SettingsRow { label, value };
    let state = match pulse.stage {
        Stage::Rising => format!(
            "{:.1} of {:.1} MA; its clock runs {:.1} times quicker meanwhile",
            pulse.current_ma,
            asked.current_ma,
            pulse.quickened(asked)
        ),
        Stage::Burning if pulse.lit => format!("for {:.0} s so far", pulse.burned_s),
        Stage::Burning if pulse.entered => {
            "in H-mode, its fuel going in; all the heating stays on till it has".into()
        }
        Stage::Burning => "all the heating there is, to get it into H-mode".into(),
        Stage::Falling => format!(
            "{:.1} MA left; its clock runs {:.1} times quicker meanwhile",
            pulse.current_ma,
            pulse.quickened(asked)
        ),
        Stage::Over => "another can be started".into(),
    };
    let (all_wb, _) = asked.machine.flux_wb();
    let left_wb = pulse.left_wb(asked);
    let lasts = if pulse.stage == Stage::Burning {
        lasts_text(pulse.lasts_s(asked, burn))
    } else {
        String::new()
    };
    let mut rows = vec![row("Pulse", format!("{}: {state}", pulse.stage.label()))];
    if let Some(ending) = pulse.ending {
        rows.push(row("Why it ended", ending_text(ending)));
    }
    // One that was held for as long as wanted has none counted.
    if left_wb.is_finite() {
        rows.push(row(
            "Coils' flux",
            format!("{left_wb:.0} of {all_wb:.0} Wb left{lasts}"),
        ));
    }
    if let (Stage::Burning, Some(plant)) = (pulse.stage, asked.cooling_plant()) {
        rows.push(row("Its cooling", cooling_text(&plant, burn)));
    }
    rows
}

/// How warm the cooling plant's basin is, and how long it lasts.
fn cooling_text(plant: &Cooling, burn: &Burn) -> String {
    let full = format!(
        "its basin {:.0} % full of heat",
        100.0 * burn.warmed_j / plant.holds_j
    );
    match plant.lasts_s(burn.flow.fusion_w, burn.warmed_j) {
        Some(left_s) => format!("{full}{}", lasts_text(left_s)),
        None => format!("{full}, and no more goes in at this power"),
    }
}

/// How much longer something lasts.
fn lasts_text(left_s: f64) -> String {
    if left_s < 600.0 {
        format!(", some {left_s:.0} s more")
    } else if left_s < 1.0e5 {
        format!(", some {:.0} minutes more", left_s / 60.0)
    } else {
        ", as good as for ever".into()
    }
}

/// Why a pulse was brought to its end.
pub fn ending_text(ending: Ending) -> String {
    match ending {
        Ending::FluxUsed => "the coils' flux is used up, which drove its current".into(),
        Ending::Asked => "it was asked to".into(),
        Ending::Protected(limit) => format!("the protection: too near {}", limit.name()),
    }
}

/// What the protection is doing, and which limit is nearest: a row a figure. `guard` is nothing if it is off.
pub fn protection_rows(guard: Option<&Protection>, near: &[(Limit, f64)]) -> Vec<SettingsRow> {
    let doing = match guard {
        None => "off".into(),
        Some(guard) => {
            if let Some(limit) = guard.shut_down {
                format!("shut the reactor down: too near {}", limit.name())
            } else if let Some(limit) = guard.holds_heat {
                format!("keeps the heating off: near {}", limit.name())
            } else if let Some(limit) = guard.turns_down {
                format!("lets the fuel run down: near {}", limit.name())
            } else if guard.holds_fuel {
                format!("keeps fuel back: near {}", Limit::Density.name())
            } else {
                "watching".into()
            }
        }
    };
    let mut rows = vec![SettingsRow {
        label: "Protection",
        value: doing,
    }];
    if let Some((limit, share)) = nearest(near) {
        rows.push(SettingsRow {
            label: "Nearest limit",
            value: format!("{}, {:.0} % of the way", limit.name(), 100.0 * share),
        });
    }
    rows
}

/// What the plasma's mode is, and what it takes.
fn mode_text(discharge: &Discharge, burn: &Burn, heating_w: f64) -> String {
    let crossing = burn.flow.crossing_w(heating_w).max(0.0);
    let takes = discharge.threshold_w();
    match discharge.mode {
        Mode::High => format!(
            "H-mode: {} crosses its edge, {} got it in",
            power_text(crossing),
            power_text(takes)
        ),
        Mode::Low => format!(
            "L-mode: {} crosses its edge, of {} for H-mode",
            power_text(crossing),
            power_text(takes)
        ),
    }
}

/// When the plasma's core crashed, and when it will again.
fn core_text(settings: &ReactorSettings, burn: &Burn) -> String {
    let life = settings.lifecycle(burn.discharge.volume_m3);
    life.sawteeth
        .map_or("mixes no more than usual".into(), |s| {
            let left_s = (s.period_s - burn.since_crash_s).max(0.0);
            format!(
                "mixes every {:.0} s (a sawtooth): again in {left_s:.1} s",
                s.period_s
            )
        })
}

/// What the plasma's edge lets go at once, and how often.
fn edge_text(settings: &ReactorSettings, burn: &Burn) -> String {
    if burn.discharge.mode == Mode::Low {
        return "holds nothing back".into();
    }
    let often = burn.bursts_per_s();
    if settings.bursts == BurstChoice::None {
        "lets its heat seep out".into()
    } else if often > 0.0 {
        format!(
            "bursts {often:.1} times a second (ELMs), {:.2} MJ each",
            burn.last_burst.heat_j * 1.0e-6
        )
    } else {
        "holding heat back for its first burst".into()
    }
}

/// What the plasma is doing, a row a figure; of one that has disrupted, only what is left of it.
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
    let electrons = discharge.temperature_at_kev(burn.heat.electrons_kev, 0.0);
    let balance = flow.crossing_w(heating) - flow.leaked_w;
    let trend = if balance.abs() < 0.01 * (flow.radiated_w + flow.leaked_w) {
        "steady"
    } else if balance > 0.0 {
        "warming"
    } else {
        "cooling"
    };
    let machine = row(
        "Machine",
        format!(
            "{}: {:.1} T, {:.1} MA, {:.0} m³",
            settings.machine.label(),
            settings.field_t,
            settings.current_ma,
            discharge.volume_m3
        ),
    );
    if let Some(disruption) = &burn.disruption {
        // The rest is of a plasma that is held.
        let plasma = if disruption.is_over() {
            "none".into()
        } else {
            format!(
                "{:.1} million °C in the middle, {:.0} % of its ions left",
                million_degrees(middle),
                100.0 * disruption.current_left()
            )
        };
        return vec![machine, row("Plasma", plasma)];
    }
    vec![
        machine,
        row(
            "Temperature",
            format!(
                "{:.0} million °C in the middle ({middle:.1} keV), {trend}",
                million_degrees(middle)
            ),
        ),
        row(
            "Its electrons",
            format!(
                "{:.0} million °C ({electrons:.1} keV), {}",
                million_degrees(electrons),
                passing_text(flow.exchanged_w)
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
        row("Gain Q", gain_text(burn, heating)),
        row(
            "Heating",
            format!(
                "{} from outside, {} from its helium, {} from its current",
                power_text(heating),
                power_text(flow.from_helium_w()),
                power_text(flow.driving.ohmic_w)
            ),
        ),
        row(
            "Fast helium",
            format!(
                "{:.1} MJ still to give up; {:.0} % goes to the electrons",
                burn.heat.fast_j * 1.0e-6,
                100.0 * flow.fast_to_electrons_w / flow.from_helium_w().max(f64::MIN_POSITIVE)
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
        row("Mode", mode_text(discharge, burn, heating)),
        row("Its core", core_text(settings, burn)),
        row("Its edge", edge_text(settings, burn)),
        row(
            "Current",
            format!(
                "takes {:.3} V round the ring; {:.0} % of it the plasma drives itself, {:.0} % the heating",
                flow.driving.loop_v,
                100.0 * flow.driving.bootstrap,
                100.0 * flow.driving.driven
            ),
        ),
        row("Turns", turning_text(burn)),
        row(
            "Limits",
            format!(
                "normalised beta {:.1}, edge safety factor {:.1}",
                normalised_beta(settings, discharge, burn.heat),
                held.q95_in(discharge)
            ),
        ),
    ]
}

/// How near the coils are to failing, and what harm is done: a row a figure.
pub fn machine_rows(loads: &Loads, harm: &[Harm]) -> Vec<SettingsRow> {
    let coils = match loads.coil_margin_k {
        Some(k) if k > 0.0 => format!("{k:.1} K from ceasing to superconduct"),
        Some(k) => format!("{:.1} K too warm to superconduct", -k),
        None => "how near they are to ceasing to superconduct is not known".into(),
    };
    let mut rows = vec![SettingsRow {
        label: "Coils",
        value: coils,
    }];
    if !harm.is_empty() {
        let told: Vec<&str> = harm.iter().map(|h| h.told()).collect();
        rows.push(SettingsRow {
            label: "Harm",
            value: told.join("; "),
        });
    }
    rows
}

/// What a plant round this plasma would give and use up: a row a figure. Nothing of a plasma that is lost.
pub fn plant_rows(settings: &ReactorSettings, burn: &Burn) -> Vec<SettingsRow> {
    let Some(made) = burn.yields(settings.machine, settings.heating_mw * 1.0e6) else {
        return Vec::new();
    };
    let row = |label: &'static str, value: String| SettingsRow { label, value };
    let takes = made.own_w.map_or_else(
        || {
            format!(
                "{} for its heating; the rest is not known",
                power_text(made.heating_w)
            )
        },
        |own_w| {
            format!(
                "{} for its heating, {} for cooling, cold and the rest",
                power_text(made.heating_w),
                power_text(own_w + made.pumps_w)
            )
        },
    );
    let grid_w = made.grid_w();
    let left = match (grid_w < 0.0, made.own_w) {
        (true, _) => format!("takes {} more than it makes", power_text(-grid_w)),
        (false, Some(_)) => format!("{} left over", power_text(grid_w)),
        (false, None) => format!("{} left, less what the rest takes", power_text(grid_w)),
    };
    let daily = |kg_s: f64| mass_text(kg_s * 86_400.0);
    let wear = Wear::of(&burn.flow, &burn.discharge.machine, &made);
    let mut rows = vec![
        row(
            "Makes",
            format!(
                "{} of electricity from {} of heat",
                power_text(made.electric_w),
                power_text(made.heat_w)
            ),
        ),
        row("Takes", takes),
        row(
            "Waste heat",
            format!("{} to the air or a river", power_text(made.waste_w())),
        ),
        row("To the grid", left),
        row(
            "Tritium",
            format!(
                "burns {} in a day of this, breeds {}",
                daily(made.burned_kg_s),
                daily(made.bred_kg_s)
            ),
        ),
        row(
            "Its stock",
            format!(
                "could grow to {:.0} kg, where as much decays",
                made.most_stock_kg()
            ),
        ),
        row("First load", first_load_text(&wear)),
        row(
            "Its wall",
            format!(
                "too brittle after {} of this, {} in a better steel",
                years_text(wear.wall_years[0]),
                years_text(wear.wall_years[1])
            ),
        ),
    ];
    // Its tiles are not water-cooled ones of tungsten.
    if settings.machine != ReactorMachine::Sparc {
        rows.push(row(
            "Its plates",
            format!(
                "worn through after {} of this, {} if the plasma there is hot",
                years_text(wear.plates_years[0]),
                years_text(wear.plates_years[1])
            ),
        ));
        let crossing_w = burn.flow.crossing_w(settings.heating_mw * 1.0e6);
        rows.push(row(
            "Cooling them",
            format!(
                "takes {:.1} times the neon ITER's do",
                burn.discharge.neon_asked(crossing_w) / REACTOR_ITER_NEON
            ),
        ));
    }
    rows
}

/// Our second reactor as it is now beside the first as it was kept: what each row is of, the one and the other. Nothing of any other machine, or of a plasma that is lost.
pub fn compared_rows(settings: &ReactorSettings, burn: &Burn) -> Vec<[String; 3]> {
    if settings.machine != ReactorMachine::Large {
        return Vec::new();
    }
    let Some(now) = Figures::of(settings, burn) else {
        return Vec::new();
    };
    let of = |label: &str, text: &dyn Fn(&Figures) -> String| {
        [label.to_string(), text(&now), text(&REACTOR_FIRST)]
    };
    let size = |m: Tokamak| format!("{:.0} by {:.1} m", m.major_radius_m, m.minor_radius_m);
    vec![
        [
            "Size".into(),
            size(burn.discharge.machine),
            size(REACTOR_OWN),
        ],
        of("Fusion", &|f| power_text(f.fusion_w)),
        of("Gain", &|f| format!("{:.1}", f.gain)),
        of("To the grid", &|f| {
            let sign = if f.grid_w < 0.0 { "−" } else { "+" };
            format!("{sign}{}", power_text(f.grid_w.abs()))
        }),
        of("Current driven", &|f| format!("{:.0}%", 100.0 * f.driven)),
        of("On its plates", &|f| {
            format!("{:.1} MW/m²", f.plates_w_m2 * 1.0e-6)
        }),
        of("Neon to cool them", &|f| format!("{:.1} × ITER's", f.neon)),
        of("Its wall lasts", &|f| years_text(f.wall_years)),
        of("Its plates last", &|f| years_text(f.plates_years)),
    ]
}

/// The tritium it takes to begin, and how long until that is made again.
fn first_load_text(wear: &Wear) -> String {
    let kg = wear.begins_with_kg;
    match wear.restocked_years {
        Some(years) => format!("{kg:.1} kg of tritium, bred again in {}", years_text(years)),
        None => format!("{kg:.1} kg of tritium, never bred again"),
    }
}

/// `years`, in months if there are few.
fn years_text(years: f64) -> String {
    if years < 2.0 {
        format!("{:.0} months", 12.0 * years)
    } else if years < 1000.0 {
        format!("{years:.0} years")
    } else {
        "ages".into()
    }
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

/// One line of a chart: its name, its colour, and its height at a moment.
type Line<'a> = (&'a str, [u8; 3], &'a dyn Fn(&Moment) -> f64);

/// `history` as lines in a unit square, time to the right and each of `heights` up from nothing, all by one scale. And the
/// height at the top: the highest there is, or `most` if that is less, which what is above is held to.
pub fn chart_lines(
    history: &History,
    heights: &[&dyn Fn(&Moment) -> f64],
    most: f64,
) -> (Vec<Vec<[f32; 2]>>, f64) {
    let points = history.points();
    let top = points
        .iter()
        .flat_map(|p| heights.iter().map(move |height| height(p)))
        .fold(f64::MIN_POSITIVE, f64::max)
        .min(most);
    let first = points.first().map_or(0.0, |p| p.time_s);
    let last = points.last().map_or(0.0, |p| p.time_s);
    let span = (last - first).max(f64::MIN_POSITIVE);
    let lines = heights
        .iter()
        .map(|height| {
            points
                .iter()
                .map(|p| {
                    let up = (height(p) / top).clamp(0.0, 1.0);
                    [((p.time_s - first) / span) as f32, up as f32]
                })
                .collect()
        })
        .collect();
    (lines, top)
}

/// The moment of `history` nearest to `along` of its time, from `0` to `1`.
pub fn moment_at(history: &History, along: f64) -> Option<&Moment> {
    let points = history.points();
    let (first, last) = (points.first()?.time_s, points.last()?.time_s);
    let time_s = first + along.clamp(0.0, 1.0) * (last - first);
    let k = points.partition_point(|p| p.time_s < time_s);
    let before = &points[k.saturating_sub(1)];
    let after = &points[k.min(points.len() - 1)];
    Some(if time_s - before.time_s < after.time_s - time_s {
        before
    } else {
        after
    })
}

/// A chart of `lines` since the start, under its `title` and their names, no higher than `most`. `text` writes a height: the top's,
/// and under the pointer each line's.
fn chart(
    ui: &mut egui::Ui,
    history: &History,
    title: &str,
    lines: &[Line],
    most: f64,
    text: &dyn Fn(f64) -> String,
) {
    let heights: Vec<_> = lines.iter().map(|line| line.2).collect();
    let (drawn, top) = chart_lines(history, &heights, most);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).small());
        // One line is what the title says.
        if lines.len() > 1 {
            for (name, [r, g, b], _) in lines {
                let (dot, painter) =
                    ui.allocate_painter(egui::vec2(8.0, 8.0), egui::Sense::hover());
                painter.circle_filled(dot.rect.center(), 4.0, egui::Color32::from_rgb(*r, *g, *b));
                ui.label(egui::RichText::new(*name).small());
            }
        }
        // Beside the title, as in the chart a line would run through it.
        let said = format!("{} at the top", text(top));
        ui.label(egui::RichText::new(said).small().weak());
    });
    let [wide, high] = REACTOR_CHART_PX;
    let (response, painter) = ui.allocate_painter(egui::vec2(wide, high), egui::Sense::hover());
    let area = response.rect.shrink(3.0);
    painter.rect_filled(response.rect, 3.0, egui::Color32::from_black_alpha(90));
    let at = |p: &[f32; 2]| {
        egui::pos2(
            area.left() + p[0] * area.width(),
            area.bottom() - p[1] * area.height(),
        )
    };
    for (line, (_, [r, g, b], _)) in drawn.iter().zip(lines) {
        painter.add(egui::Shape::line(
            line.iter().map(at).collect(),
            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(*r, *g, *b)),
        ));
    }
    let faint = ui.visuals().weak_text_color();
    let Some(pointer) = response.hover_pos() else {
        return;
    };
    let along = f64::from((pointer.x - area.left()) / area.width());
    let Some(moment) = moment_at(history, along) else {
        return;
    };
    painter.vline(pointer.x, area.y_range(), egui::Stroke::new(1.0_f32, faint));
    response.on_hover_ui_at_pointer(|ui| {
        ui.label(format!("{:.1} s", moment.time_s));
        for (name, _, height) in lines {
            ui.label(format!("{name}: {}", text(height(moment))));
        }
    });
}

/// The mass in the plasma since it started.
fn mass_chart(ui: &mut egui::Ui, history: &History) {
    let [deuterium, tritium, helium, ..] = REACTOR_KEY_SRGB;
    let lines: [Line; 3] = [
        ("Deuterium", deuterium, &|m| m.masses_kg[0]),
        ("Tritium", tritium, &|m| m.masses_kg[1]),
        ("Helium", helium, &|m| m.masses_kg[2]),
    ];
    chart(ui, history, "Mass", &lines, f64::INFINITY, &mass_text);
}

/// Its power, its temperature, its gain and its current since it started, each by its own scale.
fn run_charts(ui: &mut egui::Ui, history: &History) {
    let [fusion, put_in, ions, plain] = REACTOR_LINE_SRGB;
    let power: [Line; 2] = [
        ("from fusion", fusion, &|m| m.fusion_w),
        ("put in", put_in, &|m| m.put_in_w),
    ];
    chart(ui, history, "Power", &power, f64::INFINITY, &power_text);
    let warmth: [Line; 2] = [
        ("ions", ions, &|m| m.ions_kev),
        ("electrons", plain, &|m| m.electrons_kev),
    ];
    chart(
        ui,
        history,
        "Temperature in the middle",
        &warmth,
        f64::INFINITY,
        &|kev| format!("{:.0} million °C", million_degrees(kev)),
    );
    let gain: [Line; 1] = [("Q", plain, &Moment::gain)];
    chart(ui, history, "Gain Q", &gain, REACTOR_GAIN_TOP, &|q| {
        format!("{q:.1}")
    });
    let current: [Line; 1] = [("Current", plain, &|m| m.current_a)];
    chart(
        ui,
        history,
        "Current in the plasma",
        &current,
        f64::INFINITY,
        &|amperes| format!("{:.1} MA", amperes * 1.0e-6),
    );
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
                reactor_banner_system,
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
    mut view: Option<ResMut<ReactorView>>,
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
            let Some(view) = &mut view else {
                return;
            };
            let pressed = egui::ScrollArea::vertical()
                .max_height(high)
                // The window alone would stop it at some four hundred.
                .min_scrolled_height(high)
                .show(ui, |ui| readings(ui, view, settings.as_mut(), &keymap))
                .inner;
            match pressed {
                Some(Pressed::Again) => view.start_again = true,
                Some(Pressed::End) => view.end_pulse = true,
                None => {}
            }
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

/// What was asked of the run itself.
enum Pressed {
    /// Another plasma, from the start.
    Again,
    /// The end of this one's pulse.
    End,
}

/// All that is in the panel of a running reactor, and which of its buttons was pressed.
fn readings(
    ui: &mut egui::Ui,
    view: &ReactorView,
    controls: Option<&mut ResMut<ReactorSettings>>,
    keymap: &Option<Res<KeyMap>>,
) -> Option<Pressed> {
    let mut pressed = None;
    if let Some(disruption) = &view.burn.disruption {
        let colour = if disruption.limit.is_some() {
            egui::Color32::LIGHT_RED
        } else {
            ui.visuals().text_color()
        };
        ui.colored_label(colour, disruption_text(disruption));
        let again = if view.harm.is_empty() {
            "Start a new discharge"
        } else {
            "Mend the machine and start again"
        };
        if ui.button(again).clicked() {
            pressed = Some(Pressed::Again);
        }
    }
    if let Some(pulse) = &view.pulse {
        grid(
            ui,
            "reactor_pulse",
            pulse_rows(pulse, &view.asked, &view.burn),
        );
        if matches!(pulse.stage, Stage::Rising | Stage::Burning)
            && ui
                .button("End the pulse")
                .on_hover_text("Bring its current down, and let it go")
                .clicked()
        {
            pressed = Some(Pressed::End);
        }
    }
    let (settings, discharge) = (&view.settings, &view.burn.discharge);
    let mut rows = plasma_rows(settings, discharge, &view.burn, &view.held);
    rows.extend(machine_rows(&view.loads, &view.harm));
    if view.burn.disruption.is_none() {
        let near = nearness(&view.settings, &view.held, &view.burn, &view.loads);
        let on = view.asked.protection && view.asked.disruptions;
        rows.extend(protection_rows(on.then_some(&view.protection), &near));
    }
    grid(ui, "reactor_plasma", rows);
    egui::CollapsingHeader::new("Over time")
        .default_open(true)
        .show(ui, |ui| {
            run_charts(ui, &view.history);
        });
    // What is critical is the banner's to say.
    let mut said = Vec::new();
    if view.burn.disruption.is_none() {
        said.extend(starved(settings, discharge));
    }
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
    let plant = plant_rows(settings, &view.burn);
    if !plant.is_empty() {
        egui::CollapsingHeader::new("If it were a power plant")
            .default_open(true)
            .show(ui, |ui| {
                grid(ui, "reactor_plant", plant);
                ui.weak(
                    "It has no turbine and breeds no tritium: this is one round the same plasma.",
                );
            });
    }
    let compared = compared_rows(settings, &view.burn);
    if !compared.is_empty() {
        egui::CollapsingHeader::new("Against our first, of 7 m")
            .default_open(true)
            .show(ui, |ui| {
                egui::Grid::new("reactor_compared")
                    .num_columns(3)
                    .show(ui, |ui| {
                        for head in ["", "This, now", "The first"] {
                            ui.weak(head);
                        }
                        ui.end_row();
                        for row in compared {
                            for text in row {
                                ui.label(text);
                            }
                            ui.end_row();
                        }
                    });
                ui.weak("The first is as it was on 2026-12-27, settled.");
            });
    }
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
    pressed
}

#[cfg(test)]
#[path = "../../tst/ui/reactor_hud_tests.rs"]
mod tests;
