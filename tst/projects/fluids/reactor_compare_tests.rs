//! Tests for [`crate::projects::fluids::reactor_compare`], `#[path]`-included into it: the first design is still what was kept of it, and the second is better.

use super::*;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::projects::fluids::constants::*;
use crate::projects::fluids::reactor::ReactorMachine;
use crate::projects::fluids::reactor_design::own_needs_w;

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
        fusion_w > 5.5e8 && gain > 4.0 && grid_w > 5.0e6,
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
    assert!(third.0 > REACTOR_ENDLESS.driven && third.1 > 5.0e6);
    assert!((0.85..1.0).contains(&second.0));
    // What it needs is a seventh less than that, and with its spare launcher on a quarter.
    let least = on_waves_that_give(0.30e20, shipped(ReactorMachine::Largest));
    let spare = ReactorSettings {
        heating_mw: 150.0,
        ..shipped(ReactorMachine::Largest)
    };
    let all_on = on_waves_that_give(0.26e20, spare);
    println!("least {least:?}, all on {all_on:?}");
    assert!(least.0 > 1.0 && all_on.0 > 1.0);
}

#[test]
fn the_fourth_gives_more_than_the_third_and_still_some_if_it_holds_its_heat_a_tenth_worse() {
    let shipped = ReactorSettings::default().with_machine(ReactorMachine::Slim);
    let third = settled(ReactorMachine::Largest);
    for (now, kept) in third.into_iter().zip(REACTOR_THIRD.each()) {
        assert!((now / kept - 1.0).abs() < 0.03, "{now:e}, kept as {kept:e}");
    }
    let fourth = settled_with(shipped.clone());
    println!("the fourth: {fourth:?}");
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
    println!("a tenth worse: {tenth:?}\na fifth: {fifth:?}");
    let [fusion_w, _, _, grid_w, plates_w_m2, neon, ..] = fourth;
    assert!((6.8e8..7.6e8).contains(&fusion_w));
    assert!((6.0e7..8.0e7).contains(&grid_w) && grid_w > 2.0 * third[3]);
    assert!(plates_w_m2 < 0.9 * REACTOR_PLATES_BEAR_W_M2 && neon < third[5]);
    // A fifth worse, and it takes from the grid.
    assert!(tenth[3] > 0.0 && fifth[3] < 0.0);
    // Its current is driven on waves as measured, and on some that are a twelfth worse.
    let measured = on_waves_that_give(REACTOR_WAVES_MEASURED_A_W_M2, shipped.clone());
    let least = on_waves_that_give(0.32e20, shipped);
    println!("on waves as measured {measured:?}, and worse {least:?}");
    // With the tenth to spare it was chosen with.
    assert!(measured.0 >= REACTOR_ENDLESS.driven);
    assert!((0.98..1.05).contains(&least.0));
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
    let all = settled_with(harder.clone());
    println!("run harder: {all:?}");
    let [fusion_w, _, driven, grid_w, ..] = all;
    assert!(fusion_w > 6.8e8 && driven > 1.1 && grid_w > 1.0e8);
    // On waves as measured it is short of its current by an eighth.
    let (driven, _) = on_waves_that_give(REACTOR_WAVES_MEASURED_A_W_M2, harder);
    println!("on waves as measured {driven}");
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
    // It is run as the slim one was with eighteen coils, on less than that is now, and loses more of its helium.
    assert!((5.7e8..6.1e8).contains(&fusion_w) && fusion_w < REACTOR_FOURTH.fusion_w);
    assert!(driven > REACTOR_ENDLESS.driven && plates_w_m2 < REACTOR_FOURTH.plates_w_m2);
    assert!((-1.5e7..0.0).contains(&grid_w) && worse[3] < grid_w - 3.0e7);
}

