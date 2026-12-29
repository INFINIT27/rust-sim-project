//! `experiment_14`'s charts: what its plasma has done since it started. Small in the panel, and enlarged over the whole window when asked: all of them together or one alone, with lines across at
//! round values, the time along the bottom, and under the pointer every figure of that moment. A chart's title says what it is of.

use bevy::prelude::{DetectChangesMut, Res, ResMut, Resource};
use bevy_egui::{egui, EguiContexts};

use crate::input::menu::MenuState;
use crate::projects::fluids::reactor::{History, Moment};
use crate::render::reactor::ReactorView;
use crate::render::stellarator::StellaratorView;
use crate::ui::constants::{
    REACTOR_BIG_CHARTS_PX, REACTOR_CHART_PX, REACTOR_GAIN_TOP, REACTOR_KEY_SRGB, REACTOR_LINE_SRGB,
    REACTOR_SCALE_TEXT,
};
use crate::ui::reactor_banner::REACTOR_BANNER;
use crate::ui::reactor_hud::{mass_text, million_degrees, power_text};

/// One line of a chart.
#[derive(Clone, Copy)]
pub struct Line {
    /// Its name.
    pub name: &'static str,
    /// Its colour.
    pub srgb: [u8; 3],
    /// Its height at a moment.
    pub height: fn(&Moment) -> f64,
}

/// A chart: lines by one scale.
#[derive(Clone, Copy)]
pub struct Chart {
    /// What it is of.
    pub title: &'static str,
    /// What that means, and what to look for.
    pub about: &'static str,
    /// Its lines.
    pub lines: &'static [Line],
    /// The most it shows.
    pub most: f64,
    /// A height, in words.
    pub text: fn(f64) -> String,
}

const fn line(name: &'static str, srgb: [u8; 3], height: fn(&Moment) -> f64) -> Line {
    Line { name, srgb, height }
}

/// All of them, the mass last: the panel has that elsewhere.
pub const CHARTS: [Chart; 5] = [
    Chart {
        title: "Power",
        about: "What fusion makes, and what is put in to heat the plasma and to push its current. It pays only while the first is far over the second.",
        lines: &[
            line("from fusion", REACTOR_LINE_SRGB[0], |m| m.fusion_w),
            line("put in", REACTOR_LINE_SRGB[1], |m| m.put_in_w),
        ],
        most: f64::INFINITY,
        text: power_text,
    },
    Chart {
        title: "Temperature in the middle",
        about: "The ions are what fuses. The electrons are warmed first by the helium, and lose heat as light. Small steps down are the core's crashes.",
        lines: &[
            line("ions", REACTOR_LINE_SRGB[2], |m| million_degrees(m.ions_kev)),
            line("electrons", REACTOR_LINE_SRGB[3], |m| million_degrees(m.electrons_kev)),
        ],
        most: f64::INFINITY,
        text: |degrees| format!("{degrees:.0} million °C"),
    },
    Chart {
        title: "Gain Q",
        about: "The power from fusion over what is put in. At 1 it gives back what it takes; a power plant needs several times that. Nothing is shown while it is not heated.",
        lines: &[line("Q", REACTOR_LINE_SRGB[3], Moment::gain)],
        most: REACTOR_GAIN_TOP,
        text: |q| format!("{q:.1}"),
    },
    Chart {
        title: "Current in the plasma",
        about: "It makes the field that holds the plasma in. It is brought up at the start and down at the end; a sudden fall is a disruption.",
        lines: &[line("Current", REACTOR_LINE_SRGB[3], |m| m.current_a * 1.0e-6)],
        most: f64::INFINITY,
        text: |megaamperes| format!("{megaamperes:.1} MA"),
    },
    Chart {
        title: "Mass",
        about: "What is in the plasma. Each step up is a pellet. Helium is fusion's ash: if it goes on rising, the pumps do not keep up.",
        lines: &[
            line("Deuterium", REACTOR_KEY_SRGB[0], |m| m.masses_kg[0]),
            line("Tritium", REACTOR_KEY_SRGB[1], |m| m.masses_kg[1]),
            line("Helium", REACTOR_KEY_SRGB[2], |m| m.masses_kg[2]),
        ],
        most: f64::INFINITY,
        text: mass_text,
    },
];

