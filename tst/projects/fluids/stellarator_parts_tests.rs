use super::*;
use crate::physics_utils::plasma::bent::field_t;
use crate::projects::fluids::stellarator::{strained, windings};
use crate::projects::fluids::stellarator_shape::{case_half_m, plates};
use std::sync::OnceLock;

const OURS: crate::physics_utils::plasma::machine::Tokamak = REACTOR_STELLARATOR;

fn made() -> &'static (Inside, Divertor) {
    static MADE: OnceLock<(Inside, Divertor)> = OnceLock::new();
    MADE.get_or_init(|| {
        let all = windings(&OURS);
        let inside = Inside::new(
            OURS.major_radius_m,
            &|at| field_t(&all, at),
            [97, 97],
            96,
            REACTOR_STELLARATOR_MARGIN_M,
        )
        .unwrap();
        let now = std::time::Instant::now();
        let divertor = Divertor::new(&inside);
        println!("{:.0?}", now.elapsed());
        (inside, divertor)
    })
}

fn apart(a: Place, b: Place) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

#[test]
fn what_goes_in_and_out_clears_the_steel_and_each_other() {
    let wall = made().0.outside(REACTOR_STELLARATOR_WALL_M);
    let coils = windings(&OURS);
    let frames: Vec<_> = coils.iter().map(|c| c.frames()).collect();
    let shell = plates(&strained(&OURS, REACTOR_STELLARATOR_HOLDING, 120).unwrap());
    let dot = |a: Place, b: Place| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let all = fittings();
    assert_eq!(all.len(), 28);
    let steps = 56;
    let line = |f: &Fitted| -> Vec<Place> {
        (0..=steps)
            .map(|k| {
                f.at(
                    &wall,
                    REACTOR_STELLARATOR_PIPE_M * f64::from(k) / f64::from(steps),
                )
            })
            .collect()
    };
    let lines: Vec<Vec<Place>> = all.iter().map(line).collect();
    for (n, (fitted, line)) in all.iter().zip(&lines).enumerate() {
        let mut room_m = f64::INFINITY;
        for (coil, frames) in coils.iter().zip(&frames) {
            let (deep, wide) = case_half_m(coil);
            for (at, [along, inwards, across]) in coil.middle.iter().zip(frames) {
                for q in line {
                    let to = [0, 1, 2].map(|i| q[i] - at[i]);
                    let past = |by: f64, half: f64| (by.abs() - half).max(0.0);
                    let off = dot(to, *along)
                        .hypot(past(dot(to, *inwards), deep))
                        .hypot(past(dot(to, *across), wide));
                    room_m = room_m.min(off);
                }
            }
        }
        let mut shell_m = f64::INFINITY;
        for plate in &shell {
            let [a, b, c, d] = [plate.ends[0], plate.ends[1], plate.next[1], plate.next[0]]
                .map(|(c, k)| coils[c].middle[k]);
            for i in 0..=6 {
                let t = f64::from(i) / 6.0;
                let on = [0, 1, 2].map(|k| 0.5 * ((1.0 - t) * (a[k] + d[k]) + t * (b[k] + c[k])));
                shell_m = line.iter().map(|q| apart(*q, on)).fold(shell_m, f64::min);
            }
        }
        shell_m -= 0.5 * REACTOR_STELLARATOR_HOLDING.shell_m;
        let mut next_m = f64::INFINITY;
        for (m, other) in lines.iter().enumerate().filter(|(m, _)| *m != n) {
            for q in line {
                next_m = other
                    .iter()
                    .map(|p| apart(*p, *q))
                    .fold(next_m, |a, b| a.min(b - all[m].radius_m));
            }
        }
        if n % 4 == 0 {
            println!("{:?} {:.2} m: {room_m:.2} to the cases, {shell_m:.2} to the shell, {next_m:.2} to the next", fitted.what, fitted.radius_m);
        }
        // Its own wall, and something to keep it off the cold steel.
        for (m, to) in [("cases", room_m), ("shell", shell_m), ("next", next_m)] {
            assert!(to > fitted.radius_m + 0.1, "{fitted:?}: {to} m to the {m}");
        }
    }
    // Four of each, half of the salt's pipes in and half out, those in below.
    for (what, count) in [
        (Fitting::Launcher, 4),
        (Fitting::Pump, 8),
        (Fitting::Pellets, 4),
        (Fitting::Gas, 4),
        (Fitting::SaltIn, 4),
        (Fitting::SaltOut, 4),
    ] {
        assert_eq!(
            all.iter().filter(|f| f.what == what).count(),
            count,
            "{what:?}"
        );
    }
    assert!(all.iter().all(|f| match f.what {
        Fitting::SaltIn => f.way < 0.0,
        Fitting::SaltOut => f.way > 0.0,
        _ => true,
    }));
}

