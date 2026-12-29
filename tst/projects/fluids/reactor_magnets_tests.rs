//! Tests for [`crate::projects::fluids::reactor_magnets`], `#[path]`-included into it: each line keeps to its flux, as a field's does, and is as strong as the coils make it.

use super::*;
use crate::physics_utils::plasma::constants::{ITER, VACUUM_PERMEABILITY};
use crate::physics_utils::plasma::equilibrium::Equilibrium;
use crate::projects::fluids::constants::{
    REACTOR_COILS, REACTOR_LARGE, REACTOR_LARGEST, REACTOR_OWN, REACTOR_SLIM,
};
use crate::projects::fluids::reactor_frame::{coil_a, windings};

fn rings(machine: Tokamak, linked_wb: f64) -> (Equilibrium, Rings) {
    let field = Equilibrium::new(machine, 0.0).unwrap();
    let rings = Rings::holding(&field, &windings(&machine), linked_wb, &[]).unwrap();
    (field, rings)
}

/// Whether `at` is in one of the windings, or as near as half a metre.
fn is_by_a_coil(rings: &Rings, at: (f64, f64)) -> bool {
    rings.coils.iter().any(|(w, _)| {
        (at.0 - w.at_m.0).abs() < 0.5 * w.wide_m + 0.5
            && (at.1 - w.at_m.1).abs() < 0.5 * w.high_m + 0.5
    })
}

#[test]
fn a_line_keeps_to_its_flux() {
    for (machine, linked_wb) in [
        (ITER, 100.0),
        (ITER, -100.0),
        (REACTOR_LARGEST, 0.0),
        (REACTOR_SLIM, 0.0),
    ] {
        let (field, rings) = rings(machine, linked_wb);
        let started = std::time::Instant::now();
        let all = loops(&machine, &rings);
        println!("{} lines in {:?}", all.len(), started.elapsed());
        let deep = field.axis_flux().abs();
        for (line, seed) in all.iter().zip(seeds(&machine, &rings)) {
            assert!(line.len() > 20, "{seed:?}: {}", line.len());
            assert!(line.len() <= REACTOR_MAGNET_POINTS);
            let start = rings.field(seed).0;
            for (at, teslas) in line {
                assert!((teslas - poloidal_t(&rings, *at)).abs() < 1e-9);
                if !is_by_a_coil(&rings, *at) {
                    let off = (rings.field(*at).0 - start).abs() / deep;
                    assert!(off < 5e-3, "{seed:?} at {at:?}: {off}");
                }
            }
            // It ends where it began, or at the edge of what is drawn.
            let (a, b) = (line[0].0, line[line.len() - 1].0);
            let (far, high) = REACTOR_MAGNET_BOX_M;
            let vessel = Vessel::of(&machine);
            let near = 2.0 * REACTOR_MAGNET_STEP_M * vessel.across;
            let at_edge = |p: (f64, f64)| {
                p.0 > vessel.place((far, 0.0)).0 - near
                    || p.1.abs() > high * vessel.across - near
                    || p.0 < near
            };
            assert!(
                a == b || (at_edge(a) && at_edge(b)),
                "{seed:?}: {a:?} {b:?}"
            );
        }
    }
}

#[test]
fn the_large_coils_make_the_field_the_plasma_is_meant_to_have() {
    // Ampère's law round a circle: all the coils' current is inside it.
    let all_a = REACTOR_COILS as f64 * coil_a(&ITER);
    for r_m in [4.0, 6.2, 8.0] {
        let by_law = VACUUM_PERMEABILITY * all_a / (TAU * r_m);
        assert!((toroidal_t(&ITER, r_m) - by_law).abs() < 1e-9);
    }
    assert!((toroidal_t(&ITER, 6.2) - 5.3).abs() < 1e-12);
}

#[test]
fn iters_field_is_most_about_where_and_as_strong_as_published() {
    // `11.8 T` at its conductor (Védrine 2014, as `REACTOR_ITER_CABLE`), the ripple of single coils and all, which is not here.
    for machine in [
        ITER,
        REACTOR_OWN,
        REACTOR_LARGE,
        REACTOR_LARGEST,
        REACTOR_SLIM,
    ] {
        let most_t = toroidal_t(&machine, winding_face_m(&machine));
        println!(
            "{} m: {most_t:.2} T at {:.2} m",
            machine.major_radius_m,
            winding_face_m(&machine)
        );
    }
    let most_t = toroidal_t(&ITER, winding_face_m(&ITER));
    assert!((most_t / 11.8 - 1.0).abs() < 0.05, "{most_t}");
}

#[test]
fn the_solenoid_turns_its_field_round_as_its_flux_is_used() {
    let up = |linked_wb: f64| rings(ITER, linked_wb).1.field((0.01, 0.0)).2;
    assert!(up(120.0) * up(-120.0) < 0.0);
}

