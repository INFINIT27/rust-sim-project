//! Tests for [`crate::projects::fluids::reactor_frame`], `#[path]`-included into it: what holds our reactors bears what it is to, and what they were first drawn with did not.

use super::*;
use crate::physics_utils::plasma::constants::{CARRIER_MOVED_MAY_PA, STEEL_YOUNGS_PA};
use crate::physics_utils::plasma::structure::moved_apart_pa_m;
use crate::projects::fluids::reactor::ReactorMachine;

const OURS: [Tokamak; 4] = [REACTOR_OWN, REACTOR_LARGE, REACTOR_LARGEST, REACTOR_SLIM];

#[test]
fn everything_reckoned_bears_its_load() {
    for (name, machine) in ["ITER", "7 m", "10 m", "12 m", "13 m"]
        .into_iter()
        .zip([ITER].into_iter().chain(OURS))
    {
        for check in checks(&machine, None) {
            println!(
                "{name}: {} {:.0} of {:.0} MPa",
                check.member.label(),
                check.most_pa * 1.0e-6,
                check.may_pa * 1.0e-6
            );
            assert!(check.used() < 0.9, "{name}: {check:?}");
        }
    }
    assert_eq!(checks(&REACTOR_OWN, None).len(), 3);
    assert_eq!(checks(&REACTOR_LARGEST, None).len(), 5);
}

#[test]
fn iters_coil_stretched_down_for_a_long_leg_would_break() {
    // As the long-legged machines' were drawn at first: its bottom 1.6 m deeper and 1.1 further out.
    let eased = |t: f64| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for machine in [REACTOR_LARGE, REACTOR_LARGEST, REACTOR_SLIM] {
        let vessel = Vessel::of(&machine);
        let modelled = short_coil();
        let way: Vec<_> = modelled
            .iter()
            .map(|&((r, z), _)| {
                let share = eased((-z - 2.2) / 3.45);
                vessel.place((r + 1.1 * share * eased((r - 4.0) / 1.5), z - 1.6 * share))
            })
            .collect();
        let sections: Vec<_> = way
            .windows(2)
            .zip(&modelled)
            .map(|(real, model)| Section {
                wide_m: coil_wide_m(&machine, model.0 .0) * real[0].0 / model.0 .0,
                deep_m: model.1 * vessel.across,
            })
            .collect();
        let load_n = coil_load_n(&machine, machine.coils);
        let was = borne(&way, &sections, load_n, Ends::Clamped).most_pa;
        println!("as first drawn: {:.0} MPa", was * 1.0e-6);
        assert!(was > 2.0 * COIL_CASE_MAY_PA);
        assert!(checks(&machine, None)[0].most_pa < 0.35 * was);
    }
}

#[test]
fn its_carriers_have_to_be_pinned_at_both_ends() {
    // As ITER's do: Plant Description Document (2001), ch. 2.4, §2.4.6.
    for machine in [REACTOR_LARGE, REACTOR_LARGEST, REACTOR_SLIM] {
        let [pinned, sliding] =
            [Ends::Pinned, Ends::Sliding].map(|ends| carrier_borne(&machine, ends));
        println!("pinned {pinned:?}\nsliding {sliding:?}");
        assert!(sliding.most_pa > 1.8 * pinned.most_pa);
        // Some 300 tonnes on each rail, for a moment.
        assert!(pinned.held_n.iter().all(|f| (1.0e6..5.0e6).contains(f)));
    }
}

#[test]
fn their_rails_may_be_moved_apart_by_some_centimetres() {
    // As by one growing warmer than the other: what ITER's are squeezed by when they are put in is 14 mm (§2.4.10).
    for machine in [REACTOR_LARGE, REACTOR_LARGEST, REACTOR_SLIM] {
        let (way, sections) = carrier(&machine);
        let each = moved_apart_pa_m(&way, &sections, STEEL_YOUNGS_PA);
        let left = CARRIER_MOVED_MAY_PA - carrier_borne(&machine, Ends::Pinned).most_pa;
        println!("{:.0} mm", 1.0e3 * left / each);
        assert!((0.014..0.1).contains(&(left / each)));
    }
}

