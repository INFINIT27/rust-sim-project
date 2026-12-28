//! Tests for [`crate::render::gas`], `#[path]`-included into it: the pure parts of drawing the gas
//! (its grid in the world, the shape's mesh, the forces' figures, the rake). Every run here is
//! written out in [`settings`], not taken from the shipped defaults.

use super::*;
use crate::projects::fluids::gas::{build_gas, SliceQuantity};
use bevy::render::mesh::VertexAttributeValues;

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
        exhaust_winds: 2.5,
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
        average_flow_lines: true,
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
fn a_shape_is_drawn_from_its_model_with_smooth_sides_and_sharp_rims() {
    let run = build_gas(&settings());
    let grid = GridView {
        size: [run.setup.nx, run.setup.ny, run.setup.nz],
        cell_m: run.units.cell_m,
    };
    let parts = shape_parts(&run.drawn, &grid);
    // The cylinder is all one material.
    assert_eq!(parts.len(), 1);
    let vectors = |id| {
        let Some(VertexAttributeValues::Float32x3(v)) = parts[0].1.attribute(id) else {
            panic!("no such attribute");
        };
        v.clone()
    };
    let positions = vectors(Mesh::ATTRIBUTE_POSITION.id);
    let normals = vectors(Mesh::ATTRIBUTE_NORMAL.id);
    assert_eq!(positions.len(), 3 * run.drawn.triangles.len());
    let extent = grid.extent();
    let axis = grid.world([30.0, 29.5, 0.0]);
    for (p, n) in positions.iter().zip(&normals) {
        // Through the whole height of the box, and no further.
        assert!(p[1] > -1e-6 && p[1] < extent.y + 1e-6, "{p:?}");
        let (p, n) = (Vec3::from_array(*p), Vec3::from_array(*n));
        let out = Vec3::new(p.x - axis.x, 0.0, p.z - axis.z).normalize_or_zero();
        // A side's normal straight out, a cap's straight up or down, nothing between.
        assert!(n.dot(out) > 0.999 || n.y.abs() > 0.999, "{n:?} at {p:?}");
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
    let [low, high, z] = rake_at(&run, &grid, 0.5);
    // Across: the shape's centre ± two sizes, within a box six sizes wide.
    let y = run.centre[1] as f32;
    assert!((low - (y - 20.0)).abs() < 1e-4 && (high - (y + 20.0)).abs() < 1e-4);
    // One layer, on the slice's row, down to the floor's and up to the top's.
    assert_eq!(f64::from(z), grid.row_at(0.5));
    assert_eq!(rake_at(&run, &grid, 0.0)[2], 0.0);
    assert_eq!(rake_at(&run, &grid, 1.0)[2], grid.size[2] as f32 - 1.0);
}

#[test]
fn a_layer_key_moves_a_row_a_press_and_sweeps_when_held() {
    let grid = GridView {
        size: [40, 20, 11],
        cell_m: 0.01,
    };
    let row = |height| grid.row_at(height);
    let up = layer_moved(&grid, 0.5, 1.0, true, 0.0, 0.016);
    assert_eq!((row(0.5), row(up)), (5.0, 6.0));
    assert_eq!(row(layer_moved(&grid, up, -1.0, true, 0.0, 0.016)), 5.0);
    // Held, it waits, then sweeps the whole box in the time set.
    assert_eq!(layer_moved(&grid, 0.5, 1.0, false, 0.1, 0.016), 0.5);
    let swept = layer_moved(&grid, 0.5, -1.0, false, 1.0, 0.06);
    assert!((0.5 - swept - f64::from(0.06 / LAYER_SWEEP_S.1)).abs() < 1e-9);
    // It stops at the floor and the top.
    assert_eq!(layer_moved(&grid, 0.0, -1.0, true, 0.0, 0.016), 0.0);
    assert_eq!(layer_moved(&grid, 1.0, 1.0, true, 0.0, 0.016), 1.0);
}

/// The exhaust is drawn fainter the more of it there is, and not at all without jets.
#[test]
fn more_exhaust_is_drawn_fainter() {
    let jet = |y| Jet {
        exit: [200.0, y, 40.0],
        along: [1.0, 0.0, 0.0],
        radius: 2.0,
        speed: 0.15,
    };
    let jets = [jet(40.0), jet(45.0), jet(35.0)];
    let opacity = |count| exhaust_opacity(&jets, 300.0, count);
    assert_eq!(opacity(10), STREAK_OPACITY);
    assert!((opacity(200_000) / opacity(400_000) - 2.0).abs() < 1e-4);
    assert_eq!(exhaust_opacity(&[], 300.0, 10), 0.0);
}

/// More smoke is fainter streaks, the layer as dense; a little is drawn as opaque as streaks go.
#[test]
fn more_smoke_is_drawn_fainter() {
    let setup = |particles| TracerSetup {
        particles,
        bands: 32,
        lines: 0,
        points: 0,
        life_steps: 9600.0,
        streak_steps: 24.0,
        mean_steps: 1.0,
        wind: 0.05,
    };
    let rake = [0.5, 158.5, 80.0];
    let opacity = |particles| smoke_opacity(&setup(particles), rake, 320);
    assert_eq!(opacity(1_000), STREAK_OPACITY);
    assert_eq!(opacity(0), STREAK_OPACITY);
    let (one, two) = (opacity(1_000_000), opacity(2_000_000));
    assert!(
        one < STREAK_OPACITY && (one / two - 2.0).abs() < 1e-4,
        "{one} {two}"
    );
}

/// The slice and the ribbons are placed, and the slice's pressure worked out, in shaders with no twin: their
/// lines are read, and what they say is worked out here beside what the crate has.
#[test]
fn the_shaders_place_and_measure_the_gas_as_the_crate_does() {
    let read = |name: &str| {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/shaders/");
        std::fs::read_to_string(format!("{path}{name}")).unwrap()
    };
    let slice = read("gas_slice.wgsl");
    let ribbons = read("gas_segments.wgsl");
    for line in [
        "in.world_position.x / h + 0.5 * n.x - 0.5,",
        "-in.world_position.z / h + 0.5 * n.y - 0.5,",
        "return u32((z * n.y + cy) * n.x + cx);",
        "return CS2 * (here.w - 1.0) / (0.5 * wind * wind);",
        "return (dv_dx - du_dy) * slice.look.w / wind;",
        "const SOLID_BIT: u32 = 0x80000000u;",
    ] {
        assert!(slice.contains(line), "{line}");
    }
    for line in [
        "(p.x + 0.5 - 0.5 * g.x) * g.w,",
        "(p.z + 0.5) * g.w,",
        "-(p.y + 0.5 - 0.5 * g.y) * g.w,",
    ] {
        assert!(ribbons.contains(line), "{line}");
    }
    let grid = GridView {
        size: [40, 20, 10],
        cell_m: 0.01,
    };
    let [nx, ny] = [40.0_f32, 20.0];
    for p in [[0.0, 0.0, 0.0], [12.25, 3.5, 7.0], [39.0, 19.0, 9.0]] {
        let at = grid.world(p);
        let [x, y, z] = p.map(|v| v as f32);
        let back = (at.x / 0.01 + 0.5 * nx - 0.5, -at.z / 0.01 + 0.5 * ny - 0.5);
        assert!((back.0 - x).abs() < 1e-4 && (back.1 - y).abs() < 1e-4);
        let placed = Vec3::new(x + 0.5 - 0.5 * nx, z + 0.5, -(y + 0.5 - 0.5 * ny)) * 0.01;
        assert!((placed - at).length() < 1e-6);
    }
    // The pressure coefficient, from the crate's own pressure in pascals.
    let run = build_gas(&settings());
    let (density, wind) = (1.003, run.lattice_speed);
    let shader = (density - 1.0) / 3.0 / (0.5 * wind * wind);
    let u = run.units.speed_m_s(wind);
    let pascals = run.units.pressure_pa(density) / (0.5 * run.air.density_kg_m3 * u * u);
    assert!((shader / pascals - 1.0).abs() < 1e-6, "{shader} {pascals}");
}
