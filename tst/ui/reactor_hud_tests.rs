//! Tests for [`crate::ui::reactor_hud`], `#[path]`-included into it: its figures. The clocks' rows need a
//! running reactor, on a GPU.

use super::*;
use crate::physics_utils::plasma::disruption::Limit;
use crate::projects::fluids::reactor::{hold, EdgeChoice, ReactorMachine};

/// ITER at 50 MW, at `kev`.
fn iter(kev: f64) -> (ReactorSettings, Discharge, Burn) {
    let settings = ReactorSettings {
        field_t: 5.3,
        current_ma: 15.0,
        density_e20: 0.75,
        heating_mw: 50.0,
        confinement: 1.0,
        edge: EdgeChoice::High,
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
fn a_disruption_is_told_with_its_numbers() {
    let (_, d, burn) = iter(10.0);
    let mut end = Disruption::new(Limit::Kink, &d.machine, d.volume_m3, burn.plasma);
    end.since_s = end.thermal_s + 0.5 * end.current_s;
    let said = disruption_text(&end);
    assert!(
        said.contains("kinked") && said.contains("1.50 ms"),
        "{said}"
    );
    assert!(said.contains("50 % of its current"), "{said}");
    end.since_s = 1.0;
    assert!(disruption_text(&end).contains("died in"));
    // Nor does the panel go on about a plasma that is not there.
    let (s, d, mut lost) = iter(10.0);
    let held = hold(&d, 10.0).unwrap();
    let labels = |burn: &Burn| -> Vec<_> {
        let rows = plasma_rows(&s, &burn.discharge, burn, &held);
        rows.into_iter().map(|r| (r.label, r.value)).collect()
    };
    assert!(labels(&lost).len() > 9);
    lost.watch(Some(Limit::Kink), 2.0);
    lost.advance(&s.lifecycle(840.0), 5.0e7, 1.0);
    let rows = labels(&lost);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1], ("Plasma", "none".to_string()));
    assert_eq!(lost.pellets_per_s(), 0.0);
}

#[test]
fn a_pulses_rows_say_where_it_is_and_what_is_left() {
    let (settings, _, mut burn) = iter(8.0);
    let mut pulse = Pulse::new(&settings);
    let rows = |pulse: &Pulse, burn: &Burn| {
        let rows = pulse_rows(pulse, &settings, burn);
        rows.into_iter().map(|r| r.value).collect::<Vec<_>>()
    };
    let rising = rows(&pulse, &burn);
    assert!(
        rising[0].starts_with("current rising: 4.0 of 15.0 MA"),
        "{rising:?}"
    );
    assert!(rising[1].contains(" of 252 Wb left"), "{rising:?}");
    pulse.stage = Stage::Burning;
    pulse.lit = true;
    pulse.burned_s = 12.0;
    let burning = rows(&pulse, &burn);
    assert_eq!(burning[0], "burning: for 12 s so far");
    assert!(burning[1].ends_with(" more"), "{burning:?}");
    assert!(burning[2].starts_with("its basin 0 % full"), "{burning:?}");
    assert_eq!(lasts_text(7200.0), ", some 120 minutes more");
    assert!(lasts_text(1.0e9).contains("for ever"));
    // Let go at its end, it is not said to have disrupted.
    burn.let_go();
    let said = disruption_text(burn.disruption.as_ref().unwrap());
    assert!(said.starts_with("The pulse is over"), "{said}");
}