#[test]
fn narrower_struts_under_the_dome_would_not_have_borne_it() {
    const NARROW: Strut = Strut {
        foot: [(5.60, -6.46), (6.00, -6.53)],
        share: 0.22,
        ..REACTOR_HELD[1].struts[0]
    };
    let narrow = Held {
        struts: &[NARROW],
        ..REACTOR_HELD[1]
    };
    for machine in [REACTOR_LARGE, REACTOR_LARGEST, REACTOR_SLIM] {
        assert!(struts_pa(&machine, &narrow) > CARRIER_MAY_PA);
        assert!(struts_pa(&machine, &REACTOR_HELD[1]) < 0.5 * CARRIER_MAY_PA);
    }
}

#[test]
fn the_solenoids_as_drawn_give_what_they_are_taken_to() {
    use crate::physics_utils::plasma::coils::solenoid_wb;
    for (machine, field_t, flux_wb) in [
        (REACTOR_LARGE, 2.91, REACTOR_LARGE_FLUX_WB.0),
        (REACTOR_LARGEST, 2.26, REACTOR_LARGEST_FLUX_WB.0),
        (REACTOR_SLIM, 1.695, REACTOR_SLIM_FLUX_WB.0),
    ] {
        let vessel = Vessel::of(&machine);
        let [inner, outer] = REACTOR_MODULES_LONG_M.map(|r| vessel.place((r, 0.0)).0);
        let each_wb = solenoid_wb(1.0, outer, outer - inner);
        println!("SOL {inner} to {outer} m: {} T", flux_wb / each_wb);
        assert!(
            (field_t * each_wb / flux_wb - 1.0).abs() < 0.02,
            "{each_wb}"
        );
        // Clear of the toroidal coils' leg.
        let (way, sections) = coil(&machine);
        assert!(outer + 0.1 < way[0].0 - 0.5 * sections[0].deep_m);
    }
}

#[test]
fn more_points_change_nothing() {
    let machine = REACTOR_LARGEST;
    let (way, sections) = coil(&machine);
    let load_n = coil_load_n(&machine, machine.coils);
    let all = borne(&way, &sections, load_n, Ends::Clamped).most_pa;
    let half: Vec<_> = way.iter().copied().step_by(2).collect();
    let bars: Vec<_> = sections.iter().copied().step_by(2).collect();
    let fewer = borne(&half, &bars, load_n, Ends::Clamped).most_pa;
    assert!((fewer / all - 1.0).abs() < 0.03, "{fewer} {all}");
}

/// `machine` with its plasma at a normalised pressure of `beta_n`, its coils having `linked_wb` through it.
fn swayed(machine: Tokamak, beta_n: f64, linked_wb: f64) -> Sway {
    let magnetic = machine.field_t.powi(2) / (2.0 * VACUUM_PERMEABILITY);
    let pressure = beta_n / machine.normalised_beta(1.0) * magnetic;
    let plasma = Equilibrium::with_mean_pressure(machine, pressure).unwrap();
    sway(&plasma, linked_wb).unwrap()
}

