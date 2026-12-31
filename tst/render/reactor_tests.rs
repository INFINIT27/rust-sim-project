//! Tests for [`crate::render::reactor`], `#[path]`-included into it: the pure parts of drawing the
//! reactor (its meshes, the model's place, how many reactions show). The run itself is in
//! `reactor_gpu_tests.rs`.

use super::*;
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::projects::fluids::constants::REACTOR_COIL_FACE_M;
use bevy::math::Vec2;
use bevy::render::mesh::VertexAttributeValues;

fn floats3(mesh: &Mesh, attribute: bevy::render::mesh::MeshVertexAttribute) -> Vec<Vec3> {
    match mesh.attribute(attribute) {
        Some(VertexAttributeValues::Float32x3(v)) => v.iter().map(|&p| Vec3::from(p)).collect(),
        _ => panic!("no such attribute"),
    }
}

fn triangles(mesh: &Mesh) -> Vec<[usize; 3]> {
    let indices: Vec<usize> = mesh.indices().unwrap().iter().collect();
    indices.chunks(3).map(|t| [t[0], t[1], t[2]]).collect()
}

#[test]
fn a_surface_swept_round_is_closed_with_its_normals_outward() {
    // A circle of 1 m, 3 m out, anticlockwise.
    let circle: Vec<(f64, f64)> = (0..32)
        .map(|k| {
            let a = TAU * f64::from(k) / 32.0;
            (3.0 + a.cos(), a.sin())
        })
        .collect();
    let mesh = ring_mesh(&circle);
    let positions = floats3(&mesh, Mesh::ATTRIBUTE_POSITION);
    let normals = floats3(&mesh, Mesh::ATTRIBUTE_NORMAL);
    for (p, n) in positions.iter().zip(&normals) {
        let ring = Vec3::new(p.x, 0.0, p.z).normalize() * 3.0;
        assert!((*n - (*p - ring)).length() < 1e-4, "{p}: {n}");
    }
    // Every edge is shared by two triangles, once each way.
    let mut edges = std::collections::HashMap::new();
    for [a, b, c] in triangles(&mesh) {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            *edges.entry((from.min(to), from.max(to))).or_insert(0) +=
                if from < to { 1 } else { -1 };
        }
    }
    assert!(edges.values().all(|&n| n == 0));
}

/// ITER's vessel, which is the model's.
const AS_MODELLED: Vessel = Vessel {
    major_m: ITER.major_radius_m,
    across: 1.0,
    face_m: REACTOR_COIL_FACE_M,
};

#[test]
fn the_models_up_is_the_worlds_and_its_opening_stays_about_x() {
    let model = Model {
        corners: vec![[2.0, 0.0, 0.0], [0.0, 1.0, 3.0]],
        ..Model::default()
    };
    let half = Vessel {
        major_m: 0.5 * ITER.major_radius_m,
        across: 0.5,
        face_m: 0.5 * REACTOR_COIL_FACE_M,
    };
    let corners = machine_corners(&model, &half);
    assert!(corners[0].distance(Vec3::new(1.0, 0.0, 0.0)) < 1e-6);
    assert!(corners[1].distance(Vec3::new(0.0, 1.5, -0.5)) < 1e-6);
}

#[test]
fn the_machine_as_modelled_goes_round_the_plasma_and_not_into_it() {
    for file in ["reactor.obj", "reactor_long.obj", "reactor_long_24.obj"] {
        goes_round_the_plasma(file);
    }
}

fn goes_round_the_plasma(file: &str) {
    let model = read_model(&models_dir().join(file).to_string_lossy()).unwrap();
    let corners = machine_corners(&model, &AS_MODELLED);
    // Nothing in the opening but what stands at the middle, and nothing in the plasma.
    let plasma = Equilibrium::new(ITER, 0.0).unwrap();
    let inner = (ITER.major_radius_m - ITER.minor_radius_m) as f32;
    for c in &corners {
        let out = Vec3::new(c.x, 0.0, c.z).length();
        assert!(
            !plasma.contains(f64::from(out), f64::from(c.y)),
            "{c} is in the plasma"
        );
        let around = c.z.atan2(c.x).to_degrees().abs();
        assert!(
            out < inner || f64::from(around) > REACTOR_HALF_CUT_DEG - 1.0,
            "{c} is in the opening"
        );
    }
}

