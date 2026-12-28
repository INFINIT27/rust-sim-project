//! `render::reactor_hall`: the model has a nozzle where each pipe ends, and no pipe goes through the machine.

use super::*;
use crate::fluid::gas_mesh::read_model;
use crate::projects::fluids::constants::{REACTOR_LARGE, REACTOR_LARGEST, REACTOR_OWN};
use crate::projects::fluids::gas::models_dir;
use crate::projects::fluids::reactor_flow::{Divertor, Vessel};
use crate::render::reactor::machine_corners;
use bevy::render::mesh::VertexAttributeValues;

fn model(file: &str) -> std::sync::Arc<Model> {
    read_model(&models_dir().join(file).to_string_lossy()).unwrap()
}

fn nearest(corners: &[Vec3], p: [f64; 3]) -> f32 {
    let p = Vec3::from_array(p.map(|v| v as f32));
    let apart = corners.iter().map(|c| c.distance(p));
    apart.fold(f32::INFINITY, f32::min)
}

#[test]
fn every_pipe_ends_at_something_modelled() {
    for machine in [REACTOR_OWN, REACTOR_LARGE, REACTOR_LARGEST] {
        let hall = hall_corners(&model("turbine_hall.obj"), &machine);
        let vessel = Vessel::of(&machine);
        let round = machine_corners(&model(Divertor::of(&machine).models[0]), &vessel);
        for pipe in pipes(&machine).iter().filter(|p| p.radius_m > 0.06) {
            let points = pipe.path.points();
            for end in [points[0], points[points.len() - 1]] {
                // A port's corners are as far from its middle as it is wide.
                let near = nearest(&hall, end) < 1.3 || nearest(&round, end) < 2.8;
                assert!(near, "{:?} at {end:?}", pipe.stream);
            }
        }
    }
}

#[test]
fn no_pipe_goes_through_the_machine_or_the_hall_through_it() {
    for machine in [REACTOR_OWN, REACTOR_LARGE, REACTOR_LARGEST] {
        let hall = hall_corners(&model("turbine_hall.obj"), &machine);
        let vessel = Vessel::of(&machine);
        let round = machine_corners(&model(Divertor::of(&machine).models[0]), &vessel);
        let furthest = round.iter().map(|c| c.x.hypot(c.z)).fold(0.0, f32::max);
        for c in &hall {
            assert!(c.x.hypot(c.z) > furthest + 1.0, "{c:?} {furthest}");
        }
        for pipe in pipes(&machine).iter().filter(|p| p.radius_m > 0.0) {
            let long_m = pipe.path.length_m();
            for k in 0..(long_m / 0.25) as usize {
                let at = pipe.path.at(0.25 * k as f64);
                let port = vessel.place((Divertor::of(&machine).port_m, 0.0)).0;
                // But in the port itself.
                if at[0].hypot(at[2]) > port + 1.5 {
                    let off = nearest(&round, at);
                    assert!(
                        off > pipe.radius_m as f32,
                        "{:?} {at:?}: {off}",
                        pipe.stream
                    );
                }
            }
        }
    }
}

#[test]
fn a_pipe_is_as_wide_as_asked_all_the_way() {
    let points = [[0.0; 3], [2.0, 0.0, 0.0], [2.0, 0.0, 2.0], [2.0, 3.0, 2.0]];
    let mesh = pipe_mesh(&points, 0.25);
    let Some(VertexAttributeValues::Float32x3(places)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("no places");
    };
    let sides = REACTOR_HALL_PIPE_SIDES as usize;
    assert_eq!(places.len(), points.len() * sides);
    for (ring, middle) in places.chunks(sides).zip(points) {
        let middle = Vec3::from_array(middle.map(|v| v as f32));
        for p in ring {
            assert!((Vec3::from_array(*p).distance(middle) - 0.25).abs() < 1e-5);
        }
    }
    assert_eq!(
        mesh.indices().unwrap().len(),
        6 * sides * (points.len() - 1)
    );
}
