//! Tests for [`crate::render::stellarator`] without a GPU, `#[path]`-included into it: what is drawn is where it is reckoned to be, and coloured by its own figures.

use super::*;
use crate::physics_utils::plasma::strikes::Landed;
use crate::projects::fluids::reactor::ReactorMachine;
use bevy::render::mesh::VertexAttributeValues;
use std::sync::OnceLock;

fn shape() -> &'static Shape {
    static SHAPE: OnceLock<Shape> = OnceLock::new();
    SHAPE.get_or_init(|| {
        let settings = ReactorSettings::default().with_machine(ReactorMachine::Stellarator);
        Shape::new(&REACTOR_STELLARATOR, &settings.discharge(1240.0), 7.0).unwrap()
    })
}

fn positions(mesh: &Mesh) -> Vec<Vec3> {
    match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(all)) => {
            all.iter().map(|p| Vec3::from_array(*p)).collect()
        }
        _ => panic!("no positions"),
    }
}

fn colours(mesh: &Mesh) -> Vec<[f32; 4]> {
    match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
        Some(VertexAttributeValues::Float32x4(all)) => all.clone(),
        _ => panic!("no colours"),
    }
}

#[test]
fn the_glowing_edge_is_the_plasmas_edge() {
    let mesh = surface_mesh(shape(), 1.0, 1.0);
    let [across, round] = REACTOR_STELLARATOR_PIECES;
    let places = positions(&mesh);
    assert_eq!(places.len(), across * round);
    for at in places.iter().step_by(37) {
        // The scene's `y` is up, and its `z` the ring's `−y`.
        let (r, phi) = (at.x.hypot(at.z), (-at.z).atan2(at.x));
        let level = shape().inside.level((r.into(), at.y.into()), phi.into());
        assert!((level - 1.0).abs() < 5.0e-3, "{level}");
    }
}

#[test]
fn what_is_cut_out_is_the_same_piece_that_is_put_back() {
    let [kept, lid] = steel_meshes(shape(), None).map(|mesh| positions(&mesh));
    assert!(kept.len() > lid.len() && !lid.is_empty());
    let round = |p: &Vec3| p.z.atan2(p.x).to_degrees().abs();
    let half = REACTOR_HALF_CUT_DEG as f32;
    // Nothing of what is left stands before the middle of the opening.
    assert!(kept
        .iter()
        .filter(|p| p.x.hypot(p.z) > 12.0)
        .all(|p| round(p) > 0.5 * half));
    assert!(lid
        .iter()
        .filter(|p| p.x.hypot(p.z) > 12.0)
        .all(|p| round(p) < 1.6 * half));
    let [kept, lid] = blanket_meshes(13.0, 1.1).map(|mesh| positions(&mesh));
    assert!(kept.iter().all(|p| round(p) > half - 0.01));
    assert!(lid.iter().all(|p| round(p) < half + 0.01));
}

#[test]
fn steel_is_coloured_by_its_own_strain_and_red_past_what_it_may_bear() {
    let plain = steel_meshes(shape(), None).map(|mesh| colours(&mesh));
    let as_run = steel_meshes(shape(), Some(1.0)).map(|mesh| colours(&mesh));
    let first = linear(strain_colour(shape().case_used(0, 0)));
    let lid = usize::from(is_lid(&shape().coils[0].middle));
    assert_eq!(as_run[lid][0][..3], first);
    assert_ne!(plain[lid][0], as_run[lid][0]);
    let red = linear(REACTOR_CUT_OVER_SRGB);
    let over = |all: &[Vec<[f32; 4]>; 2]| all.iter().flatten().filter(|c| c[..3] == red).count();
    // As it is run no piece is past it; with a fifth more field, some are.
    assert_eq!(over(&as_run), 0);
    let harder = steel_meshes(shape(), Some(1.44)).map(|mesh| colours(&mesh));
    assert!(over(&harder) > 0);
}

#[test]
fn a_stronger_field_is_as_much_stronger_everywhere_and_no_further_out() {
    let table = &shape().inside.table;
    let twice = stronger(table, 2.0);
    for (a, b) in table.nodes.iter().zip(&twice.nodes).step_by(101) {
        assert_eq!([2.0 * a[0], 2.0 * a[1], 2.0 * a[2], a[3]], *b);
    }
}

#[test]
fn the_cut_is_hottest_in_its_middle() {
    let mesh = section_mesh(shape(), &|inside| 1.0 - inside, 0.5);
    let all = colours(&mesh);
    let bright = |c: &[f32; 4]| c[0] + c[1] + c[2];
    assert!(bright(&all[0]) > 2.0 && bright(&all[all.len() - 1]) < 0.1);
}

#[test]
fn its_plates_are_drawn_where_the_heat_was_reckoned_to_land() {
    let divertor = &shape().divertor;
    let [kept, lid] = plate_meshes(divertor).map(|mesh| positions(&mesh));
    let plates = divertor.is_plate.iter().filter(|on| **on).count();
    // Both halves of the ring, four corners each.
    assert_eq!(kept.len() + lid.len(), 2 * 4 * plates);
    assert!(kept.len() > lid.len() && !lid.is_empty());
    let wall = &divertor.landed.wall;
    for corners in kept.chunks(4).step_by(23) {
        let at = corners.iter().sum::<Vec3>() / 4.0;
        let phi = f64::from((-at.z).atan2(at.x));
        let place = (f64::from(at.x.hypot(at.z)), f64::from(at.y));
        assert!(divertor.is_plate[Landed::cell(wall, place, phi)]);
        // Before the wall, and outside the plasma.
        assert!(!wall.is_past(place, phi) && shape().inside.level(place, phi) >= 1.0);
    }
}