#[test]
fn round_a_slimmer_plasma_it_closes_in_without_touching_it() {
    use crate::physics_utils::plasma::machine::Tokamak;
    use crate::projects::fluids::constants::{REACTOR_LARGE, REACTOR_OWN};
    // The first design's is ITER's, only larger.
    let own = Vessel::of(&REACTOR_OWN);
    assert!((own.across - 7.0 / 6.2).abs() < 1e-9);
    // How near the wall comes to the plasma's outer side, at its middle, over the plasma's half width.
    let room = |machine: &Tokamak| {
        let file = Divertor::of(machine).models[0];
        let model = read_model(&models_dir().join(file).to_string_lossy()).unwrap();
        let plasma = Equilibrium::new(*machine, 0.0).unwrap();
        let edge = machine.major_radius_m + machine.minor_radius_m;
        let mut nearest = f64::INFINITY;
        for c in machine_corners(&model, &Vessel::of(machine)) {
            let (r, z) = (f64::from(c.x.hypot(c.z)), f64::from(c.y));
            assert!(!plasma.contains(r, z), "{c} is in the plasma");
            if r > edge && z.abs() < 0.5 * machine.minor_radius_m {
                nearest = nearest.min((r - edge) / machine.minor_radius_m);
            }
        }
        nearest
    };
    let (iter, large) = (room(&ITER), room(&REACTOR_LARGE));
    assert!((large / iter - 1.0).abs() < 0.05, "{large} {iter}");
}

#[test]
fn the_lid_fills_the_opening_and_nothing_else() {
    // The outer rim of a coil's case, at its middle.
    lid_fits(["reactor.obj", "reactor_lid.obj"], (11.2, 0.0), (18, 0.36));
    let long = (13.68, -0.8);
    lid_fits(
        ["reactor_long.obj", "reactor_long_lid.obj"],
        long,
        (18, 0.36),
    );
    lid_fits(
        ["reactor_long_24.obj", "reactor_long_24_lid.obj"],
        long,
        (24, 0.31),
    );
}

fn lid_fits([machine, lid]: [&str; 2], (rim, up): (f32, f32), (coils, half_wide): (usize, f32)) {
    let model = read_model(&models_dir().join(lid).to_string_lossy()).unwrap();
    let corners = machine_corners(&model, &AS_MODELLED);
    let plasma = Equilibrium::new(ITER, 0.0).unwrap();
    let mut widest: f32 = 0.0;
    for c in &corners {
        let out = c.x.hypot(c.z);
        assert!(
            !plasma.contains(f64::from(out), f64::from(c.y)),
            "{c} is in the plasma"
        );
        widest = widest.max(c.z.atan2(c.x).to_degrees().abs());
    }
    // To the opening's edges, and past them by no more than what stood across one: at most the braces that go on to the next coil, a bay off.
    let edge = REACTOR_HALF_CUT_DEG as f32;
    assert!((edge..edge + 20.0).contains(&widest), "{widest}");
    // Every coil is in one model or the other.
    let rest = read_model(&models_dir().join(machine).to_string_lossy()).unwrap();
    let rest = machine_corners(&rest, &AS_MODELLED);
    for k in 0..coils {
        let turn = (360.0 * (k as f32 + 0.5) / coils as f32).to_radians();
        let stands = |all: &[Vec3]| {
            all.iter().any(|c| {
                let along = c.x * turn.cos() + c.z * turn.sin();
                let across = c.z * turn.cos() - c.x * turn.sin();
                (along - rim).abs() < 0.02
                    && (across.abs() - half_wide).abs() < 0.01
                    && (c.y - up).abs() < 0.1
            })
        };
        assert!(stands(&corners) != stands(&rest), "coil {k}");
    }
}

