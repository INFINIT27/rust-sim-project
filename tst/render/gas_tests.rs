//! Tests for [`crate::render::gas`], `#[path]`-included into it: the pure parts of drawing the gas
//! (its grid in the world, the shape's mesh, the forces' figures, the rake). Every run here is
//! written out in [`settings`], not taken from the shipped defaults.

use super::*;
use crate::projects::fluids::gas::{build_gas, SliceQuantity};

/// Air at `20 °C` and sea-level pressure, `0.3 m/s` past a `1 cm` cylinder, `10` nodes across it,
/// in a box `12 × 6 × 2` diameters, open sides.
fn settings() -> GasSettings {
    GasSettings {
        temperature_c: 20.0,
        pressure_pa: 101_325.0,
        wind_m_s: 0.3,
        shape: GasShapeKind::Cylinder,
        size_m: 0.01,
        cells_across: 10.0,
        box_sizes: [12.0, 6.0, 2.0],
        upstream_sizes: 3.0,
        tunnel_walls: false,
        wing_naca: "2412".to_string(),
        wing_angle_deg: 5.0,
        wing_span_sizes: 3.0,
        car_slant_deg: 30.0,
        pitch_deg: 4.0,
        model_file: String::new(),
        model_nose: "-x".to_string(),
        model_up: "z".to_string(),
        model_on_ground: false,
        lattice_speed: 0.04,
        smagorinsky: 0.01,
        sponge_sizes: 1.5,
        steps_per_frame: 8,
        smoke: 1000,
        flow_lines: 12,
        show_smoke: true,
        show_flow_lines: true,
        show_slice: true,
        slice: SliceQuantity::Speed,
        slice_height: 0.5,
        camera_speed_m_s: 0.05,
    }
}

#[test]
fn the_grid_stands_on_the_floor_centred_across_with_up_as_world_y() {
    let grid = GridView {
        size: [40, 20, 10],
        cell_m: 0.01,
    };
    // The first node's centre: half a cell in from the floor, the inlet and the near side.
    let first = grid.world([0.0, 0.0, 0.0]);
    assert!((first - Vec3::new(-0.195, 0.005, 0.095)).length() < 1e-6);
    // Lattice `+x` is world `+X`, `+y` world `−Z`, `+z` world `+Y`, each a cell a node.
    let along = grid.world([1.0, 0.0, 0.0]) - first;
    let across = grid.world([0.0, 1.0, 0.0]) - first;
    let up = grid.world([0.0, 0.0, 1.0]) - first;
    assert!((along - Vec3::new(0.01, 0.0, 0.0)).length() < 1e-6);
    assert!((across - Vec3::new(0.0, 0.0, -0.01)).length() < 1e-6);
    assert!((up - Vec3::new(0.0, 0.01, 0.0)).length() < 1e-6);
    // The box: length, height, width; its walls half a cell beyond the outer nodes.
    assert!((grid.extent() - Vec3::new(0.4, 0.1, 0.2)).length() < 1e-6);
    let last = grid.world([39.0, 19.0, 9.0]);
    assert!((last - Vec3::new(0.195, 0.095, -0.095)).length() < 1e-6);
    // Rows by height: the floor's, the top's, the middle's (rounded), and clamped beyond.
    assert_eq!(grid.row_at(0.0), 0.0);
    assert_eq!(grid.row_at(1.0), 9.0);
    assert_eq!(grid.row_at(0.5), 5.0);
    assert_eq!(grid.row_at(-1.0), 0.0);
    assert_eq!(grid.row_at(2.0), 9.0);
}