#[test]
fn the_third_and_the_fourth_come_to_what_the_readme_has() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path.join("src/projects/fluids/README.md")).unwrap();
    let (_, text) = text
        .split_once("| | Third, `12 m` | Fourth, `13 m` |")
        .unwrap();
    let mut told = [const { Vec::new() }; 6];
    for machine in [ReactorMachine::Largest, ReactorMachine::Slim] {
        let shipped = ReactorSettings::default().with_machine(machine);
        let [well, tenth, fifth] = [1.0, 0.9, 0.8].map(|confinement| {
            settled_with(ReactorSettings {
                confinement,
                ..shipped.clone()
            })
        });
        let mw = |w: f64| format!("{:+.0}", w * 1.0e-6).replace('-', "−");
        let (driven, _) = on_waves_that_give(REACTOR_WAVES_MEASURED_A_W_M2, shipped);
        let cells = [
            format!("{:.0} MW, {:.1}", well[0] * 1.0e-6, well[1]),
            format!("{} MW", mw(well[3])),
            format!("{} MW; {}", mw(tenth[3]), mw(fifth[3])),
            format!("{:.0}%", 100.0 * driven),
            format!("{:.1} MW/m²", well[4] * 1.0e-6),
            format!("{:.1}", well[5]),
        ];
        for (row, cell) in told.iter_mut().zip(cells) {
            row.push(cell);
        }
    }
    println!("{told:#?}");
    let labels = [
        "Fusion, gain",
        "To the grid",
        "…if it holds its heat `0.9` times as well; `0.8`",
        "Current driven, by waves as measured",
        "On the plates",
        "Neon to cool what goes there, over ITER's",
    ];
    for (label, told) in labels.iter().zip(&told) {
        let row = text.lines().find(|l| l.contains(&format!("| {label} |")));
        let cells: Vec<_> = row
            .unwrap()
            .split('|')
            .skip(2)
            .take(2)
            .map(|c| c.trim().replace('`', ""))
            .collect();
        assert_eq!(&cells, told, "{label}");
    }
    // The fourth's again, beside the stellarator's.
    let (_, text) = text
        .split_once("| | Fourth, slim tokamak | Stellarator |")
        .unwrap();
    let beside = |label: &str| {
        let row = text.lines().find(|l| l.contains(&format!("| {label} |")));
        row.unwrap()
            .split('|')
            .nth(2)
            .unwrap()
            .trim()
            .replace('`', "")
    };
    let fourth = told.map(|row| row[1].clone());
    let (tenth, fifth) = fourth[2].split_once("; ").unwrap();
    assert!(beside("Field, fusion, gain").ends_with(&fourth[0]));
    assert_eq!(beside("To the grid"), fourth[1]);
    assert_eq!(beside("…if it holds its heat `0.9` times as well"), tenth);
    assert_eq!(beside("…`0.8`"), format!("{fifth} MW"));
    assert_eq!(beside("On its plates where most lands"), fourth[4]);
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

/// The slim tokamak with the eighteen coils it was first given: `0.26` of its helium's energy out within `0.3 s`, followed on the GPU, and what is taken to follow.
const WITH_EIGHTEEN: Tokamak = Tokamak {
    coils: 18,
    loses_helium: 0.28,
    ..REACTOR_SLIM
};

/// What `asked` comes to on waves as measured, with the coils of `held` and what helium they lose: its figures, its normalised beta, and what crosses its edge over what H-mode takes. The mean of twenty seconds.
fn on_measured_waves(asked: &ReactorSettings, held: &Tokamak, volume_m3: f64) -> Option<[f64; 10]> {
    // What its own coils take to keep cold is in its figures; those of `held` may take less.
    let warmer_w = own_needs_w(&asked.machine.tokamak()) - own_needs_w(held);
    let heating_w = asked.heating_mw * 1.0e6;
    let mut life = asked.lifecycle(volume_m3);
    life.discharge.machine.loses_helium = held.loses_helium;
    life.discharge.pushed_a_m2 = heating_w * REACTOR_WAVES_MEASURED_A_W_M2;
    let mut burn = Burn::new(&life, 1.0, 8.0)?;
    burn.advance(&life, heating_w, 200.0);
    let mut sum = [0.0; 10];
    for _ in 0..40 {
        burn.advance(&life, heating_w, 0.5);
        let figures = Figures::of(asked, &burn)?.each();
        let now = &burn.discharge;
        let magnetic = now.machine.field_t.powi(2)
            / (2.0 * crate::physics_utils::plasma::constants::VACUUM_PERMEABILITY);
        let beta = now
            .machine
            .normalised_beta(now.mean_pressure_pa(burn.heat) / magnetic);
        let edge = burn.flow.crossing_w(heating_w) / now.threshold_w();
        let one = |i: usize| match i {
            8 => beta,
            9 => edge,
            3 => figures[3] + warmer_w,
            _ => figures[i],
        };
        sum = std::array::from_fn(|i| sum[i] + one(i) / 40.0);
    }
    Some(sum)
}

