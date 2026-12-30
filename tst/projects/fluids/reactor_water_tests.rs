//! Tests for [`crate::projects::fluids::reactor_water`], `#[path]`-included into it: the water goes where the model has room for it, as much of it as published, and as warm as the plasma makes it.

use super::*;
use crate::fluid::gas_mesh::{read_model, Model};
use crate::physics_utils::plasma::constants::{ITER, SPARC};
use crate::projects::fluids::gas::models_dir;
use crate::projects::fluids::reactor_parts::PartState;
use bevy::math::DVec3;
use std::sync::Arc;

const COOLED: [(ReactorMachine, Tokamak); 5] = [
    (ReactorMachine::Iter, ITER),
    (ReactorMachine::Own, REACTOR_OWN),
    (ReactorMachine::Large, REACTOR_LARGE),
    (ReactorMachine::Largest, REACTOR_LARGEST),
    (ReactorMachine::Slim, REACTOR_SLIM),
];

fn model(tokamak: &Tokamak) -> Arc<Model> {
    let file = Divertor::of(tokamak).models[0];
    read_model(&models_dir().join(file).to_string_lossy()).unwrap()
}

/// Loads that put `divertor_c` in the divertor's water half way, and `blanket_c` in the blanket's.
fn loads(blanket_c: f64, divertor_c: f64) -> Loads {
    let mut states = [PartState::default(); Part::NAMED.len()];
    for (part, celsius) in [(Part::Blanket, blanket_c), (Part::Divertor, divertor_c)] {
        let k = Part::NAMED.iter().position(|p| *p == part).unwrap();
        states[k].temperature_c = Some(celsius);
    }
    Loads {
        wall_w_m2: 0.0,
        neutrons_w_m2: 0.0,
        target_w_m2: 0.0,
        target_edge_c: 0.0,
        coil_margin_k: None,
        designed_margin_k: None,
        basin: None,
        burst: None,
        states,
    }
}

