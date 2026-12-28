//! Tests for [`crate::render::stream`], `#[path]`-included into it: the pure parts of running and
//! drawing the fluid experiments (coordinates, meshes, the readout, tracers on the CPU) and
//! headless apps that run them.

use super::*;
use crate::fluid::shallow_water::{Boundaries, Physics};
use crate::projects::fluids::creek::Step;
use crate::projects::fluids::stream::Rock;
use bevy::asset::AssetApp;

/// A small stream with every setting given.
fn settings() -> StreamSettings {
    StreamSettings {
        length_m: 20.0,
        width_m: 4.0,
        cell_m: 0.5,
        slope: 0.002,
        discharge_m3_s: 2.0,
        manning: 0.033,
        sill_x_m: 12.0,
        sill_height_m: 0.0,
        sill_length_m: 3.0,
        rocks: vec![Rock {
            x_m: 6.0,
            y_m: 2.0,
            radius_m: 0.8,
            height_m: 1.5,
        }],
        time_scale: 1.0,
        tracers: 50,
        camera_speed_m_s: 6.0,
    }
}
/// A small creek with every setting given: one bend, one step, a short narrows.
fn creek() -> CreekSettings {
    CreekSettings {
        length_m: 40.0,
        width_m: 20.0,
        cell_m: 0.5,
        discharge_m3_s: 2.0,
        manning: 0.033,
        slope: 0.01,
        channel_width_m: 5.0,
        bank_height_m: 0.8,
        meander_amplitude_m: 3.0,
        meander_wavelength_m: 40.0,
        riffle_height_m: 0.05,
        bar_height_m: 0.2,
        pebble_relief_m: 0.01,
        pebble_size_m: 1.0,
        waterfall_x_m: 10.0,
        waterfall_drop_m: 0.4,
        steps: vec![Step {
            x_m: 20.0,
            drop_m: 0.3,
        }],
        narrows_from_m: 28.0,
        narrows_to_m: 34.0,
        narrows_width_m: 3.0,
        narrows_bank_height_m: 1.2,
        boulders: 4,
        boulder_seed: 7,
        start_dry: false,
        time_scale: 1.0,
        tracers: 30,
        camera_speed_m_s: 8.0,
    }
}
/// Still water `depth` deep on a flat bed, `nx × ny` cells of `1 m`, closed.
fn still(nx: usize, ny: usize, depth: f64) -> ShallowWater {
    let mut water = ShallowWater::new(
        nx,
        ny,
        1.0,
        1.0,
        Physics {
            gravity: 9.81,
            manning: 0.0,
        },
        Boundaries::CLOSED,
    );
    for j in 0..ny {
        for i in 0..nx {
            water.set_water(i, j, depth, (0.0, 0.0));
        }
    }
    water
}

/// `water` as an experiment to draw: a plain grey bed, the inlet the whole west side.
fn setup_of(water: ShallowWater, tracers: usize) -> FluidSetup {
    let (nx, ny) = water.size();
    let width = ny as f64 * water.cell().1;
    FluidSetup {
        water,
        brink: None,
        bed_colours: vec![[0.5, 0.5, 0.5, 1.0]; nx * ny],
        banks: true,
        inlet: (0.0, width),
        eye: [0.0, 0.0, 5.0],
        target: [1.0, 1.0, 0.0],
        tracers,
        time_scale: 1.0,
        camera_speed_m_s: 6.0,
    }
}

#[test]
fn the_world_is_metres_with_the_channel_centred_and_its_width_along_minus_z() {
    let (length, width) = (60.0, 8.0);
    assert_eq!(world_point(30.0, 4.0, 0.0, length, width), Vec3::ZERO);
    assert_eq!(
        world_point(0.0, 0.0, 1.5, length, width),
        Vec3::new(-30.0, 1.5, 4.0)
    );
    // Right-handed: down the channel × across it is up.
    let along =
        world_point(1.0, 0.0, 0.0, length, width) - world_point(0.0, 0.0, 0.0, length, width);
    let across =
        world_point(0.0, 1.0, 0.0, length, width) - world_point(0.0, 0.0, 0.0, length, width);
    assert_eq!(along.cross(across), Vec3::Y);
}

