//! `experiment_14`'s second panel, at the lower right: one half of the machine, cut through, three times over. On the
//! left by temperature and beside it by pressure, of the plasma and of the machine that holds it; and then by stress, of what holds the machine together.
//!
//! The two are drawn on scales of their own: from the coils, a few degrees over absolute zero, to the plasma is
//! eight powers of ten, on which a change in either would not show. Grey is a part whose figure is not known.
//! Stress is coloured by how much of what its own steel may bear each place does, evenly from nothing to all of it: a coil's steel may bear five times what the vessel's may, and what matters is how near each is to its own limit.
//! The table has it in megapascals. It is laid out by [`reactor_strain`](crate::projects::fluids::reactor_strain).
//!
//! What each is comes from [`reactor_parts`](crate::projects::fluids::reactor_parts).

use bevy::color::ColorToPacked;
use bevy::prelude::{Color, Local, Res};
use bevy_egui::{egui, EguiContexts};
use std::sync::Arc;
use std::time::Instant;

use crate::physics_utils::plasma::constants::BOLTZMANN_J_K;
use crate::physics_utils::plasma::constants::JOULES_PER_KEV;
use crate::projects::fluids::reactor::{Burn, HeldPlasma, ReactorMachine, ReactorSettings};
use crate::projects::fluids::reactor_flow::Vessel;
use crate::projects::fluids::reactor_frame::{checks, Check, Member};
use crate::projects::fluids::reactor_parts::{struck, Harm, Loads, Part, PartState, VesselCut};
use crate::render::reactor::{heat_colour, ReactorView};
use crate::render::reactor_strain::Strained;
use crate::ui::constants::{
    MENU_SECTION_GAP_PX, REACTOR_CUT_BAR_PX, REACTOR_CUT_BLANK_SRGB, REACTOR_CUT_HIGH_PX,
    REACTOR_CUT_MACHINE_SRGB, REACTOR_CUT_OVER_SRGB, REACTOR_CUT_PLASMA_MOST,
    REACTOR_CUT_PRESSURES_PA, REACTOR_CUT_REFRESH_S, REACTOR_CUT_TEMPERATURES_K,
    REACTOR_CUT_UNKNOWN_SRGB,
};
use crate::ui::reactor_hud::million_degrees;

/// A temperature in `°C`, as the panel writes it.
pub fn celsius_text(celsius: Option<f64>) -> String {
    match celsius {
        None => "not known".into(),
        Some(c) if c >= 1.0e6 => format!("{:.0} million °C", c * 1.0e-6),
        Some(c) => format!("{c:.0} °C"),
    }
}

/// A pressure in pascals, in the unit that suits it.
pub fn pressure_text(pascals: Option<f64>) -> String {
    match pascals {
        None => "—".into(),
        Some(p) if p >= 1.0e6 => format!("{:.1} MPa", p * 1.0e-6),
        Some(p) if p >= 1.0e3 => format!("{:.0} kPa", p * 1.0e-3),
        Some(p) => format!("{p:.1} Pa"),
    }
}

/// Where `value` is between `least` and `most` by powers of ten, `0` to `1`.
fn by_powers(value: f64, (least, most): (f64, f64)) -> f64 {
    ((value.max(least) / least).ln() / (most / least).ln()).clamp(0.0, 1.0)
}

/// The machine's colour at `share` of its scale.
pub fn machine_colour(share: f64) -> egui::Color32 {
    let stops = &REACTOR_CUT_MACHINE_SRGB;
    let place = share.clamp(0.0, 1.0) * (stops.len() - 1) as f64;
    let k = (place as usize).min(stops.len() - 2);
    let t = place - k as f64;
    let [r, g, b] = std::array::from_fn(|i| {
        (f64::from(stops[k][i]) * (1.0 - t) + f64::from(stops[k + 1][i]) * t).round() as u8
    });
    egui::Color32::from_rgb(r, g, b)
}

/// The plasma's colour at `share` of its scale: that of the cut in the scene.
pub fn plasma_colour(share: f64) -> egui::Color32 {
    let [r, g, b, _] = heat_colour(share);
    let [r, g, b, _] = Color::linear_rgb(r, g, b).to_srgba().to_u8_array();
    egui::Color32::from_rgb(r, g, b)
}

