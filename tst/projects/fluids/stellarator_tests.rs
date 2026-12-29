//! Tests for [`crate::projects::fluids::stellarator`], `#[path]`-included into it: its steel holds its coils with something to spare, it fits, and it pays with less than is hoped for.

use super::*;
use crate::physics_utils::plasma::bent::most_t;

const OURS: Tokamak = REACTOR_STELLARATOR;

#[test]
fn it_is_as_large_as_it_is_said_to_be() {
    let half_m = round_half_width_m(&OURS);
    assert!(
        (half_m / OURS.minor_radius_m - 1.0).abs() < 1.0e-3,
        "{half_m}"
    );
    assert!(OURS.is_valid() && OURS.is_stellarator());
}

/// What the cases, the shell and the hub bear over what they may.
fn uses(cage: &Cage) -> [f64; 3] {
    let most = |parts: Vec<&Bears>| parts.into_iter().map(used).fold(0.0, f64::max);
    [
        most(cage.cases.iter().flatten().collect()),
        most(cage.shells.iter().flatten().flatten().collect()),
        most(cage.hub.iter().flatten().flatten().collect()),
    ]
}

#[test]
fn its_steel_holds_its_coils_with_a_tenth_to_spare() {
    // Cut finer, the cases bear a little more, as the shell ends at an edge there. As the app cuts them, they are strained within a hundredth of what they are cut half as fine again.
    let app = 120 * REACTOR_STELLARATOR_STRAIN_FINER;
    let cages = [app, 720, 1440].map(|n| strained(&OURS, REACTOR_STELLARATOR_HOLDING, n).unwrap());
    let [coarse, fine, finest] = cages.each_ref().map(uses);
    println!(
        "{coarse:.3?}, {fine:.3?}, {finest:.3?} of what they may bear; {:.0?} t",
        cages[1].steel_m3.map(|v| 4.0 * 7.9 * v)
    );
    for part in [coarse, fine, finest] {
        assert!(part.iter().all(|u| *u < 0.9), "{part:?}");
    }
    assert!(
        (fine[0] / coarse[0] - 1.0).abs() < 0.01 && (finest[0] / fine[0] - 1.0).abs() < 0.01,
        "{finest:?} {fine:?} {coarse:?}"
    );
    assert!(
        (finest[1] / coarse[1] - 1.0).abs() < 0.03,
        "{finest:?} {coarse:?}"
    );
    // The hub's hardest place does not settle: cut twice as fine it bears a tenth more, at its edge. It is far from what it may.
    assert!(finest[2] < 0.4, "{finest:?}");
    // With no hub, and a shell as thin as the walls, it would not.
    let thin = Holding {
        shell_m: 0.35,
        hub: (0.0, 0.0),
        ..REACTOR_STELLARATOR_HOLDING
    };
    let bad = uses(&strained(&OURS, thin, 240).unwrap());
    assert!(bad[1] > 1.2, "{bad:?}");
}

#[test]
fn its_cases_leave_room_for_the_blanket() {
    let (deep_m, wide_m) = REACTOR_STELLARATOR_HOLDING.walls_m;
    let all = windings(&OURS);
    let apart =
        |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
    let (mut room_m, mut next_m) = (f64::INFINITY, f64::INFINITY);
    for kind in 0..KINDS {
        let coil = &all[4 * kind];
        for at in &coil.middle {
            for i in 0..120 {
                for j in 0..40 {
                    let phi = TAU * f64::from(i) / 120.0;
                    let (r, z) = edge_m(OURS.major_radius_m, TAU * f64::from(j) / 40.0, phi);
                    let edge = [r * phi.cos(), r * phi.sin(), z];
                    room_m = room_m.min(apart(*at, edge) - 0.5 * coil.pack_m.0 - deep_m);
                }
            }
            for (_, other) in all.iter().enumerate().filter(|(k, _)| *k != 4 * kind) {
                let half_m = 0.5 * (coil.pack_m.0 + other.pack_m.0) + 2.0 * wide_m;
                let near_m = other
                    .middle
                    .iter()
                    .map(|p| apart(*at, *p))
                    .fold(f64::INFINITY, f64::min);
                next_m = next_m.min(near_m - half_m);
            }
        }
    }
    println!("{room_m} m before the cases, {next_m} m between them");
    assert!(
        room_m > OURS.gap_m + 0.08 && next_m > 0.0,
        "{room_m} {next_m}"
    );
}