#[test]
fn a_grid_mesh_is_two_upward_triangles_a_quad() {
    let indices = grid_indices(3, 2);
    assert_eq!(indices.len(), 2 * 2 * 3);
    // On a flat grid laid out as `world_point` lays it, every triangle faces up.
    let positions: Vec<[f32; 3]> = (0..2)
        .flat_map(|r| (0..3).map(move |c| world_point(c as f64, r as f64, 0.0, 2.0, 1.0).into()))
        .collect();
    for triangle in indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(positions[triangle[k] as usize]));
        assert!((b - a).cross(c - a).y > 0.0, "{triangle:?} faces down");
    }
    for normal in grid_normals(&positions, 3, 2) {
        assert_eq!(normal, [0.0, 1.0, 0.0]);
    }
}

#[test]
fn the_waters_mesh_is_one_vertex_per_cell_in_the_cells_order() {
    // The surface shader takes a vertex's cell from its index: row by row, as the cells are.
    let water = still(4, 3, 0.5);
    let mesh = water_mesh(&water);
    assert_eq!(mesh.count_vertices(), 12);
    let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("no positions");
    };
    for j in 0..3 {
        for i in 0..4 {
            let (x, y) = water.centre(i, j);
            assert_eq!(
                Vec3::from(positions[j * 4 + i]),
                world_point(x, y, 0.0, 4.0, 3.0)
            );
        }
    }
    // White, so the shader's colour is the water's.
    assert!(matches!(
        mesh.attribute(Mesh::ATTRIBUTE_COLOR),
        Some(bevy::render::mesh::VertexAttributeValues::Float32x4(colours))
            if colours.iter().all(|c| *c == [1.0; 4])
    ));
}

#[test]
fn the_beds_mesh_has_a_bank_beyond_each_wall_where_asked() {
    let settings = settings();
    let setup = stream_setup(&settings);
    let water = &setup.water;
    let (nx, ny) = water.size();
    let mesh = bed_mesh(&setup);
    assert_eq!(mesh.count_vertices(), nx * (ny + 6));
    let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("no positions");
    };
    // The first and last rows are the banks' tops, above the channel at their end.
    let first = positions[0];
    let last = positions[positions.len() - 1];
    assert!(
        (first[1] as f64 - (settings.channel_bed(water.centre(0, 0).0) + STREAM_BANK_HEIGHT_M))
            .abs()
            < 1e-5
    );
    assert!(last[1] > 1.0);
    assert!(
        first[2] > last[2],
        "the right bank is at +Z, the left at −Z"
    );
    // The wall stands straight up from the bed at the channel's edge, as in the solver.
    let (top, foot) = (positions[nx], positions[2 * nx]);
    assert_eq!((top[0], top[2]), (foot[0], foot[2]));
    assert!((top[1] - foot[1] - STREAM_BANK_HEIGHT_M as f32).abs() < 1e-5);
    assert_eq!(top[2], world_point(0.0, 0.0, 0.0, 20.0, 4.0).z);
    // A valley has no banks drawn: its banks are its terrain.
    let valley = creek_setup(&creek());
    let (nx, ny) = valley.water.size();
    assert_eq!(bed_mesh(&valley).count_vertices(), nx * ny);
}

