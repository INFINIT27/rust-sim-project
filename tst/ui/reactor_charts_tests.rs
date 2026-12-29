//! Tests for [`crate::ui::reactor_charts`], `#[path]`-included into it.

use super::*;
use crate::projects::fluids::reactor::{Burn, EdgeChoice, ReactorMachine, ReactorSettings};

/// ITER from `8 keV`, a moment a second for ten.
fn ten_seconds() -> History {
    let settings = ReactorSettings {
        edge: EdgeChoice::High,
        ..ReactorSettings::default().with_machine(ReactorMachine::Iter)
    };
    let life = settings.lifecycle(840.0);
    let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
    let mut history = History::default();
    for _ in 0..10 {
        history.note(Moment::of(&burn, 50.0e6));
        burn.advance(&life, 50.0e6, 1.0);
    }
    history
}

#[test]
fn the_chart_fills_its_square() {
    let masses = CHARTS[MASS].lines;
    let empty = History::default();
    let (none, _) = chart_lines(&empty, masses, f64::INFINITY);
    assert!(moment_at(&empty, 0.5).is_none());
    assert!(none.iter().all(Vec::is_empty));
    let history = ten_seconds();
    let (lines, most) = chart_lines(&history, masses, f64::INFINITY);
    let points: Vec<[f32; 2]> = lines.concat();
    assert_eq!(points.len(), 30);
    assert!(points.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
    assert!(
        points.iter().any(|p| p[1] == 1.0),
        "the most touches the top"
    );
    assert_eq!((lines[0][0][0], lines[0][9][0]), (0.0, 1.0));
    assert!(most > 1.0e-5);
    // Held to a top, what is over it runs along it.
    let (held, top) = chart_lines(&history, masses, 0.5 * most);
    assert_eq!(top, 0.5 * most);
    assert!(held.concat().iter().all(|p| p[1] <= 1.0));
    // Under the pointer is the moment nearest to it.
    for (along, seconds) in [
        (-1.0, 0.0),
        (0.0, 0.0),
        (0.54, 5.0),
        (0.57, 5.0),
        (2.0, 9.0),
    ] {
        assert_eq!(
            moment_at(&history, along).unwrap().time_s,
            seconds,
            "{along}"
        );
    }
}

#[test]
fn the_lines_across_are_at_round_values() {
    assert_eq!(
        round_values(0.0, 487.0, 5),
        [0.0, 100.0, 200.0, 300.0, 400.0]
    );
    assert_eq!(round_values(130.0, 470.0, 6), [200.0, 300.0, 400.0]);
    assert_eq!(round_values(0.0, 10.0, 5), [0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
    for top in [3.0e-7, 0.9, 7.3, 61.0, 4.9e8] {
        let values = round_values(0.0, top, 5);
        assert!((3..=6).contains(&values.len()), "{top}: {values:?}");
        assert!(values.iter().all(|v| *v <= top));
    }
    // Of nothing, none.
    assert!(round_values(0.0, 0.0, 5).is_empty());
    assert!(round_values(0.0, f64::INFINITY, 5).is_empty());
}

#[test]
fn all_fit_side_by_side_unless_the_window_is_narrow() {
    assert_eq!(laid_out(5, 1.8), (2, 3));
    assert_eq!(laid_out(5, 0.7), (1, 5));
    assert_eq!(laid_out(1, 1.8), (1, 1));
}

#[test]
fn enlarged_they_take_the_window_and_say_what_is_under_the_pointer() {
    let history = ten_seconds();
    let context = egui::Context::default();
    let size = egui::vec2(1600.0, 900.0);
    let run = |at: Option<egui::Pos2>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events: at.map(egui::Event::PointerMoved).into_iter().collect(),
            ..Default::default()
        };
        let mut found = (None, false);
        let _ = context.run(input, |context| {
            egui::CentralPanel::default().show(context, |ui| {
                found = big_chart(ui, &history, 0, egui::vec2(1500.0, 800.0), None);
            });
        });
        found
    };
    assert_eq!(run(None), (None, false));
    // Egui knows what is where from the frame before.
    run(Some(egui::pos2(800.0, 400.0)));
    let (along, _) = run(Some(egui::pos2(800.0, 400.0)));
    assert!((0.4..0.6).contains(&along.unwrap()), "{along:?}");
}

#[test]
fn every_chart_says_what_it_is_and_the_mass_is_where_it_is_looked_for() {
    assert_eq!(CHARTS[MASS].title, "Mass");
    let history = ten_seconds();
    let last = history.points().last().unwrap();
    for chart in &CHARTS {
        assert!(chart.about.len() > 40, "{}", chart.title);
        for line in chart.lines {
            let height = (line.height)(last);
            assert!(height.is_finite() && height >= 0.0, "{}", line.name);
            assert!(!(chart.text)(height).is_empty());
        }
    }
    assert_eq!(time_text(90.0, 500.0), "90 s");
    assert_eq!(time_text(900.0, 1200.0), "15 min");
    assert_eq!(time_text(300.0, 1200.0), "5 min", "one unit an axis");
}

#[test]
fn a_stellarator_has_every_chart_but_the_currents() {
    let titles = |bent: bool| charted(bent).map(|k| CHARTS[k].title).collect::<Vec<_>>();
    assert_eq!(titles(false).len(), CHARTS.len());
    assert_eq!(
        titles(true),
        ["Power", "Temperature in the middle", "Gain Q", "Mass"]
    );
    assert_eq!(CHARTS[MASS].title, "Mass");
}