#[test]
fn each_tube_holds_as_much_flux() {
    // Field by area, its strength taken at its middle.
    let held: Vec<f64> = tubes(&ITER)
        .iter()
        .map(|tube| {
            assert_eq!(tube[0].0, tube[tube.len() - 1].0);
            let (low, high) = tube.iter().fold((f64::MAX, 0.0_f64), |s, p| {
                (s.0.min(p.0 .0), s.1.max(p.0 .0))
            });
            toroidal_t(&ITER, 0.5 * (low + high)) * (high - low).powi(2)
        })
        .collect();
    assert_eq!(held.len(), REACTOR_MAGNET_ROUNDS_M.len());
    assert!(held.iter().all(|h| (h / held[0] - 1.0).abs() < 1e-9));
}

#[test]
fn the_colour_is_the_strength() {
    let (weak, strong) = REACTOR_MAGNET_SHOWN_T;
    assert_eq!([0.0, weak, strong, 99.0].map(shade), [0.0, 0.0, 1.0, 1.0]);
    assert!((shade((weak * strong).sqrt()) - 0.5).abs() < 1e-12);
}

#[test]
fn the_map_has_the_large_coils_field_in_them_and_the_others_everywhere() {
    use crate::fluid::gas_mesh::read_model;
    use crate::projects::fluids::gas::models_dir;
    let path = models_dir().join("reactor.obj");
    let cut = VesselCut::new(&read_model(&path.to_string_lossy()).unwrap());
    let (field, rings) = rings(ITER, 100.0);
    let started = std::time::Instant::now();
    let map = field_squares(&cut, &ITER, Some(&field), Some(&rings));
    println!("mapped in {:?}", started.elapsed());
    let square = |r: f64, z: f64| {
        (0..cut.parts.len())
            .min_by_key(|&k| {
                let at = VesselCut::place_m(k % cut.wide, k / cut.wide);
                (1.0e6 * (at.0 - r).hypot(at.1 - z)) as u64
            })
            .unwrap()
    };
    let place = |k: usize| VesselCut::place_m(k % cut.wide, k / cut.wide);
    // By Ampère's law in the coils, nought outside, and the most where their winding begins.
    for (r, z) in [(3.6, 0.0), (9.9, 0.0)] {
        let k = square(r, z);
        let off = f64::from(map.toroidal[k]) - toroidal_t(&ITER, place(k).0);
        assert!(off.abs() < 1e-3, "{r} {z}: {off}");
    }
    // In the plasma, as the plasma leaves it.
    let k = square(6.2, 0.5);
    let (r, z) = place(k);
    let own = field.field_components_t(r, z).1.abs();
    assert!((f64::from(map.toroidal[k]) - own).abs() < 1e-6);
    for (r, z) in [(1.0, 0.0), (13.5, 0.0), (6.0, 9.0)] {
        assert_eq!(map.toroidal[square(r, z)], 0.0, "{r} {z}");
    }
    let most = (0..map.toroidal.len())
        .max_by(|&a, &b| map.toroidal[a].total_cmp(&map.toroidal[b]))
        .unwrap();
    assert!(
        (place(most).0 - winding_face_m(&ITER)).abs() < 0.1,
        "{:?}",
        place(most)
    );
    // The others', away from any winding: as the rings make it.
    for (r, z) in [(0.5, 0.0), (9.4, 0.5), (6.0, 7.0), (13.5, -2.0)] {
        let k = square(r, z);
        let (is, by_rings) = (f64::from(map.poloidal[k]), poloidal_t(&rings, place(k)));
        assert!(
            (is / by_rings - 1.0).abs() < 0.05,
            "{r} {z}: {is} {by_rings}"
        );
    }
    // In the plasma, its own: none in its middle, and more towards its edge.
    let middle = field_squares(&cut, &ITER, Some(&field), None);
    let (r, z) = (6.5, 0.5);
    assert!(middle.poloidal[square(r, z)] < 0.3 * middle.poloidal[square(r + 1.4, z)]);
    // What is not known is left so.
    assert!(middle.poloidal[square(0.5, 0.0)].is_nan());
    let none = field_squares(&cut, &ITER, None, None);
    assert!(none.poloidal.iter().all(|t| t.is_nan()));
    assert!((f64::from(none.toroidal[k]) - toroidal_t(&ITER, place(k).0)).abs() < 1e-6);
}

#[test]
fn an_outline_is_where_one_part_meets_another() {
    let of = |part| VesselCut {
        wide: 3,
        high: 1,
        parts: vec![None, Some(Part::Blanket), Some(part)],
    };
    assert_eq!(edges(&of(Part::Vessel)), [true, true, false]);
    // A block and its face are one.
    assert_eq!(edges(&of(Part::FirstWall)), [true, false, false]);
}
