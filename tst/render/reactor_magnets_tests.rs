//! Tests for [`crate::render::reactor_magnets`], `#[path]`-included into it: its surfaces, and its colours.

use super::*;
use crate::physics_utils::plasma::constants::ITER;
use bevy::render::mesh::VertexAttributeValues;

fn places(mesh: &Mesh) -> Vec<[f32; 3]> {
    match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(places)) => places.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_field_is_open_where_the_machine_is() {
    let [beside, within] = field_meshes(&ITER, None);
    let turn = |[x, _, z]: [f32; 3]| f64::from(z.atan2(x)).to_degrees().abs();
    let half = REACTOR_HALF_CUT_DEG;
    assert!(places(&beside).into_iter().all(|p| turn(p) > half - 1e-3));
    assert!(places(&within).into_iter().all(|p| turn(p) < half + 1e-3));
}

#[test]
fn a_surface_has_a_colour_and_a_way_off_it_at_every_corner() {
    let curve = vec![((2.0, 0.0), 0.1), ((3.0, 0.0), 1.0), ((4.0, 0.0), 15.0)];
    let mesh = swept(&[curve], (0.0, 90.0));
    let count = places(&mesh).len();
    assert_eq!(count, 3 * ((90.0 / REACTOR_FIELD_PIECE_DEG) as usize + 1));
    let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
    else {
        panic!("no normals");
    };
    // A flat ring's is along the axis.
    assert!(normals.iter().all(|n| (n[1].abs() - 1.0).abs() < 1e-6));
    assert_eq!(mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap().len(), count);
    let indices = mesh.indices().unwrap();
    assert!(indices.iter().all(|k| k < count));
    // One line of the field alone is no surface.
    assert!(places(&swept(&[vec![((2.0, 0.0), 1.0)]], (0.0, 90.0))).is_empty());
}

#[test]
fn the_colours_run_from_the_first_to_the_last() {
    assert_eq!(field_colour(-1.0), REACTOR_FIELD_SRGB[0]);
    assert_eq!(field_colour(2.0), REACTOR_FIELD_SRGB[4]);
    assert_eq!(field_colour(0.5), REACTOR_FIELD_SRGB[2]);
}

#[test]
fn what_is_drawn_lies_where_it_is_reckoned_to() {
    use crate::physics_utils::plasma::equilibrium::Equilibrium;
    use crate::projects::fluids::reactor::{hold, Burn, ReactorMachine, ReactorSettings};
    use crate::projects::fluids::reactor_frame::windings;
    use crate::render::reactor::ring_mesh;
    for which in [
        ReactorMachine::Iter,
        ReactorMachine::Largest,
        ReactorMachine::Slim,
    ] {
        let settings = ReactorSettings::default().with_machine(which);
        let machine = settings.tokamak();
        let volume = Equilibrium::new(machine, 0.0).unwrap().volume_m3();
        let burn = Burn::new(&settings.lifecycle(volume), 1.0, 12.0).unwrap();
        let held = hold(&burn.discharge, burn.heat).unwrap();
        let plasma = &held.equilibrium;
        let level = |[x, y, z]: [f64; 3]| plasma.normalised_flux(x.hypot(z), y);
        // The plasma's surfaces, as the graphics card has them, and its field lines: each on its flux.
        for (surface, is) in held.surfaces.iter().zip(&held.levels) {
            for place in places(&ring_mesh(surface)) {
                assert!((level(place.map(f64::from)) - is).abs() < 1e-5);
            }
        }
        for (is, line) in &held.lines {
            assert!(line.iter().all(|p| (level(*p) - is).abs() < 1e-5));
        }
        // The coils' field: a corner of each surface as reckoned, and no field through it there.
        let rings = Rings::holding(plasma, &windings(&machine), 0.0, &[]).unwrap();
        let shells = loops(&machine, &rings);
        let [mesh, _] = field_meshes(&machine, Some(&rings));
        let drawn = places(&mesh);
        let tubes: usize = tubes(&machine).iter().map(Vec::len).sum();
        let turns = drawn.len() / (tubes + shells.iter().map(Vec::len).sum::<usize>());
        let mut from = tubes * turns;
        for shell in &shells {
            let flux = rings.field(shell[shell.len() / 2].0).0;
            for (k, place) in drawn[from..from + turns * shell.len()].iter().enumerate() {
                let [x, y, z] = place.map(f64::from);
                let (r, up) = shell[k % shell.len()].0;
                assert!((x.hypot(z) - r).hypot(y - up) < 1e-4);
            }
            for &(at, _) in shell {
                let (there, out, up) = rings.field(at);
                // How far off its surface that is, in metres.
                let off = (there - flux).abs() / (at.0 * out.hypot(up)).max(0.05);
                assert!(off < 0.03, "{which:?} at {at:?}: {off}");
            }
            from += turns * shell.len();
        }
    }
}
