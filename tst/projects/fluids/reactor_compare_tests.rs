//! Tests for [`crate::projects::fluids::reactor_compare`], `#[path]`-included into it: the first design is still what was kept of it, and the second is better.

use super::*;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::projects::fluids::constants::*;
use crate::projects::fluids::reactor::ReactorMachine;

/// `machine` as shipped, settled: the mean of a minute, over its pellets, crashes and bursts.
fn settled(machine: ReactorMachine) -> [f64; 8] {
    settled_with(ReactorSettings::default().with_machine(machine))
}

fn settled_with(settings: ReactorSettings) -> [f64; 8] {
    let volume = Equilibrium::new(settings.tokamak(), 0.0)
        .unwrap()
        .volume_m3();
    let life = settings.lifecycle(volume);
    let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
    let heating_w = settings.heating_mw * 1.0e6;
    burn.advance(&life, heating_w, 240.0);
    let mut sum = [0.0; 8];
    for _ in 0..240 {
        burn.advance(&life, heating_w, 0.25);
        let now = Figures::of(&settings, &burn).unwrap().each();
        sum = std::array::from_fn(|i| sum[i] + now[i] / 240.0);
    }
    sum
}

#[test]
fn the_first_is_still_what_was_kept_of_it() {
    let now = settled(ReactorMachine::Own);
    println!("the first: {now:?}");
    for (now, kept) in now.into_iter().zip(REACTOR_FIRST.each()) {
        assert!((now / kept - 1.0).abs() < 0.03, "{now:e}, kept as {kept:e}");
    }
}

#[test]
fn the_second_feeds_the_grid_and_the_first_does_not() {
    let now = settled(ReactorMachine::Large);
    println!("the second: {now:?}");
    let [_, gain, driven, grid_w, plates_w_m2, neon, ..] = now;
    assert!(REACTOR_FIRST.grid_w < 0.0 && grid_w > 2.5e7, "{now:?}");
    assert!(gain > 1.5 * REACTOR_FIRST.gain, "{now:?}");
    assert!(
        driven > 1.05 && plates_w_m2 < REACTOR_PLATES_BEAR_W_M2,
        "{now:?}"
    );
    // Its long leg makes up for its power: they are no harder to cool.
    assert!(neon < REACTOR_FIRST.neon, "{now:?}");
}

#[test]
fn the_second_is_still_what_was_kept_of_it_and_the_third_drives_more_and_still_pays() {
    let second = settled(ReactorMachine::Large);
    println!("the second: {second:?}");
    for (now, kept) in second.into_iter().zip(REACTOR_SECOND.each()) {
        assert!((now / kept - 1.0).abs() < 0.03, "{now:e}, kept as {kept:e}");
    }
    let third = settled(ReactorMachine::Largest);
    println!("the third: {third:?}");
    let [fusion_w, gain, driven, grid_w, plates_w_m2, ..] = third;
    assert!(
        fusion_w > 5.5e8 && gain > 4.0 && grid_w > 1.5e7,
        "{third:?}"
    );
    assert!(
        driven > second[2] + 0.3 && plates_w_m2 < 0.9 * REACTOR_PLATES_BEAR_W_M2,
        "{third:?}"
    );
}

#[test]
fn a_plasma_that_holds_its_heat_worse_still_burns_without_end_but_stops_paying() {
    let settings = |confinement: f64| ReactorSettings {
        confinement,
        ..ReactorSettings::default().with_machine(ReactorMachine::Large)
    };
    let [well, worse] = [1.0, 0.8].map(|h| settled_with(settings(h)));
    println!("{well:?}\n{worse:?}");
    assert!(worse[2] > 1.05, "driven {}", worse[2]);
    assert!(well[3] > 0.0 && worse[3] < 0.0);
    assert!(worse[4] < REACTOR_PLATES_BEAR_W_M2);
}