fn grey([r, g, b]: [u8; 3]) -> egui::Color32 {
    egui::Color32::from_rgb(r, g, b)
}

/// A part's two colours, by temperature and by pressure.
fn part_colours(state: PartState) -> [egui::Color32; 2] {
    let unknown = grey(REACTOR_CUT_UNKNOWN_SRGB);
    [
        state.temperature_c.map_or(unknown, |c| {
            machine_colour(by_powers(c + 273.15, REACTOR_CUT_TEMPERATURES_K))
        }),
        state.pressure_pa.map_or(unknown, |p| {
            machine_colour(by_powers(p, REACTOR_CUT_PRESSURES_PA))
        }),
    ]
}

/// The most on the plasma's two scales: `°C` and pascals.
fn plasma_most(machine: ReactorMachine) -> (f64, f64) {
    match machine {
        ReactorMachine::Iter
        | ReactorMachine::Own
        | ReactorMachine::Large
        | ReactorMachine::Largest => REACTOR_CUT_PLASMA_MOST[0],
        ReactorMachine::Sparc => REACTOR_CUT_PLASMA_MOST[1],
    }
}

/// For each square of `cut`, the share of `held`'s plasma further in than it, or `NAN` outside.
pub fn plasma_squares(cut: &VesselCut, held: &HeldPlasma) -> Vec<f32> {
    let vessel = Vessel::of(held.equilibrium.machine());
    let edge = &held.surfaces[held.surfaces.len() - 1];
    let reach = |pick: fn(&(f64, f64)) -> f64| {
        edge.iter()
            .map(pick)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
                (low.min(v), high.max(v))
            })
    };
    let (r_reach, z_reach) = (reach(|p| p.0), reach(|p| p.1));
    let mut squares = vec![f32::NAN; cut.parts.len()];
    for row in 0..cut.high {
        for column in 0..cut.wide {
            let (r, z) = vessel.place(VesselCut::place_m(column, row));
            let near = r >= r_reach.0 && r <= r_reach.1 && z >= z_reach.0 && z <= z_reach.1;
            if near && held.equilibrium.contains(r, z) {
                let inside = held.inside_at(held.equilibrium.normalised_flux(r, z));
                squares[row * cut.wide + column] = inside as f32;
            }
        }
    }
    squares
}

/// The picture: `cut` by temperature, turned about so its axis is in the middle, and beside it by pressure.
/// `inside` is [`plasma_squares`].
pub fn cut_image(
    (machine, burn, held): (ReactorMachine, &Burn, &HeldPlasma),
    cut: &VesselCut,
    inside: &[f32],
    loads: &Loads,
) -> egui::ColorImage {
    let discharge = &burn.discharge;
    let kev = burn.kev;
    let (hottest, hardest) = plasma_most(machine);
    let vessel = Vessel::of(&discharge.machine);
    let blank = grey(REACTOR_CUT_BLANK_SRGB);
    let ends: Vec<(f64, f64)> = held
        .legs
        .iter()
        .filter_map(|leg| leg.last().copied())
        .collect();
    let known: Vec<(Part, [egui::Color32; 2])> = Part::NAMED
        .into_iter()
        .map(|part| (part, part_colours(loads.state(part))))
        .collect();
    let unknown = [grey(REACTOR_CUT_UNKNOWN_SRGB); 2];
    // The faces have no pressure of their own: they are drawn as what is behind them.
    let behind = |part: Part| match part {
        Part::FirstWall => Part::Blanket,
        Part::Target | Part::Carrier => Part::Divertor,
        other => other,
    };
    let of = |part: Part| {
        let part = if part == Part::Carrier {
            Part::Divertor
        } else {
            part
        };
        known.iter().find(|k| k.0 == part).map_or(unknown, |k| k.1)
    };
    let mut image = egui::ColorImage::new([2 * cut.wide, cut.high], blank);
    for row in 0..cut.high {
        for column in 0..cut.wide {
            let k = row * cut.wide + column;
            let share = f64::from(inside[k]);
            let [heat, push] = if share.is_nan() {
                let Some(part) = cut.parts[k] else {
                    continue;
                };
                let mut heat = of(part)[0];
                if let (Part::Target, Some(peak)) = (part, loads.state(part).temperature_c) {
                    let (r, z) = vessel.place(VesselCut::place_m(column, row));
                    let falls = ends
                        .iter()
                        .map(|end| struck((r - end.0).hypot(z - end.1), vessel.across))
                        .fold(0.0, f64::max);
                    let here = loads.target_edge_c + falls * (peak - loads.target_edge_c);
                    heat = part_colours(PartState {
                        temperature_c: Some(here),
                        pressure_pa: None,
                    })[0];
                }
                [heat, of(behind(part))[1]]
            } else {
                let degrees = million_degrees(discharge.temperature_at_kev(kev, share)) * 1.0e6;
                [
                    plasma_colour(degrees / hottest),
                    plasma_colour(discharge.pressure_at_pa(burn.heat, share) / hardest),
                ]
            };
            image.pixels[row * 2 * cut.wide + cut.wide - 1 - column] = heat;
            image.pixels[row * 2 * cut.wide + cut.wide + column] = push;
        }
    }
    image
}