#[test]
fn its_plates_are_where_most_lands_and_its_pumps_are_behind_them() {
    let (_, divertor) = made();
    let whole: f64 = divertor.landed.area_m2.iter().sum();
    let each = divertor
        .landed
        .share_m2
        .iter()
        .zip(&divertor.landed.area_m2)
        .zip(&divertor.is_plate);
    let caught: f64 = each
        .map(|((share, m2), on)| if *on { share * m2 } else { 0.0 })
        .sum();
    println!(
        "{:.0} m² of {whole:.0} catch {caught:.3}; most {:.4} /m²",
        divertor.plates_m2,
        divertor.landed.most_m2()
    );
    assert!((REACTOR_STELLARATOR_CAUGHT..REACTOR_STELLARATOR_CAUGHT + 0.01).contains(&caught));
    assert!((0.05..0.25).contains(&(divertor.plates_m2 / whole)));
    // Followed line by line it is spread more widely than the simulation the heat is reckoned by has it.
    assert!(divertor.landed.most_m2() < REACTOR_STELLARATOR_PLATES_M2);
    // Within a metre of each pump's mouth there is a plate.
    let wall = &divertor.landed.wall;
    for pump in fittings().iter().filter(|f| f.what == Fitting::Pump) {
        let mouth = pump.at(wall, 0.0);
        let near = (0..2 * divertor.is_plate.len())
            .filter(|n| divertor.is_plate[n % divertor.is_plate.len()])
            .map(|n| {
                apart(
                    divertor.corners(
                        n % divertor.is_plate.len(),
                        n / divertor.is_plate.len(),
                        0.0,
                    )[0],
                    mouth,
                )
            })
            .fold(f64::INFINITY, f64::min);
        assert!(near < 1.0, "{pump:?}: {near} m");
    }
}

#[test]
fn what_leaks_out_is_led_from_the_edge_over_a_plate_to_a_pump() {
    let (inside, divertor) = made();
    let ways = exhaust_paths(inside, divertor);
    println!("{} ways", ways.len());
    assert!(ways.len() >= 32);
    let wall = &divertor.landed.wall;
    let ring = |[x, y, z]: Place| [x, -z, y];
    let mouths: Vec<Place> = fittings()
        .iter()
        .filter(|f| f.what == Fitting::Pump)
        .map(|f| f.at(wall, REACTOR_STELLARATOR_PIPE_M))
        .collect();
    for way in &ways {
        let points = way.points();
        let first = ring(points[0]);
        let phi = first[1].atan2(first[0]);
        let level = inside.level((first[0].hypot(first[1]), first[2]), phi);
        assert!((level - 1.0).abs() < 1.0e-6, "{level}");
        let last = ring(points[points.len() - 1]);
        assert!(mouths.iter().any(|m| apart(*m, last) < 1.0e-3));
    }
    let gas = gas_paths(inside, wall);
    assert_eq!(gas.len(), 4);
}

#[test]
fn a_pellet_boils_away_in_its_plasma_and_a_larger_one_goes_deeper() {
    let (inside, divertor) = made();
    let run = crate::projects::fluids::reactor::ReactorSettings::default()
        .with_machine(crate::projects::fluids::reactor::ReactorMachine::Stellarator);
    let d = run.discharge(1240.0);
    let deep = |atoms: f64| {
        let (path, left) = pellet_track(inside, &divertor.landed.wall, &d, 6.8, atoms).unwrap();
        assert_eq!(left[0], 1.0);
        assert!(left.windows(2).all(|p| p[1] <= p[0]));
        assert_eq!(left[left.len() - 1], 0.0);
        path.length_m()
    };
    let (small, large) = (deep(2.0e21), deep(1.0e22));
    println!("{small:.2} m, {large:.2} m");
    assert!(small > REACTOR_STELLARATOR_WALL_M && large > 1.2 * small);
}