/// The share of its current that is driven in the `asked` machine, with waves that drive `gives` `A/(W m²)`, and what it gives the grid.
fn on_waves_that_give(gives: f64, asked: ReactorSettings) -> (f64, f64) {
    let volume = Equilibrium::new(asked.tokamak(), 0.0).unwrap().volume_m3();
    let heating_w = asked.heating_mw * 1.0e6;
    let gives_now = |settings: &ReactorSettings| {
        let life = settings.lifecycle(volume);
        let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
        burn.advance(&life, heating_w, 240.0);
        burn.discharge.pushed_a_m2 / heating_w
    };
    let wave_drive = gives / gives_now(&asked);
    let settings = ReactorSettings {
        wave_drive,
        ..asked
    };
    let now = gives_now(&settings);
    assert!((now / gives - 1.0).abs() < 0.01, "{now:e}, not {gives:e}");
    let [_, _, driven, grid_w, ..] = settled_with(settings);
    (driven, grid_w)
}

#[test]
fn only_the_third_burns_without_end_on_waves_no_better_than_measured() {
    let shipped = |machine| ReactorSettings::default().with_machine(machine);
    let measured = REACTOR_WAVES_MEASURED_A_W_M2;
    let third = on_waves_that_give(measured, shipped(ReactorMachine::Largest));
    let second = on_waves_that_give(measured, shipped(ReactorMachine::Large));
    println!("the third {third:?}, the second {second:?}");
    assert!(third.0 > REACTOR_ENDLESS.driven && third.1 > 1.5e7);
    assert!((0.85..1.0).contains(&second.0));
    // What it needs is a sixth less than that, and with its spare launcher on a quarter.
    let least = on_waves_that_give(0.29e20, shipped(ReactorMachine::Largest));
    let spare = ReactorSettings {
        heating_mw: 150.0,
        ..shipped(ReactorMachine::Largest)
    };
    let all_on = on_waves_that_give(0.26e20, spare);
    println!("least {least:?}, all on {all_on:?}");
    assert!(least.0 > 1.0 && all_on.0 > 1.0);
}

#[test]
fn the_fourth_gives_more_than_the_third_and_still_pays_if_it_holds_its_heat_a_tenth_worse() {
    let shipped = ReactorSettings::default().with_machine(ReactorMachine::Slim);
    let third = settled(ReactorMachine::Largest);
    for (now, kept) in third.into_iter().zip(REACTOR_THIRD.each()) {
        assert!((now / kept - 1.0).abs() < 0.03, "{now:e}, kept as {kept:e}");
    }
    let fourth = settled_with(shipped.clone());
    // As it is kept, to be held against the stellarator.
    for (now, kept) in fourth.into_iter().zip(REACTOR_FOURTH.each()) {
        assert!((now / kept - 1.0).abs() < 0.03, "{now:e}, kept as {kept:e}");
    }
    let [tenth, fifth] = [0.9, 0.8].map(|confinement| {
        settled_with(ReactorSettings {
            confinement,
            ..shipped.clone()
        })
    });
    println!("the fourth: {fourth:?}\na tenth worse: {tenth:?}\na fifth: {fifth:?}");
    let [fusion_w, _, _, grid_w, plates_w_m2, neon, ..] = fourth;
    assert!((6.4e8..7.1e8).contains(&fusion_w));
    assert!((5.5e7..7.5e7).contains(&grid_w) && grid_w > 2.0 * third[3]);
    assert!(plates_w_m2 < 0.9 * REACTOR_PLATES_BEAR_W_M2 && neon < third[5]);
    // The third takes from the grid by then.
    assert!(tenth[3] > 0.0 && fifth[3] < 0.0);
    // Its current is driven on waves as measured, and on some that are a twelfth worse.
    let measured = on_waves_that_give(REACTOR_WAVES_MEASURED_A_W_M2, shipped.clone());
    let least = on_waves_that_give(0.32e20, shipped);
    println!("on waves as measured {measured:?}, and worse {least:?}");
    assert!(measured.0 > REACTOR_ENDLESS.driven && least.0 > 1.0);
}

