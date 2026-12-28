//! `experiment_14`'s second panel, at the lower right: the machine cut through, on pages of one thing each, which the icons at its top turn ([`CutPage`]).
//!
//! - **Temperature** and **pressure**, of the plasma and of the machine that holds it. The two have scales of their own: from the coils, a few degrees over absolute zero, to the plasma is
//!   eight powers of ten, on which a change in either would not show. Grey is a part whose figure is not known.
//! - **Stress**, of what holds the machine together, coloured by how much of what its own steel may bear each place does, evenly from nothing to all of it: a coil's steel may bear five times what the vessel's may, and what matters is how near each is to its own limit.
//!   The table has it in megapascals. It is laid out by [`reactor_strain`](crate::projects::fluids::reactor_strain).
//! - **Magnetic field**: that of the large coils on the left, and that of all that goes round the axis on the right, by [`reactor_magnets`](crate::projects::fluids::reactor_magnets), with the machine's outlines over it.
//!
//! What each part is comes from [`reactor_parts`](crate::projects::fluids::reactor_parts).

use bevy::color::ColorToPacked;
use bevy::prelude::{Color, Local, Res, ResMut};
use bevy_egui::{egui, EguiContexts};
use std::sync::Arc;
use std::time::Instant;

use crate::physics_utils::plasma::constants::BOLTZMANN_J_K;
use crate::physics_utils::plasma::constants::JOULES_PER_KEV;
use crate::projects::fluids::constants::REACTOR_MAGNET_SHOWN_T;
use crate::projects::fluids::reactor::{
    Burn, CutPage, HeldPlasma, ReactorMachine, ReactorSettings,
};
use crate::projects::fluids::reactor_flow::Vessel;
use crate::projects::fluids::reactor_frame::{checks, Check, Member};
use crate::projects::fluids::reactor_magnets::{edges, shade};
use crate::projects::fluids::reactor_parts::{struck, Harm, Loads, Part, PartState, VesselCut};
use crate::render::reactor::{heat_colour, ReactorView};
use crate::render::reactor_magnets::{carried, field_colour, same, Mapped};
use crate::render::reactor_strain::Strained;
use crate::ui::constants::{
    MENU_SECTION_GAP_PX, REACTOR_CUT_BAR_PX, REACTOR_CUT_BLANK_SRGB, REACTOR_CUT_HIGH_PX,
    REACTOR_CUT_ICON_PX, REACTOR_CUT_MACHINE_SRGB, REACTOR_CUT_NOTE_PX, REACTOR_CUT_OVER_SRGB,
    REACTOR_CUT_PAGE_PX, REACTOR_CUT_PLASMA_MOST, REACTOR_CUT_PRESSURES_PA, REACTOR_CUT_REFRESH_S,
    REACTOR_CUT_TAB_PX, REACTOR_CUT_TEMPERATURES_K, REACTOR_CUT_UNKNOWN_SRGB,
};
use crate::ui::reactor_hud::{magnet_rows, million_degrees};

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

/// Two pictures of a half cut made one of the whole: `left` turned about, so the axis is in the middle, and `right` beside it.
pub fn halves(
    cut: &VesselCut,
    left: &[egui::Color32],
    right: &[egui::Color32],
) -> egui::ColorImage {
    let rows = left.chunks(cut.wide).zip(right.chunks(cut.wide));
    egui::ColorImage {
        size: [2 * cut.wide, cut.high],
        pixels: rows
            .flat_map(|(left, right)| left.iter().rev().chain(right).copied())
            .collect(),
    }
}

/// The colours of `cut`'s squares, by temperature and by pressure. `inside` is [`plasma_squares`].
pub fn cut_colours(
    (machine, burn, held): (ReactorMachine, &Burn, &HeldPlasma),
    cut: &VesselCut,
    inside: &[f32],
    loads: &Loads,
) -> [Vec<egui::Color32>; 2] {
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
    let mut colours = [(); 2].map(|()| vec![blank; cut.parts.len()]);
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
            colours[0][k] = heat;
            colours[1][k] = push;
        }
    }
    colours
}