/// Of both experiments as shipped: the bed drawn is the bed the water runs over, the surface drawn is
/// at each wet cell's level, both end where the grid does, and next to no water goes undrawn.
#[test]
fn the_bed_and_the_water_are_drawn_where_the_solver_has_them() {
    use crate::render::constants::WATER_SURFACE_FILM_M;
    use crate::render::water_surface::surface_point;
    let stream = stream_setup(&StreamSettings::default());
    let creek = creek_setup(&CreekSettings::default());
    for (setup, banks) in [(stream, 3), (creek, 0)] {
        let water = &setup.water;
        let (nx, ny) = water.size();
        let (dx, dy) = water.cell();
        let mesh = bed_mesh(&setup);
        let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(bed)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no positions");
        };
        let (cells, params) = (cells_of(water), Params::of(water));
        let grid = SurfaceGrid::of(&params);
        let (mut all, mut undrawn) = (0.0, 0.0);
        for j in 0..ny {
            for i in 0..nx {
                let drawn = bed[(j + banks) * nx + i];
                assert!((f64::from(drawn[1]) - water.bed(i, j)).abs() < 1e-5);
                let surface = surface_point(&cells, &grid, i as i32, j as i32);
                assert!((surface[0] - drawn[0]).abs() < 1e-4, "{i} {j}");
                assert!((surface[2] - drawn[2]).abs() < 1e-4, "{i} {j}");
                // Within half a cell of its own middle, and only at the edge.
                let (x, y) = water.centre(i, j);
                let middle = world_point(x, y, 0.0, nx as f64 * dx, ny as f64 * dy);
                let edge = i == 0 || j == 0 || i == nx - 1 || j == ny - 1;
                let off = (surface[0] - middle.x).hypot(surface[2] - middle.z);
                assert!(off < if edge { 0.71 * dx.max(dy) as f32 } else { 1e-4 });
                let depth = water.depth(i, j);
                all += depth;
                if depth > f64::from(WATER_SURFACE_FILM_M) {
                    assert!((f64::from(surface[1]) - water.surface(i, j)).abs() < 1e-5);
                } else {
                    undrawn += depth;
                }
            }
        }
        assert!(all > 0.0 && undrawn < 1e-3 * all, "{undrawn} of {all}");
    }
}

#[test]
fn the_readout_sums_the_outflow_and_finds_the_fastest_water() {
    // Two rows of three 0.5 m cells; the last column carries 0.3 and 0.5 m²/s out.
    let mut water = ShallowWater::new(
        3,
        2,
        1.0,
        0.5,
        Physics {
            gravity: 9.81,
            manning: 0.0,
        },
        Boundaries::CLOSED,
    );
    for j in 0..2 {
        for i in 0..3 {
            water.set_water(i, j, 0.25, (0.0, 0.0));
        }
    }
    water.set_water(2, 0, 0.25, (0.3, 0.0));
    water.set_water(2, 1, 0.25, (0.5, 0.0));
    water.set_water(0, 0, 0.1, (0.0, 0.4));
    let read = readout(&water);
    // In `f32`, as the GPU reads it: to a few parts in ten million.
    assert!(
        (read.outflow_m3_s - 0.4).abs() < 1e-6,
        "(0.3 + 0.5) × 0.5 m"
    );
    assert!((read.max_speed_m_s - 4.0).abs() < 1e-6, "0.4 / 0.1 m");
    assert!((read.max_froude - 4.0 / (9.81f64 * 0.1).sqrt()).abs() < 1e-5);
    assert!((read.volume_m3 - (5.0 * 0.25 + 0.1) * 0.5).abs() < 1e-6);
    assert_eq!(read.time_s, 0.0);
}

#[test]
fn tracers_start_on_the_water_and_ride_it_on_the_cpu() {
    let setup = stream_setup(&settings());
    let mut stream = Stream::new(&setup, "Water in a stream", 2.0);
    assert_eq!(stream.tracers.len(), 50);
    let cells = cells_of(&stream.water);
    for tracer in &stream.tracers {
        assert!(tracer.alive);
        assert!(
            velocity_at(&cells, &stream.params, tracer.at[0], tracer.at[1]).is_some(),
            "{tracer:?} is not on the water"
        );
    }
    let (length, width) = stream.params.extent();
    for _ in 0..200 {
        stream.step_on_cpu(0.1);
    }
    assert!((stream.water.time() - 20.0).abs() < 1e-9);
    assert!((stream.readout.time_s - 20.0).abs() < 1e-9);
    // Every tracer is on the grid, alive, and younger than a tracer may grow: the spent ones
    // started again at the inlet.
    for tracer in &stream.tracers {
        assert!(tracer.alive, "{tracer:?}");
        assert!((0.0..length).contains(&tracer.at[0]) && (0.0..width).contains(&tracer.at[1]));
        assert!(tracer.age < STREAM_TRACER_LIFETIME_S);
    }
    assert!(stream.readout.outflow_m3_s > 0.0);
}