#[test]
fn a_sphere_s_surface_net_lies_on_it_with_its_normals_outward() {
    let (centre, radius) = ([5.0, 5.0, 5.0], 3.0);
    let distance = |p: [f64; 3]| {
        let d: [f64; 3] = std::array::from_fn(|a| p[a] - centre[a]);
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() - radius
    };
    let mesh = surface_nets(distance, [0.0; 3], [10.0; 3], 0.5);
    assert!(!mesh.positions.is_empty());
    assert_eq!(mesh.positions.len(), mesh.normals.len());
    assert_eq!(mesh.indices.len() % 3, 0);
    assert!(mesh
        .indices
        .iter()
        .all(|&i| (i as usize) < mesh.positions.len()));
    for (p, n) in mesh.positions.iter().zip(&mesh.normals) {
        // Each vertex within a fraction of the sampling of the sphere.
        assert!(
            distance(*p).abs() < 0.1,
            "vertex {p:?} off by {}",
            distance(*p)
        );
        // Its normal is a unit vector along the radius.
        let r: [f64; 3] = std::array::from_fn(|a| (p[a] - centre[a]) / (radius + distance(*p)));
        let dot = r[0] * n[0] + r[1] * n[1] + r[2] * n[2];
        assert!(dot > 0.999, "normal {n:?} at {p:?}");
    }
    // A closed surface: each edge belongs to exactly two triangles.
    let mut edges = std::collections::HashMap::new();
    for t in mesh.indices.chunks(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    assert!(edges.values().all(|&count| count == 2));
}

#[test]
fn the_shape_s_mesh_is_held_inside_the_box() {
    let run = build_gas(&settings());
    let size = [run.setup.nx, run.setup.ny, run.setup.nz];
    let mesh = shape_mesh(run.setup.shape.as_ref().expect("a cylinder"), size);
    assert!(!mesh.positions.is_empty());
    for p in &mesh.positions {
        for a in 0..3 {
            assert!(p[a] >= -0.5 && p[a] <= size[a] as f64 - 0.5, "{p:?}");
        }
    }
}

#[test]
fn a_ribbon_a_segment_is_two_triangles_over_its_own_four_vertices() {
    let mesh = segments_mesh(3);
    assert_eq!(mesh.count_vertices(), 12);
    let Some(Indices::U32(indices)) = mesh.indices() else {
        panic!("the segments' mesh has u32 indices");
    };
    assert_eq!(indices.len(), 18);
    for (s, ribbon) in indices.chunks(6).enumerate() {
        let s = s as u32;
        assert!(ribbon.iter().all(|&i| (4 * s..4 * s + 4).contains(&i)));
    }
}

#[test]
fn the_forces_figures_are_the_settled_half_s_mean_swing_and_shedding() {
    let run = build_gas(&settings());
    assert_eq!(run.lift_axis, 1);
    // The start (to be left out) pushes hard; the settled half drags steadily and swings the lift
    // with a period of 400 steps.
    let (drag, swing, period) = (2.0e-3_f32, 5.0e-4_f32, 400.0_f64);
    let mut history = VecDeque::new();
    for step in 0..8000 {
        let lift = swing * (std::f64::consts::TAU * step as f64 / period).sin() as f32;
        // And a swing from one step to the next, larger than the shedding's, which is not shedding.
        let lift = lift
            + if step % 2 == 0 {
                3.0 * swing
            } else {
                -3.0 * swing
            };
        let f = if step < 4000 {
            [1.0, 1.0, 0.0, 0.0]
        } else {
            [drag, lift, 0.0, 0.0]
        };
        history.push_back(f);
    }
    let figures = force_figures(&history, &run);
    assert!((figures.drag_coefficient - run.coefficient(f64::from(drag))).abs() < 1e-6);
    assert!((figures.drag_n - run.units.force_n(f64::from(drag))).abs() < 1e-6 * figures.drag_n);
    assert!(figures.lift_coefficient.abs() < 1e-3 * figures.drag_coefficient);
    assert!((figures.lift_swing - run.coefficient(f64::from(swing))).abs() < 1e-3);
    let strouhal = figures.strouhal.expect("ten periods shed");
    let expected = run.strouhal(1.0 / period);
    assert!(
        (strouhal - expected).abs() < 0.01 * expected,
        "{strouhal} against {expected}"
    );
    // No history, no figures.
    assert_eq!(force_figures(&VecDeque::new(), &run), GasReadout::default());
    // One step: a mean, and no swing yet.
    let one = force_figures(&VecDeque::from([[drag, swing, 0.0, 0.0]]), &run);
    assert!(one.lift_swing == 0.0 && one.strouhal.is_none());
}

#[test]
fn the_box_ringing_with_sound_is_not_shown_as_shedding() {
    // Six sizes of ten nodes across, two high: sound (√3 steps a node) comes round the periodic
    // sides in 60 √3 steps; between tunnel walls it goes there and back, 120 √3.
    let run = build_gas(&settings());
    assert!((sound_round_steps(&run.setup) - 60.0 * 3.0_f64.sqrt()).abs() < 1e-9);
    let walled = build_gas(&GasSettings {
        tunnel_walls: true,
        ..settings()
    });
    assert!((sound_round_steps(&walled.setup) - 120.0 * 3.0_f64.sqrt()).abs() < 1e-9);
    // A steady drag and a lift swinging with a period of `times` the sound's round trip.
    let swinging = |times: f64| {
        let period = times * sound_round_steps(&run.setup);
        let history: VecDeque<[f32; 4]> = (0..8000)
            .map(|step| {
                let lift = 5.0e-4 * (std::f64::consts::TAU * step as f64 / period).sin();
                [2.0e-3, lift as f32, 0.0, 0.0]
            })
            .collect();
        force_figures(&history, &run).strouhal
    };
    // At the sound's own period, and just under twice it: ringing, not shown.
    assert_eq!(swinging(1.0), None);
    assert_eq!(swinging(1.9), None);
    // Past twice it: shedding, shown.
    let strouhal = swinging(2.5).expect("a slow swing is shedding");
    let expected = run.strouhal(1.0 / (2.5 * sound_round_steps(&run.setup)));
    assert!(
        (strouhal - expected).abs() < 0.01 * expected,
        "{strouhal} against {expected}"
    );
}

#[test]
fn the_rake_spans_the_shape_at_the_slice_s_height_and_stays_in_the_box() {
    let run = build_gas(&settings());
    let grid = GridView {
        size: [run.setup.nx, run.setup.ny, run.setup.nz],
        cell_m: run.units.cell_m,
    };
    let [low, high, bottom, top] = rake_at(&run, &grid, 0.5);
    // Across: the shape's centre ± two sizes, within a box six sizes wide.
    let y = run.centre[1] as f32;
    assert!((low - (y - 20.0)).abs() < 1e-4 && (high - (y + 20.0)).abs() < 1e-4);
    // Up and down: the slice's row ± 0.15 sizes.
    let row = grid.row_at(0.5) as f32;
    assert!((bottom - (row - 1.5)).abs() < 1e-4 && (top - (row + 1.5)).abs() < 1e-4);
    // At the floor the spread is cut at the first row.
    let [_, _, floor, _] = rake_at(&run, &grid, 0.0);
    assert_eq!(floor, 0.0);
}
