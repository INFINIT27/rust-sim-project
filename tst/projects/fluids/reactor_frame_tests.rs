//! Tests for [`crate::projects::fluids::reactor_frame`], `#[path]`-included into it: what holds our reactors bears what it is to, and what they were first drawn with did not.

use super::*;
use crate::physics_utils::plasma::constants::{CARRIER_MOVED_MAY_PA, STEEL_YOUNGS_PA};
use crate::physics_utils::plasma::structure::moved_apart_pa_m;
use crate::projects::fluids::reactor::ReactorMachine;

const OURS: [Tokamak; 3] = [REACTOR_OWN, REACTOR_LARGE, REACTOR_LARGEST];

#[test]
fn everything_reckoned_bears_its_load() {
    for (name, machine) in ["ITER", "7 m", "10 m", "12 m"]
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
            if check.member != Member::InnerLegs {
                assert!(check.used() < 0.8, "{name}: {check:?}");
            }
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
    for machine in [REACTOR_LARGE, REACTOR_LARGEST] {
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
                wide_m: REACTOR_COIL_WIDE_M * real[0].0 / model.0 .0,
                deep_m: model.1 * vessel.across,
            })
            .collect();
        let load_n = coil_load_n(&machine, REACTOR_COILS);
        let was = borne(&way, &sections, load_n, Ends::Clamped).most_pa;
        println!("as first drawn: {:.0} MPa", was * 1.0e-6);
        assert!(was > 2.0 * COIL_CASE_MAY_PA);
        assert!(checks(&machine, None)[0].most_pa < 0.35 * was);
    }
}

#[test]
fn its_carriers_have_to_be_pinned_at_both_ends() {
    // As ITER's do: Plant Description Document (2001), ch. 2.4, §2.4.6.
    for machine in [REACTOR_LARGE, REACTOR_LARGEST] {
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
    for machine in [REACTOR_LARGE, REACTOR_LARGEST] {
        let (way, sections) = carrier(&machine);
        let each = moved_apart_pa_m(&way, &sections, STEEL_YOUNGS_PA);
        let left = CARRIER_MOVED_MAY_PA - carrier_borne(&machine, Ends::Pinned).most_pa;
        println!("{:.0} mm", 1.0e3 * left / each);
        assert!((0.014..0.1).contains(&(left / each)));
    }
}

#[test]
fn narrower_struts_under_the_dome_would_not_have_borne_it() {
    let narrow = Held {
        struts: &[([(5.60, -6.46), (6.00, -6.53)], 0.22)],
        ..REACTOR_HELD[1]
    };
    for machine in [REACTOR_LARGE, REACTOR_LARGEST] {
        assert!(struts_pa(&machine, &narrow) > CARRIER_MAY_PA);
        assert!(struts_pa(&machine, &REACTOR_HELD[1]) < 0.5 * CARRIER_MAY_PA);
    }
}

#[test]
fn the_largest_ones_solenoid_as_drawn_gives_what_it_is_taken_to() {
    use crate::physics_utils::plasma::coils::solenoid_wb;
    let vessel = Vessel::of(&REACTOR_LARGEST);
    let [inner, outer] = [1.35, 2.15].map(|r| vessel.place((r, 0.0)).0);
    let flux_wb = solenoid_wb(2.15, outer, outer - inner);
    println!("{inner} to {outer} m: {flux_wb} Wb");
    assert!(
        (flux_wb / REACTOR_LARGEST_FLUX_WB.0 - 1.0).abs() < 0.02,
        "{flux_wb}"
    );
}

#[test]
fn more_points_change_nothing() {
    let machine = REACTOR_LARGEST;
    let (way, sections) = coil(&machine);
    let load_n = coil_load_n(&machine, REACTOR_COILS);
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
fn held() -> [(&'static str, Sway); 5] {
    [
        ("ITER, first", ITER, 1.8, -60.0),
        ("ITER, last", ITER, 1.8, -126.0),
        ("7 m", REACTOR_OWN, 1.5, -60.0),
        ("10 m", REACTOR_LARGE, 1.5, -80.0),
        ("12 m", REACTOR_LARGEST, 1.5, -26.0),
    ]
    .map(|(name, machine, beta_n, linked_wb)| (name, swayed(machine, beta_n, linked_wb)))
}

#[test]
fn pushed_sideways_too_coils_and_braces_bear_it() {
    for (name, sway) in held() {
        for check in &checks(&sway.machine, Some(&sway))[..2] {
            println!(
                "{name}: {} {:.0} of {:.0} MPa",
                check.member.label(),
                check.most_pa * 1.0e-6,
                check.may_pa * 1.0e-6
            );
            assert!(check.used() < 0.95, "{name}: {check:?}");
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
            REACTOR_COILS,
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
fn the_long_legged_ones_inner_legs_are_drawn_too_thin() {
    // Not as it should be: open in notes.md. When their legs are drawn thicker, all four are to bear it.
    let used = |machine: &Tokamak| inner_leg_pa(machine) / COIL_LEG_MAY_PA;
    assert!(used(&ITER) < 0.8 && used(&REACTOR_OWN) < 0.8);
    for machine in [REACTOR_LARGE, REACTOR_LARGEST] {
        let used = used(&machine);
        assert!(used > 1.0 && used < 1.25, "{used}");
        // A fifth of a metre more would do. As thick as it was designed would not: the coils go further out than that sum has them.
        let (way, sections) = coil(&machine);
        let deep_m = sections[0].deep_m;
        let outer_m = way.iter().map(|p| p.0).fold(0.0, f64::max);
        let thicker = inner_leg_strained_pa(
            &machine,
            REACTOR_OWN_COILS.design.winding_a_m2,
            (way[0].0 + 0.5 * deep_m, deep_m + 0.2, outer_m),
        );
        assert!(thicker < COIL_LEG_MAY_PA, "{thicker}");
    }
}