#[test]
fn the_most_field_in_its_coils_is_well_under_what_they_bear() {
    let all = windings(&OURS);
    let most = (0..KINDS).map(|k| most_t(&all, 4 * k)).fold(0.0, f64::max);
    println!("{most} T");
    // Under what a coil of such a superconductor has reached, by a quarter; and as the panel has it.
    assert!(most < 0.75 * REACTOR_STRONG_COILS.most_t, "{most}");
    assert!(
        (most / REACTOR_STELLARATOR_COIL_T - 1.0).abs() < 2.0e-3,
        "{most}"
    );
}

/// Whether it is within the margins it is chosen with.
fn keeps(s: &Settled) -> bool {
    s.crowded <= 1.0
        && s.heat_w_m <= REACTOR_STELLARATOR_HEAT_W_M
        && s.beta <= REACTOR_STELLARATOR_BETA
}

#[test]
fn it_burns_without_end_with_margins_and_feeds_the_grid() {
    let s = settled(&OURS, REACTOR_STELLARATOR_RUN, 1.0).unwrap();
    println!(
        "{s:?}, itself {:.0} MW",
        needs_w(&OURS, REACTOR_STELLARATOR_HOLDING) * 1.0e-6
    );
    assert!(keeps(&s) && s.crowded < 0.9 && s.heat_w_m < 0.9 * REACTOR_STELLARATOR_HEAT_W_M);
    // It is settled: nothing in it still changes, and it has nothing that runs out.
    assert!(s.changes < 1.0e-3, "{}", s.changes);
    assert!(
        (900.0e6..1000.0e6).contains(&s.fusion_w) && s.gain > 10.0,
        "{s:?}"
    );
    assert!((210.0e6..230.0e6).contains(&s.grid_w), "{s:?}");
}

#[test]
fn it_pays_if_it_holds_its_heat_a_tenth_worse_and_keeps_itself_a_fifth_worse() {
    // Denser and heated more, but still within its margins.
    for (confinement, run, least_w) in [(0.9, (1.2, 110.0), 130.0e6), (0.8, (1.3, 143.0), 0.0)] {
        let s = settled(&OURS, run, confinement).unwrap();
        println!("{confinement}: {s:?}");
        assert!(keeps(&s) && s.grid_w > least_w, "{confinement}: {s:?}");
    }
}

#[test]
fn its_surface_is_larger_than_a_round_ones() {
    // Pressed out of the round, it has more for the same volume: never less.
    let ratio = surface_m2(&OURS) / OURS.surface_m2();
    println!("{ratio}");
    assert!((1.05..1.35).contains(&ratio), "{ratio}");
}

#[test]
fn it_holds_its_heat_and_its_density_by_the_published_fits() {
    let asked = ReactorSettings::default().with_machine(ReactorMachine::Stellarator);
    let d = asked.discharge(1240.0);
    // Sudo's, by hand: `0.25 √(280 · 8.28 / (2.199² · 13)) = 1.518`.
    let most = d.machine.density_limit_m3(280.0e6);
    assert!((most / 1.518e20 - 1.0).abs() < 1.0e-3, "{most:e}");
    // ISS04, with the power that leaks as the one that is lost.
    for kev in [4.0, 6.8, 9.0] {
        let flow = d.flow(kev).unwrap();
        let fit = 0.134
            * 2.199_f64.powf(2.28)
            * 13.0_f64.powf(0.64)
            * (flow.leaked_w * 1.0e-6).powf(-0.61)
            * (d.line_density_m3() * 1.0e-19).powf(0.54)
            * 8.28_f64.powf(0.84)
            * 0.418_f64.powf(0.41);
        let held_s = flow.thermal_j / flow.leaked_w;
        assert!((held_s / fit - 1.0).abs() < 1.0e-6, "{held_s} s, {fit} s");
        // It has no current, so none is driven and none warms it; and some of its helium's heat gets out.
        let driving = flow.driving;
        assert_eq!([driving.ohmic_w, driving.bootstrap, d.driven_a()], [0.0; 3]);
        assert!((flow.escaped_w / flow.charged_w - 0.10).abs() < 1.0e-9);
    }
}

#[test]
fn no_tokamak_but_the_hybrid_has_a_twist_of_its_coils_or_loses_helium() {
    let flat = |m: &ReactorMachine| *m != ReactorMachine::Hybrid;
    for machine in ReactorMachine::TOKAMAKS.into_iter().filter(flat) {
        let asked = ReactorSettings::default().with_machine(machine);
        let d = asked.discharge(800.0);
        assert_eq!([d.machine.coils_twist, d.machine.loses_helium], [0.0; 2]);
        assert_eq!(d.flow(8.0).unwrap().escaped_w, 0.0);
        // Its density is held to Greenwald's limit, whatever heats it.
        assert_eq!(
            d.machine.density_limit_m3(1.0e6),
            d.machine.density_limit_m3(1.0e9)
        );
    }
}
