//! `experiment_14`'s panels when our stellarator runs in it: what its plasma is doing and its controls at the upper left, and at the lower right two cuts across it, coloured by temperature, pressure, stress or field.
//!
//! The rows a tokamak has too are [`reactor_hud`](crate::ui::reactor_hud)'s; those here are of what is its own: it has no current, and how dense it may be goes with what heats it.

use std::time::Instant;

use bevy::prelude::{Local, Res, ResMut};
use bevy_egui::{egui, EguiContexts};

use crate::bindings::{keymap_or_default, KeyMap};
use crate::physics_utils::plasma::constants::{BOLTZMANN_J_K, JOULES_PER_KEV};
use crate::physics_utils::plasma::disruption::{Disruption, Limit};
use crate::projects::fluids::constants::{
    REACTOR_FOURTH, REACTOR_ITER_COIL_K, REACTOR_PLATES_BEAR_W_M2, REACTOR_SALT_C, REACTOR_SLIM,
    REACTOR_STELLARATOR, REACTOR_STELLARATOR_BETA, REACTOR_STELLARATOR_COIL_T,
    REACTOR_STELLARATOR_CUT_SQUARES, REACTOR_STELLARATOR_HEAT_W_M,
};
use crate::projects::fluids::reactor::{choked, starved, CutPage, ReactorMachine, ReactorSettings};
use crate::projects::fluids::reactor_magnets::shade;
use crate::projects::fluids::reactor_parts::Part;
use crate::projects::fluids::stellarator_run::{crowded, nearness, pressed, Run, Stage};
use crate::projects::fluids::stellarator_shape::{CutPart, CutSquare, Shape};
use crate::render::constants::REACTOR_CUT_UNKNOWN_SRGB;
use crate::render::stellarator::{strain_colour, StellaratorStarting, StellaratorView};
use crate::ui::constants::{
    MENU_SECTION_GAP_PX, REACTOR_CUT_BLANK_SRGB, REACTOR_CUT_HIGH_PX, REACTOR_CUT_NOTE_PX,
    REACTOR_CUT_REFRESH_S, REACTOR_KEY_SRGB, REACTOR_PANEL_HIGH, REACTOR_STELLARATOR_PAGE_PX,
};
use crate::ui::menu::SettingsRow;
use crate::ui::reactor_banner::{show_banner, Notice, Said};
use crate::ui::reactor_charts::{charted, small_chart, Enlarged, ReactorCharts, CHARTS, MASS};
use crate::ui::reactor_cutaway::{
    celsius_text, grey, page_icons, part_colours, plasma_colour, plasma_most, pressure_text,
    scales, strength_colour,
};
use crate::ui::reactor_hud::{
    flow_rows, gain_text, grid, live_controls, mass_rows, million_degrees, plant_rows, power_text,
    protection_rows,
};
use crate::ui::stream_hud::key_hint;

fn row(label: &'static str, value: String) -> SettingsRow {
    SettingsRow { label, value }
}

/// What has become of a plasma that went out, or was let go.
pub fn ended_text(lost: &Disruption, stage: Stage) -> String {
    let heat_mj = lost.heat_j() * 1.0e-6;
    match (lost.limit, stage) {
        (Some(limit), _) if lost.is_mitigated => format!(
            "Ended by the protection: {}. Its {heat_mj:.0} MJ of heat were radiated over the whole wall.",
            limit.threatens()
        ),
        (Some(limit), _) => format!(
            "It went out: {}. Its {heat_mj:.0} MJ of heat went to the walls in {:.1} s.",
            limit.told(),
            lost.thermal_s
        ),
        (None, Stage::Stopping(Some(limit))) => format!(
            "Shut down by the protection, too near {}: its fuel was run down, and the last {heat_mj:.0} MJ let go.",
            limit.name()
        ),
        (None, _) => {
            format!("Shut down: its fuel was run down, and the last {heat_mj:.0} MJ of heat let go.")
        }
    }
}

/// Where it is between being lit and let go.
pub fn stage_text(run: &Run) -> String {
    match run.stage {
        _ if run.burn.disruption.is_some() => "out".into(),
        Stage::Lighting(_) => format!("being lit, on {:.0} MW", run.settings.heating_mw),
        Stage::Burning => "burning, for as long as wanted".into(),
        Stage::Stopping(_) => "shutting down: its fuel runs down".into(),
    }
}