#[test]
fn a_spent_tracer_starts_again_at_the_inlet() {
    let mut water = still(10, 6, 0.5);
    water.set_boundaries(Boundaries::CLOSED);
    let mut setup = setup_of(water, 3);
    setup.inlet = (2.0, 4.0);
    let mut stream = Stream::new(&setup, "still", 0.0);
    stream.tracers[0].alive = false;
    stream.tracers[1].age = STREAM_TRACER_LIFETIME_S + 1.0;
    let kept = stream.tracers[2];
    stream.renew_tracers();
    for tracer in &stream.tracers[..2] {
        assert!(tracer.alive && tracer.age == 0.0, "{tracer:?}");
        assert!(
            tracer.at[0] < 2.0 * stream.params.dx,
            "at the west side: {tracer:?}"
        );
        assert!(
            (2.0..=4.0).contains(&tracer.at[1]),
            "across the inlet: {tracer:?}"
        );
    }
    assert_eq!(stream.tracers[2], kept, "a live young tracer is left alone");
}

#[test]
fn a_fluid_on_the_cpu_is_coarsened_to_the_cells_it_can_step() {
    let stream = settings();
    let creek = creek();
    // Under the limit: as asked.
    let (setup, inflow) = fluid_setup(FluidExperimentId::Stream, &stream, &creek, 1_000).unwrap();
    assert_eq!(setup.water.size(), (40, 8));
    assert_eq!(inflow, 2.0);
    // Over it: the smallest cells that keep under it.
    let (setup, inflow) = fluid_setup(FluidExperimentId::Creek, &stream, &creek, 1_000).unwrap();
    let (nx, ny) = setup.water.size();
    assert!(nx * ny <= 1_000, "{nx} × {ny}");
    assert!(
        nx * ny > 800,
        "not coarsened more than it needs: {nx} × {ny}"
    );
    assert_eq!(inflow, 2.0);
    // The gas is no water: `render::gas` runs it.
    assert!(fluid_setup(FluidExperimentId::Gas, &stream, &creek, 1_000).is_none());
    // Nor the plasma: `render::reactor` does.
    assert!(fluid_setup(FluidExperimentId::Reactor, &stream, &creek, 1_000).is_none());
}

#[test]
fn the_yaw_and_pitch_look_where_asked() {
    for direction in [
        Vec3::new(1.0, -0.4, -0.3),
        Vec3::new(-2.0, 0.5, 1.0),
        Vec3::NEG_Z,
    ] {
        let (yaw, pitch) = yaw_pitch(direction);
        let forward = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0) * Vec3::NEG_Z;
        assert!(
            (forward - direction.normalize()).length() < 1e-5,
            "{direction} → {forward}"
        );
    }
}

/// A headless app of the fluid view, with no renderer: the water steps on the CPU and no surface
/// is drawn, as there is nothing to draw it with.
fn app(choice: FluidExperimentId) -> App {
    let mut app = App::new();
    app.add_plugins((bevy::MinimalPlugins, bevy::asset::AssetPlugin::default()))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        // The gizmos the tracers are drawn with load their shader into this when added.
        .init_asset::<bevy::render::render_resource::Shader>()
        .add_plugins(bevy::gizmos::GizmoPlugin)
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(settings())
        .insert_resource(creek())
        .add_plugins(bevy::state::app::StatesPlugin)
        .add_plugins(crate::render::showing::ShowingPlugin {
            start: Showing::Fluid(choice),
        })
        .add_plugins(StreamViewPlugin);
    app
}

#[test]
fn the_plugin_builds_the_stream_and_runs_it() {
    let mut app = app(FluidExperimentId::Stream);
    app.update();
    app.update();
    let stream = app.world().resource::<Stream>();
    assert_eq!(stream.water.size(), (40, 8));
    assert_eq!(stream.tracers.len(), 50);
    assert_eq!(stream.name, "Water in a stream");
    let camera = app
        .world_mut()
        .query::<&crate::input::camera::FreeFlyController>()
        .single(app.world());
    assert_eq!(camera.move_speed, 6.0, "the stream's camera speed");
}

