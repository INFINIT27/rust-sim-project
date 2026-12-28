//! Tests for [`crate::ui::reactor_cutaway`], `#[path]`-included into it: its words, its colours and its picture.
//! The window itself needs a running reactor, on a GPU.

use super::*;
use crate::fluid::gas_mesh::read_model;
use crate::physics_utils::plasma::constants::ITER;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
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
    let image = cut_image((ReactorMachine::Iter, &burn, &held), &cut, &inside, &loads);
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
        let row = ((8.8 - z) / 0.04) as usize;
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
    // And the table has a row a part.
    let rows = cut_rows(&burn, &loads, &[Harm::Plates]);
    println!("cut rows {rows:?}");
    assert_eq!(rows.len(), 1 + Part::NAMED.len());
    let harmed: Vec<_> = rows.iter().filter(|r| r[0].contains("harmed")).collect();
    assert_eq!(harmed.len(), 1);
    assert!(harmed[0][0].starts_with(Part::Target.label()));
}