/// `cut` by how much of what its steel may bear each place does, its axis on the left. `strained` is [`strained_squares`](crate::projects::fluids::reactor_strain::strained_squares), or empty while it is not known.
pub fn stress_image(cut: &VesselCut, strained: &[f32]) -> egui::ColorImage {
    let pixels = cut.parts.iter().enumerate().map(|(k, part)| {
        let share = strained.get(k).copied().unwrap_or(f32::NAN);
        match part {
            None => grey(REACTOR_CUT_BLANK_SRGB),
            Some(_) if share.is_nan() => grey(REACTOR_CUT_UNKNOWN_SRGB),
            Some(_) if share > 1.0 => grey(REACTOR_CUT_OVER_SRGB),
            Some(_) => machine_colour(f64::from(share)),
        }
    });
    egui::ColorImage {
        size: [cut.wide, cut.high],
        pixels: pixels.collect(),
    }
}

/// The hardest any of `members` is strained for what it may bear, as the panel writes it.
fn stress_text(checks: &[Check], members: &[Member]) -> String {
    checks
        .iter()
        .filter(|check| members.contains(&check.member))
        .max_by(|a, b| a.used().total_cmp(&b.used()))
        .map_or("—".into(), |check| {
            format!(
                "{:.0} of {:.0} MPa",
                check.most_pa * 1.0e-6,
                check.may_pa * 1.0e-6
            )
        })
}

/// The table under the picture: a part, whether it is harmed, its temperature, its pressure, and the hardest it is strained, of what `checks` has.
pub fn cut_rows(burn: &Burn, loads: &Loads, harm: &[Harm], checks: &[Check]) -> Vec<[String; 4]> {
    let discharge = &burn.discharge;
    let kev = burn.kev;
    let middle = discharge.temperature_at_kev(kev, 0.0) * JOULES_PER_KEV / BOLTZMANN_J_K;
    let gone = burn.disruption.is_some_and(|d| d.is_over());
    let mut rows = vec![if gone {
        ["Plasma's middle", "no plasma", "—", "—"].map(String::from)
    } else {
        [
            "Plasma's middle".to_string(),
            celsius_text(Some(middle)),
            pressure_text(Some(discharge.pressure_at_pa(burn.heat, 0.0))),
            "—".into(),
        ]
    }];
    rows.extend(Part::NAMED.into_iter().map(|part| {
        let state = loads.state(part);
        let harmed = harm.iter().any(|h| h.part() == part);
        [
            format!("{}{}", part.label(), if harmed { " (harmed)" } else { "" }),
            celsius_text(state.temperature_c),
            pressure_text(state.pressure_pa),
            match part {
                Part::ToroidalCoil => stress_text(checks, &[Member::Coils]),
                Part::Vessel => stress_text(checks, &[Member::InnerWall]),
                Part::Divertor => stress_text(checks, &[Member::Carrier, Member::Struts]),
                _ => "—".into(),
            },
        ]
    }));
    for (label, member) in [
        ("Coils' inner legs", Member::InnerLegs),
        ("Braces between coils", Member::Braces),
    ] {
        if checks.iter().any(|check| check.member == member) {
            // They are as cold as the coils they are part of, or stand between.
            rows.push([
                label.into(),
                celsius_text(loads.state(Part::ToroidalCoil).temperature_c),
                "—".into(),
                stress_text(checks, &[member]),
            ]);
        }
    }
    rows
}