#[test]
fn what_goes_in_and_out_is_drawn_through_the_modelled_ports() {
    use crate::projects::fluids::constants::{
        REACTOR_LONG_DIVERTOR, REACTOR_SHORT_DIVERTOR, REACTOR_SLIM_DIVERTOR,
    };
    ports_are_modelled(&REACTOR_SHORT_DIVERTOR);
    ports_are_modelled(&REACTOR_LONG_DIVERTOR);
    ports_are_modelled(&REACTOR_SLIM_DIVERTOR);
}

fn ports_are_modelled(divertor: &Divertor) {
    use crate::projects::fluids::constants::*;
    let model = read_model(&models_dir().join(divertor.models[0]).to_string_lossy()).unwrap();
    let corners = machine_corners(&model, &AS_MODELLED);
    // Whether the model has something within `near` of `(R, Z)`, at `degrees` or anywhere round.
    let has = |(r, z): (f64, f64), degrees: Option<f64>, near: f32| {
        corners.iter().any(|c| {
            let out = c.x.hypot(c.z);
            let flat = Vec2::new(out - r as f32, c.y - z as f32).length();
            let off = degrees.map_or(0.0, |d| {
                let at = Vec2::from_angle(d.to_radians() as f32) * out;
                (at - Vec2::new(c.x, c.z)).length()
            });
            flat.hypot(off) < near
        })
    };
    for (foot, top) in divertor.plates {
        assert!(has(foot, None, 0.02) && has(top, None, 0.02), "a plate");
    }
    assert!(has(REACTOR_DOME_M, None, 0.02), "the dome");
    // The ends of round pipes: as far off as they are wide.
    assert!(has(REACTOR_TUBE_MOUTH_M, Some(divertor.tube_deg), 0.05));
    for degrees in divertor.valves_deg {
        assert!(has(REACTOR_GAS_MOUTH_M, Some(degrees), 0.06), "{degrees}");
    }
    for degrees in divertor.pumps_deg {
        for k in [0, 4] {
            assert!(
                has(divertor.duct_m[k], Some(degrees), 0.45),
                "{degrees} {k}"
            );
        }
    }
    // The check itself can fail.
    assert!(!has(REACTOR_TUBE_MOUTH_M, Some(-divertor.tube_deg), 0.05));
    let (r, z) = REACTOR_TUBE_HEADING;
    assert!((r.hypot(z) - 1.0).abs() < 1e-9);
}

/// How far along `a` to `b` the triangle `t` is crossed, if it is: Möller and Trumbore's test.
fn crossed(a: Vec3, b: Vec3, t: [Vec3; 3]) -> Option<f32> {
    let (along, one, two) = (b - a, t[1] - t[0], t[2] - t[0]);
    let p = along.cross(two);
    let det = one.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let from = a - t[0];
    let u = from.dot(p) / det;
    let q = from.cross(one);
    let (v, s) = (along.dot(q) / det, two.dot(q) / det);
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&s)).then_some(s)
}

#[test]
fn the_exhaust_goes_from_the_plates_to_the_pumps_through_no_wall() {
    use crate::projects::fluids::constants::{REACTOR_LARGE, REACTOR_LARGEST, REACTOR_SLIM};
    meets_no_wall(ITER);
    meets_no_wall(REACTOR_LARGE);
    meets_no_wall(REACTOR_LARGEST);
    meets_no_wall(REACTOR_SLIM);
}