#[test]
fn if_its_waves_are_as_good_as_reckoned_the_third_can_be_run_harder_and_gives_more() {
    // As it was run until 2026-12-28.
    let harder = ReactorSettings {
        current_ma: 11.1,
        density_e20: 0.425,
        heating_mw: 110.0,
        ..ReactorSettings::default().with_machine(ReactorMachine::Largest)
    };
    let [fusion_w, _, driven, grid_w, ..] = settled_with(harder.clone());
    println!("{fusion_w:e} W, {driven}, {grid_w:e} W");
    assert!(fusion_w > 7.0e8 && driven > 1.1 && grid_w > 1.2e8);
    // On waves as measured it is short of its current by an eighth.
    let (driven, _) = on_waves_that_give(REACTOR_WAVES_MEASURED_A_W_M2, harder);
    assert!((0.85..0.9).contains(&driven), "{driven}");
}

#[test]
fn the_hybrid_burns_without_end_but_takes_from_the_grid() {
    let shipped = ReactorSettings::default().with_machine(ReactorMachine::Hybrid);
    let [[fusion_w, gain, driven, grid_w, plates_w_m2, ..], worse] =
        [1.0, 0.9].map(|confinement| {
            settled_with(ReactorSettings {
                confinement,
                ..shipped.clone()
            })
        });
    println!("{fusion_w:e} W, {gain}, {driven}, {grid_w:e} W, {plates_w_m2:e}; worse {worse:?}");
    // It is the slim one with an eighth less power, as its helium warms it less.
    assert!((0.84..0.92).contains(&(fusion_w / REACTOR_FOURTH.fusion_w)));
    assert!(driven > REACTOR_ENDLESS.driven && plates_w_m2 < REACTOR_FOURTH.plates_w_m2);
    assert!((-1.5e7..0.0).contains(&grid_w) && worse[3] < grid_w - 3.0e7);
}

#[test]
fn the_hybrids_table_is_what_comes_out() {
    use crate::projects::fluids::reactor_magnets::winding_most_t;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path.join("src/projects/fluids/README.md")).unwrap();
    let (_, text) = text.split_once("| | 13-T | 13-H |").unwrap();
    let quoted = |label: &str| -> [String; 2] {
        let row = text
            .lines()
            .find(|l| l.starts_with(&format!("| {label} |")));
        let cells: Vec<_> = row
            .unwrap()
            .split('|')
            .map(|c| c.trim().replace('`', ""))
            .collect();
        [cells[2].clone(), cells[3].clone()]
    };
    let machines = [ReactorMachine::Slim, ReactorMachine::Hybrid];
    let all = machines.map(settled);
    type Told = fn(&[f64; 8]) -> String;
    let rows: [(&str, Told); 4] = [
        ("Fusion", |f| format!("{:.0} MW", f[0] * 1.0e-6)),
        ("Gain", |f| format!("{:.1}", f[1])),
        ("To the grid", |f| format!("{:+.0} MW", f[3] * 1.0e-6)),
        ("On its plates", |f| format!("{:.1} MW/m²", f[4] * 1.0e-6)),
    ];
    for (label, text) in rows {
        assert_eq!(quoted(label), [text(&all[0]), text(&all[1])], "{label}");
    }
    for (label, confinement) in [
        ("…if it holds its heat `0.9` times as well", 0.9),
        ("…`0.8`", 0.8),
    ] {
        let grid = machines.map(|m| {
            let shipped = ReactorSettings::default().with_machine(m);
            let worse = ReactorSettings {
                confinement,
                ..shipped
            };
            format!("{:+.0} MW", settled_with(worse)[3] * 1.0e-6)
        });
        assert_eq!(quoted(label), grid, "{label}");
    }
    let driven = machines.map(|m| {
        let shipped = ReactorSettings::default().with_machine(m);
        let (share, _) = on_waves_that_give(REACTOR_WAVES_MEASURED_A_W_M2, shipped);
        format!("{:.0}%", 100.0 * share)
    });
    assert_eq!(quoted("Its current driven, by waves as measured"), driven);
    let most = machines.map(|m| format!("{:.1} T", winding_most_t(&m.tokamak())));
    assert_eq!(quoted("Most field in the winding"), most);
}
