use super::*;
use bevy::render::mesh::VertexAttributeValues;

use crate::physics_utils::plasma::cage::Holding;
use crate::projects::fluids::constants::REACTOR_HALF_CUT_DEG;
use crate::projects::fluids::hybrid::strained;

/// A mesh's corners, in the scene.
fn places(mesh: &Mesh) -> Vec<Vec3> {
    let Some(VertexAttributeValues::Float32x3(all)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("no places");
    };
    all.iter().map(|p| Vec3::from_array(*p)).collect()
}

fn colours(mesh: &Mesh) -> Vec<[f32; 4]> {
    let Some(VertexAttributeValues::Float32x4(all)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else {
        panic!("no colours");
    };
    all.clone()
}

/// How its steel bears its coils' own push, with nothing round the axis.
fn cage() -> Cage {
    strained(
        &REACTOR_HYBRID_MAINS,
        None,
        REACTOR_HYBRID_HOLDING,
        REACTOR_HYBRID_CORNERS,
    )
    .unwrap()
}

#[test]
fn its_cases_are_drawn_round_the_coils_whose_field_is_reckoned() {
    let (deep, wide) = case_half_m();
    let all: Vec<Vec3> = steel_meshes(None).iter().flat_map(places).collect();
    let mut cases = 0;
    let far = deep.hypot(wide) as f32;
    for coil in REACTOR_HYBRID_MAINS.coils_cut(REACTOR_HYBRID_CORNERS) {
        for [x, y, z] in &coil.middle {
            // In the scene `y` is up, and `z` the ring's `-y`.
            let middle = Vec3::new(*x as f32, *z as f32, -*y as f32);
            let on = all
                .iter()
                .filter(|p| (p.distance(middle) - far).abs() < 1e-3);
            // Four edges, each in two faces.
            assert!(on.count() >= 8, "{middle}");
            cases += 8;
        }
    }
    assert!(cases < all.len());
}

#[test]
fn what_is_cut_out_is_the_coils_in_the_opening() {
    let half = REACTOR_HALF_CUT_DEG.to_radians() as f32;
    let [beside, lid] = steel_meshes(None).map(|mesh| {
        let all = places(&mesh);
        let front = all.iter().filter(|p| p.z.atan2(p.x).abs() < half).count();
        front as f32 / all.len() as f32
    });
    println!("{beside} {lid}");
    assert!(beside < 0.05 && lid > 0.85, "{beside} {lid}");
}

#[test]
fn as_much_shell_is_drawn_as_was_reckoned() {
    let cage = cage();
    let (corners, each) = (REACTOR_HYBRID_CORNERS, REACTOR_HYBRID_MAINS.each);
    let drawn = plates(corners);
    for coil in 0..REACTOR_HYBRID_MAINS.count() {
        let row = &cage.shells[coil % each];
        for k in 0..corners {
            let there = drawn.iter().any(|[_, other]| *other == (coil, k));
            let both = row[k].is_some() && row[(k + 1) % corners].is_some();
            assert_eq!(there, both, "{coil} {k}");
        }
    }
}

#[test]
fn it_is_coloured_by_its_own_strain_and_red_past_what_it_may_bear() {
    let red = linear(crate::render::constants::REACTOR_CUT_OVER_SRGB);
    let is_red = |c: &&[f32; 4]| c[..3] == red;
    let count = |cage: &Cage| -> usize {
        let meshes = steel_meshes(Some(cage));
        meshes
            .iter()
            .map(|m| colours(m).iter().filter(is_red).count())
            .sum()
    };
    let held = cage();
    assert_eq!(count(&held), 0);
    let thin = Holding {
        shell_m: 0.7,
        ..REACTOR_HYBRID_HOLDING
    };
    let corners = REACTOR_HYBRID_CORNERS;
    let not = strained(&REACTOR_HYBRID_MAINS, None, thin, corners).unwrap();
    assert!(count(&not) > 0);
    // What is brightest drawn is what bears most: the same share of the map.
    let most = held.cases[0].iter().map(used).fold(0.0, f64::max);
    let [r, g, b] = linear(strain_colour(most));
    let first = colours(&steel_meshes(Some(&held))[1]);
    assert!(first.contains(&[r, g, b, 1.0]));
}

#[test]
fn what_goes_round_its_axis_is_drawn_where_its_field_is_reckoned_from() {
    let all: Vec<Vec3> = rings_meshes().iter().flat_map(places).collect();
    for w in windings(&REACTOR_HYBRID) {
        for (a, b) in [(-0.5, -0.5), (0.5, 0.5)] {
            let at = (
                (w.at_m.0 + a * w.wide_m) as f32,
                (w.at_m.1 + b * w.high_m) as f32,
            );
            let near = |p: &&Vec3| (p.x.hypot(p.z) - at.0).hypot(p.y - at.1) < 1e-3;
            assert!(
                all.iter().filter(near).count() >= REACTOR_STELLARATOR_PIECES[1],
                "{at:?}"
            );
        }
    }
}

#[test]
fn its_rings_are_cut_out_of_the_opening_and_its_solenoid_is_not() {
    let half = REACTOR_HALF_CUT_DEG.to_radians() as f32;
    let [beside, lid] = rings_meshes().map(|mesh| places(&mesh));
    let within = |p: &Vec3| p.z.atan2(p.x).abs() < half - 1e-3;
    // The main coils' inner legs are at some eight metres: what is nearer the axis is the solenoid.
    let (ours, rings): (Vec<Vec3>, Vec<Vec3>) = beside.iter().partition(|p| p.x.hypot(p.z) < 8.0);
    assert!(ours.iter().any(within) && !rings.is_empty());
    assert!(!rings.iter().any(within));
    assert!(!lid.is_empty() && lid.iter().all(|p| p.z.atan2(p.x).abs() < half + 1e-3));
}
