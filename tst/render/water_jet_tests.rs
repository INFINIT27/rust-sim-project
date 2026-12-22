//! Tests for [`crate::render::water_jet`], `#[path]`-included into it: the mesh, and the shader held
//! to the buffers it reads.

use super::*;
use crate::fluid::jet::{Parcel, ParcelState};

fn source() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/",
        "shaders/water_jet.wgsl"
    ))
    .expect("the sheet's shader is in assets/shaders")
    .replace('\r', "")
}

#[test]
fn the_sheet_is_a_quad_between_each_two_rows_and_launches() {
    // Four rows of five launches: three gaps between rows, and five launches round to the first.
    let mesh = jet_mesh(4, 5);
    assert_eq!(mesh.count_vertices(), 4 * 15);
    let Some(Indices::U32(indices)) = mesh.indices() else {
        panic!("no indices");
    };
    assert_eq!(indices.len(), 6 * 15);
    for (k, triangles) in indices.chunks(6).enumerate() {
        // Each quad's triangles use its own four corners, all of them.
        let mut corners: Vec<u32> = triangles.iter().map(|i| i - 4 * k as u32).collect();
        corners.sort_unstable();
        assert_eq!(corners, [0, 0, 1, 2, 3, 3]);
    }
    // What the shader passes on in a `uv` and a colour, only a mesh with them has.
    assert!(mesh.attribute(Mesh::ATTRIBUTE_UV_0).is_some());
    assert!(mesh.attribute(Mesh::ATTRIBUTE_COLOR).is_some());
    assert_eq!(jet_mesh(1, 5).count_vertices(), 0, "one row has no width");
}

#[test]
fn the_shader_reads_the_parcels_the_solver_keeps() {
    let source = source();
    // The same two vectors as the solver's, and the same code for one in the air.
    let solver = crate::compute::shallow_water::SHALLOW_WATER_SHADER.replace('\r', "");
    let parcel = "struct Parcel {\n    place: vec4<f32>,\n    motion: vec4<f32>,\n}";
    assert!(source.contains(parcel) && solver.contains(parcel));
    let flying = Parcel {
        at: [0.0; 3],
        volume: 0.0,
        velocity: [0.0; 3],
        state: ParcelState::Flying,
    };
    let code = format!("const FLYING: f32 = {:.1};", flying.to_floats()[7]);
    assert!(source.contains(&code) && solver.contains(&code));
    // The uniform, field for field, and the bindings the material gives.
    let start = source.find("struct JetView {").unwrap();
    let fields: Vec<&str> = source[start..]
        .lines()
        .skip(1)
        .take_while(|line| !line.starts_with('}'))
        .map(str::trim)
        .collect();
    assert_eq!(
        fields,
        [
            "length: f32,",
            "width: f32,",
            "gravity: f32,",
            "interval: f32,",
            "drop: f32,",
            "rows: u32,",
            "slots: u32,"
        ]
    );
    assert!(source.contains("@group(2) @binding(100) var<uniform> jet: JetView;"));
    assert!(source.contains("@group(2) @binding(101) var<storage, read> parcels: array<Parcel>;"));
    assert_eq!(WATER_JET_SHADER_PATH, "shaders/water_jet.wgsl");
}