/// What its plasma is doing, a row a figure; of one that is out, only the machine.
pub fn plasma_rows(run: &Run) -> Vec<SettingsRow> {
    let (burn, d) = (&run.burn, &run.burn.discharge);
    let (flow, heating_w) = (&burn.flow, run.heating_w());
    let mut rows = vec![
        row(
            "Machine",
            format!(
                "{}: {:.1} T, no current, {:.0} m³",
                run.asked.machine.label(),
                run.settings.field_t,
                run.volume_m3
            ),
        ),
        row("It is", stage_text(run)),
    ];
    if burn.disruption.is_some() {
        return rows;
    }
    let middle = d.temperature_at_kev(burn.kev, 0.0);
    let into_w = run.into_w();
    rows.extend([
        row(
            "Temperature",
            format!(
                "{:.0} million °C in the middle ({middle:.1} keV)",
                million_degrees(middle)
            ),
        ),
        row(
            "Density",
            format!(
                "{:.2} × 10²⁰/m³ of {:.2} asked for, {:.0} % of Sudo's limit",
                d.electron_density_m3 * 1.0e-20,
                run.asked.density_e20,
                100.0 * crowded(d, into_w)
            ),
        ),
        row("Fusion power", power_text(flow.fusion_w)),
        row("Gain Q", gain_text(burn, heating_w)),
        row(
            "Heating",
            format!(
                "{} from outside, {} from its helium",
                power_text(heating_w),
                power_text(flow.from_helium_w())
            ),
        ),
        row(
            "Helium that gets out",
            format!("takes {} with it to the wall", power_text(flow.escaped_w)),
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
            "Pressure",
            format!(
                "{:.1} % of its field's, of the {:.1} % it is held to",
                100.0 * pressed(burn) * REACTOR_STELLARATOR_BETA,
                100.0 * REACTOR_STELLARATOR_BETA
            ),
        ),
        row(
            "On its divertor",
            format!(
                "{:.0} MW for each metre of its ring, of the {:.0} it is taken to bear",
                into_w / d.machine.major_radius_m * 1.0e-6,
                REACTOR_STELLARATOR_HEAT_W_M * 1.0e-6
            ),
        ),
        row(
            "On its plates",
            format!(
                "{:.1} MW/m² where it is most, of the {:.0} they bear",
                run.loads.target_w_m2 * 1.0e-6,
                REACTOR_PLATES_BEAR_W_M2 * 1.0e-6
            ),
        ),
    ]);
    rows
}

/// How hard its steel is strained at its worst, a row a part, over what it may be.
pub fn steel_rows(shape: &Shape, field_t: f64) -> Vec<SettingsRow> {
    let times = Shape::pushed(field_t);
    let [cases, shell, hub] = shape.most_used();
    [
        ("Coils' cases", cases),
        ("Shell between them", shell),
        ("Hub", hub),
    ]
    .map(|(label, used)| {
        row(
            label,
            format!("{:.0} % of what it may bear", 100.0 * used * times),
        )
    })
    .to_vec()
}

/// It as it is now beside the tokamak of its size, as that was kept: the first row is what each column is of. Nothing, of a plasma that is out.
pub fn beside_rows(run: &Run) -> Vec<[String; 3]> {
    let Some(made) = run
        .burn
        .yields(ReactorMachine::Stellarator, run.heating_w())
    else {
        return Vec::new();
    };
    let size = |r: f64, a: f64| format!("{r:.0} by {a:.1} m");
    let grid = |w: f64| {
        let sign = if w < 0.0 { "−" } else { "+" };
        format!("{sign}{}", power_text(w.abs()))
    };
    let (now, kept) = (&REACTOR_STELLARATOR, &REACTOR_SLIM);
    [
        ["", "This, now", ReactorMachine::Slim.label()].map(String::from),
        [
            "Size".into(),
            size(now.major_radius_m, now.minor_radius_m),
            size(kept.major_radius_m, kept.minor_radius_m),
        ],
        [
            "Fusion".into(),
            power_text(run.burn.flow.fusion_w),
            power_text(REACTOR_FOURTH.fusion_w),
        ],
        [
            "Gain".into(),
            format!("{:.1}", run.burn.flow.fusion_w / run.heating_w().max(1.0)),
            format!("{:.1}", REACTOR_FOURTH.gain),
        ],
        [
            "To the grid".into(),
            grid(made.grid_w()),
            grid(REACTOR_FOURTH.grid_w),
        ],
        [
            "Holds without end".into(),
            "by its coils alone".into(),
            "by waves that drive its current".into(),
        ],
    ]
    .to_vec()
}