/// Each machine as it is held in the middle of its burn, and ITER at the end of its own.
fn held() -> [(&'static str, Sway); 6] {
    [
        ("ITER, first", ITER, 1.8, -60.0),
        ("ITER, last", ITER, 1.8, -126.0),
        ("7 m", REACTOR_OWN, 1.5, -60.0),
        ("10 m", REACTOR_LARGE, 1.5, -80.0),
        ("12 m", REACTOR_LARGEST, 1.5, 7.0),
        ("13 m", REACTOR_SLIM, 1.8, 0.0),
    ]
    .map(|(name, machine, beta_n, linked_wb)| (name, swayed(machine, beta_n, linked_wb)))
}

#[test]
fn pushed_sideways_too_coils_and_braces_bear_it() {
    let mut over = Vec::new();
    for (name, sway) in held() {
        for check in &checks(&sway.machine, Some(&sway))[..2] {
            println!(
                "{name}: {} {:.0} of {:.0} MPa",
                check.member.label(),
                check.most_pa * 1.0e-6,
                check.may_pa * 1.0e-6
            );
            if check.used() > 1.0 {
                over.push((name, check.member));
            }
        }
        assert_eq!(sway.braces_pa.len(), 6);
        let worst = (0..sway.strained_pa.len())
            .max_by(|&a, &b| sway.strained_pa[a].total_cmp(&sway.strained_pa[b]))
            .unwrap();
        println!(
            "  worst at {:?} of {:?}",
            sway.joints[worst], sway.machine.major_radius_m
        );
    }
    // All that is over its limit, by name. The first machine is kept as it was, to compare with: its cases, of ITER's shape, are thin at the shoulders.
    assert_eq!(over, [("7 m", Member::Coils)]);
}

#[test]
fn cases_as_narrow_all_round_as_at_the_leg_would_have_too_little_to_spare() {
    let sway = swayed(REACTOR_SLIM, 1.8, 0.0);
    let machine = sway.machine;
    let (way, sections) = coil(&machine);
    let count = sway.joints.len();
    let pushes: Vec<f64> = (0..count)
        .map(|i| {
            let (a, b) = (sway.joints[i], sway.joints[(i + 1) % count]);
            sway.pushes_n_m[i] * (b.0 - a.0).hypot(b.1 - a.1)
        })
        .collect();
    let (leg, else_) = REACTOR_SLIM_COIL_WIDE_M;
    // The most strain there is with cases `else_` wide away from the leg, over what there may be, in the middle of each stretch.
    let used = |wide_m: f64| {
        let vessel = Vessel::of(&machine);
        let narrower = |i: usize, s: &Section| {
            let at = 0.5 * (sway.joints[i].0 + sway.joints[(i + 1) % count].0);
            let on = from_leg(vessel.model((at, 0.0)).0);
            let [is, was] = [wide_m, else_].map(|w| leg + (w - leg) * on);
            Section {
                wide_m: s.wide_m * is / was,
                ..*s
            }
        };
        let all: Vec<Section> = (0..count).map(|i| narrower(i, &sway.sections[i])).collect();
        let steel = (STEEL_YOUNGS_PA, STEEL_POISSON);
        let borne = wrung(
            &sway.joints,
            &all,
            &pushes,
            &sway.braces,
            machine.coils,
            steel,
        )
        .unwrap();
        let load_n = coil_load_n(&machine, machine.coils);
        let (_, pulled) = borne_all_along(&way, &all[..sections.len()], load_n, Ends::Clamped);
        let most = (0..pulled.len())
            .map(|i| {
                let found = &borne.stretches[i];
                together_pa(
                    pulled[i].most_pa + all[i].bent_over_pa(found.bending_n_m),
                    all[i].sheared_pa(found.twist_n_m),
                )
            })
            .fold(0.0, f64::max);
        most / COIL_CASE_MAY_PA
    };
    let [narrow, ours] = [leg, else_].map(used);
    println!("{narrow:.3}, {ours:.3}");
    assert!(narrow > 0.9 && ours < 0.85);
}

#[test]
fn a_closed_coil_is_not_turned_round_the_axis() {
    for (name, sway) in held() {
        let count = sway.joints.len();
        let (mut sum, mut all) = (0.0, 0.0);
        for (i, push) in sway.pushes_n_m.iter().enumerate() {
            let (a, b) = (sway.joints[i], sway.joints[(i + 1) % count]);
            let torque = push * (b.0 - a.0).hypot(b.1 - a.1) * 0.5 * (a.0 + b.0);
            sum += torque;
            all += torque.abs();
        }
        assert!(sum.abs() < 1.0e-9 * all, "{name}: {sum} of {all}");
    }
}

#[test]
fn iters_braces_bear_about_what_its_makers_reckon() {
    let [_, (_, last), ..] = held();
    let mega: Vec<f64> = last
        .borne
        .braces_n
        .iter()
        .map(|n| n.abs() * 1.0e-6)
        .collect();
    println!("keys and plates: {mega:.1?} MN");
    // Four keys a side of 15 to 19 MN each.
    for keys in [mega[0], mega[5]] {
        assert!(keys > 0.8 * 60.0 && keys < 1.2 * 76.0, "{mega:?}");
    }
    // 22.7 MN and 25.6. Ours bear less, about a half and two thirds: they are plates alone, without the cases' stiffer corners, and the coils bear the more for it.
    for (ours, theirs) in [(mega[2], 22.7), (mega[3], 25.6)] {
        assert!(ours > 0.4 * theirs && ours < 1.2 * theirs, "{mega:?}");
    }
}

#[test]
fn without_plates_between_them_the_coils_would_not_bear_it() {
    for (name, sway) in held() {
        let without: Vec<Brace> = sway
            .braces
            .iter()
            .enumerate()
            .map(|(k, brace)| Brace {
                thick_m: if (1..5).contains(&k) {
                    1.0e-6
                } else {
                    brace.thick_m
                },
                ..*brace
            })
            .collect();
        let count = sway.joints.len();
        let pushes: Vec<f64> = (0..count)
            .map(|i| {
                let (a, b) = (sway.joints[i], sway.joints[(i + 1) % count]);
                sway.pushes_n_m[i] * (b.0 - a.0).hypot(b.1 - a.1)
            })
            .collect();
        let steel = (STEEL_YOUNGS_PA, STEEL_POISSON);
        let bent = |found: &Sideways| {
            let most = found.stretches.iter().map(|s| s.moved_m.abs());
            most.fold(0.0, f64::max)
        };
        let found = wrung(
            &sway.joints,
            &sway.sections,
            &pushes,
            &without,
            sway.machine.coils,
            steel,
        )
        .unwrap();
        println!(
            "{name}: {:.0} mm, not {:.0}",
            1e3 * bent(&found),
            1e3 * bent(&sway.borne)
        );
        assert!(bent(&found) > 1.5 * bent(&sway.borne), "{name}");
    }
}

#[test]
fn at_the_start_of_a_pulse_they_bear_it_too() {
    // A quarter of the current, and the solenoid at the first end of its swing.
    for (name, machine, swing_wb) in [
        ("ITER", ITER, ReactorMachine::Iter.flux_wb().0),
        ("7 m", REACTOR_OWN, ReactorMachine::Own.flux_wb().0),
        ("10 m", REACTOR_LARGE, ReactorMachine::Large.flux_wb().0),
        ("12 m", REACTOR_LARGEST, ReactorMachine::Largest.flux_wb().0),
        ("13 m", REACTOR_SLIM, ReactorMachine::Slim.flux_wb().0),
    ] {
        let begun = Tokamak {
            current_a: 0.25 * machine.current_a,
            ..machine
        };
        let sway = swayed(begun, 0.3, 0.5 * swing_wb);
        for check in &checks(&begun, Some(&sway))[..2] {
            println!(
                "{name}, begun: {} {:.0} of {:.0} MPa",
                check.member.label(),
                check.most_pa * 1.0e-6,
                check.may_pa * 1.0e-6
            );
            assert!(check.used() < 0.95, "{name}: {check:?}");
        }
    }
}

#[test]
fn every_inner_leg_bears_its_load_with_some_to_spare() {
    for machine in [
        ITER,
        REACTOR_OWN,
        REACTOR_LARGE,
        REACTOR_LARGEST,
        REACTOR_SLIM,
    ] {
        let used = inner_leg_pa(&machine) / COIL_LEG_MAY_PA;
        println!(
            "LEG {} m: {}",
            machine.major_radius_m,
            used * COIL_LEG_MAY_PA / 1e6
        );
        assert!(used < 0.9, "{used}");
    }
}

#[test]
fn the_readme_quotes_what_comes_out() {
    let readme = include_str!("../../../src/projects/fluids/README.md");
    let quoted = |label: &str| -> Vec<Option<f64>> {
        let row = readme
            .lines()
            .find(|l| l.trim_start().starts_with(&format!("| {label}")))
            .unwrap_or_else(|| panic!("no row {label}"));
        let cells: Vec<&str> = row.trim().trim_matches('|').split('|').collect();
        assert_eq!(cells.len(), 6, "{row}");
        cells[1..]
            .iter()
            .map(|c| c.trim().trim_matches('`').parse().ok())
            .collect()
    };
    // The most of each: ITER is held at two moments.
    let names = ["ITER", "7 m", "10 m", "12 m", "13 m"];
    let all = held();
    let most = |member: Member, swayed: bool| {
        names.map(|name| {
            all.iter()
                .filter(|(held, _)| held.starts_with(name))
                .flat_map(|(_, sway)| checks(&sway.machine, swayed.then_some(sway)))
                .filter(|check| check.member == member)
                .map(|check| check.most_pa * 1.0e-6)
                .reduce(f64::max)
        })
    };
    for (label, is) in [
        ("Toroidal coils' cases", most(Member::Coils, true)),
        ("…by their own pull alone", most(Member::Coils, false)),
        ("Their inner legs", most(Member::InnerLegs, true)),
        ("Braces between them", most(Member::Braces, true)),
        ("Vessel's inner wall", most(Member::InnerWall, true)),
        ("Divertor's carriers", most(Member::Carrier, true)),
        ("Struts under its blocks", most(Member::Struts, true)),
    ] {
        for ((says, is), name) in quoted(label).into_iter().zip(is).zip(names) {
            let agree = match (says, is) {
                (Some(says), Some(is)) => (says - is).abs() < 1.5,
                (None, None) => true,
                _ => false,
            };
            assert!(agree, "{label}, {name}: it says {says:?}, and is {is:?}");
        }
    }
}

#[test]
fn the_solenoid_of_the_third_is_strained_far_less_than_iters() {
    use crate::physics_utils::plasma::coils::solenoid_hoop_pa;
    // Before there is a plasma, swung all the way: as wide as they are drawn, ITER's in its published 13 T.
    let before = |machine: &Tokamak, field_t| {
        let module = windings(machine).pop().unwrap();
        solenoid_hoop_pa(field_t, module.at_m.0 + 0.5 * module.wide_m, module.wide_m)
    };
    let (iters, ours) = (before(&ITER, 13.0), before(&REACTOR_LARGEST, 2.26));
    println!("before: {iters:.3e}, {ours:.3e} Pa");
    assert!((1.2e8..1.6e8).contains(&iters) && ours < 0.2 * iters);
    // With the plasma up: from where its burn begins to the end of the swing.
    let worst = |machine: Tokamak, webers: [f64; 3]| {
        let all = webers.map(|linked_wb| solenoid_bears(&swayed(machine, 1.5, linked_wb).rings));
        all.into_iter()
            .fold((0.0_f64, 0.0_f64), |a, b| (a.0.max(b.0), a.1.max(b.1)))
    };
    let iters = worst(ITER, [-60.0, -90.0, -126.0]);
    let ours = worst(REACTOR_LARGEST, [7.0, -150.0, -300.0]);
    println!("burning: {iters:?}, {ours:?}");
    assert!(ours.0 < 3.5 && ours.0 < 0.6 * iters.0);
    assert!(ours.1 < 5.0e7 && ours.1 < iters.1);
}

#[test]
fn the_seconds_solenoid_gives_more_and_is_still_strained_less_than_iters() {
    use crate::physics_utils::plasma::coils::solenoid_hoop_pa;
    let module = windings(&REACTOR_LARGE).pop().unwrap();
    let outer_m = module.at_m.0 + 0.5 * module.wide_m;
    let before = solenoid_hoop_pa(2.91, outer_m, module.wide_m);
    // Some 244 of its 400 Wb are used once its current is up: from there to the end of the swing.
    let all =
        [-44.0, -120.0, -200.0].map(|wb| solenoid_bears(&swayed(REACTOR_LARGE, 1.5, wb).rings));
    println!("before: {before:.3e} Pa, burning: {all:?}");
    // ITER's come to 136 MPa and, burning, to 8.8 T and 71 MPa.
    assert!((2.0e7..3.5e7).contains(&before));
    assert!(all.iter().all(|(t, pa)| *t < 5.0 && *pa < 7.0e7));
}
