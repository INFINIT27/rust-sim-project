//! Tests for [`crate::projects::fluids::reactor_flow`], `#[path]`-included into it: the ways into the plasma
//! and out of it, the pellet's, and the streaks drawn along them.

use super::*;
use crate::physics_utils::plasma::constants::SPARC;
use crate::projects::fluids::reactor::{hold, ReactorMachine, ReactorSettings};
use std::f64::consts::{PI, TAU};
use std::sync::OnceLock;

/// `machine` as run at `kev`, held.
fn made(machine: ReactorMachine, kev: f64) -> (HeldPlasma, Discharge) {
    let settings = ReactorSettings::default().with_machine(machine);
    let volume = Equilibrium::new(machine.tokamak(), 0.0)
        .unwrap()
        .volume_m3();
    let discharge = settings.discharge(volume);
    (hold(&discharge, kev).unwrap(), discharge)
}

/// ITER at 9 keV: made once, as it takes a while.
fn iter() -> &'static (HeldPlasma, Discharge) {
    static HELD: OnceLock<(HeldPlasma, Discharge)> = OnceLock::new();
    HELD.get_or_init(|| made(ReactorMachine::Iter, 9.0))
}

/// `(R, Z)` and the angle of a place.
fn polar([x, y, z]: [f64; 3]) -> (f64, f64, f64) {
    (x.hypot(z), y, z.atan2(x))
}

#[test]
fn a_path_is_as_long_as_its_parts_and_gives_any_place_on_it() {
    let path = Path::new(vec![[0.0; 3], [3.0, 0.0, 0.0], [3.0, 4.0, 0.0]]);
    assert_eq!(path.length_m(), 7.0);
    assert_eq!(path.at(1.5), [1.5, 0.0, 0.0]);
    assert_eq!(path.at(5.0), [3.0, 2.0, 0.0]);
    assert_eq!(path.at(-1.0), [0.0; 3]);
    assert_eq!(path.at(99.0), [3.0, 4.0, 0.0]);
}

#[test]
fn what_has_become_gas_goes_slower() {
    let points = vec![[0.0; 3], [4.0, 0.0, 0.0], [6.0, 0.0, 0.0]];
    let path = Path::part_gas(points, |k| k >= 1);
    assert_eq!(path.length_m(), 4.0 + 2.0 * REACTOR_GAS_SLOWER);
    assert_eq!(path.at(3.0), [3.0, 0.0, 0.0]);
    let on = path.at(4.0 + REACTOR_GAS_SLOWER);
    assert!((on[0] - 5.0).abs() < 1e-12);
    // On every way out it is so from the plate to the pump, and only there.
    for path in &iter().0.exhaust {
        let points = path.points();
        let plate = points.len() - REACTOR_TURN_POINTS - REACTOR_DUCT_M.len();
        for (k, pair) in points.windows(2).enumerate() {
            let slower = (path.along_m[k + 1] - path.along_m[k]) / apart_m(pair[0], pair[1]);
            let meant = if k >= plate { REACTOR_GAS_SLOWER } else { 1.0 };
            assert!((slower - meant).abs() < 1e-6, "{k}: {slower}");
        }
    }
}

#[test]
fn gas_is_not_drawn_where_the_room_it_goes_round_in_is_cut_away() {
    // Along x at first, in the opening; then off to the back, out of it.
    let points = vec![[5.0, 0.0, 0.0], [6.0, 0.0, 0.0], [-6.0, 0.0, 1.0]];
    let gas = Path::part_gas(points.clone(), |_| true);
    assert!(!gas.is_seen(0.0) && !gas.is_seen(2.0));
    assert!(gas.is_seen(gas.length_m()));
    assert!(tail(&gas, 2.0, 1.0, 1.0, true)
        .chunks(8)
        .all(|s| s[3] == 0.0));
    // Of a machine that is whole, all of it is.
    assert!(tail(&gas, 2.0, 1.0, 1.0, false)
        .chunks(8)
        .all(|s| s[3] > 0.0));
    let plasma = Path::new(points);
    assert!(plasma.is_seen(0.5));
    assert!(tail(&plasma, 1.0, 0.5, 1.0, true)
        .chunks(8)
        .all(|s| s[3] > 0.0));
}