/// No quick test does this: the salt is only known once the whole machine is worked out.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn its_salt_carries_all_the_heat_in_below_and_out_above() {
    let (inside, _) = made();
    let heat_w = 1.1e9;
    let ways = salt_courses(inside, salt_kg_s(heat_w));
    let all: f64 = ways.iter().map(|c| c.kg_s).sum();
    println!(
        "{} ways, {all:.0} kg/s of {:.0}, {:.1} m/s",
        ways.len(),
        salt_kg_s(heat_w),
        salt_m_s(heat_w)
    );
    // Those past the piece that is cut out: what the ones in it would carry is left out.
    assert!((0.4..0.8).contains(&(all / salt_kg_s(heat_w))), "{all}");
    let wall = inside.outside(0.0);
    for way in &ways {
        let points = way.path.points();
        // On the faces of the opening only its way up is drawn: from the lower side to the upper.
        assert!(points[0][1] < points[points.len() - 1][1]);
        assert_eq!(
            (way.warmed[0], way.warmed[way.warmed.len() - 1]),
            (0.0, 1.0)
        );
        assert!(way.warmed.windows(2).all(|w| w[1] >= w[0]));
        // Nowhere in the plasma.
        for [x, y, z] in points {
            assert!(wall.is_past((x.hypot(*z), *y), (-z).atan2(*x)));
        }
    }
    assert!((0.5..5.0).contains(&salt_m_s(heat_w)));
}

#[test]
fn its_plates_bear_the_heat_once_half_of_it_is_radiated() {
    let run = crate::projects::fluids::reactor::ReactorSettings::default()
        .with_machine(crate::projects::fluids::reactor::ReactorMachine::Stellarator);
    let flow = run.discharge(1240.0).flow(6.8).unwrap();
    // By hand: 14.2 MW/m² for 160 MW, of half of what leaks out.
    let by_hand = 0.5 * flow.leaked_w * 14.2 / 160.0;
    assert!((plates_w_m2(&flow) / by_hand - 1.0).abs() < 1.0e-12);
    println!(
        "{:.0} MW leak: {:.1} MW/m²; {:.2} has to be radiated",
        flow.leaked_w * 1.0e-6,
        by_hand * 1.0e-6,
        must_radiate(&flow)
    );
    assert!(by_hand < REACTOR_PLATES_BEAR_W_M2);
    assert!(must_radiate(&flow) < REACTOR_LEGS_RADIATE);
    let all = PowerFlow {
        leaked_w: 200.0e6,
        ..flow
    };
    assert!((must_radiate(&all) - (1.0 - 10.0 / 17.75)).abs() < 1.0e-9);
}

#[test]
fn a_mouth_is_as_wide_as_its_duct_and_on_the_wall() {
    let wall = &made().1.landed.wall;
    for fitted in fittings() {
        let rings = fitted.mouth(wall, 0.0);
        let middle = rings[0][0];
        assert!(apart(middle, fitted.at(wall, 0.0)) < 1.0e-9);
        for [x, y, z] in rings.iter().flatten().copied() {
            let (phi, m) = (y.atan2(x), wall.middle(y.atan2(x)));
            let (r, k) = (x.hypot(y), 1.0e-3);
            let by = |s: f64| (m.0 + s * (r - m.0), m.1 + s * (z - m.1));
            assert!(wall.is_past(by(1.0 + k), phi) && !wall.is_past(by(1.0 - k), phi));
        }
        let wide: Vec<f64> = rings[4].iter().map(|p| apart(*p, middle)).collect();
        let mean = wide.iter().sum::<f64>() / wide.len() as f64;
        // The wall is not flat, nor square to the duct.
        assert!(
            (0.95..1.3).contains(&(mean / fitted.radius_m)),
            "{fitted:?}: {mean}"
        );
    }
}