/// A scale: its colours, and what its two ends are.
fn scale_bar(
    ui: &mut egui::Ui,
    name: &str,
    (least, most): (String, String),
    colour: fn(f64) -> egui::Color32,
) {
    ui.label(egui::RichText::new(name).small());
    ui.label(egui::RichText::new(least).small());
    let [wide, high] = REACTOR_CUT_BAR_PX;
    let (response, painter) = ui.allocate_painter(egui::vec2(wide, high), egui::Sense::hover());
    let area = response.rect;
    let pieces = 32;
    for k in 0..pieces {
        let across = area.width() / pieces as f32;
        let from = area.left() + k as f32 * across;
        let piece = egui::Rect::from_min_max(
            egui::pos2(from, area.top()),
            egui::pos2(from + across + 0.5, area.bottom()),
        );
        painter.rect_filled(piece, 0.0, colour((k as f64 + 0.5) / pieces as f64));
    }
    ui.label(egui::RichText::new(most).small());
}

/// The picture as it was last drawn.
#[derive(Default)]
pub struct CutPicture {
    texture: Option<egui::TextureHandle>,
    /// The field `inside` was worked out for.
    held: Option<Arc<HeldPlasma>>,
    inside: Vec<f32>,
    /// The picture by stress, and the loads it is of.
    stress: Option<egui::TextureHandle>,
    strained: Option<Arc<Strained>>,
    drawn: Option<Instant>,
}

