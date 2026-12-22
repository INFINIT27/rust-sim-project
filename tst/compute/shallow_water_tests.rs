//! Tests for [`crate::compute::shallow_water`], `#[path]`-included into it: without a GPU. The
//! shader's text against its twin, [`crate::fluid::twin`], and the bytes the kernels are given.

use super::*;
use crate::compute::constants::SHALLOW_WATER_WORKGROUP;
use crate::fluid::constants::{
    JET_LANDED_SCALE, SHALLOW_WATER_COURANT, TWIN_DRY_DEPTH_M, TWIN_FIGURE_DEPTH_M,
};
use crate::fluid::twin::{
    Stats, Tracer, DEPTH, EAST, INFLOW, NORTH, OUTFLOW, SOUTH, WALL, WEST, WHOLE_SIDE,
};

fn source() -> String {
    SHALLOW_WATER_SHADER.replace('\r', "")
}

/// The text of `fn name(...) {...}` in `source`.
fn function<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source
        .find(&format!("\nfn {name}("))
        .unwrap_or_else(|| panic!("no fn {name}"));
    let end = source[start..].find("\n}\n").expect("it ends") + start;
    &source[start..end]
}

/// The number a `const name: ... = value;` line gives.
fn constant(source: &str, name: &str) -> f64 {
    let line = source
        .lines()
        .find(|line| line.starts_with(&format!("const {name}:")))
        .unwrap_or_else(|| panic!("no const {name}"));
    let value = line.split('=').nth(1).unwrap();
    value
        .trim()
        .trim_end_matches(';')
        .trim_end_matches('u')
        .parse()
        .unwrap_or_else(|_| panic!("const {name} is not a number"))
}

#[test]
fn the_shader_mirrors_its_twin() {
    let source = source();
    // Every function of the twin, by name.
    for name in [
        "velocity",
        "hll",
        "face_flux",
        "ghost",
        "inflow",
        "cell",
        "x_face",
        "y_face",
        "update",
        "speed",
        "plan",
        "side_kind",
        "along_x_side",
        "along_y_side",
        "cell_under",
        "cell_velocity",
        "velocity_at",
        "advect_tracer",
        "cell_stats",
        "combine",
    ] {
        function(&source, name);
    }
    // Every constant, by value.
    assert_eq!(
        constant(&source, "WORKGROUP"),
        f64::from(SHALLOW_WATER_WORKGROUP)
    );
    assert_eq!(
        constant(&source, "DRY") as f32,
        TWIN_DRY_DEPTH_M,
        "the dry depth"
    );
    assert_eq!(
        constant(&source, "FIGURE") as f32,
        TWIN_FIGURE_DEPTH_M,
        "the figures' depth"
    );
    assert_eq!(constant(&source, "COURANT"), SHALLOW_WATER_COURANT);
    assert_eq!(constant(&source, "LANDED_SCALE") as f32, JET_LANDED_SCALE);
    for (name, side) in [
        ("WEST", WEST),
        ("EAST", EAST),
        ("SOUTH", SOUTH),
        ("NORTH", NORTH),
    ] {
        assert_eq!(constant(&source, name), side as f64, "{name}");
    }
    for (name, kind) in [
        ("WALL", WALL),
        ("OUTFLOW", OUTFLOW),
        ("INFLOW", INFLOW),
        ("DEPTH", DEPTH),
    ] {
        assert_eq!(constant(&source, name), f64::from(kind), "{name}");
    }
    // Each kernel a workgroup wide.
    assert_eq!(
        source
            .matches(&format!("@workgroup_size({SHALLOW_WATER_WORKGROUP})"))
            .count(),
        5
    );
    // The pieces most easily got wrong in a transcription, as the twin has them.
    let update = function(&source, "update");
    assert!(update.contains("let west = x_face(i, j).right;"));
    assert!(update.contains("let east = x_face(i + 1, j).left;"));
    assert!(update.contains("let south = y_face(i, j).right;"));
    assert!(update.contains("let north = y_face(i, j + 1).left;"));
    assert!(update.contains("pow(h, 4.0 / 3.0)"));
    let y_face = function(&source, "y_face");
    assert!(y_face.contains("face_flux(p.gravity, b.xzyw, t.xzyw)"));
    assert!(y_face.contains("face.left = face.left.xzy;"));
    let hll = function(&source, "hll");
    assert!(hll.contains("if (ul + ur > 0.0) {"));
}

