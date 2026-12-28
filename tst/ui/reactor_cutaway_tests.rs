//! Tests for [`crate::ui::reactor_cutaway`], `#[path]`-included into it: its words, its colours and its picture.
//! The window itself needs a running reactor, on a GPU.

use super::*;
use crate::fluid::gas_mesh::read_model;
use crate::physics_utils::plasma::constants::ITER;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::projects::fluids::constants::REACTOR_CUT_M;
use crate::projects::fluids::gas::models_dir;
use crate::projects::fluids::reactor::hold;
use crate::projects::fluids::reactor_parts::loads;

#[test]
fn figures_read_in_the_unit_that_suits_them() {
    assert_eq!(celsius_text(Some(2.61e8)), "261 million °C");
    assert_eq!(celsius_text(Some(-268.65)), "-269 °C");
    assert_eq!(celsius_text(None), "not known");
    assert_eq!(pressure_text(Some(4.41e7)), "44.1 MPa");
    assert_eq!(pressure_text(Some(6.2e5)), "620 kPa");
    assert_eq!(pressure_text(Some(2.27)), "2.3 Pa");
    assert_eq!(pressure_text(None), "—");
}

#[test]
fn the_machines_scale_runs_by_powers_of_ten_and_stops_at_its_ends() {
    assert_eq!(by_powers(1.0, (1.0, 1.0e8)), 0.0);
    assert!((by_powers(1.0e4, (1.0, 1.0e8)) - 0.5).abs() < 1e-12);
    assert_eq!(by_powers(1.0e12, (1.0, 1.0e8)), 1.0);
    assert_eq!(by_powers(0.0, (1.0, 1.0e8)), 0.0);
    let [r, g, b] = REACTOR_CUT_MACHINE_SRGB[6];
    assert_eq!(machine_colour(9.0), egui::Color32::from_rgb(r, g, b));
}

#[test]
fn the_picture_has_the_plasma_in_both_halves_and_the_machine_round_it() {
    let settings = ReactorSettings::default().with_machine(ReactorMachine::Iter);
    let volume = Equilibrium::new(ITER, 0.0).unwrap().volume_m3();
    let life = settings.lifecycle(volume);
    let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
    burn.advance(&life, 50.0e6, 60.0);
    let held = hold(&burn.discharge, burn.heat).unwrap();
    let path = models_dir().join("reactor.obj");
    let cut = VesselCut::new(&read_model(&path.to_string_lossy()).unwrap());
    let inside = plasma_squares(&cut, &held);
    let loads = loads(&settings, &held, &life, &burn);
    let began = Instant::now();
    let [heat, push] = cut_colours((ReactorMachine::Iter, &burn, &held), &cut, &inside, &loads);
    let image = halves(&cut, &heat, &push);
    println!("cut drawn in {:?}", began.elapsed());
    assert_eq!(image.size, [2 * cut.wide, cut.high]);
    if let Ok(file) = std::env::var("REACTOR_CUT_PPM") {
        let mut bytes = format!("P6 {} {} 255\n", image.size[0], image.size[1]).into_bytes();
        bytes.extend(image.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]));
        std::fs::write(file, bytes).unwrap();
    }
    // At a place in ITER's metres, by temperature and by pressure.
    let at = |r: f64, z: f64| {
        let column = (r / 0.04) as usize;
        let row = ((REACTOR_CUT_M.1 - z) / 0.04) as usize;
        let k = row * image.size[0] + cut.wide;
        [image.pixels[k - 1 - column], image.pixels[k + column]]
    };
    let light = |c: egui::Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
    let (middle, rim) = (at(6.36, 0.29), at(8.0, 0.29));
    for side in 0..2 {
        assert!(light(middle[side]) > light(rim[side]) + 100, "{side}");
    }
    // The coils are the coldest there is, and the most pressed.
    let coil = at(2.7, 0.0);
    assert_eq!(coil[0], machine_colour(0.0));
    assert!(coil[1].r() > 200 && coil[1].b() < 150);
    let nothing = grey(REACTOR_CUT_BLANK_SRGB);
    assert_eq!(at(9.0, 8.0), [nothing; 2]);
    // The plate glows where the leg strikes it, more than further up.
    let end = *held.legs[1].last().unwrap();
    let [hot, _] = at(end.0 + 0.03, end.1 - 0.05);
    let [cooler, _] = at(6.38, -4.27);
    assert!(hot.r() > cooler.r(), "{hot:?} {cooler:?}");
    // And each page's table has what that page is about.
    let known = checks(&ITER, None);
    let rows = |page| cut_rows(page, &burn, &loads, &[Harm::Plates], &known);
    let hot = rows(CutPage::Temperature);
    assert_eq!(hot.len(), 1 + Part::NAMED.len());
    let harmed: Vec<_> = hot.iter().filter(|r| r[0].contains("harmed")).collect();
    assert_eq!(harmed.len(), 1);
    assert!(harmed[0][0].starts_with(Part::Target.label()));
    let pressed = rows(CutPage::Pressure);
    assert!(pressed.len() > 3 && pressed.iter().all(|r| r[1].ends_with("Pa")));
    // What bears a load says how much of what it may; the coils' inner legs have a row of their own.
    let strained = rows(CutPage::Stress);
    assert_eq!(strained.len(), 3, "{strained:?}");
    assert!(strained.iter().all(|r| r[1].ends_with("MPa")));
    assert!(rows(CutPage::Field).is_empty());
}