/// The panel, lower right, while the reactor runs and its settings show it.
pub fn reactor_cutaway_system(
    mut contexts: EguiContexts,
    view: Option<Res<ReactorView>>,
    settings: Option<Res<ReactorSettings>>,
    mut picture: Local<CutPicture>,
) {
    let (Some(view), Some(settings)) = (view, settings) else {
        *picture = CutPicture::default();
        return;
    };
    let Some(cut) = view.cut.as_ref().filter(|_| settings.show_cutaway) else {
        return;
    };
    let loads = &view.loads;
    let context = contexts.ctx_mut();
    let picture = &mut *picture;
    let due = picture
        .drawn
        .is_none_or(|then| then.elapsed().as_secs_f64() > REACTOR_CUT_REFRESH_S);
    if due {
        if !picture
            .held
            .as_ref()
            .is_some_and(|held| Arc::ptr_eq(held, &view.held))
        {
            picture.inside = plasma_squares(cut, &view.held);
            picture.held = Some(view.held.clone());
        }
        let image = cut_image(
            (view.settings.machine, &view.burn, &view.held),
            cut,
            &picture.inside,
            loads,
        );
        match &mut picture.texture {
            Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
            None => {
                picture.texture =
                    Some(context.load_texture("reactor_cut", image, egui::TextureOptions::LINEAR));
            }
        }
        let found = &view.strain.found;
        let same = match (&picture.strained, found) {
            (Some(was), Some(is)) => Arc::ptr_eq(was, is),
            (None, None) => true,
            _ => false,
        };
        if picture.stress.is_none() || !same {
            let squares = found.as_ref().map_or(&[][..], |found| &found.squares);
            let image = stress_image(cut, squares);
            let how = egui::TextureOptions::LINEAR;
            picture.stress = Some(context.load_texture("reactor_cut_stress", image, how));
            picture.strained.clone_from(found);
        }
        picture.drawn = Some(Instant::now());
    }
    let (Some(texture), Some(stress)) = (&picture.texture, &picture.stress) else {
        return;
    };
    egui::Window::new("The machine, cut through")
        .anchor(egui::Align2::RIGHT_BOTTOM, [-12.0, -12.0])
        .resizable(false)
        .collapsible(true)
        .show(context, |ui| {
            let wide = REACTOR_CUT_HIGH_PX * 2.0 * cut.wide as f32 / cut.high as f32;
            let [area, strained_area] = ui
                .horizontal(|ui| {
                    [(texture, wide), (stress, 0.5 * wide)].map(|(texture, wide)| {
                        let size = [wide, REACTOR_CUT_HIGH_PX];
                        ui.image(egui::load::SizedTexture::new(texture.id(), size))
                            .rect
                    })
                })
                .inner;
            let font = egui::TextStyle::Body.resolve(ui.style());
            let bright = egui::Color32::WHITE;
            let painter = ui.painter();
            painter.text(
                area.left_top() + egui::vec2(6.0, 4.0),
                egui::Align2::LEFT_TOP,
                "Temperature",
                font.clone(),
                bright,
            );
            painter.text(
                area.right_top() + egui::vec2(-6.0, 4.0),
                egui::Align2::RIGHT_TOP,
                "Pressure",
                font.clone(),
                bright,
            );
            painter.text(
                strained_area.right_top() + egui::vec2(-6.0, 4.0),
                egui::Align2::RIGHT_TOP,
                "Stress",
                font,
                bright,
            );
            let (hottest, hardest) = plasma_most(view.settings.machine);
            let (cold, hot) = REACTOR_CUT_TEMPERATURES_K;
            let (soft, hard) = REACTOR_CUT_PRESSURES_PA;
            let heat = |kelvin: f64| celsius_text(Some(kelvin - 273.15));
            let push = |pascals: f64| pressure_text(Some(pascals));
            egui::Grid::new("reactor_cut_scales")
                .num_columns(12)
                .show(ui, |ui| {
                    let zero = || "0".to_string();
                    let most = celsius_text(Some(hottest));
                    scale_bar(ui, "Plasma", (zero(), most), plasma_colour);
                    scale_bar(ui, "Plasma", (zero(), push(hardest)), plasma_colour);
                    ui.end_row();
                    scale_bar(ui, "Machine", (heat(cold), heat(hot)), machine_colour);
                    scale_bar(ui, "Machine", (push(soft), push(hard)), machine_colour);
                    let ends = ("0".into(), "its limit".into());
                    scale_bar(ui, "Stress", ends, machine_colour);
                    ui.end_row();
                });
            ui.add_space(MENU_SECTION_GAP_PX);
            let sway = picture.strained.as_deref().map(|found| &found.sway);
            let checks = match view.settings.machine {
                ReactorMachine::Sparc => Vec::new(),
                _ => checks(&view.settings.tokamak(), sway),
            };
            egui::Grid::new("reactor_cut_rows")
                .num_columns(4)
                .striped(true)
                .show(ui, |ui| {
                    for row in cut_rows(&view.burn, loads, &view.harm, &checks) {
                        for cell in row {
                            ui.label(cell);
                        }
                        ui.end_row();
                    }
                });
            ui.label(format!(
                "On the wall {:.2} MW/m² of neutrons and {:.2} of light; on the divertor's plates {:.1}.",
                loads.neutrons_w_m2 * 1.0e-6,
                loads.wall_w_m2 * 1.0e-6,
                loads.target_w_m2 * 1.0e-6
            ));
            let note = match view.settings.machine {
                ReactorMachine::Iter => {
                    "A coil's pressure is its own field's. The plates' heat is set to what they are \
                     designed for at 500 MW."
                }
                ReactorMachine::Own => {
                    "Drawn in ITER's vessel, a little larger. Its blanket is molten salt; its plates and its vessel are cooled as ITER's. A coil's pressure is its own field's."
                }
                ReactorMachine::Large | ReactorMachine::Largest => {
                    "Drawn in ITER's vessel, larger round and little larger across. Its blanket is molten salt; its plates and its vessel are cooled as ITER's. A coil's pressure is its own field's."
                }
                ReactorMachine::Sparc => {
                    "Drawn in ITER's vessel. Its plates have no water: they soak up the heat of a shot, \
                     which lasts 10 s, and go on warming here."
                }
            };
            ui.label(egui::RichText::new(note).small().weak());
            let note = match view.settings.machine {
                ReactorMachine::Sparc => "What SPARC's coils and vessel bear is not known.",
                _ => {
                    "Stress: the coils' as they are pushed now; the vessel's inner wall and what carries the divertor as they would be if the plasma were lost now. Red is more than its steel may bear; grey is not worked out."
                }
            };
            ui.label(egui::RichText::new(note).small().weak());
        });
}

#[cfg(test)]
#[path = "../../tst/ui/reactor_cutaway_tests.rs"]
mod tests;