/// Which of [`CHARTS`] is the mass.
pub const MASS: usize = 4; // ALGORITHM CONSTANT: its place in the list above

/// Which of them is the current.
const CURRENT: usize = 3; // ALGORITHM CONSTANT: its place in the list above

/// Those there are of a machine: a stellarator has no current to chart.
pub fn charted(is_stellarator: bool) -> impl Iterator<Item = usize> {
    (0..CHARTS.len()).filter(move |k| !(is_stellarator && *k == CURRENT))
}

/// What is enlarged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enlarged {
    /// All of them, side by side.
    All,
    /// One of [`CHARTS`] alone.
    One(usize),
}

/// Whether the charts are enlarged, and where in them the pointer is.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct ReactorCharts {
    /// What is enlarged. `None`: nothing.
    pub open: Option<Enlarged>,
    /// How far along the time the pointer is, from `0` to `1`.
    pub along: Option<f64>,
}

/// `history` as `lines` in a unit square, time to the right and each up from nothing, all by one scale. And the
/// height at the top: the highest there is, or `most` if that is less, which what is above is held to.
pub fn chart_lines(history: &History, lines: &[Line], most: f64) -> (Vec<Vec<[f32; 2]>>, f64) {
    let points = history.points();
    let top = points
        .iter()
        .flat_map(|p| lines.iter().map(move |line| (line.height)(p)))
        .fold(f64::MIN_POSITIVE, f64::max)
        .min(most);
    let (first, last) = spans_s(history);
    let span = (last - first).max(f64::MIN_POSITIVE);
    let drawn = lines
        .iter()
        .map(|line| {
            points
                .iter()
                .map(|p| {
                    let up = ((line.height)(p) / top).clamp(0.0, 1.0);
                    [((p.time_s - first) / span) as f32, up as f32]
                })
                .collect()
        })
        .collect();
    (drawn, top)
}

