//! Tests for [`crate::ui::reactor_hud`], `#[path]`-included into it: its figures. The clocks' rows need a
//! running reactor, on a GPU.

use super::*;
use crate::projects::fluids::reactor::{hold, ReactorMachine};

/// ITER at 50 MW, at `kev`.
fn iter(kev: f64) -> (ReactorSettings, Discharge, Burn) {
    let settings = ReactorSettings {
        field_t: 5.3,
        current_ma: 15.0,
        density_e20: 0.75,
        heating_mw: 50.0,
        confinement: 1.0,
        ..ReactorSettings::default().with_machine(ReactorMachine::Iter)
    };
    let burn = Burn::new(&settings.lifecycle(840.0), 1.0, kev).unwrap();
    (settings, burn.discharge, burn)
}

#[test]
fn a_kev_is_11_6_million_degrees() {
    assert!((million_degrees(1.0) - 11.604_518).abs() < 1e-5);
}

#[test]
fn a_power_reads_in_the_unit_that_suits_it() {
    assert_eq!(power_text(512.3e6), "512 MW");
    assert_eq!(power_text(4.2e5), "420 kW");
}

#[test]
fn a_mass_reads_in_the_unit_that_suits_it() {
    assert_eq!(mass_text(1.234e-3), "1.23 g");
    assert_eq!(mass_text(8.6e-5), "86 mg");
    assert_eq!(mass_text(3.34e-7), "0.3 mg");
    assert_eq!(mass_text(4.0e-9), "4.0 µg");
    assert_eq!(mass_text(0.0), "0.0 µg");
}

#[test]
fn the_mass_rows_follow_the_fuel() {
    let (settings, _, mut burn) = iter(8.0);
    let row = |burn: &Burn, label: &str| {
        let rows = mass_rows(burn);
        rows.into_iter().find(|r| r.label == label).unwrap().value
    };
    // No helium yet, and tritium half as heavy again as deuterium.
    assert_eq!(row(&burn, "Helium"), "0.0 µg, 0.0 %");
    assert!(row(&burn, "Tritium").ends_with("60.0 %"));
    assert!(row(&burn, "Fuel so far").starts_with("0.0 µg shot"));
    burn.advance(&settings.lifecycle(840.0), 50.0e6, 20.0);
    assert!(row(&burn, "Helium").contains(" mg, "));
    assert!(row(&burn, "Fuel so far").contains(" mg fused"));
    assert!(row(&burn, "Turned to energy").ends_with("of mass"));
}

#[test]
fn the_flow_rows_say_what_goes_in_and_what_the_pumps_take() {
    let (mut settings, _, mut burn) = iter(8.0);
    settings.pumping = 1.0;
    settings.gas_pa_m3_s = 100.0;
    let life = settings.lifecycle(840.0);
    let row = |burn: &Burn, label: &str, depth| {
        let rows = flow_rows(&life, burn, depth);
        rows.into_iter().find(|r| r.label == label).unwrap().value
    };
    assert_eq!(row(&burn, "Pellets", None), "0 shot, 0.0 a second");
    assert_eq!(row(&burn, "Pumps", None), "50 m³/s, taking 0 Pa m³/s");
    burn.advance(&life, 50.0e6, 20.0);
    assert!(row(&burn, "Pellets", Some(0.42)).ends_with(", boiled away 42 cm into the plasma"));
    assert!(!row(&burn, "Pumps", None).ends_with("taking 0 Pa m³/s"));
    assert!(row(&burn, "Divertor", None).contains(" Pa, "));
    assert!(!row(&burn, "Tritium burned", None).starts_with("0.0 %"));
}

#[test]
fn the_chart_fills_its_square() {
    let (settings, _, mut burn) = iter(8.0);
    let mut history = MassHistory::default();
    let (none, _) = chart_lines(&history);
    assert!(none.iter().all(Vec::is_empty));
    for _ in 0..10 {
        history.note(&burn);
        burn.advance(&settings.lifecycle(840.0), 50.0e6, 1.0);
    }
    let (lines, most) = chart_lines(&history);
    let points: Vec<[f32; 2]> = lines.concat();
    assert_eq!(points.len(), 30);
    assert!(points.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
    assert!(
        points.iter().any(|p| p[1] == 1.0),
        "the most touches the top"
    );
    assert_eq!((lines[0][0][0], lines[0][9][0]), (0.0, 1.0));
    assert!(most > 1.0e-5);
}

#[test]
fn the_gain_says_what_it_means() {
    let (_, d, cold) = iter(2.0);
    assert!(gain_text(&d, &cold, 50.0e6).ends_with("less than it takes"));
    let (_, d, hot) = iter(10.0);
    assert!(gain_text(&d, &hot, 50.0e6).ends_with("it mostly heats itself"));
    assert!(gain_text(&d, &hot, 0.0).starts_with("no heating"));
}

#[test]
fn the_rows_say_which_way_the_temperature_goes() {
    let (s, d, cold) = iter(3.0);
    let held = hold(&d, 3.0).unwrap();
    let row = |burn: &Burn, label: &str| {
        plasma_rows(&s, &d, burn, &held)
            .into_iter()
            .find(|r| r.label == label)
            .unwrap()
            .value
    };
    assert!(row(&cold, "Temperature").ends_with("warming"));
    // 2.5 times the average, in the middle.
    assert!(row(&cold, "Temperature").contains("(7.5 keV)"));
    let too_hot = Burn::new(&s.lifecycle(840.0), 1.0, 20.0).unwrap();
    assert!(row(&too_hot, "Temperature").ends_with("cooling"));
    assert!(row(&cold, "Machine").starts_with("ITER: 5.3 T, 15.0 MA"));
}