#[test]
fn the_plugin_builds_the_creek_and_runs_it() {
    let mut app = app(FluidExperimentId::Creek);
    app.update();
    app.update();
    let stream = app.world().resource::<Stream>();
    assert_eq!(stream.water.size(), (80, 40));
    assert_eq!(stream.tracers.len(), 30);
    assert_eq!(stream.inflow_m3_s, 2.0);
    let camera = app
        .world_mut()
        .query::<&crate::input::camera::FreeFlyController>()
        .single(app.world());
    assert_eq!(camera.move_speed, 8.0, "the creek's camera speed");
}

/// A tracer at `at` moving at `velocity`, `age` seconds old, on water whose surface is at `0`.
fn moving(at: [f32; 2], velocity: [f32; 2], age: f32) -> Tracer {
    Tracer {
        velocity,
        ..Tracer::new(at, age)
    }
}

#[test]
fn a_tracers_trail_bends_with_its_path_and_fades_behind_it() {
    // A tracer going round a circle of `2 m` at `1 m/s`, recorded every `0.01 s` for a second
    // and a half, on a `20 × 10 m` grid.
    let (radius, speed) = (2.0_f32, 1.0_f32);
    let mut trails = TracerTrails::default();
    for frame in 0..=150 {
        let time = 0.01 * frame as f32;
        let angle = speed * time / radius;
        let tracer = moving(
            [10.0 + radius * angle.cos(), 5.0 + radius * angle.sin()],
            [-speed * angle.sin(), speed * angle.cos()],
            time,
        );
        trails.record(&[tracer], (20.0, 10.0));
    }
    assert_eq!(trails.len(), 1);
    let path = trails.path(0).expect("a trail");
    // Its length is what the tracer covers in the trail's time at its speed.
    let expected = STREAM_TRACER_TRAIL_S * speed;
    assert!(
        (path.length_units() - expected).abs() < 1e-3,
        "{}",
        path.length_units()
    );
    // It is a curve: every point on the circle, `3 cm` above the surface, and it turns.
    let segments = path.segments(TRACER_HEAD_ALPHA, 0.0);
    assert!(segments.len() >= 30, "{} segments", segments.len());
    let centre = world_point(10.0, 5.0, 0.0, 20.0, 10.0);
    for s in &segments {
        let off = s.from - centre;
        assert!((off.y - TRACER_LIFT_M as f32).abs() < 1e-5);
        assert!((off.x.hypot(off.z) - radius).abs() < 1e-3, "{off:?}");
    }
    let (first, last) = (segments[0], segments[segments.len() - 1]);
    let turned = (first.from - first.to).angle_between(last.from - last.to);
    assert!((turned - expected / radius).abs() < 0.1, "turned {turned}");
    // Bright at the tracer, gone at the far end.
    assert_eq!(first.from_alpha, TRACER_HEAD_ALPHA);
    assert!(last.to_alpha.abs() < 1e-5);
}

#[test]
fn a_renewed_or_stranded_tracer_starts_a_new_trail() {
    let mut trails = TracerTrails::default();
    let extent = (20.0, 10.0);
    for frame in 0..50 {
        let time = 0.02 * frame as f32;
        trails.record(&[moving([2.0 + time, 5.0], [1.0, 0.0], time)], extent);
    }
    assert!(trails.path(0).unwrap().length_units() > 0.9);
    // Renewed at the inlet: younger than it was, somewhere else. No line back to where it was.
    trails.record(&[moving([0.1, 5.0], [1.0, 0.0], 0.0)], extent);
    assert!(trails.path(0).unwrap().is_empty());
    trails.record(&[moving([0.12, 5.0], [1.0, 0.0], 0.02)], extent);
    assert!(trails.path(0).unwrap().length_units() < 0.03);
    // Aground: no trail at all until it is renewed.
    let aground = Tracer {
        alive: false,
        ..moving([0.14, 5.0], [0.0, 0.0], 0.04)
    };
    trails.record(&[aground], extent);
    assert!(trails.path(0).unwrap().is_empty());
    // Fewer tracers, fewer trails.
    trails.record(&[], extent);
    assert!(trails.is_empty());
}

#[test]
fn the_plugin_keeps_a_trail_for_each_tracer() {
    let mut app = app(FluidExperimentId::Stream);
    for _ in 0..5 {
        app.update();
    }
    let trails = app.world().resource::<TracerTrails>();
    assert_eq!(trails.len(), 50);
}