#[test]
fn what_leaves_goes_round_the_plasma_to_both_plates_and_ends_at_a_pump() {
    for (held, machine) in [
        (&iter().0, ITER),
        (&made(ReactorMachine::Sparc, 7.0).0, SPARC),
        (&made(ReactorMachine::Large, 12.0).0, REACTOR_LARGE),
        (&made(ReactorMachine::Largest, 12.0).0, REACTOR_LARGEST),
        (&made(ReactorMachine::Slim, 12.0).0, REACTOR_SLIM),
    ] {
        let vessel = Vessel::of(&machine);
        let e = &held.equilibrium;
        assert_eq!(held.exhaust.len(), REACTOR_EXHAUST_WAYS, "none is lost");
        assert_eq!(held.gas.len(), 2 * REACTOR_GAS_VALVES_DEG.len());
        let mut sides = [0, 0];
        for path in held.exhaust.iter().chain(&held.gas) {
            // Never in the plasma, and at the end where a pump is.
            for &p in path.points() {
                let (r, z, _) = polar(p);
                assert!(!e.contains(r, z), "({r}, {z}) is in the plasma");
            }
            let (r, z, around) = polar(*path.points().last().unwrap());
            let (to_r, to_z) = vessel.place(Divertor::of(&machine).duct_m[6]);
            assert!((r - to_r).abs() < 1e-9 && (z - to_z).abs() < 1e-9);
            assert!(Divertor::of(&machine).pumps_deg.iter().any(|d| {
                let off = (around - d.to_radians()).rem_euclid(TAU);
                off.min(TAU - off) < 1e-9
            }));
            // Where it met a plate: the last point before the way under the divertor.
            let ways = path.points().len() - REACTOR_TURN_POINTS - (REACTOR_DUCT_M.len() - 1);
            let (r, z, _) = polar(path.points()[ways - 1]);
            let (r, z) = vessel.model((r, z));
            assert!(Divertor::of(&machine).is_at_plate(r, z), "({r}, {z})");
            sides[usize::from(r > REACTOR_DOME_M.0)] += 1;
        }
        assert!(sides[0] >= 12 && sides[1] >= 12, "{sides:?}");
    }
}

#[test]
fn what_leaves_never_turns_back_on_its_way_round_to_a_pump() {
    let sparc = made(ReactorMachine::Sparc, 7.0).0;
    let large = made(ReactorMachine::Large, 12.0).0;
    let largest = made(ReactorMachine::Largest, 12.0).0;
    let slim = made(ReactorMachine::Slim, 12.0).0;
    for held in [&iter().0, &sparc, &large, &largest, &slim] {
        let (mut back, mut most) = (0, 0.0_f64);
        for path in held.exhaust.iter().chain(&held.gas) {
            // The way round between each two points, short of half a turn.
            let turns: Vec<f64> = path
                .points()
                .windows(2)
                .map(|w| (polar(w[1]).2 - polar(w[0]).2 + PI).rem_euclid(TAU) - PI)
                .collect();
            let plate = path.points().len() - REACTOR_TURN_POINTS - REACTOR_DUCT_M.len();
            let way = turns[plate - 1].signum();
            let after: f64 = turns[plate..].iter().map(|t| t * way).sum();
            back += usize::from(turns[plate..].iter().any(|t| t * way < -1e-9));
            most = most.max(-after);
        }
        // Nor anywhere sharply, from the plate to the pump.
        let sharpest = held
            .exhaust
            .iter()
            .chain(&held.gas)
            .flat_map(|path| {
                let plate = path.points().len() - REACTOR_TURN_POINTS - REACTOR_DUCT_M.len();
                let bend = |w: &[[f64; 3]]| {
                    let dot: f64 = (0..3)
                        .map(|i| (w[1][i] - w[0][i]) * (w[2][i] - w[1][i]))
                        .sum();
                    dot / (apart_m(w[0], w[1]) * apart_m(w[1], w[2]))
                };
                path.points()[plate - 1..]
                    .windows(3)
                    .map(bend)
                    .collect::<Vec<_>>()
            })
            .fold(1.0, f64::min);
        println!("sharpest bend {} degrees", sharpest.acos().to_degrees());
        assert!(sharpest > 60.0_f64.to_radians().cos());
        println!("{back} turn back, by up to {} degrees", most.to_degrees());
        assert_eq!(back, 0);
    }
}