/// The colours of `cut`'s squares by how much of what its steel may bear each place does. `strained` is [`strained_squares`](crate::projects::fluids::reactor_strain::strained_squares), or empty while it is not known.
pub fn stress_colours(cut: &VesselCut, strained: &[f32]) -> Vec<egui::Color32> {
    let colour = |(k, part): (usize, &Option<Part>)| {
        let share = strained.get(k).copied().unwrap_or(f32::NAN);
        match part {
            None => grey(REACTOR_CUT_BLANK_SRGB),
            Some(_) if share.is_nan() => grey(REACTOR_CUT_UNKNOWN_SRGB),
            Some(_) if share > 1.0 => grey(REACTOR_CUT_OVER_SRGB),
            Some(_) => machine_colour(f64::from(share)),
        }
    };
    cut.parts.iter().enumerate().map(colour).collect()
}

/// A magnetic field's colour at `share` of its scale: that of its surfaces in the scene.
pub fn strength_colour(share: f64) -> egui::Color32 {
    grey(field_colour(share))
}

/// The colours of `cut`'s squares by how strong a field is, `teslas` in each: grey where it is not known, and darkened along `edges`, the outlines of the machine's parts.
pub fn field_colours(teslas: &[f32], edges: &[bool]) -> Vec<egui::Color32> {
    let colour = |(&teslas, &edge): (&f32, &bool)| {
        if teslas.is_nan() {
            grey(if edge {
                REACTOR_CUT_BLANK_SRGB
            } else {
                REACTOR_CUT_UNKNOWN_SRGB
            })
        } else if edge {
            grey(field_colour(shade(f64::from(teslas))).map(|part| part / 3))
        } else {
            strength_colour(shade(f64::from(teslas)))
        }
    };
    teslas.iter().zip(edges).map(colour).collect()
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

/// The table under the picture on `page`: a part, whether it is harmed, and what the page is about: its temperature, its pressure, or the hardest it is strained, of what `checks` has. Parts without such a figure are left out. The magnetic field's is [`magnet_rows`].
pub fn cut_rows(
    page: CutPage,
    burn: &Burn,
    loads: &Loads,
    harm: &[Harm],
    checks: &[Check],
) -> Vec<[String; 2]> {
    let discharge = &burn.discharge;
    let gone = burn.disruption.is_some_and(|d| d.is_over());
    let mut rows = Vec::new();
    let plasma = match page {
        CutPage::Temperature | CutPage::Pressure if gone => Some("no plasma".into()),
        CutPage::Temperature => {
            let middle = discharge.temperature_at_kev(burn.kev, 0.0);
            Some(celsius_text(Some(middle * JOULES_PER_KEV / BOLTZMANN_J_K)))
        }
        CutPage::Pressure => Some(pressure_text(Some(
            discharge.pressure_at_pa(burn.heat, 0.0),
        ))),
        CutPage::Stress | CutPage::Field => None,
    };
    rows.extend(plasma.map(|value| ["Plasma's middle".to_string(), value]));
    let strained = |members: &[Member]| {
        checks
            .iter()
            .any(|check| members.contains(&check.member))
            .then(|| stress_text(checks, members))
    };
    rows.extend(Part::NAMED.into_iter().filter_map(|part| {
        let state = loads.state(part);
        let value = match (page, part) {
            (CutPage::Temperature, _) => celsius_text(state.temperature_c),
            (CutPage::Pressure, _) => pressure_text(Some(state.pressure_pa?)),
            (CutPage::Stress, Part::ToroidalCoil) => strained(&[Member::Coils])?,
            (CutPage::Stress, Part::Vessel) => strained(&[Member::InnerWall])?,
            (CutPage::Stress, Part::Divertor) => strained(&[Member::Carrier, Member::Struts])?,
            _ => return None,
        };
        let name = match (page, part) {
            (CutPage::Stress, Part::Vessel) => "Vessel's inner wall",
            (CutPage::Stress, Part::Divertor) => "Divertor's carriers",
            _ => part.label(),
        };
        let harmed = harm.iter().any(|h| h.part() == part);
        Some([
            format!("{name}{}", if harmed { " (harmed)" } else { "" }),
            value,
        ])
    }));
    if page == CutPage::Stress {
        for (label, member) in [
            ("Coils' inner legs", Member::InnerLegs),
            ("Braces between coils", Member::Braces),
        ] {
            rows.extend(strained(&[member]).map(|value| [label.to_string(), value]));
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

/// `page`'s icon in `area`: a thermometer, a gauge, a bar that is pulled, a horseshoe magnet.
fn icon(painter: &egui::Painter, area: egui::Rect, page: CutPage, colour: egui::Color32) {
    let line = egui::Stroke::new(1.5_f32, colour);
    // From `0` to `1` across and down.
    let at = |x: f32, y: f32| area.min + egui::vec2(x, y) * area.size();
    let arc = |middle: (f32, f32), radius: f32, from: f32, to: f32| {
        (0..=16)
            .map(|k| {
                let turn = from + (to - from) * k as f32 / 16.0;
                at(
                    middle.0 + radius * turn.cos(),
                    middle.1 + radius * turn.sin(),
                )
            })
            .collect::<Vec<_>>()
    };
    let pi = std::f32::consts::PI;
    match page {
        CutPage::Temperature => {
            let mut glass = arc((0.5, 0.17), 0.13, -pi, 0.0);
            glass.extend(arc((0.5, 0.77), 0.21, -0.29 * pi, 1.29 * pi));
            painter.add(egui::Shape::closed_line(glass, line));
            painter.circle_filled(at(0.5, 0.77), 0.11 * area.width(), colour);
            painter.line_segment([at(0.5, 0.77), at(0.5, 0.36)], line);
        }
        CutPage::Pressure => {
            let dial = arc((0.5, 0.58), 0.44, -1.2 * pi, 0.2 * pi);
            painter.add(egui::Shape::line(dial, line));
            painter.line_segment([at(0.5, 0.58), at(0.74, 0.32)], line);
            painter.circle_filled(at(0.5, 0.58), 0.08 * area.width(), colour);
        }
        CutPage::Stress => {
            let bar = egui::Rect::from_min_max(at(0.34, 0.28), at(0.66, 0.72));
            painter.rect_stroke(bar, 0.0, line);
            for (from, to) in [(0.30, 0.0), (0.70, 1.0)] {
                painter.line_segment([at(from, 0.5), at(to, 0.5)], line);
                let back = to + 0.4 * (from - to);
                painter.line_segment([at(back, 0.36), at(to, 0.5)], line);
                painter.line_segment([at(back, 0.64), at(to, 0.5)], line);
            }
        }
        CutPage::Field => {
            let mut shoe = vec![at(0.06, 0.95)];
            shoe.extend(arc((0.5, 0.48), 0.44, -pi, 0.0));
            shoe.extend([at(0.94, 0.95), at(0.68, 0.95)]);
            shoe.extend(arc((0.5, 0.48), 0.18, 0.0, -pi));
            shoe.push(at(0.32, 0.95));
            painter.add(egui::Shape::closed_line(shoe, line));
            painter.line_segment([at(0.06, 0.72), at(0.32, 0.72)], line);
            painter.line_segment([at(0.68, 0.72), at(0.94, 0.72)], line);
        }
    }
}

/// The icons that turn the pages, `now` the one that is open. The one that is pressed, if one is.
fn page_icons(ui: &mut egui::Ui, now: CutPage) -> Option<CutPage> {
    let mut pressed = None;
    ui.horizontal(|ui| {
        for page in CutPage::ALL {
            let [wide, high] = REACTOR_CUT_TAB_PX;
            let (area, response) =
                ui.allocate_exact_size(egui::vec2(wide, high), egui::Sense::click());
            let look = ui.style().interact_selectable(&response, page == now);
            let painter = ui.painter();
            if page == now || response.hovered() {
                painter.rect_filled(area, look.rounding, look.bg_fill);
            }
            let side = egui::Vec2::splat(REACTOR_CUT_ICON_PX);
            icon(
                painter,
                egui::Rect::from_center_size(area.center(), side),
                page,
                look.fg_stroke.color,
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    true,
                    page == now,
                    page.label(),
                )
            });
            if response.on_hover_text(page.label()).clicked() {
                pressed = Some(page);
            }
        }
        ui.add_space(MENU_SECTION_GAP_PX);
        ui.strong(now.label());
    });
    pressed
}

/// The picture as it was last drawn.
#[derive(Default)]
pub struct CutPicture {
    texture: Option<egui::TextureHandle>,
    /// The page it is of.
    page: CutPage,
    /// The field `inside` was worked out for.
    held: Option<Arc<HeldPlasma>>,
    inside: Vec<f32>,
    /// What the picture by stress is of, and that of the magnetic field.
    strained: Option<Arc<Strained>>,
    mapped: Option<Arc<Mapped>>,
    drawn: Option<Instant>,
}

/// The picture on `page`, if it is another than `picture` has.
fn repainted(
    picture: &mut CutPicture,
    page: CutPage,
    view: &ReactorView,
    cut: &VesselCut,
) -> Option<egui::ColorImage> {
    let turned = picture.texture.is_none() || picture.page != page;
    match page {
        CutPage::Temperature | CutPage::Pressure => {
            if !same(picture.held.as_ref(), Some(&view.held)) {
                picture.inside = plasma_squares(cut, &view.held);
                picture.held = Some(view.held.clone());
            }
            let of = (view.settings.machine, &view.burn, &*view.held);
            let [heat, push] = cut_colours(of, cut, &picture.inside, &view.loads);
            let half = if page == CutPage::Pressure {
                push
            } else {
                heat
            };
            Some(halves(cut, &half, &half))
        }
        CutPage::Stress => {
            let found = view.strain.found.as_ref();
            let new = turned || !same(picture.strained.as_ref(), found);
            new.then(|| {
                picture.strained = found.cloned();
                let half = stress_colours(cut, found.map_or(&[][..], |found| &found.squares));
                halves(cut, &half, &half)
            })
        }
        CutPage::Field => {
            let found = view.magnets.map.as_ref();
            let new = turned || !same(picture.mapped.as_ref(), found);
            new.then(|| {
                picture.mapped = found.cloned();
                let edges = edges(cut);
                let blank = vec![f32::NAN; cut.parts.len()];
                let of =
                    |teslas: Option<&Vec<f32>>| field_colours(teslas.unwrap_or(&blank), &edges);
                halves(
                    cut,
                    &of(found.map(|m| &m.squares.toroidal)),
                    &of(found.map(|m| &m.squares.poloidal)),
                )
            })
        }
    }
}

/// The scales of `page`'s colours.
fn scales(ui: &mut egui::Ui, page: CutPage, machine: ReactorMachine) {
    let (hottest, hardest) = plasma_most(machine);
    let heat = |kelvin: f64| celsius_text(Some(kelvin - 273.15));
    let push = |pascals: f64| pressure_text(Some(pascals));
    let zero = || "0".to_string();
    match page {
        CutPage::Temperature => {
            let (cold, hot) = REACTOR_CUT_TEMPERATURES_K;
            let most = celsius_text(Some(hottest));
            scale_bar(ui, "Plasma", (zero(), most), plasma_colour);
            scale_bar(ui, "Machine", (heat(cold), heat(hot)), machine_colour);
        }
        CutPage::Pressure => {
            let (soft, hard) = REACTOR_CUT_PRESSURES_PA;
            scale_bar(ui, "Plasma", (zero(), push(hardest)), plasma_colour);
            scale_bar(ui, "Machine", (push(soft), push(hard)), machine_colour);
        }
        CutPage::Stress => scale_bar(ui, "Stress", (zero(), "its limit".into()), machine_colour),
        CutPage::Field => {
            let (weak, strong) = REACTOR_MAGNET_SHOWN_T;
            let ends = (format!("{weak} T or less"), format!("{strong} T"));
            scale_bar(ui, "Strength", ends, strength_colour);
        }
    }
}

/// What is to be said of `page` for `machine`: what is drawn, and what it leaves out.
fn page_note(page: CutPage, machine: ReactorMachine) -> &'static str {
    let sparc = machine == ReactorMachine::Sparc;
    match page {
        CutPage::Temperature => match machine {
            ReactorMachine::Iter => "The plates' heat is set to what they are designed for at 500 MW.",
            ReactorMachine::Own | ReactorMachine::Large | ReactorMachine::Largest => {
                "Drawn in ITER's vessel, made larger. Its blanket is molten salt; its plates and its vessel are cooled as ITER's."
            }
            ReactorMachine::Sparc => {
                "Drawn in ITER's vessel. Its plates have no water: they soak up the heat of a shot, which lasts 10 s, and go on warming here."
            }
        },
        CutPage::Pressure => "A coil's pressure is its own field's. Grey is not known.",
        CutPage::Stress if sparc => "What SPARC's coils and vessel bear is not known.",
        CutPage::Stress => {
            "The coils' as they are pushed now; the vessel's inner wall and what carries the divertor as they would be if the plasma were lost now. Red is more than its steel may bear; grey is not worked out."
        }
        CutPage::Field if sparc => {
            "Drawn in ITER's coils. What SPARC's solenoid and rings carry is not known, so their field is grey but in the plasma. The dark lines are the machine's outlines."
        }
        CutPage::Field => {
            "Left: the large coils' field, which ends in them. Right: that of the solenoid, the ring coils and the plasma's current; grey if what they carry is not known. The dark lines are the machine's outlines."
        }
    }
}

/// The panel, lower right, while the reactor runs and its settings show it.
pub fn reactor_cutaway_system(
    mut contexts: EguiContexts,
    view: Option<Res<ReactorView>>,
    settings: Option<ResMut<ReactorSettings>>,
    mut picture: Local<CutPicture>,
) {
    let (Some(view), Some(mut settings)) = (view, settings) else {
        *picture = CutPicture::default();
        return;
    };
    let Some(cut) = view.cut.as_ref().filter(|_| settings.show_cutaway) else {
        return;
    };
    let page = settings.cut_page;
    let machine = view.settings.machine;
    let context = contexts.ctx_mut();
    let picture = &mut *picture;
    let due = picture.page != page
        || picture
            .drawn
            .is_none_or(|then| then.elapsed().as_secs_f64() > REACTOR_CUT_REFRESH_S);
    if due {
        if let Some(image) = repainted(picture, page, &view, cut) {
            let how = egui::TextureOptions::LINEAR;
            match &mut picture.texture {
                Some(texture) => texture.set(image, how),
                None => picture.texture = Some(context.load_texture("reactor_cut", image, how)),
            }
        }
        picture.page = page;
        picture.drawn = Some(Instant::now());
    }
    let Some(texture) = &picture.texture else {
        return;
    };
    let pressed = egui::Window::new("The machine, cut through")
        .anchor(egui::Align2::RIGHT_BOTTOM, [-12.0, -12.0])
        .resizable(false)
        .collapsible(true)
        .show(context, |ui| {
            ui.set_min_height(REACTOR_CUT_PAGE_PX);
            let pressed = page_icons(ui, page);
            let wide = REACTOR_CUT_HIGH_PX * 2.0 * cut.wide as f32 / cut.high as f32;
            let size = [wide, REACTOR_CUT_HIGH_PX];
            let area = ui
                .image(egui::load::SizedTexture::new(texture.id(), size))
                .rect;
            if page == CutPage::Field {
                let font = egui::TextStyle::Body.resolve(ui.style());
                for (corner, align, text) in [
                    (area.left_top(), egui::Align2::LEFT_TOP, "Large coils"),
                    (
                        area.right_top(),
                        egui::Align2::RIGHT_TOP,
                        "Solenoid, rings, plasma",
                    ),
                ] {
                    let inwards = if align == egui::Align2::LEFT_TOP { 6.0 } else { -6.0 };
                    ui.painter().text(
                        corner + egui::vec2(inwards, 4.0),
                        align,
                        text,
                        font.clone(),
                        egui::Color32::WHITE,
                    );
                }
            }
            ui.horizontal(|ui| scales(ui, page, machine));
            ui.add_space(MENU_SECTION_GAP_PX);
            let rows: Vec<[String; 2]> = if page == CutPage::Field {
                let carried = carried(&view);
                let rings = carried.as_ref().map(|c| &c.sway.rings);
                magnet_rows(&view.settings.tokamak(), rings)
                    .into_iter()
                    .map(|row| [row.label.to_string(), row.value])
                    .collect()
            } else {
                let sway = view.strain.found.as_deref().map(|found| &found.sway);
                let checks = match (page, machine) {
                    (CutPage::Stress, ReactorMachine::Sparc) => Vec::new(),
                    (CutPage::Stress, _) => checks(&view.settings.tokamak(), sway),
                    _ => Vec::new(),
                };
                cut_rows(page, &view.burn, &view.loads, &view.harm, &checks)
            };
            egui::Grid::new("reactor_cut_rows")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    for cell in rows {
                        for text in cell {
                            ui.label(text);
                        }
                        ui.end_row();
                    }
                });
            ui.scope(|ui| {
                ui.set_max_width(wide.max(REACTOR_CUT_NOTE_PX));
                if page == CutPage::Temperature {
                    let loads = &view.loads;
                    ui.label(format!(
                        "On the wall {:.2} MW/m² of neutrons and {:.2} of light; on the divertor's plates {:.1}.",
                        loads.neutrons_w_m2 * 1.0e-6,
                        loads.wall_w_m2 * 1.0e-6,
                        loads.target_w_m2 * 1.0e-6
                    ));
                }
                ui.label(egui::RichText::new(page_note(page, machine)).small().weak());
            });
            pressed
        })
        .and_then(|shown| shown.inner)
        .flatten();
    if let Some(page) = pressed {
        settings.cut_page = page;
    }
}

#[cfg(test)]
#[path = "../../tst/ui/reactor_cutaway_tests.rs"]
mod tests;