/// What was asked of the run itself.
enum Pressed {
    Again,
    Stop,
}

/// The panel, upper left, while it runs or is being worked out.
pub fn stellarator_hud_system(
    mut contexts: EguiContexts,
    starting: Option<Res<StellaratorStarting>>,
    view: Option<ResMut<StellaratorView>>,
    keymap: Option<Res<KeyMap>>,
    mut settings: Option<ResMut<ReactorSettings>>,
    mut charts: ResMut<ReactorCharts>,
) {
    if view.is_none() && starting.is_none() {
        return;
    }
    let context = contexts.ctx_mut();
    let high = REACTOR_PANEL_HIGH * context.screen_rect().height();
    egui::Window::new("A stellarator")
        .anchor(egui::Align2::LEFT_TOP, [12.0, 12.0])
        .resizable(false)
        .collapsible(true)
        .show(context, |ui| {
            let Some(mut view) = view else {
                ui.label("Following the field of its coils, and what holds them: some seconds.");
                return;
            };
            let pressed = egui::ScrollArea::vertical()
                .max_height(high)
                .min_scrolled_height(high)
                .show(ui, |ui| {
                    readings(ui, &view, settings.as_mut(), &keymap, &mut charts)
                })
                .inner;
            match pressed {
                Some(Pressed::Again) => view.start_again = true,
                Some(Pressed::Stop) => view.stop = true,
                None => {}
            }
        });
}