fn meets_no_wall(machine: crate::physics_utils::plasma::machine::Tokamak) {
    use crate::projects::fluids::constants::*;
    use crate::projects::fluids::reactor_flow::{exhaust_paths, gas_paths};
    let file = Divertor::of(&machine).models[0];
    let model = read_model(&models_dir().join(file).to_string_lossy()).unwrap();
    let vessel = Vessel::of(&machine);
    let corners = machine_corners(&model, &vessel);
    // What is low enough to be met, but for the pellets' thin tube and the struts the plates stand on, which gas flows round.
    let low: Vec<[Vec3; 3]> = model
        .triangles
        .iter()
        .zip(&model.material_of)
        .filter(|&(_, &m)| {
            !matches!(
                model.materials[m as usize].name.as_str(),
                "guide_tube" | "strut"
            )
        })
        .map(|(t, _)| t.map(|k| corners[k as usize]))
        .filter(|t| t.iter().any(|c| c.y < -3.5))
        .collect();
    let through = |a: Vec3, b: Vec3| {
        let (least, most) = (a.min(b), a.max(b));
        low.iter().any(|&t| {
            let (from, to) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
            from.cmple(most).all() && to.cmpge(least).all() && crossed(a, b, t).is_some()
        })
    };
    let plasma = Equilibrium::new(machine, 0.0).unwrap();
    let mut met = std::collections::BTreeMap::<usize, usize>::new();
    let paths = [exhaust_paths(&plasma), gas_paths(&plasma)].concat();
    for path in &paths {
        let points: Vec<Vec3> = path
            .points()
            .iter()
            .map(|p| Vec3::from_array(p.map(|v| v as f32)))
            .collect();
        // It is at the plate a step's length within it: from the next point on.
        let plate = points.len() - REACTOR_TURN_POINTS - REACTOR_DUCT_M.len();
        for (k, pair) in points[plate + 1..].windows(2).enumerate() {
            if through(pair[0], pair[1]) {
                *met.entry(k).or_default() += 1;
            }
        }
    }
    assert!(
        met.is_empty(),
        "of {} ways, by the part of it: {met:?}",
        paths.len()
    );
    // The check can fail: straight out from under the plates is through the vessel.
    let angle = 80.0_f32.to_radians();
    let at = |r: f64| {
        let (r, z) = vessel.place((r, -5.01));
        Vec3::new(r as f32 * angle.cos(), z as f32, r as f32 * angle.sin())
    };
    assert!(through(at(5.95), at(9.0)));
}

#[test]
fn a_curve_swept_open_has_two_edges_and_a_ring_none() {
    let leg = [(5.0, -3.0), (5.2, -3.5), (5.5, -4.0)];
    let open = triangles(&swept_mesh(&leg, false)).len();
    assert_eq!(3 * open, 2 * triangles(&ring_mesh(&leg)).len());
}

#[test]
fn a_pellet_in_flight_is_not_yet_in_the_plasma() {
    use crate::projects::fluids::reactor_flow::Path;
    let there = Contents::mixed(10.0, 0.5);
    let mut flight = Flight {
        path: Path::new(vec![[0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]]),
        left: vec![1.0, 1.0, 0.0],
        ions: 4.0,
        gone_m: 0.5,
    };
    assert_eq!(landed(&there, &[flight.clone()], 0.5).fuel(), 6.0);
    flight.gone_m = 2.0;
    assert_eq!(landed(&there, &[flight], 0.5), there);
}

#[test]
fn the_more_leaves_the_more_streaks_and_no_more_than_there_is_room_for() {
    let settings = ReactorSettings {
        density_e20: 0.7,
        gas_pa_m3_s: 0.0,
        ..ReactorSettings::default()
    };
    let life = settings.lifecycle(800.0);
    let fuel = life.fuel_for(0.7e20).fuel();
    let counts = |s: &ReactorSettings, per_s| streak_counts(s, &life, &Contents::mixed(per_s, 0.5));
    let few = counts(&settings, 0.05 * fuel);
    assert_eq!(few, [50, 50, 0, 0]);
    assert_eq!(counts(&settings, 0.1 * fuel)[0], 100);
    let most = counts(&settings, 9.0 * fuel);
    assert_eq!(most[0], REACTOR_STREAK_ROOM[0]);
    let usual = settings.machine.operation().gas_pa_m3_s;
    let blown = |times: f64| {
        let s = ReactorSettings {
            gas_pa_m3_s: times * usual,
            ..settings.clone()
        };
        counts(&s, 0.0)[3]
    };
    assert_eq!(blown(1.0), REACTOR_GAS_STREAKS as u32);
    assert_eq!(blown(50.0), REACTOR_STREAK_ROOM[3]);
}

