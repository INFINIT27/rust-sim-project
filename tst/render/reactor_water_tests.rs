//! `render::reactor_water`: a pipe and a channel are as wide as asked.

use super::*;
use crate::projects::fluids::reactor_water::Circuit;
use bevy::math::Vec3;
use bevy::render::mesh::VertexAttributeValues;

fn places(mesh: &Mesh) -> &[[f32; 3]] {
    let Some(VertexAttributeValues::Float32x3(places)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("no places");
    };
    places
}

#[test]
fn a_channel_is_a_flat_band_as_wide_as_asked() {
    let channel = Channel {
        circuit: Circuit::Vessel,
        points: vec![[0.0; 3], [0.0, 1.0, 0.0], [0.0, 2.0, 0.0]],
        faces: [0.0, 0.0, 1.0],
        wide_m: 0.3,
    };
    let mesh = channel_mesh(&channel);
    let places = places(&mesh);
    assert_eq!(places.len(), 6);
    for pair in places.chunks(2) {
        let apart = Vec3::from_array(pair[0]).distance(Vec3::from_array(pair[1]));
        assert!((apart - 0.3).abs() < 1e-6);
        assert_eq!((pair[0][2], pair[1][2]), (0.0, 0.0));
    }
    assert_eq!(mesh.indices().unwrap().len(), 12);
}