/// All that is in the panel, and which of its buttons was pressed.
fn readings(
    ui: &mut egui::Ui,
    view: &StellaratorView,
    controls: Option<&mut ResMut<ReactorSettings>>,
    keymap: &Option<Res<KeyMap>>,
    charts: &mut ReactorCharts,
) -> Option<Pressed> {
    let mut pressed = None;
    let run = &view.run;
    if let Some(lost) = &run.burn.disruption {
        let colour = if lost.limit.is_some() {
            egui::Color32::LIGHT_RED
        } else {
            ui.visuals().text_color()
        };
        ui.colored_label(colour, ended_text(lost, run.stage));
        let again = if run.harm.is_empty() {
            "Light it again"
        } else {
            "Mend the machine and light it again"
        };
        if ui.button(again).clicked() {
            pressed = Some(Pressed::Again);
        }
    } else if !matches!(run.stage, Stage::Stopping(_))
        && ui
            .button("Shut it down")
            .on_hover_text("Let its fuel run down, and then let it go")
            .clicked()
    {
        pressed = Some(Pressed::Stop);
    }
    let mut rows = plasma_rows(run);
    if !run.harm.is_empty() {
        let told: Vec<&str> = run.harm.iter().map(|h| h.told()).collect();
        rows.push(row("Harm", told.join("; ")));
    }
    if run.burn.disruption.is_none() {
        let near = nearness(&run.settings, &run.burn, &run.loads, run.into_w());
        let guard = run.is_guarded().then_some(&run.protection);
        rows.extend(protection_rows(guard, &near));
    }
    grid(ui, "stellarator_plasma", rows);
    egui::CollapsingHeader::new("Over time")
        .default_open(true)
        .show(ui, |ui| {
            if ui
                .button("Enlarge the charts")
                .on_hover_text("Over the whole window, with their scales")
                .clicked()
            {
                charts.open = Some(Enlarged::All);
            }
            for k in charted(true).filter(|k| *k != MASS) {
                if small_chart(ui, &view.history, &CHARTS[k]) {
                    charts.open = Some(Enlarged::One(k));
                }
            }
        });
    let life = run.settings.lifecycle(run.volume_m3);
    let mut said = Vec::new();
    if run.burn.disruption.is_none() && run.stage == Stage::Burning {
        said.extend(starved(&run.settings, &run.burn.discharge));
    }
    said.extend(choked(&life, &run.burn.plasma.gas));
    if run.beyond {
        said.push("Hotter than fusion's rate is known for: held here.".into());
    }
    for caution in said {
        ui.colored_label(egui::Color32::from_rgb(255, 190, 90), caution);
    }
    if let Some(controls) = controls {
        live_controls(ui, controls);
    }
    egui::CollapsingHeader::new("What holds it together")
        .default_open(true)
        .show(ui, |ui| {
            grid(
                ui,
                "stellarator_steel",
                steel_rows(&view.shape, run.settings.field_t),
            );
            ui.weak("At its worst place. Turn the panel at the lower right to stress to see it on the machine itself.");
        });
    egui::CollapsingHeader::new("In and out")
        .default_open(true)
        .show(ui, |ui| {
            grid(
                ui,
                "stellarator_flow",
                flow_rows(&life, &run.burn, view.pellet_depth_m),
            )
        });
    let plant = plant_rows(&run.settings, &run.burn);
    if !plant.is_empty() {
        egui::CollapsingHeader::new("As a power plant")
            .default_open(true)
            .show(ui, |ui| grid(ui, "stellarator_plant", plant));
    }
    let beside = beside_rows(run);
    if !beside.is_empty() {
        egui::CollapsingHeader::new("Against the tokamak of its size")
            .default_open(true)
            .show(ui, |ui| {
                egui::Grid::new("stellarator_beside")
                    .num_columns(3)
                    .show(ui, |ui| {
                        for (k, cells) in beside.into_iter().enumerate() {
                            for text in cells {
                                if k == 0 {
                                    ui.weak(text);
                                } else {
                                    ui.label(text);
                                }
                            }
                            ui.end_row();
                        }
                    });
                ui.weak("The other as it was on 2026-12-28, settled.");
            });
    }
    egui::CollapsingHeader::new("In the plasma").show(ui, |ui| {
        if small_chart(ui, &view.history, &CHARTS[MASS]) {
            charts.open = Some(Enlarged::One(MASS));
        }
        grid(ui, "stellarator_mass", mass_rows(&run.burn));
    });
    egui::CollapsingHeader::new("Clocks and colours").show(ui, |ui| {
        let slowed = if view.ion_pace > 0.0 {
            format!("{:.0} thousand times slowed", 1.0e-3 / view.ion_pace)
        } else {
            "stopped".into()
        };
        let state = if view.paused { " (paused)" } else { "" };
        let clocks = vec![
            row(
                "Plasma's clock",
                format!(
                    "{:.1} s, at {:.1}× real time{state}",
                    run.burn.time_s, run.settings.discharge_pace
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
                format!("stands for {:.0e} ions of the plasma", view.ions_each),
            ),
        ];
        grid(ui, "stellarator_clocks", clocks);
        for ([r, g, b], text) in REACTOR_KEY_SRGB.into_iter().zip([
            "Deuterium",
            "Tritium",
            "Helium: bright just made, faint spent",
            "Neutrons, which leave with four fifths of the energy",
        ]) {
            ui.colored_label(egui::Color32::from_rgb(r, g, b), text);
        }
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

/// The colour of `square` of a cut, on `page`.
pub fn square_colour(run: &Run, page: CutPage, square: &CutSquare) -> egui::Color32 {
    let d = &run.burn.discharge;
    let (hottest_c, hardest_pa) = plasma_most(ReactorMachine::Stellarator);
    let inside = f64::from(square.inside);
    let part = match square.part {
        CutPart::Blanket => Some(Part::Blanket),
        // The shell is as cold as the coils it joins.
        CutPart::Shell | CutPart::Coil => Some(Part::ToroidalCoil),
        CutPart::Plate => Some(Part::Target),
        CutPart::Nothing | CutPart::Plasma => None,
    };
    let known = part.map(|part| part_colours(run.loads.state(part)));
    let blank = grey(REACTOR_CUT_BLANK_SRGB);
    let times = run.settings.field_t / REACTOR_STELLARATOR.field_t;
    match (page, square.part) {
        (CutPage::Field, _) => strength_colour(shade(f64::from(square.teslas) * times)),
        (_, CutPart::Nothing) => blank,
        (CutPage::Temperature, CutPart::Plasma) => plasma_colour(
            million_degrees(d.temperature_at_kev(run.burn.kev, inside)) * 1.0e6 / hottest_c,
        ),
        (CutPage::Pressure, CutPart::Plasma) => {
            plasma_colour(d.pressure_at_pa(run.burn.heat, inside) / hardest_pa)
        }
        (CutPage::Temperature, _) => known.map_or(blank, |k| k[0]),
        // What presses on the salt and in the shell is not known.
        (CutPage::Pressure, CutPart::Coil) => known.map_or(blank, |k| k[1]),
        (CutPage::Stress, _) if square.used >= 0.0 => grey(strain_colour(
            f64::from(square.used) * Shape::pushed(run.settings.field_t),
        )),
        _ => grey(REACTOR_CUT_UNKNOWN_SRGB),
    }
}

/// The two cuts beside each other on `page`, top row first.
pub fn cuts_image(run: &Run, shape: &Shape, page: CutPage) -> egui::ColorImage {
    let count = REACTOR_STELLARATOR_CUT_SQUARES;
    let pixels = (0..count)
        .rev()
        .flat_map(|line| {
            shape
                .cuts
                .iter()
                .flat_map(move |cut| &cut[line * count..(line + 1) * count])
        })
        .map(|square| square_colour(run, page, square))
        .collect();
    egui::ColorImage {
        size: [2 * count, count],
        pixels,
    }
}

/// The table under the cuts on `page`.
pub fn cut_rows(run: &Run, shape: &Shape, page: CutPage) -> Vec<SettingsRow> {
    let d = &run.burn.discharge;
    let gone = run.burn.disruption.is_some_and(|lost| lost.is_over());
    let wall_c = run.loads.state(Part::FirstWall).temperature_c;
    let coil = run.loads.state(Part::ToroidalCoil);
    let field_t = run.settings.field_t;
    match page {
        CutPage::Temperature => {
            let middle = d.temperature_at_kev(run.burn.kev, 0.0);
            let kelvin = (!gone).then_some(middle * JOULES_PER_KEV / BOLTZMANN_J_K);
            vec![
                row(
                    "Plasma's middle",
                    kelvin.map_or("no plasma".into(), |k| celsius_text(Some(k))),
                ),
                row("First wall", celsius_text(wall_c)),
                row(
                    "Divertor's plates",
                    celsius_text(run.loads.state(Part::Target).temperature_c),
                ),
                row(
                    "Blanket's salt",
                    format!(
                        "{} in, {} out",
                        celsius_text(Some(REACTOR_SALT_C.0)),
                        celsius_text(Some(REACTOR_SALT_C.1))
                    ),
                ),
                row("Coils", celsius_text(Some(REACTOR_ITER_COIL_K - 273.15))),
            ]
        }
        CutPage::Pressure => {
            let middle = (!gone).then(|| d.pressure_at_pa(run.burn.heat, 0.0));
            vec![
                row(
                    "Plasma's middle",
                    middle.map_or("no plasma".into(), |p| pressure_text(Some(p))),
                ),
                row("Coils, of their field", pressure_text(coil.pressure_pa)),
            ]
        }
        CutPage::Stress => steel_rows(shape, field_t),
        CutPage::Field => vec![
            row("Round its middle", format!("{field_t:.1} T")),
            row(
                "Most, in its coils",
                format!(
                    "{:.1} T",
                    REACTOR_STELLARATOR_COIL_T * field_t / REACTOR_STELLARATOR.field_t
                ),
            ),
        ],
    }
}

/// What is to be said of `page`.
fn page_note(page: CutPage) -> &'static str {
    match page {
        CutPage::Temperature => "The coils are taken to be as cold as ITER's.",
        CutPage::Pressure => "A coil's pressure is its own field's. Grey is not known.",
        CutPage::Stress => {
            "The machine beside this is coloured the same. Red is more than its steel may bear; grey is not steel, or not worked out."
        }
        CutPage::Field => "That of its coils, which twists by itself. What the plasma adds, about a hundredth, is left out.",
    }
}

/// The picture as it was last drawn.
#[derive(Default)]
pub struct CutsPicture {
    texture: Option<egui::TextureHandle>,
    page: CutPage,
    drawn: Option<Instant>,
}

/// The panel, lower right, while it runs and its settings show it.
pub fn stellarator_cuts_system(
    mut contexts: EguiContexts,
    view: Option<Res<StellaratorView>>,
    settings: Option<ResMut<ReactorSettings>>,
    mut picture: Local<CutsPicture>,
) {
    let (Some(view), Some(mut settings)) = (view, settings) else {
        *picture = CutsPicture::default();
        return;
    };
    if !settings.show_cutaway {
        return;
    }
    let page = settings.cut_page;
    let context = contexts.ctx_mut();
    let stale = |then: Instant| then.elapsed().as_secs_f64() > REACTOR_CUT_REFRESH_S;
    if picture.page != page || picture.drawn.is_none_or(stale) {
        let image = cuts_image(&view.run, &view.shape, page);
        let how = egui::TextureOptions::LINEAR;
        match &mut picture.texture {
            Some(texture) => texture.set(image, how),
            None => {
                picture.texture = Some(context.load_texture("stellarator_cuts", image, how));
            }
        }
        picture.page = page;
        picture.drawn = Some(Instant::now());
    }
    let Some(texture) = &picture.texture else {
        return;
    };
    let pressed = egui::Window::new("The stellarator, cut across")
        .anchor(egui::Align2::RIGHT_BOTTOM, [-12.0, -12.0])
        .resizable(false)
        .collapsible(true)
        .show(context, |ui| {
            ui.set_min_height(REACTOR_STELLARATOR_PAGE_PX);
            let pressed = page_icons(ui, page);
            let high = 0.8 * REACTOR_CUT_HIGH_PX;
            let size = [2.0 * high, high];
            let area = ui
                .image(egui::load::SizedTexture::new(texture.id(), size))
                .rect;
            let font = egui::TextStyle::Body.resolve(ui.style());
            for (at, text) in [
                (area.left_top(), "Where it is tallest"),
                (area.center_top(), "A quarter of the way round"),
            ] {
                ui.painter().text(
                    at + egui::vec2(6.0, 4.0),
                    egui::Align2::LEFT_TOP,
                    text,
                    font.clone(),
                    egui::Color32::WHITE,
                );
            }
            ui.horizontal(|ui| scales(ui, page, ReactorMachine::Stellarator));
            ui.add_space(MENU_SECTION_GAP_PX);
            grid(
                ui,
                "stellarator_cut_rows",
                cut_rows(&view.run, &view.shape, page),
            );
            ui.scope(|ui| {
                ui.set_max_width((2.0 * high).max(REACTOR_CUT_NOTE_PX));
                if page == CutPage::Temperature {
                    let loads = &view.run.loads;
                    ui.label(format!(
                        "On the wall {:.2} MW/m² of neutrons and {:.2} of light and helium.",
                        loads.neutrons_w_m2 * 1.0e-6,
                        loads.wall_w_m2 * 1.0e-6
                    ));
                }
                ui.label(egui::RichText::new(page_note(page)).small().weak());
            });
            pressed
        })
        .and_then(|shown| shown.inner)
        .flatten();
    if let Some(page) = pressed {
        settings.cut_page = page;
    }
}

/// What its guard did or does, or that it was shut down, if there is either.
pub fn notice(run: &Run) -> Option<Notice> {
    let guarded = |title: String, detail: String| Notice {
        title,
        detail,
        is_protection: true,
    };
    if let Some(lost) = &run.burn.disruption {
        let is_protection = lost.is_mitigated || matches!(run.stage, Stage::Stopping(Some(_)));
        // Lost to a limit: the red banner's to say.
        let told = lost.limit.is_none() || lost.is_mitigated;
        return told.then(|| Notice {
            title: if is_protection {
                "Protection: it was shut down".into()
            } else {
                "It was shut down".into()
            },
            detail: ended_text(lost, run.stage),
            is_protection,
        });
    }
    if let Stage::Stopping(Some(limit)) = run.stage {
        return Some(guarded(
            format!("Protection: too near {}", limit.name()),
            "It is being shut down: its fuel runs down, and then it is let go.".into(),
        ));
    }
    let guard = &run.protection;
    let held: Option<(Limit, &str)> = guard
        .holds_heat
        .map(|limit| (limit, "The heating is off until it is further from it."))
        .or(guard
            .turns_down
            .map(|limit| (limit, "Its fuel is let run down until it fuses less.")));
    let (limit, detail) = held?;
    Some(guarded(
        format!("Protection: near {}", limit.name()),
        detail.into(),
    ))
}

/// The banner, while it runs and something is critical, or its guard has something to say.
pub fn stellarator_banner_system(
    mut contexts: EguiContexts,
    view: Option<Res<StellaratorView>>,
    mut said: Local<Said>,
) {
    let Some(view) = view else {
        *said = Said::default();
        return;
    };
    let now = view.run.criticals();
    show_banner(contexts.ctx_mut(), &mut said, now, notice(&view.run));
}

#[cfg(test)]
#[path = "../../tst/ui/stellarator_hud_tests.rs"]
mod tests;