#[test]
fn the_heat_colours_run_from_the_first_to_the_last_and_never_leave_them() {
    assert_eq!(heat_colour(0.0)[..3], HEAT[0]);
    assert_eq!(heat_colour(1.0)[..3], HEAT[4]);
    assert_eq!(heat_colour(7.0), heat_colour(1.0));
    let red = |v: f64| heat_colour(v)[0];
    assert!((0..100).all(|k| red(f64::from(k) / 100.0) <= red(f64::from(k + 1) / 100.0)));
}

#[test]
fn as_many_reactions_show_as_the_power_says() {
    assert_eq!(reactions_shown(500, 0.0), 0);
    assert_eq!(reactions_shown(500, 0.5 * REACTOR_FULL_POWER_W), 250);
    assert_eq!(reactions_shown(500, 9.0 * REACTOR_FULL_POWER_W), 500);
}

#[test]
fn the_field_is_asked_for_again_only_past_a_share() {
    let then = [5.0, 15.0e6, 2.0e5];
    assert!(!has_moved([5.0, 15.0e6, 2.09e5], then, 0.05));
    assert!(has_moved([5.0, 15.0e6, 2.11e5], then, 0.05));
    assert!(has_moved([4.7, 15.0e6, 2.0e5], then, 0.05));
}

#[test]
fn every_part_has_its_own_switch() {
    let whole = ReactorSettings {
        cut_open: false,
        ..ReactorSettings::default()
    };
    let open = ReactorSettings {
        cut_open: true,
        ..whole.clone()
    };
    assert!(ReactorPart::Lid.is_shown(&whole) && !ReactorPart::Section.is_shown(&whole));
    assert!(!ReactorPart::Lid.is_shown(&open) && ReactorPart::Section.is_shown(&open));
    let mut none = ReactorSettings::default();
    for switch in [
        &mut none.show_machine,
        &mut none.show_fuel,
        &mut none.show_alphas,
        &mut none.show_neutrons,
        &mut none.show_exhaust,
        &mut none.show_field_lines,
        &mut none.show_magnetic_field,
        &mut none.show_glow,
        &mut none.show_section,
        &mut none.show_water,
    ] {
        *switch = false;
    }
    let parts = [
        ReactorPart::Machine,
        ReactorPart::Fuel,
        ReactorPart::Alphas,
        ReactorPart::Neutrons,
        ReactorPart::Exhaust,
        ReactorPart::Water,
        ReactorPart::FieldLines,
        ReactorPart::Magnets,
        ReactorPart::MagnetsLid,
        ReactorPart::Glow,
        ReactorPart::Section,
    ];
    assert!(parts.iter().all(|p| !p.is_shown(&none)));
    let one = ReactorSettings {
        show_glow: true,
        ..none
    };
    let on: Vec<_> = parts.iter().filter(|p| p.is_shown(&one)).collect();
    assert_eq!(on, [&ReactorPart::Glow]);
}

#[test]
fn the_glow_is_drawn_on_surfaces_there_are() {
    use crate::projects::fluids::constants::REACTOR_SURFACES;
    for (surface, _) in REACTOR_GLOW {
        assert!((1..=REACTOR_SURFACES).contains(&surface));
    }
    assert_eq!(REACTOR_GLOW[0].0, REACTOR_SURFACES, "the edge");
}