/// Whether that keeps to the margins of [`REACTOR_ENDLESS`].
fn is_endless(f: &[f64; 10]) -> bool {
    let e = REACTOR_ENDLESS;
    f[2] >= e.driven
        && f[4] <= e.plates * REACTOR_PLATES_BEAR_W_M2
        && f[8] <= e.beta
        && f[9] >= e.edge
        && f[1] >= e.gain
}

/// The slim tokamak and the hybrid each run as suits it best, chosen as the slim one was: the most for the grid if it holds its heat a tenth worse. `cargo test --release -- --ignored each_run_as_suits_it --nocapture`.
#[test]
#[ignore = "a survey, not a check"]
fn each_run_as_suits_it() {
    let machines = [
        ("13-T, 18 coils", ReactorMachine::Slim, WITH_EIGHTEEN),
        ("13-T", ReactorMachine::Slim, REACTOR_SLIM),
        ("13-H", ReactorMachine::Hybrid, REACTOR_HYBRID),
    ];
    for (name, machine, held) in machines {
        let shipped = ReactorSettings::default().with_machine(machine);
        let volume_m3 = Equilibrium::new(shipped.tokamak(), 0.0)
            .unwrap()
            .volume_m3();
        let mut asked = Vec::new();
        for k in 0..12 {
            let current_ma = 8.75 + 0.25 * f64::from(k);
            for crowded in [0.80, 0.85] {
                for heating_mw in [
                    110.0, 120.0, 130.0, 135.0, 140.0, 150.0, 160.0, 170.0, 180.0,
                ] {
                    asked.push(ReactorSettings {
                        current_ma,
                        heating_mw,
                        density_e20: shipped.density_e20 * crowded / 0.85 * current_ma
                            / shipped.current_ma,
                        ..shipped.clone()
                    });
                }
            }
        }
        let one = |s: &ReactorSettings| {
            let as_reckoned = on_measured_waves(s, &held, volume_m3)?;
            let worse = ReactorSettings {
                confinement: 0.9,
                ..s.clone()
            };
            let worse = on_measured_waves(&worse, &held, volume_m3)?;
            (is_endless(&as_reckoned) && worse[2] >= 1.0 && worse[4] <= REACTOR_PLATES_BEAR_W_M2)
                .then(|| (s.clone(), as_reckoned, worse))
        };
        let mut found: Vec<_> = std::thread::scope(|scope| {
            let parts: Vec<_> = asked
                .chunks(asked.len().div_ceil(12))
                .map(|part| scope.spawn(|| part.iter().filter_map(&one).collect::<Vec<_>>()))
                .collect();
            parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
        });
        found.sort_by(|a, b| b.2[3].total_cmp(&a.2[3]));
        println!("{name}: {} of {}", found.len(), asked.len());
        for (s, f, worse) in found.iter().take(3) {
            println!(
                "  {} MA, {:.3}, {} MW: {:.0} MW, gain {:.2}, driven {:.2}, grid {:.0} MW, a tenth worse {:.0}, plates {:.1}, beta {:.2}, edge {:.2}",
                s.current_ma, s.density_e20, s.heating_mw, f[0] * 1.0e-6, f[1], f[2], f[3] * 1.0e-6, worse[3] * 1.0e-6, f[4] * 1.0e-6, f[8], f[9]
            );
        }
        assert!(!found.is_empty());
    }
}

/// How well `machine`, a tokamak as shipped, would hold its heat by other fits, over the one it is reckoned by: the least and the most.
fn by_other_fits(machine: ReactorMachine) -> [f64; 2] {
    use crate::physics_utils::plasma::confinement::Fit;
    let shipped = ReactorSettings::default().with_machine(machine);
    let volume_m3 = Equilibrium::new(shipped.tokamak(), 0.0)
        .unwrap()
        .volume_m3();
    let life = shipped.lifecycle(volume_m3);
    let mut burn = Burn::new(&life, 1.0, 8.0).unwrap();
    burn.advance(&life, shipped.heating_mw * 1.0e6, 200.0);
    let flow = &burn.flow;
    let all = Fit::ALL.map(|f| burn.discharge.held_by_s(f, flow.leaked_w) / flow.confinement_s);
    println!("{machine:?}: {all:.2?}");
    [
        all.into_iter().fold(f64::INFINITY, f64::min),
        all.into_iter().fold(0.0, f64::max),
    ]
}