/// How far `p` is from the triangle `a b c`.
fn off_triangle(p: DVec3, [a, b, c]: [DVec3; 3]) -> f64 {
    let normal = (b - a).cross(c - a);
    let within = [(a, b), (b, c), (c, a)]
        .into_iter()
        .all(|(from, to)| (to - from).cross(p - from).dot(normal) >= 0.0);
    if within && normal.length_squared() > 1e-18 {
        return (p - a).dot(normal.normalize()).abs();
    }
    [(a, b), (b, c), (c, a)]
        .into_iter()
        .map(|(from, to)| {
            let along = to - from;
            let t = (p - from).dot(along) / along.length_squared().max(1e-18);
            (from + along * t.clamp(0.0, 1.0)).distance(p)
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn as_much_flows_as_is_published_but_for_what_the_opening_leaves_out() {
    for (machine, tokamak) in COOLED {
        let all = courses(machine, &tokamak);
        for &circuit in Circuit::of(machine) {
            let share: f64 = all
                .iter()
                .filter(|c| c.circuit == circuit)
                .map(|c| c.kg_s / circuit.kg_s(machine))
                .sum();
            // Thirteen of the eighteen gaps between the coils, or seventeen of twenty-four.
            let open = if tokamak.coils == 24 { 17.0 } else { 13.0 };
            let meant = open / tokamak.coils as f64;
            assert!((share - meant).abs() < 1e-9, "{circuit:?} {share}");
        }
        for course in &all {
            assert_eq!(course.warmed.len(), course.path.points().len());
            assert_eq!(course.warmed[0], 0.0);
            assert_eq!(*course.warmed.last().unwrap(), 1.0);
            assert!(course.warmed.windows(2).all(|w| w[1] >= w[0]));
            // Each streak is so many kilograms a second for so many metres.
            let meant = course.kg_s * course.path.length_m() / REACTOR_WATER_STREAK_KG_M_S;
            assert!((course.streaks() as f64 - meant).abs() <= 0.5);
        }
    }
    assert!(courses(ReactorMachine::Sparc, &SPARC).is_empty());
    assert!(water_pipes(ReactorMachine::Sparc, &SPARC).is_empty());
}

#[test]
fn it_is_as_warm_as_what_it_cools_makes_it() {
    let loads = loads(112.0, 125.0);
    let iter = ReactorMachine::Iter;
    assert_eq!(Circuit::Divertor.from_to_c(iter, &loads), (100.0, 150.0));
    assert_eq!(Circuit::Blanket.from_to_c(iter, &loads), (100.0, 124.0));
    assert_eq!(Circuit::Vessel.from_to_c(iter, &loads), (100.0, 102.5));
    // Ours is salt, pumped so that it keeps to its two.
    let ours = ReactorMachine::Large;
    assert_eq!(Circuit::Blanket.from_to_c(ours, &loads), REACTOR_SALT_C);
    assert_eq!(
        [90.0, 100.0, 125.0, 180.0].map(warmth),
        [0.0, 0.0, 0.5, 1.0]
    );
}

#[test]
fn every_streak_is_written_at_every_moment_and_moves_with_the_water() {
    let all = courses(ReactorMachine::Iter, &ITER);
    let count: usize = all.iter().map(Course::streaks).sum();
    let loads = loads(112.0, 125.0);
    let started = std::time::Instant::now();
    let now = water_streaks(ReactorMachine::Iter, &all, &loads, 0.0, 7.0);
    println!("{count} streaks in {:?}", started.elapsed());
    assert_eq!(now.len(), count * REACTOR_WATER_PIECES * SEGMENT_FLOATS);
    let later = water_streaks(ReactorMachine::Iter, &all, &loads, 0.0, 7.1);
    assert_eq!(later.len(), now.len());
    let each = REACTOR_WATER_PIECES * SEGMENT_FLOATS;
    let head = |all: &[f32], k: usize| {
        let at = (k + 1) * each - 4;
        DVec3::new(all[at].into(), all[at + 1].into(), all[at + 2].into())
    };
    let moved = (0..count)
        .filter(|&k| {
            let gone = head(&now, k).distance(head(&later, k));
            // Less where it goes round a corner.
            gone > 0.02 && gone < 0.1 * REACTOR_WATER_M_S + 1e-3
        })
        .count();
    assert!(moved * 100 > count * 98, "{moved} of {count}");
}

#[test]
fn the_vessels_water_is_between_its_shells() {
    for tokamak in [ITER, REACTOR_LARGEST] {
        let model = model(&tokamak);
        let long = Divertor::of(&tokamak).led_from_m.is_some();
        // The shells as modelled: in from the outside by none, one shell, that and the gap, and another shell.
        let shell = REACTOR_VESSEL_SHELL_M;
        let gap = REACTOR_VESSEL_GAP_M;
        let faces: Vec<(f64, f64)> = [0.0, shell, shell + gap, 2.0 * shell + gap]
            .into_iter()
            .flat_map(|deep| (0..1440).map(move |k| (deep, TAU * f64::from(k) / 1440.0)))
            .map(|(deep, turn)| vessel_wall(long, turn, deep))
            .collect();
        let mut seen = 0;
        for (triangle, material) in model.triangles.iter().zip(&model.material_of) {
            if model.materials[*material as usize].name != "vessel_steel" {
                continue;
            }
            for &corner in triangle.iter().take(1) {
                let [x, y, z] = model.corners[corner as usize].map(f64::from);
                // Where nothing is cut out for the ducts.
                if z < -4.0 && x.hypot(y) > 5.5 {
                    continue;
                }
                let r = x.hypot(y);
                let off = faces
                    .iter()
                    .map(|f| (f.0 - r).hypot(f.1 - z))
                    .fold(f64::INFINITY, f64::min);
                assert!(off < 0.03, "{r} {z}: {off}");
                seen += 1;
            }
        }
        assert!(seen > 1000);
    }
}

#[test]
fn no_pipe_goes_through_what_is_modelled_but_the_vessels_wall() {
    for (machine, tokamak) in COOLED {
        let model = model(&tokamak);
        let vessel = Vessel::of(&tokamak);
        let corners: Vec<DVec3> = model
            .corners
            .iter()
            .map(|c| {
                let [x, y, z] = c.map(f64::from);
                let (r, up) = vessel.place((x.hypot(y), z));
                DVec3::from_array(placed((r, up), (-y).atan2(x)))
            })
            .collect();
        let solid: Vec<([DVec3; 3], DVec3, f64, &str)> = model
            .triangles
            .iter()
            .zip(&model.material_of)
            .map(|(t, m)| {
                let t = [0, 1, 2].map(|i| corners[t[i] as usize]);
                let middle = (t[0] + t[1] + t[2]) / 3.0;
                let reach = t.iter().map(|c| c.distance(middle)).fold(0.0, f64::max);
                let name = model.materials[*m as usize].name.as_str();
                (t, middle, reach, name)
            })
            .filter(|t| t.3 != "vessel_steel")
            .collect();
        // What a pipe, turned round the ring by so much, goes through.
        let met = |pipe: &WaterPipe, turned: f64| {
            let path = Path::new(pipe.points.clone());
            // Closer together than it is wide, so that it steps over nothing.
            let steps = (path.length_m() / pipe.radius_m).ceil();
            let places: Vec<DVec3> = (0..=steps as usize)
                .map(|k| {
                    let [x, up, z] = path.at(pipe.radius_m * k as f64);
                    let (r, turn) = (x.hypot(z), z.atan2(x) + turned);
                    DVec3::from_array(placed((r, up), turn))
                })
                .collect();
            let low = places.iter().fold(DVec3::MAX, |a, p| a.min(*p)) - pipe.radius_m;
            let high = places.iter().fold(DVec3::MIN, |a, p| a.max(*p)) + pipe.radius_m;
            solid
                .iter()
                .filter(|(_, middle, reach, _)| {
                    (*middle + *reach).cmpge(low).all() && (*middle - *reach).cmple(high).all()
                })
                .find_map(|(triangle, middle, reach, name)| {
                    places
                        .iter()
                        .filter(|p| middle.distance(**p) < reach + pipe.radius_m)
                        .find(|p| off_triangle(**p, *triangle) <= pipe.radius_m)
                        .map(|p| (*name, *p / vessel.across))
                })
        };
        let half_a_gap = PI / tokamak.coils as f64;
        for pipe in water_pipes(machine, &tokamak) {
            let found = met(&pipe, 0.0);
            assert!(
                found.is_none(),
                "{machine:?} {:?} {}: {found:?}",
                pipe.circuit,
                pipe.back
            );
            // Where the coils are it would not go: those that come up to the wall.
            if pipe.points.len() < 6 {
                let main = pipe.points.iter().all(|p| p[2].abs() < 1e-6);
                // One way or the other: beside the opening there are none on one side.
                let meets = (-6..=6)
                    .filter(|k| *k != 0)
                    .any(|k| met(&pipe, 0.25 * f64::from(k) * half_a_gap).is_some());
                assert!(
                    main || meets,
                    "{machine:?} {:?} {}: {:?}",
                    pipe.circuit,
                    pipe.back,
                    pipe.points
                );
            }
        }
    }
}

#[test]
fn no_pipe_goes_back_into_the_vessel() {
    for (machine, tokamak) in COOLED {
        let long = Divertor::of(&tokamak).led_from_m.is_some();
        let wall: Vec<(f64, f64)> = (0..2880)
            .map(|k| vessel_wall(long, TAU * f64::from(k) / 2880.0, 0.0))
            .collect();
        let round: Vec<_> = wall
            .iter()
            .zip(wall.iter().cycle().skip(1))
            .map(|(a, b)| [*a, *b])
            .collect();
        for &circuit in Circuit::of(machine) {
            for back in [false, true] {
                let way = branch(circuit, back, &tokamak, PI);
                for pair in way.windows(2) {
                    let ((from, _), (to, _)) = (pair[0], pair[1]);
                    for k in 1..=100 {
                        let t = f64::from(k) / 100.0;
                        let at = (from.0 + t * (to.0 - from.0), from.1 + t * (to.1 - from.1));
                        assert!(!is_within(at, &round), "{machine:?} {circuit:?}: {at:?}");
                    }
                }
            }
        }
        assert!(is_within((6.2, 0.5), &round));
    }
}

#[test]
fn no_pipe_meets_another_circuits() {
    for (machine, tokamak) in COOLED {
        let sampled = |points: &[[f64; 3]]| {
            let path = Path::new(points.to_vec());
            (0..=(path.length_m() / 0.15) as usize)
                .map(|k| DVec3::from_array(path.at(0.15 * k as f64)))
                .collect::<Vec<_>>()
        };
        let all: Vec<(usize, f64, Vec<DVec3>)> = water_pipes(machine, &tokamak)
            .iter()
            .map(|p| {
                let whose = 2 * p.circuit as usize + usize::from(p.back);
                (whose, p.radius_m, sampled(&p.points))
            })
            .collect();
        for (i, a) in all.iter().enumerate() {
            for b in all[i + 1..].iter().filter(|b| b.0 != a.0) {
                for p in &a.2 {
                    let nearest = b.2.iter().map(|q| q.distance(*p)).fold(1e9, f64::min);
                    assert!(
                        nearest > a.1 + b.1,
                        "{machine:?}: {} and {} at {p}: {nearest}",
                        a.0,
                        b.0
                    );
                }
            }
        }
    }
}

/// The lines in which `model` is cut by the half plane at `turn` round the ring, in its own `(R, Z)`, with what each is of.
fn slice(model: &Model, turn: f64) -> Vec<([(f64, f64); 2], &str)> {
    let (sin, cos) = turn.sin_cos();
    let mut all = Vec::new();
    for (triangle, material) in model.triangles.iter().zip(&model.material_of) {
        // Along the half plane, off it, and up.
        let at = triangle.map(|c| {
            let [x, y, z] = model.corners[c as usize].map(f64::from);
            [x * cos + y * sin, y * cos - x * sin, z]
        });
        let mut met = Vec::new();
        for (a, b) in [(at[0], at[1]), (at[1], at[2]), (at[2], at[0])] {
            if (a[1] > 0.0) != (b[1] > 0.0) {
                let t = a[1] / (a[1] - b[1]);
                met.push((a[0] + t * (b[0] - a[0]), a[2] + t * (b[2] - a[2])));
            }
        }
        if let [a, b] = met[..] {
            if a.0 > 0.0 {
                all.push(([a, b], model.materials[*material as usize].name.as_str()));
            }
        }
    }
    all
}

/// Whether the lines from `a` to `b` and from `c` to `d` cross.
fn cross(a: (f64, f64), b: (f64, f64), [c, d]: [(f64, f64); 2]) -> bool {
    let side = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| {
        (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0) > 0.0
    };
    side(a, b, c) != side(a, b, d) && side(c, d, a) != side(c, d, b)
}

/// The outlines of the solid parts in `cut`, a [`slice`]: lines that meet at their ends are of one.
fn outlines(cut: &[([(f64, f64); 2], &str)]) -> Vec<Vec<[(f64, f64); 2]>> {
    let mut all: Vec<Vec<[(f64, f64); 2]>> = Vec::new();
    let meet = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-5;
    for (line, name) in cut {
        if *name == "vessel_steel" {
            continue;
        }
        let touches = |one: &Vec<[(f64, f64); 2]>| {
            one.iter()
                .any(|l| l.iter().any(|p| line.iter().any(|q| meet(*p, *q))))
        };
        let (joined, mut rest): (Vec<_>, Vec<_>) = all.into_iter().partition(touches);
        let mut one: Vec<_> = joined.into_iter().flatten().collect();
        one.push(*line);
        rest.push(one);
        all = rest;
    }
    all
}

/// Whether `outline` goes round `p`.
fn is_within(p: (f64, f64), outline: &[[(f64, f64); 2]]) -> bool {
    let far = (p.0 + 31.7, p.1 + 47.3);
    outline.iter().filter(|l| cross(p, far, **l)).count() % 2 == 1
}

#[test]
fn nothing_that_cools_is_in_the_plasmas_chamber() {
    for (machine, tokamak) in COOLED {
        let model = model(&tokamak);
        let long = Divertor::of(&tokamak).led_from_m.is_some();
        let wall: Vec<(f64, f64)> = (0..2880)
            .map(|k| {
                let deep = 2.0 * REACTOR_VESSEL_SHELL_M + REACTOR_VESSEL_GAP_M;
                vessel_wall(long, TAU * f64::from(k) / 2880.0, deep)
            })
            .collect();
        let (rows, low, high) = REACTOR_BLANKET_ROWS;
        let backs: Vec<(f64, f64)> = (0..=2000)
            .map(|k| low + (high - low) * f64::from(k) / 2000.0)
            .map(|degrees| d_shape(REACTOR_MODULE_D[0], degrees.to_radians()))
            .collect();
        assert_eq!(rows, 11);
        for circuit in [Circuit::Divertor, Circuit::Blanket] {
            let (each, first) = circuit.parts_deg(&tokamak).unwrap();
            // Through the first part beside the opening: just in from its face, a pair of struts, and its middle.
            let begins = (first / each).floor() * each;
            let solid: Vec<_> = [first + 0.05, begins + 0.2 * each, begins + 0.5 * each]
                .into_iter()
                .map(|degrees| outlines(&slice(&model, -degrees.to_radians())))
                .collect();
            let is_held = |p: (f64, f64)| {
                // Against the wall or the modules' backs, or in a part.
                let off = wall
                    .iter()
                    .map(|w| (w.0 - p.0).hypot(w.1 - p.1))
                    .fold(f64::INFINITY, f64::min);
                let behind = circuit == Circuit::Blanket
                    && backs.iter().any(|b| (b.0 - p.0).hypot(b.1 - p.1) < 0.1);
                off < 0.2 || behind || solid.iter().flatten().any(|one| is_within(p, one))
            };
            for (_, places) in inside(circuit, long) {
                let points = places.iter().map(|((r, z), _)| [*r, *z, 0.0]).collect();
                let path = Path::new(points);
                for k in 0..=(path.length_m() / 0.02) as usize {
                    let [r, z, _] = path.at(0.02 * k as f64);
                    assert!(is_held((r, z)), "{machine:?} {circuit:?}: {r:.3} {z:.3}");
                }
            }
            // The plasma's own places are not held.
            for p in [(6.2, 0.5), (5.0, -2.0), (5.2, -4.2), (7.5, 1.0)] {
                assert!(!is_held(p), "{p:?}");
            }
            // And what is drawn is where the parts are: beside the opening off the face of the first, elsewhere in the middle of one.
            for gap in flat_gaps(tokamak.coils) {
                let turn = circuit.turn(gap, &tokamak).to_degrees();
                let turn = turn.min(360.0 - turn);
                let share = (turn / each).fract();
                let off_face = (first - turn) > 0.0 && (first - turn) < 0.5;
                assert!(off_face || (share - 0.5).abs() < 1e-6, "{circuit:?} {turn}");
            }
        }
    }
}

#[test]
fn as_much_salt_is_bright_as_flows() {
    let machine = ReactorMachine::Largest;
    let mut all = courses(machine, &REACTOR_LARGEST);
    all.retain(|c| c.salt);
    let loads = loads(576.85, 125.0);
    let lit = |salt: f64| {
        let all = water_streaks(machine, &all, &loads, salt, 3.0);
        let bright = all.chunks(SEGMENT_FLOATS).filter(|s| s[3] > 0.0).count();
        (all.len(), bright as f64)
    };
    let (full, half) = (
        lit(REACTOR_SALT_MOST_KG_S),
        lit(0.5 * REACTOR_SALT_MOST_KG_S),
    );
    assert_eq!(full.0, half.0);
    assert!((half.1 / full.1 - 0.5).abs() < 0.02);
    assert_eq!(lit(0.0).1, 0.0);
    // ARC's, warmed by 100 K: 2.4 kJ/kg/K.
    assert!((salt_kg_s(240.0e6) - 1000.0).abs() < 1e-6);
}

#[test]
fn what_is_beside_the_opening_goes_in_a_channel() {
    for (machine, tokamak) in COOLED {
        let across = Vessel::of(&tokamak).across;
        let all = channels(machine, &tokamak);
        for course in courses(machine, &tokamak) {
            // Those beside it: inside the machine they are at a channel's middle.
            let inner = course.path.points().iter().filter(|p| {
                let turn = p[2].atan2(p[0]).abs().to_degrees();
                turn < 54.2 && p[0].hypot(p[2]) < 9.0 * across
            });
            for p in inner {
                let near = all
                    .iter()
                    .filter(|c| c.circuit == course.circuit)
                    .flat_map(|c| &c.points)
                    .map(|q| DVec3::from_array(*p).distance(DVec3::from_array(*q)))
                    .fold(f64::INFINITY, f64::min);
                assert!(near < 1e-6, "{machine:?} {:?}: {near}", course.circuit);
            }
        }
        for channel in &all {
            // Flat against a face that looks round the ring.
            let faces = DVec3::from_array(channel.faces);
            for w in channel.points.windows(2) {
                let way = DVec3::from_array(w[1]) - DVec3::from_array(w[0]);
                assert!(way.dot(faces).abs() < 1e-6);
            }
        }
    }
}