#[test]
fn the_uniform_is_laid_out_as_the_shader_reads_it() {
    let params = Params {
        nx: 300,
        ny: 40,
        dx: 0.2,
        dy: 0.25,
        gravity: 9.81,
        manning: 0.033,
        kind: [INFLOW, DEPTH, WALL, OUTFLOW],
        discharge: [0.5, 0.0, 0.0, 0.0],
        depth: [-1.0, 0.55, -1.0, -1.0],
        span_from: [2.0, -WHOLE_SIDE, -WHOLE_SIDE, -WHOLE_SIDE],
        span_to: [6.0, WHOLE_SIDE, WHOLE_SIDE, WHOLE_SIDE],
    };
    let jet = JetParams {
        brink: 12,
        foot: 15,
        slots: 64,
        interval: 0.5,
    };
    let bytes = params_bytes(&params, &jet, 47, 9);
    assert_eq!(bytes.len() as u64, PARAMS_BYTES);
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let float = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    // `nx, ny, dx, dy, gravity, manning, groups, tracers`, then five 16-byte vectors.
    assert_eq!((word(0), word(4)), (300, 40));
    assert_eq!((float(8), float(12)), (0.2, 0.25));
    assert_eq!((float(16), float(20)), (9.81, 0.033));
    assert_eq!((word(24), word(28)), (47, 9));
    assert_eq!(
        [word(32), word(36), word(40), word(44)],
        [INFLOW, DEPTH, WALL, OUTFLOW]
    );
    assert_eq!(float(48), 0.5);
    assert_eq!((float(64), float(68)), (-1.0, 0.55));
    assert_eq!((float(80), float(84)), (2.0, -WHOLE_SIDE));
    assert_eq!((float(96), float(100)), (6.0, WHOLE_SIDE));
    assert_eq!((word(112), word(116), word(120)), (12, 15, 64));
    assert_eq!(float(124), 0.5);
    // The shader's struct, field for field.
    let source = source();
    let start = source.find("struct Params {").unwrap();
    let fields: Vec<&str> = source[start..]
        .lines()
        .skip(1)
        .take_while(|line| !line.starts_with('}'))
        .map(|line| line.trim().split(':').next().unwrap())
        .collect();
    assert_eq!(
        fields,
        [
            "nx",
            "ny",
            "dx",
            "dy",
            "gravity",
            "manning",
            "groups",
            "tracers",
            "kind",
            "discharge",
            "depth",
            "span_from",
            "span_to",
            "brink",
            "foot",
            "slots",
            "interval"
        ]
    );
}

#[test]
fn an_advance_starts_with_all_its_time_left() {
    let bytes = control_bytes(0.25);
    assert_eq!(bytes.len() as u64, CONTROL_BYTES);
    let values = floats(&bytes);
    assert_eq!(values[0], 0.0, "no step planned");
    assert_eq!(values[1], 0.25, "all of it left");
    assert_eq!(values[2], 0.0, "none of it done");
    assert_eq!(u32::from_le_bytes(bytes[12..16].try_into().unwrap()), 0);
    let source = source();
    let start = source.find("struct Control {").unwrap();
    let fields: Vec<&str> = source[start..]
        .lines()
        .skip(1)
        .take_while(|line| !line.starts_with('}'))
        .map(|line| line.trim().split(':').next().unwrap())
        .collect();
    assert_eq!(
        fields[..CONTROL_FRESH_BYTES / 4],
        ["dt", "left", "elapsed", "steps", "last_dt"],
        "what each advance starts afresh; the sheet's clock after it runs on"
    );
}

#[test]
fn cells_go_up_as_four_floats_each() {
    let bytes = cells_bytes(&[[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0]]);
    assert_eq!(floats(&bytes), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
}

#[test]
fn tracers_go_up_as_eight_floats_each_and_come_back_whole() {
    let tracers = [
        Tracer {
            at: [1.5, 2.5],
            velocity: [0.25, -0.5],
            age: 3.0,
            surface: 0.75,
            alive: true,
            falling: -1.5,
        },
        Tracer {
            at: [4.0, 0.5],
            velocity: [0.0, 0.0],
            age: 9.0,
            surface: 0.0,
            alive: false,
            falling: 0.0,
        },
    ];
    let bytes = tracers_bytes(&tracers);
    assert_eq!(bytes.len() as u64, 2 * TRACER_BYTES);
    let values = floats(&bytes);
    assert_eq!(values[..8], [1.5, 2.5, 0.25, -0.5, 3.0, 0.75, 1.0, -1.5]);
    assert_eq!(values[14], 0.0, "the second is not alive");
    let back: Vec<Tracer> = values.chunks(8).map(Tracer::from_floats).collect();
    assert_eq!(back, tracers);
    // A grid with no tracers still binds one, as a buffer may not be empty.
    assert_eq!(tracers_bytes(&[]).len() as u64, TRACER_BYTES);
    // The shader's struct is the same two vectors.
    let source = source();
    let start = source.find("struct Tracer {").unwrap();
    let fields: Vec<&str> = source[start..]
        .lines()
        .skip(1)
        .take_while(|line| !line.starts_with('}'))
        .map(|line| line.trim().split(':').next().unwrap())
        .collect();
    assert_eq!(fields, ["motion", "state"]);
}

#[test]
fn the_figures_come_back_as_four_floats() {
    let stats = Stats {
        depth_sum: 12.5,
        outflow: 4.0,
        max_speed: 2.5,
        max_froude: 1.25,
    };
    assert_eq!(stats.to_floats(), [12.5, 4.0, 2.5, 1.25]);
    assert_eq!(Stats::from_floats(&stats.to_floats()), stats);
    assert_eq!(STATS_BYTES, 16);
}

#[test]
fn an_advance_takes_an_even_number_of_steps() {
    // So the water always ends in the buffer the surface draws: see `even_budget`.
    assert_eq!(even_budget(0), 2);
    assert_eq!(even_budget(1), 2);
    assert_eq!(even_budget(2), 2);
    assert_eq!(even_budget(7), 8);
    assert_eq!(even_budget(1000), 1000);
}