/// How much of its heat each could hold and still pay, run as suits it then and with nothing to spare. `cargo test --release -- --ignored how_much_worse_each_could --nocapture`.
#[test]
#[ignore = "a survey, not a check"]
fn how_much_worse_each_could_hold_its_heat() {
    use crate::projects::fluids::stellarator::settled as bent;
    let holds = [1.0, 0.9, 0.85, 0.8, 0.75, 0.7];
    let slim = ReactorMachine::Slim;
    let machines = [
        ("13-T, 18 coils", slim, WITH_EIGHTEEN),
        ("13-T", slim, REACTOR_SLIM),
        ("13-H", ReactorMachine::Hybrid, REACTOR_HYBRID),
    ];
    for (name, machine, held) in machines {
        let shipped = ReactorSettings::default().with_machine(machine);
        let volume_m3 = Equilibrium::new(shipped.tokamak(), 0.0)
            .unwrap()
            .volume_m3();
        let best = |confinement: f64| {
            let mut best = (f64::NEG_INFINITY, 0.0, 0.0);
            for current_ma in [9.25, 9.5, 9.75, 10.0, 10.25, 10.5] {
                for heating_mw in [130.0, 140.0, 150.0, 160.0, 170.0, 180.0, 190.0] {
                    let asked = run_at(machine, (current_ma, heating_mw), confinement);
                    match on_measured_waves(&asked, &held, volume_m3) {
                        Some(f) if just_burns(&f) && f[3] > best.0 => {
                            best = (f[3], current_ma, heating_mw);
                        }
                        _ => {}
                    }
                }
            }
            best
        };
        let found = std::thread::scope(|s| {
            holds
                .map(|h| s.spawn(move || best(h)))
                .map(|t| t.join().unwrap())
        });
        for (h, (grid_w, ma, mw)) in holds.iter().zip(found) {
            println!("{name} at {h}: {:.0} MW, {ma} MA, {mw} MW", grid_w * 1.0e-6);
        }
    }
    let best = |confinement: f64| {
        let mut best = (f64::NEG_INFINITY, 0.0, 0.0);
        for density in [1.0, 1.1, 1.2, 1.3, 1.4] {
            for heating_mw in [80.0, 90.0, 100.0, 110.0, 120.0, 130.0, 140.0, 150.0] {
                match bent(&REACTOR_STELLARATOR, (density, heating_mw), confinement) {
                    Some(s)
                        if s.crowded <= 1.0
                            && s.heat_w_m <= REACTOR_STELLARATOR_HEAT_W_M
                            && s.changes < 1.0e-3
                            && s.grid_w > best.0 =>
                    {
                        best = (s.grid_w, density, heating_mw);
                    }
                    _ => {}
                }
            }
        }
        best
    };
    let found = std::thread::scope(|s| {
        holds
            .map(|h| s.spawn(move || best(h)))
            .map(|t| t.join().unwrap())
    });
    for (h, (grid_w, density, mw)) in holds.iter().zip(found) {
        println!("13-S at {h}: {:.0} MW, {density}, {mw} MW", grid_w * 1.0e-6);
    }
}

/// `machine` at this current (`MA`) and heating (`MW`) and as near its density limit as shipped.
fn run_at(machine: ReactorMachine, run: (f64, f64), confinement: f64) -> ReactorSettings {
    let shipped = ReactorSettings::default().with_machine(machine);
    let (current_ma, heating_mw) = run;
    ReactorSettings {
        current_ma,
        heating_mw,
        density_e20: shipped.density_e20 * current_ma / shipped.current_ma,
        confinement,
        ..shipped
    }
}

/// Whether what one comes to burns without end at all, with nothing to spare.
fn just_burns(f: &[f64; 10]) -> bool {
    f[2] >= 1.0 && f[4] <= REACTOR_PLATES_BEAR_W_M2 && f[8] <= REACTOR_ENDLESS.beta && f[9] >= 1.0
}