#[test]
fn stress_is_blank_where_nothing_is_and_grey_where_it_is_not_known() {
    let cut = VesselCut {
        wide: 3,
        high: 1,
        parts: vec![None, Some(Part::Solenoid), Some(Part::ToroidalCoil)],
    };
    let image = stress_colours(&cut, &[f32::NAN, f32::NAN, 1.0]);
    let [blank, unknown] = [REACTOR_CUT_BLANK_SRGB, REACTOR_CUT_UNKNOWN_SRGB].map(grey);
    assert_eq!(image, [blank, unknown, machine_colour(1.0)]);
    let over = stress_colours(&cut, &[f32::NAN, f32::NAN, 1.1]);
    assert_eq!(over[2], grey(REACTOR_CUT_OVER_SRGB));
    // Before anything is known, all of it is grey.
    assert_eq!(stress_colours(&cut, &[]), [blank, unknown, unknown]);
}

#[test]
fn a_field_is_grey_where_it_is_not_known_and_darker_along_the_outlines() {
    let (weak, strong) = REACTOR_MAGNET_SHOWN_T;
    let teslas = [f32::NAN, weak as f32, strong as f32, strong as f32];
    let drawn = field_colours(&teslas, &[false, false, false, true]);
    assert_eq!(drawn[0], grey(REACTOR_CUT_UNKNOWN_SRGB));
    assert_eq!(drawn[1], strength_colour(0.0));
    assert_eq!(drawn[2], strength_colour(1.0));
    assert!(drawn[3].r() < drawn[2].r() / 2 && drawn[3].a() == 255);
}

#[test]
fn an_icon_turns_the_page() {
    // Pressed in the middle of the last.
    let context = egui::Context::default();
    let mut pressed = None;
    let mut area = egui::Rect::NOTHING;
    for step in 0..4 {
        let mut input = egui::RawInput::default();
        let [wide, high] = REACTOR_CUT_TAB_PX;
        let at = area.left_top() + egui::vec2(0.5 * wide, 0.5 * high);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        match step {
            1 => input.events.push(egui::Event::PointerMoved(at)),
            2 => input.events.push(button(true)),
            3 => input.events.push(button(false)),
            _ => {}
        }
        let _ = context.run(input, |context| {
            egui::CentralPanel::default().show(context, |ui| {
                area = egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO);
                let gap = ui.spacing().item_spacing.x;
                area = area.translate(egui::vec2(3.0 * (REACTOR_CUT_TAB_PX[0] + gap), 0.0));
                pressed = page_icons(ui, CutPage::Temperature);
            });
        });
    }
    assert_eq!(pressed, Some(CutPage::Field));
}