#[test]
fn the_legs_run_from_the_x_point_to_a_plate_each_along_the_edges_flux() {
    let (held, _) = iter();
    let e = &held.equilibrium;
    for (leg, side) in held.legs.iter().zip([-1.0, 1.0]) {
        assert_eq!(leg[0], e.x_point_m());
        let &(r, z) = leg.last().unwrap();
        assert!(REACTOR_SHORT_DIVERTOR.is_at_plate(r, z) && leg.len() < 200);
        assert!((r - leg[0].0) * side > 0.2, "to its own side");
        for &(r, z) in &leg[1..] {
            assert!((e.normalised_flux(r, z) - 1.0).abs() < 1e-3);
        }
    }
}

#[test]
fn a_pellet_boils_away_in_the_outer_part_of_iters_plasma() {
    let (held, discharge) = iter();
    let atoms = 0.9 * 92.0e-9 * 6.1e28;
    let (path, left) = pellet_track(held, discharge, 9.0, atoms);
    assert_eq!(path.points().len(), left.len());
    assert_eq!((left[0], *left.last().unwrap()), (1.0, 0.0));
    let flight = Flight {
        path,
        left,
        ions: atoms,
        gone_m: 0.0,
    };
    let deep = flight.depth_m();
    println!("iter pellet {deep} m");
    // Well short of the middle, two metres in: why where it is let go matters.
    assert!((0.1..1.0).contains(&deep), "{deep}");
    // Colder, further.
    let (path, left) = pellet_track(held, discharge, 3.0, atoms);
    let cold = Flight {
        path,
        left,
        ..flight
    };
    assert!(cold.depth_m() > 1.3 * deep);
}

#[test]
fn a_flight_has_all_of_its_pellet_until_it_boils_and_none_at_its_end() {
    let points = (0..=10).map(|k| [f64::from(k), 0.0, 0.0]).collect();
    let mut flight = Flight {
        path: Path::new(points),
        left: (0..=10)
            .map(|k| (1.0 - 0.2 * f64::from(k - 5)).clamp(0.0, 1.0))
            .collect(),
        ions: 1.0,
        gone_m: 3.0,
    };
    assert_eq!(flight.share_left(), 1.0);
    assert_eq!(flight.depth_m(), 5.0);
    flight.gone_m = 8.0;
    assert!((flight.share_left() - 0.4).abs() < 1e-12 && !flight.is_over());
    let drawn = flight.segments(1.0);
    assert_eq!(drawn.len(), REACTOR_STREAK_PIECES * SEGMENT_FLOATS);
    assert_eq!(drawn[drawn.len() - 4], 8.0, "its head is where it is");
    flight.gone_m = 10.0;
    assert!(flight.is_over() && flight.share_left() == 0.0);
}

#[test]
fn as_many_streaks_are_lit_as_asked_and_they_move_on_at_their_speed() {
    let round: Vec<[f64; 3]> = (0..=100)
        .map(|k| placed((5.0, 0.0), PI * f64::from(k) / 100.0))
        .collect();
    let paths = [Path::new(round)];
    let lit = |segments: &[f32]| {
        segments
            .chunks(SEGMENT_FLOATS)
            .filter(|s| s[3] > 0.0)
            .count()
    };
    let at = |count, clock| streaks(&paths, count, 20, 1, clock, (2.0, 0.5), true);
    for count in [0, 7, 20, 50] {
        let drawn = at(count, 0.3);
        assert_eq!(drawn.len(), 20 * REACTOR_STREAK_PIECES * SEGMENT_FLOATS);
        assert_eq!(lit(&drawn), count.min(20) * REACTOR_STREAK_PIECES);
    }
    // A tenth of a second at 2 m/s, but for those that have come to the end and begun again.
    let head = |s: &[f32], k: usize| {
        let end = (k + 1) * REACTOR_STREAK_PIECES * SEGMENT_FLOATS;
        Path::new(vec![
            [0.0; 3],
            [s[end - 4], s[end - 3], s[end - 2]].map(f64::from),
        ])
        .points()[1]
    };
    let (then, now) = (at(20, 1.0), at(20, 1.1));
    let moved = (0..20).filter(|&k| (apart_m(head(&then, k), head(&now, k)) - 0.2).abs() < 1e-3);
    assert!(moved.count() >= 17);
    // No ways, no streaks.
    assert_eq!(lit(&streaks(&[], 9, 20, 0, 0.0, (2.0, 0.5), true)), 0);
}