#[test]
fn the_gain_says_what_it_means() {
    let (_, _, cold) = iter(2.0);
    assert!(gain_text(&cold, 50.0e6).ends_with("less than it takes"));
    let (_, _, hot) = iter(10.0);
    assert!(gain_text(&hot, 50.0e6).ends_with("it mostly heats itself"));
    assert!(gain_text(&hot, 0.0).starts_with("no heating"));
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

#[test]
fn our_later_ones_are_shown_against_our_earlier() {
    let (settings, _, burn) = iter(9.0);
    assert!(compared_rows(&settings, &burn).is_empty());
    let large = ReactorSettings::default().with_machine(ReactorMachine::Large);
    let life = large.lifecycle(1620.0);
    let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
    burn.advance(&life, large.heating_mw * 1.0e6, 60.0);
    let rows = compared_rows(&large, &burn);
    assert_eq!(rows.len(), 10);
    assert_eq!(rows[0], ["", "This, now", "Perenna 7"]);
    assert_eq!(rows[1], ["Size", "10 by 2.4 m", "7 by 2.3 m"]);
    let grid = rows.iter().find(|r| r[0] == "To the grid").unwrap();
    assert!(grid[1].starts_with('+') && grid[2] == "−57 MW", "{grid:?}");
    let largest = ReactorSettings::default().with_machine(ReactorMachine::Largest);
    let life = largest.lifecycle(2150.0);
    let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
    burn.advance(&life, largest.heating_mw * 1.0e6, 60.0);
    let rows = compared_rows(&largest, &burn);
    assert_eq!(rows[0], ["", "This, now", "Perenna 10", "Perenna 7"]);
    assert_eq!(rows[1][1..], ["12 by 2.5 m", "10 by 2.4 m", "7 by 2.3 m"]);
    assert!(rows.iter().all(|r| r.len() == 4));
    let slim = ReactorSettings::default().with_machine(ReactorMachine::Slim);
    let life = slim.lifecycle(1970.0);
    let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
    burn.advance(&life, slim.heating_mw * 1.0e6, 60.0);
    let rows = compared_rows(&slim, &burn);
    assert_eq!(rows[0], ["", "This, now", "Perenna 12", "Perenna 7"]);
    assert_eq!(rows[1][1..], ["13 by 2.3 m", "12 by 2.5 m", "7 by 2.3 m"]);
}

#[test]
fn what_holds_it_together_goes_with_the_field_that_is_set() {
    let settings = ReactorSettings::default().with_machine(ReactorMachine::Largest);
    let rows = frame_rows(&settings, None);
    assert_eq!(rows.len(), 5);
    // All of it bears its load.
    for row in &rows {
        assert!(row.value.ends_with("MPa"), "{}: {}", row.label, row.value);
    }
    let stronger = ReactorSettings {
        field_t: 1.6 * settings.field_t,
        ..settings
    };
    assert!(frame_rows(&stronger, None)[0]
        .value
        .contains("more than its steel may bear"));
    let sparc = ReactorSettings::default().with_machine(ReactorMachine::Sparc);
    assert!(frame_rows(&sparc, None).is_empty());
}

#[test]
fn the_plants_rows_say_what_is_known_of_it() {
    let (settings, _, burn) = iter(9.0);
    let rows = plant_rows(&settings, &burn);
    let of = |rows: &[SettingsRow], label| {
        rows.iter()
            .find(|r| r.label == label)
            .map(|r| r.value.clone())
            .unwrap()
    };
    assert_eq!(
        of(&rows, "Takes"),
        "144 MW for its heating, 88 MW for cooling, cold and the rest"
    );
    assert_eq!(
        of(&rows, "Its plates"),
        "worn through after 4 years of this, 4 months if the plasma there is hot"
    );
    assert!(of(&rows, "First load").contains("bred again in"));
    let sparc = ReactorSettings {
        machine: ReactorMachine::Sparc,
        ..settings
    };
    assert!(plant_rows(&sparc, &burn)
        .iter()
        .all(|r| r.label != "Its plates"));
    assert!(of(&plant_rows(&sparc, &burn), "Takes").ends_with("the rest is not known"));
}

#[test]
fn the_protections_rows_say_what_it_does_and_what_is_nearest() {
    let near = [(Limit::Density, 0.81), (Limit::Kink, 0.63)];
    let rows = |guard: Option<&Protection>| {
        let rows = protection_rows(guard, &near);
        rows.into_iter().map(|r| r.value).collect::<Vec<_>>()
    };
    assert_eq!(rows(None)[0], "off");
    let mut guard = Protection::default();
    assert_eq!(
        rows(Some(&guard)),
        ["watching", "how dense the plasma may be, 81 % of the way"]
    );
    guard.holds_fuel = true;
    assert!(rows(Some(&guard))[0].starts_with("keeps fuel back"));
    guard.holds_heat = Some(Limit::Melt);
    assert!(rows(Some(&guard))[0].starts_with("keeps the heating off"));
    guard.shut_down = Some(Limit::Kink);
    assert!(rows(Some(&guard))[0].starts_with("shut the reactor down"));
}

#[test]
fn a_pulse_says_why_it_ended() {
    let (settings, _, burn) = iter(8.0);
    let mut pulse = Pulse::new(&settings);
    pulse.end(Ending::FluxUsed);
    let rows = pulse_rows(&pulse, &settings, &burn);
    assert_eq!(rows[1].label, "Why it ended");
    assert!(rows[1].value.contains("flux is used up"));
    // One that was held, and whose flux was not counted, says nothing of it.
    let held = pulse_rows(&Pulse::of_held(&settings, 9.0), &settings, &burn);
    assert!(held.iter().all(|r| r.label != "Coils' flux"));
}

#[test]
fn a_plasma_ended_on_purpose_is_not_said_to_have_disrupted() {
    let (_, _, mut burn) = iter(10.0);
    burn.mitigate(Limit::Pressure, 0.1);
    let said = disruption_text(&burn.disruption.unwrap());
    assert!(said.starts_with("Ended by the protection"), "{said}");
    assert!(said.contains("100 ms"), "{said}");
}

#[test]
fn how_long_it_holds_its_heat_is_said_with_what_other_fits_say_in_their_mode_only() {
    let (_, mut discharge, burn) = iter(10.0);
    let said = held_text(&discharge, &burn.flow);
    assert!(
        said.contains(" s; ") && said.contains("by other fits"),
        "{said}"
    );
    discharge.mode = Mode::Low;
    assert!(!held_text(&discharge, &burn.flow).contains("other"));
}

#[test]
fn how_strong_the_coils_field_is_is_told() {
    use crate::physics_utils::plasma::constants::ITER;
    use crate::physics_utils::plasma::equilibrium::Equilibrium;
    use crate::projects::fluids::reactor_frame::windings;
    let field = Equilibrium::new(ITER, 0.0).unwrap();
    let rings = Rings::holding(&field, &windings(&ITER), 100.0, &[]).unwrap();
    let known = magnet_rows(&ITER, Some(&rings));
    assert_eq!(known.len(), 5);
    assert!(known[0].value.starts_with("5.3 T in the plasma's middle"));
    assert!(known[2].value.ends_with("in the middle of its bore"));
    assert!(known[3].value.starts_with("in up to") && known[3].value.contains(" MPa"));
    // Without a plasma, or of SPARC, only the large coils' is.
    let alone = magnet_rows(&ITER, None);
    assert_eq!(alone.len(), 3);
    assert!(alone[2].value.contains("not known"));
}

#[test]
fn what_is_known_of_the_water_is_told() {
    use crate::physics_utils::plasma::equilibrium::Equilibrium;
    let told = |machine: ReactorMachine| {
        let settings = ReactorSettings::default().with_machine(machine);
        let field = Equilibrium::new(machine.tokamak(), 0.0).unwrap();
        let life = settings.lifecycle(field.volume_m3());
        let burn = Burn::new(&life, 0.5, 5.0).unwrap();
        let held = hold(&burn.discharge, burn.heat).unwrap();
        let loads = crate::projects::fluids::reactor_parts::loads(&settings, &held, &life, &burn);
        water_rows(machine, &loads)
    };
    let iter = told(ReactorMachine::Iter);
    assert_eq!(iter.len(), 3);
    assert_eq!(iter[0].label, "Vessel's water");
    assert!(iter[0].value.starts_with("950 kg a second, 100 to 10"));
    // Under their pressures none of it boils.
    for (row, boils) in iter.iter().zip(["184", "253", "234"]) {
        let end = format!("liquid: boils at {boils} °C");
        assert!(row.value.ends_with(&end), "{}", row.value);
    }
    // Ours have salt in their blanket.
    assert_eq!(told(ReactorMachine::Largest).len(), 2);
    assert!(told(ReactorMachine::Sparc).is_empty());
}

#[test]
fn what_lost_helium_does_to_the_wall_is_told_where_any_is_lost() {
    let told = |machine: ReactorMachine| {
        let run = ReactorSettings::default().with_machine(machine);
        let life = run.lifecycle(1970.0);
        let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
        burn.advance(&life, run.heating_mw * 1.0e6, 60.0);
        let row = plant_rows(&run, &burn)
            .into_iter()
            .find(|r| r.label == "Helium let out")?;
        Some((row.value, burn.flow.escaped_w, run.tokamak().surface_m2()))
    };
    let (text, escaped_w, surface_m2) = told(ReactorMachine::Slim).unwrap();
    println!("{text}: {escaped_w:e} W over {surface_m2} m²");
    // By hand: seventeen to thirty-four times what it would be spread evenly.
    let even = escaped_w / surface_m2 * 1.0e-6;
    assert_eq!(
        text,
        format!(
            "28% of its heat, {:.1} to {:.1} MW/m² where most lands; ITER's wall bears 0.5",
            17.0 * even,
            34.0 * even
        )
    );
    assert!(told(ReactorMachine::Own).is_none() && told(ReactorMachine::Iter).is_none());
}

#[test]
fn what_the_hybrids_coils_do_is_told_and_of_no_other() {
    use crate::projects::fluids::constants::{REACTOR_HYBRID, REACTOR_SLIM};
    assert!(bent_rows(&REACTOR_SLIM, 4.0).is_empty());
    let rows = bent_rows(&REACTOR_HYBRID, 4.0);
    let values: Vec<&str> = rows.iter().map(|r| r.value.as_str()).collect();
    // `0.036` beside a quarter: `1/0.286`, of which it is an eighth.
    assert_eq!(
        values,
        [
            "0.036 turns; 0.10 is said to guard it from a sudden end",
            "13% of the twist at its edge",
            "3.5 with it, 4.0 without",
            "22 of its 28 m² across",
        ]
    );
    let field = &magnet_rows(&REACTOR_HYBRID, None)[0].value;
    assert!(field.contains("17.1 T at most in their winding"), "{field}");
}