#[test]
fn how_sure_each_is_of_feeding_the_grid_is_as_the_readme_has_it() {
    use crate::physics_utils::plasma::confinement::BentFit;
    use crate::projects::fluids::stellarator::settled as bent;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path.join("src/projects/fluids/README.md")).unwrap();
    let row = |label: &str| -> Vec<String> {
        let line = text
            .lines()
            .find(|l| l.starts_with(&format!("| {label} |")));
        line.unwrap_or_else(|| panic!("no row {label}"))
            .split('|')
            .skip(2)
            .take(4)
            .map(|c| c.trim().replace('`', ""))
            .collect()
    };
    let told = |w: f64| format!("{:+.0} MW", w * 1.0e-6);
    // Which, what it loses, its run, and how much of its heat it can hold and pay, with the run for that.
    let slim = ReactorMachine::Slim;
    let tokamaks = [
        (slim, WITH_EIGHTEEN, (10.25, 160.0), 0.80, (10.5, 170.0)),
        (slim, REACTOR_SLIM, (9.5, 135.0), 0.80, (10.5, 160.0)),
        (
            ReactorMachine::Hybrid,
            REACTOR_HYBRID,
            (10.5, 170.0),
            0.85,
            (10.5, 170.0),
        ),
    ];
    let [mut lost, mut runs, mut grid, mut worse, mut pays, mut wall] = [const { Vec::new() }; 6];
    for (machine, held, run, least, then) in tokamaks {
        let loses = held.loses_helium;
        let volume_m3 = Equilibrium::new(machine.tokamak(), 0.0)
            .unwrap()
            .volume_m3();
        let of = |run, holds| on_measured_waves(&run_at(machine, run, holds), &held, volume_m3);
        let [well, tenth] = [1.0, 0.9].map(|h| of(run, h).unwrap());
        assert!(
            is_endless(&well) && just_burns(&tenth),
            "{well:?} {tenth:?}"
        );
        let last = of(then, least).unwrap();
        println!("{machine:?} {loses}: {well:?}\n{tenth:?}\n{last:?}");
        assert!(just_burns(&last) && last[3] > 0.0, "{last:?}");
        lost.push(format!("{:.0}%", 100.0 * loses));
        runs.push(format!("{} MA, {} MW", run.0, run.1));
        grid.push(told(well[3]));
        worse.push(told(tenth[3]));
        pays.push(format!("{least:.2}"));
        // A fifth of what is fused is the helium's.
        let even = loses * 0.2 * well[0] / machine.tokamak().surface_m2() * 1.0e-6;
        let (from, to) = REACTOR_HELIUM_LANDS;
        wall.push(format!("{:.1} to {:.1}", from * even, to * even));
    }
    let [well, tenth, last] = [((1.1, 80.0), 1.0), ((1.2, 110.0), 0.9), ((1.3, 143.0), 0.8)]
        .map(|(run, h)| bent(&REACTOR_STELLARATOR, run, h).unwrap());
    assert!(last.grid_w > 0.0 && last.crowded < 1.0);
    lost.push(format!("{:.0}%", 100.0 * REACTOR_STELLARATOR.loses_helium));
    grid.push(told(well.grid_w));
    worse.push(told(tenth.grid_w));
    pays.push("0.80".into());
    assert_eq!(row("Helium's heat let out"), lost);
    assert_eq!(row("Run as suits it best")[..3], runs);
    assert_eq!(
        row("On the wall where most helium lands, `MW/m²`")[..3],
        wall
    );
    assert_eq!(row("To the grid, so run"), grid);
    assert_eq!(row("…if it holds its heat a tenth worse"), worse);
    assert_eq!(row("Can hold this much of its heat and still pay"), pays);

    // What the other fits say, at the runs that are shipped.
    let range = |all: &[f64]| {
        let least = all.iter().copied().fold(f64::INFINITY, f64::min);
        let most = all.iter().copied().fold(0.0, f64::max);
        format!("{least:.2} to {most:.2}")
    };
    let run = ReactorSettings::default().with_machine(ReactorMachine::Stellarator);
    let d = run.discharge(1240.0);
    let flow = d.flow(7.0).unwrap();
    let m = &d.machine;
    let theirs = BentFit::ALL.map(|fit| {
        fit.held_s(
            (m.minor_radius_m, m.major_radius_m),
            flow.leaked_w * 1.0e-6,
            d.line_density_m3() * 1.0e-19,
            (m.field_t, m.coils_twist),
        ) / flow.confinement_s
    });
    println!("{theirs:?}");
    let [slim, hybrid] = [ReactorMachine::Slim, ReactorMachine::Hybrid].map(by_other_fits);
    let quoted = row("Would hold, by the other fits");
    assert_eq!(
        [&quoted[1], &quoted[2], &quoted[3]],
        [&range(&slim), &range(&hybrid), &range(&theirs)]
    );
}