/// When `history` begins and ends.
fn spans_s(history: &History) -> (f64, f64) {
    let points = history.points();
    (
        points.first().map_or(0.0, |p| p.time_s),
        points.last().map_or(0.0, |p| p.time_s),
    )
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

/// Round values from `from` to `to`, `most` of them or fewer: by ones, twos or fives of a power of ten.
pub fn round_values(from: f64, to: f64, most: usize) -> Vec<f64> {
    let span = to - from;
    if !span.is_finite() || span <= 0.0 || most == 0 {
        return Vec::new();
    }
    let least = span / most as f64;
    let ten = 10.0_f64.powf(least.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|by| by * ten)
        .find(|step| *step >= least * (1.0 - 1.0e-9))
        .unwrap_or(10.0 * ten);
    let first = (from / step - 1.0e-9).ceil();
    (0..=most)
        .map(|k| (first + k as f64) * step)
        .filter(|v| *v <= to + 1.0e-9 * step)
        .collect()
}

/// A time since the start, in minutes if the last there is, `to_s`, is ten or more: one unit for all of them.
pub fn time_text(seconds: f64, to_s: f64) -> String {
    if to_s < 600.0 {
        format!("{seconds:.0} s")
    } else {
        // Halves of a minute at times; no more than that is written.
        let minutes = (seconds / 60.0 * 10.0).round() / 10.0;
        format!("{minutes} min")
    }
}

fn colour([r, g, b]: [u8; 3]) -> egui::Color32 {
    egui::Color32::from_rgb(r, g, b)
}

fn dot(ui: &mut egui::Ui, srgb: [u8; 3]) {
    let (dot, painter) = ui.allocate_painter(egui::vec2(8.0, 8.0), egui::Sense::hover());
    painter.circle_filled(dot.rect.center(), 4.0, colour(srgb));
}

/// A chart's title, its lines' names and what is at its top.
fn heading(ui: &mut egui::Ui, chart: &Chart, top: f64, is_big: bool) {
    ui.horizontal(|ui| {
        let sized = |text: egui::RichText| if is_big { text } else { text.small() };
        let title = egui::RichText::new(chart.title);
        let title = if is_big { title.strong() } else { title };
        ui.label(sized(title)).on_hover_text(chart.about);
        // One line is what the title says.
        if chart.lines.len() > 1 {
            for line in chart.lines {
                dot(ui, line.srgb);
                ui.label(sized(egui::RichText::new(line.name)));
            }
        }
        // Beside the title, as in the chart a line would run through it.
        let said = format!("{} at the top", (chart.text)(top));
        ui.label(sized(egui::RichText::new(said)).weak());
    });
}

/// The lines of `chart` in `area`.
fn draw_lines(painter: &egui::Painter, area: egui::Rect, chart: &Chart, drawn: &[Vec<[f32; 2]>]) {
    let above = (0..chart.lines.len()).rev();
    for ((points, line), above) in drawn.iter().zip(chart.lines).zip(above) {
        let points = points
            .iter()
            .map(|p| {
                egui::pos2(
                    area.left() + p[0] * area.width(),
                    area.bottom() - p[1] * area.height(),
                )
            })
            .collect();
        painter.add(egui::Shape::line(
            points,
            // Wider under others, to show where they are the same.
            egui::Stroke::new(2.0 + above as f32, colour(line.srgb)),
        ));
    }
}

/// `chart` as the panel has it. Whether it was clicked.
pub fn small_chart(ui: &mut egui::Ui, history: &History, chart: &Chart) -> bool {
    let (drawn, top) = chart_lines(history, chart.lines, chart.most);
    heading(ui, chart, top, false);
    let [wide, high] = REACTOR_CHART_PX;
    let (response, painter) = ui.allocate_painter(egui::vec2(wide, high), egui::Sense::click());
    let area = response.rect.shrink(3.0);
    painter.rect_filled(response.rect, 3.0, egui::Color32::from_black_alpha(90));
    draw_lines(&painter, area, chart, &drawn);
    let clicked = response.clicked();
    let Some(pointer) = response.hover_pos() else {
        return clicked;
    };
    let along = f64::from((pointer.x - area.left()) / area.width());
    if let Some(moment) = moment_at(history, along) {
        let faint = ui.visuals().weak_text_color();
        painter.vline(pointer.x, area.y_range(), egui::Stroke::new(1.0_f32, faint));
        response.on_hover_ui_at_pointer(|ui| {
            ui.label(format!("{:.1} s", moment.time_s));
            for line in chart.lines {
                ui.label(format!(
                    "{}: {}",
                    line.name,
                    (chart.text)((line.height)(moment))
                ));
            }
            ui.weak("Click to enlarge");
        });
    }
    clicked
}

/// Every figure of `moment`, those of `first` first and brighter.
fn moment_table(ui: &mut egui::Ui, moment: &Moment, first: usize) {
    ui.strong(format!("At {:.1} s", moment.time_s));
    egui::Grid::new("reactor_moment")
        .num_columns(3)
        .min_col_width(8.0)
        .show(ui, |ui| {
            let others = (0..CHARTS.len()).filter(|k| *k != first);
            for k in std::iter::once(first).chain(others) {
                let chart = &CHARTS[k];
                for line in chart.lines {
                    dot(ui, line.srgb);
                    let name = if chart.lines.len() > 1 {
                        format!("{}, {}", chart.title, line.name)
                    } else {
                        chart.title.to_string()
                    };
                    let value = (chart.text)((line.height)(moment));
                    if k == first {
                        ui.strong(name);
                        ui.strong(value);
                    } else {
                        ui.label(name);
                        ui.label(value);
                    }
                    ui.end_row();
                }
            }
        });
}

/// The `k`th chart, `size` large, with its scales. Where along it the pointer is, and whether it was clicked.
fn big_chart(
    ui: &mut egui::Ui,
    history: &History,
    k: usize,
    size: egui::Vec2,
    along: Option<f64>,
) -> (Option<f64>, bool) {
    let chart = &CHARTS[k];
    let (drawn, top) = chart_lines(history, chart.lines, chart.most);
    let mut found = (None, false);
    ui.vertical(|ui| {
        heading(ui, chart, top, true);
        let high = (size.y - ui.text_style_height(&egui::TextStyle::Body) - 10.0).max(40.0);
        let (response, painter) =
            ui.allocate_painter(egui::vec2(size.x, high), egui::Sense::click());
        painter.rect_filled(response.rect, 3.0, egui::Color32::from_black_alpha(110));
        let [left, below, ..] = REACTOR_BIG_CHARTS_PX;
        let area = egui::Rect::from_min_max(
            response.rect.min + egui::vec2(left, 8.0),
            response.rect.max - egui::vec2(12.0, below),
        );
        let faint = ui.visuals().weak_text_color();
        let hair = egui::Stroke::new(1.0_f32, faint.gamma_multiply(0.3));
        let ink = ui.visuals().text_color();
        let mut font = egui::TextStyle::Small.resolve(ui.style());
        font.size *= REACTOR_SCALE_TEXT;
        let empty = history.points().len() < 2;
        for value in round_values(0.0, if empty { 0.0 } else { top }, 6) {
            let y = area.bottom() - (value / top) as f32 * area.height();
            painter.hline(area.x_range(), y, hair);
            let at = egui::pos2(area.left() - 6.0, y);
            painter.text(
                at,
                egui::Align2::RIGHT_CENTER,
                if value == 0.0 {
                    "0".into()
                } else {
                    (chart.text)(value)
                },
                font.clone(),
                ink,
            );
        }
        let (from_s, to_s) = spans_s(history);
        let unit_s = if to_s < 600.0 { 1.0 } else { 60.0 };
        for time in round_values(from_s / unit_s, to_s / unit_s, 6) {
            let time_s = time * unit_s;
            let x = area.left() + ((time_s - from_s) / (to_s - from_s)) as f32 * area.width();
            painter.vline(x, area.y_range(), hair);
            let at = egui::pos2(x, area.bottom() + 4.0);
            painter.text(
                at,
                egui::Align2::CENTER_TOP,
                time_text(time_s, to_s),
                font.clone(),
                ink,
            );
        }
        draw_lines(&painter, area, chart, &drawn);
        found.1 = response.clicked();
        if let Some(pointer) = response.hover_pos() {
            let here = (pointer.x - area.left()) / area.width();
            found.0 = Some(f64::from(here.clamp(0.0, 1.0)));
        }
        // The same moment in each chart, whichever the pointer is in.
        let Some(moment) = found
            .0
            .or(along)
            .and_then(|along| moment_at(history, along))
        else {
            return;
        };
        let span_s = (to_s - from_s).max(f64::MIN_POSITIVE);
        let x = area.left() + ((moment.time_s - from_s) / span_s) as f32 * area.width();
        painter.vline(x, area.y_range(), egui::Stroke::new(1.0_f32, faint));
        for line in chart.lines {
            let up = ((line.height)(moment) / top).clamp(0.0, 1.0) as f32;
            let at = egui::pos2(x, area.bottom() - up * area.height());
            painter.circle(
                at,
                4.0,
                colour(line.srgb),
                egui::Stroke::new(2.0_f32, egui::Color32::BLACK),
            );
        }
        if found.0.is_some() {
            response.on_hover_ui_at_pointer(|ui| moment_table(ui, moment, k));
        }
    });
    found
}

/// How many charts side by side, and how many rows of them, for `count` in a space so much wider than it is high.
pub fn laid_out(count: usize, wider: f32) -> (usize, usize) {
    let columns = if count < 2 || wider < 1.0 { 1 } else { 2 };
    (columns, count.div_ceil(columns))
}

/// The charts over the whole window, while they are enlarged.
pub fn reactor_charts_system(
    mut contexts: EguiContexts,
    view: Option<Res<ReactorView>>,
    bent: Option<Res<StellaratorView>>,
    menu: Option<Res<MenuState>>,
    mut charts: ResMut<ReactorCharts>,
) {
    let tokamaks = view.as_ref().map(|view| &view.history);
    let Some(history) = tokamaks.or(bent.as_ref().map(|view| &view.history)) else {
        if charts.open.is_some() {
            *charts = ReactorCharts::default();
        }
        return;
    };
    let Some(open) = charts.open else {
        return;
    };
    // The menu would be behind them.
    if menu.is_some_and(|menu| menu.is_open()) {
        return;
    }
    let context = contexts.ctx_mut();
    let [_, _, edge, apart] = REACTOR_BIG_CHARTS_PX;
    let mut room = context.screen_rect().shrink(edge);
    // Under the banner, while there is one: what it says is not to be missed.
    let banner = egui::Id::new(REACTOR_BANNER);
    let below = context.memory(|memory| {
        let layer = egui::LayerId::new(egui::Order::Foreground, banner);
        let shown = memory.areas().is_visible(&layer);
        shown.then(|| memory.area_rect(banner)).flatten()
    });
    if let Some(banner) = below {
        room.min.y = room.min.y.max(banner.bottom() + 8.0);
    }
    let mut next = Some(open);
    let mut along = None;
    let frame = egui::Frame::window(&context.style());
    let inside = room.size() - frame.total_margin().sum();
    egui::Area::new("reactor_charts".into())
        .order(egui::Order::Foreground)
        .fixed_pos(room.min)
        .show(context, |ui| {
            frame.show(ui, |ui| {
                ui.set_min_size(inside);
                ui.set_max_size(inside);
                ui.horizontal_wrapped(|ui| {
                    ui.heading("Over time");
                    let each = charted(bent.is_some()).map(|k| (k, &CHARTS[k]));
                    let tabs = std::iter::once((Enlarged::All, "All"))
                        .chain(each.map(|(k, chart)| (Enlarged::One(k), chart.title)));
                    for (which, name) in tabs {
                        if ui.selectable_label(open == which, name).clicked() {
                            next = Some(which);
                        }
                    }
                    if ui.button("Close").clicked() {
                        next = None;
                    }
                    ui.weak("Point at a chart to read it, at its title for what it means.");
                });
                let shown: Vec<usize> = match open {
                    Enlarged::All => charted(bent.is_some()).collect(),
                    Enlarged::One(k) => vec![k],
                };
                let left = ui.available_size();
                let (columns, rows) = laid_out(shown.len(), left.x / left.y.max(1.0));
                let each = egui::vec2(
                    (left.x - apart * (columns - 1) as f32) / columns as f32,
                    (left.y - apart * rows as f32) / rows as f32,
                );
                ui.spacing_mut().item_spacing = egui::vec2(apart, 4.0);
                for row in shown.chunks(columns) {
                    ui.horizontal_top(|ui| {
                        for &k in row {
                            let (here, clicked) = big_chart(ui, history, k, each, charts.along);
                            along = along.or(here);
                            if clicked {
                                next = Some(match open {
                                    Enlarged::All => Enlarged::One(k),
                                    Enlarged::One(_) => Enlarged::All,
                                });
                            }
                        }
                    });
                }
            });
        });
    charts.set_if_neq(ReactorCharts { open: next, along });
}

#[cfg(test)]
#[path = "../../tst/ui/reactor_charts_tests.rs"]
mod tests;
