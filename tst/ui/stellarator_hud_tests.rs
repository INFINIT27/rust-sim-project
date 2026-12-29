//! Tests for [`crate::ui::stellarator_hud`], `#[path]`-included into it: the panel says what the run is, and the cuts are coloured by it.

use super::*;
use std::sync::OnceLock;

/// The shipped run after `minutes`.
fn run_for(minutes: usize) -> Run {
    let asked = ReactorSettings::default().with_machine(ReactorMachine::Stellarator);
    let mut run = Run::new(&asked).unwrap();
    for _ in 0..240 * minutes {
        run.advance(0.25);
    }
    run
}

fn shape() -> &'static Shape {
    static SHAPE: OnceLock<Shape> = OnceLock::new();
    SHAPE.get_or_init(|| {
        let run = run_for(0);
        let machine = ReactorMachine::Stellarator.tokamak();
        Shape::new(&machine, &run.burn.discharge, run.burn.kev).unwrap()
    })
}

fn value(rows: &[SettingsRow], label: &str) -> String {
    let found = rows.iter().find(|row| row.label == label);
    found
        .unwrap_or_else(|| panic!("no row {label}"))
        .value
        .clone()
}

#[test]
fn the_rows_are_of_the_run_and_go_with_its_plasma() {
    let mut run = run_for(5);
    let rows = plasma_rows(&run);
    assert_eq!(
        value(&rows, "Fusion power"),
        power_text(run.burn.flow.fusion_w)
    );
    assert!(value(&rows, "Machine").contains("no current"));
    assert!(value(&rows, "It is").starts_with("burning"));
    let density = value(&rows, "Density");
    let share = 100.0 * crowded(&run.burn.discharge, run.into_w());
    assert!(
        density.contains(&format!("{share:.0} % of Sudo's")),
        "{density}"
    );
    // No heat of its helium is lost from the count, on the average of half a minute: each pellet cools it, and more is given up for a while. In short steps: at the end of a long one that is read some hundredths low.
    let (mut counted, mut made, mut later) = (0.0, 0.0, run.clone());
    for _ in 0..12_000 {
        later.advance(0.0025);
        let flow = &later.burn.flow;
        counted += flow.escaped_w + flow.from_helium_w();
        made += flow.charged_w;
    }
    println!(
        "{} of it counted; it lasts {} s",
        counted / made,
        run.burn.discharge.sharing(run.burn.heat).fast_s
    );
    assert!((counted / made - 1.0).abs() < 2.0e-3, "{}", counted / made);
    let flow = &run.burn.flow;
    assert!(flow.escaped_w > 0.0);
    assert_eq!(
        value(&rows, "Helium that gets out"),
        format!("takes {} with it to the wall", power_text(flow.escaped_w))
    );
    run.stop();
    for _ in 0..2400 {
        run.advance(0.25);
    }
    assert!(run.burn.disruption.is_some());
    assert_eq!(plasma_rows(&run).len(), 2);
    assert!(beside_rows(&run).is_empty());
    let said = notice(&run).unwrap();
    assert!(
        !said.is_protection && said.detail.starts_with("Shut down"),
        "{}",
        said.detail
    );
}

#[test]
fn it_is_held_against_the_tokamak_of_its_size_as_that_was_kept() {
    let run = run_for(5);
    let rows = beside_rows(&run);
    let grid = rows.iter().find(|row| row[0] == "To the grid").unwrap();
    assert_eq!(grid[2], format!("+{}", power_text(REACTOR_FOURTH.grid_w)));
    let made = run
        .burn
        .yields(ReactorMachine::Stellarator, run.heating_w())
        .unwrap();
    assert_eq!(grid[1], format!("+{}", power_text(made.grid_w())));
}

#[test]
fn the_steel_is_said_as_it_is_drawn_and_strained_by_the_square_of_the_field() {
    let field_t = REACTOR_STELLARATOR.field_t;
    let [cases, ..] = shape().most_used();
    let percent = |used: f64| format!("{:.0} % of what it may bear", 100.0 * used);
    assert_eq!(steel_rows(shape(), field_t)[0].value, percent(cases));
    assert_eq!(
        steel_rows(shape(), 1.1 * field_t)[0].value,
        percent(1.21 * cases)
    );
}

#[test]
fn a_cut_shows_each_part_in_its_own_colour_on_every_page() {
    let run = run_for(5);
    let count = REACTOR_STELLARATOR_CUT_SQUARES;
    for page in CutPage::ALL {
        let image = cuts_image(&run, shape(), page);
        assert_eq!(image.size, [2 * count, count]);
        // The picture's first line is the cuts' highest, and the second cut is right of the first.
        for (at, pixel) in image.pixels.iter().enumerate() {
            let (line, column) = (at / (2 * count), at % (2 * count));
            let cut = &shape().cuts[column / count];
            let square = &cut[(count - 1 - line) * count + column % count];
            assert_eq!(
                *pixel,
                square_colour(&run, page, square),
                "{line}, {column}"
            );
        }
        assert!(!cut_rows(&run, shape(), page).is_empty());
    }
    let squares = || shape().cuts.iter().flatten();
    let of = |part: CutPart| squares().find(|square| square.part == part).unwrap();
    // Steel by its strain, as on the machine itself; what is not steel is not known.
    let case = squares()
        .find(|s| s.part == CutPart::Coil && s.used >= 0.0)
        .unwrap();
    assert_eq!(
        square_colour(&run, CutPage::Stress, case),
        grey(strain_colour(f64::from(case.used)))
    );
    let unknown = grey(REACTOR_CUT_UNKNOWN_SRGB);
    assert_eq!(
        square_colour(&run, CutPage::Stress, of(CutPart::Blanket)),
        unknown
    );
    // The plasma's middle is hotter than its edge.
    let plasma = || squares().filter(|s| s.part == CutPart::Plasma);
    let sum = |c: egui::Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
    let bright = |inside: fn(f32) -> bool| {
        let square = plasma().find(|s| inside(s.inside)).unwrap();
        sum(square_colour(&run, CutPage::Temperature, square))
    };
    assert!(bright(|x| x < 0.02) > bright(|x| x > 0.95));
    // Its field, by the same scale as the tokamaks'.
    let square = of(CutPart::Plasma);
    assert_eq!(
        square_colour(&run, CutPage::Field, square),
        strength_colour(shade(f64::from(square.teslas)))
    );
}

#[test]
fn a_guard_that_ends_it_says_so() {
    let asked = ReactorSettings {
        field_t: 1.3 * REACTOR_STELLARATOR.field_t,
        ..ReactorSettings::default().with_machine(ReactorMachine::Stellarator)
    };
    let mut run = Run::new(&asked).unwrap();
    for _ in 0..20 {
        run.advance(0.25);
    }
    let said = notice(&run).unwrap();
    assert!(
        said.is_protection && said.detail.starts_with("Ended by the protection"),
        "{}",
        said.detail
    );
}