#[test]
fn the_pump_ahead_is_the_first_one_that_way_with_room_to_turn() {
    use crate::projects::fluids::constants::REACTOR_LARGEST;
    let degrees =
        |around: f64, sense| pump_ahead(&REACTOR_LARGEST, around.to_radians(), sense).to_degrees();
    for (around, sense, pump) in [
        (70.0, 1.0, 100.0),
        (85.0, -1.0, 60.0),
        // Too near to turn into: the next.
        (95.0, 1.0, 140.0),
        // Over the opening, and round past the end of a turn.
        (310.0, 1.0, 420.0),
        (50.0, -1.0, -60.0),
        (-180.0, 1.0, -140.0),
    ] {
        let got = degrees(around, sense);
        assert!((got - pump).abs() < 1e-9, "{around} {sense}: {got}");
    }
}

#[test]
fn a_vessels_places_go_back_to_where_they_were_and_its_coils_stand_where_they_should() {
    use crate::projects::fluids::constants::REACTOR_OWN;
    for machine in [
        ITER,
        SPARC,
        REACTOR_OWN,
        REACTOR_LARGE,
        REACTOR_LARGEST,
        REACTOR_SLIM,
    ] {
        let vessel = Vessel::of(&machine);
        for r in [1.5, 3.0, 3.12, 3.7, 4.2, 6.2, 9.0, 13.0] {
            let (back, up) = vessel.model(vessel.place((r, -2.0)));
            assert!(
                (back - r).abs() < 1e-9 && (up + 2.0).abs() < 1e-9,
                "{r} {back}"
            );
        }
        let (face, _) = vessel.place((REACTOR_COIL_FACE_M, 0.0));
        assert!((face - machine.coil_face_m()).abs() < 1e-9);
    }
    // ITER is as modelled, and in the second the coils' field is what it was chosen by.
    assert!((Vessel::of(&ITER).place((2.0, 1.0)).0 - 2.0).abs() < 1e-9);
    let face_t = REACTOR_LARGE.field_t * REACTOR_LARGE.major_radius_m / REACTOR_LARGE.coil_face_m();
    assert!((11.5..11.65).contains(&face_t), "{face_t}");
}

#[test]
fn iters_outer_leg_is_as_short_as_a_short_one() {
    use crate::physics_utils::plasma::constants::SHORT_LEG;
    let [_, outer] = legs_m(&iter().0.equilibrium);
    let long_m: f64 = outer
        .windows(2)
        .map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1))
        .sum();
    let over = long_m / ITER.minor_radius_m;
    let out = (outer[outer.len() - 1].0 - outer[0].0) / ITER.minor_radius_m;
    println!("leg {over} {out}");
    assert!((out - SHORT_LEG.outwards).abs() < 0.02, "{out}");
    assert!((over / SHORT_LEG.length - 1.0).abs() < 0.05, "{over}");
}

#[test]
fn a_long_leg_is_as_long_and_ends_as_far_out_as_it_is_reckoned_with() {
    let held = made(ReactorMachine::Large, 12.0).0;
    let [_, outer] = &held.legs;
    let long_m: f64 = outer
        .windows(2)
        .map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1))
        .sum();
    let half_m = REACTOR_LARGE.minor_radius_m;
    let end = outer[outer.len() - 1];
    assert!((long_m / half_m - LONG_LEG.length).abs() < 1e-3);
    assert!(((end.0 - outer[0].0) / half_m - LONG_LEG.outwards).abs() < 1e-9);
    // On its plate, within a finger's breadth.
    let (r, z) = Vessel::of(&REACTOR_LARGE).model(end);
    let ((r0, z0), (r1, z1)) = REACTOR_LONG_DIVERTOR.plates[1];
    let off = z - (z0 + (r - r0) / (r1 - r0) * (z1 - z0));
    assert!((r0..r1).contains(&r) && off.abs() < 0.02, "{r} {off}");
}
