//! The fluid experiments run and drawn: `experiment_11`'s stream and `experiment_12`'s creek, their
//! beds, their water and the tracers on it.
//!
//! [`StreamViewPlugin`] is the fluid app's counterpart of `ScenePlugin`. It builds the experiment
//! the app's [`Showing`] state names from its settings (a [`FluidSetup`]), steps it every frame
//! ([`step_stream_system`]) on the GPU when there is one ([`crate::render::stream_gpu`]) and on
//! the CPU otherwise, and draws it. There is no [`Scene`](crate::core::scene::Scene) in this app.
//!
//! # Switching in place
//!
//! The experiment is built on a transition into [`Showing::Fluid`] ([`spawn_stream_system`]),
//! from the settings as they are then, so an edit made in the menu applies when the experiment is
//! next started. Everything it spawns is scoped to that state, and [`leave_stream_system`] removes
//! the resources it inserted when the state is left, so the creek, the stream, the picker, or the
//! same experiment again (Restart) follow in the same window. See [`crate::render::showing`].
//!
//! # Coordinates
//!
//! One world unit is one metre here, not `10⁹ m`. The solver's `x` (down the channel) is world
//! `+X`, its `y` (across, from the right bank) is world `−Z`, and up is `+Y`, which keeps the
//! axes right-handed. The grid is centred on the origin ([`world_point`]).
//!
//! # The meshes
//!
//! - **The bed**: one vertex per cell centre, at the height the water runs over. Two
//!   pictures are laid over it, of its colours and of the grain finer than its cells ([`Skin`]). Built once.
//! - **The water**: a flat grid with one vertex per cell, uploaded once. Its vertex shader places
//!   each vertex at its cell's surface, from the cells where they lie on the GPU
//!   ([`crate::render::water_surface`]). Nothing is rebuilt on the CPU each frame.
//! - **The falling sheet** of an experiment with a waterfall, on the GPU: its parcels, drawn from
//!   the solver's buffer too ([`crate::render::water_jet`]).
//!
//! # Without a GPU
//!
//! The CPU steps the `f64` solver, on a grid coarsened to at most
//! [`STREAM_CPU_MAX_CELLS`] cells, and each frame writes its cells into the buffer the surface
//! shader reads, moves the tracers and works out the panel's figures with the same `f32` twin
//! functions the GPU runs ([`crate::fluid::twin`]).

use bevy::core_pipeline::core_3d::Camera3dBundle;
use bevy::math::{EulerRot, Quat, Vec3};
use bevy::pbr::{
    AmbientLight, DirectionalLight, DirectionalLightBundle, MaterialMeshBundle, MaterialPlugin,
    NotShadowCaster, PbrBundle, StandardMaterial,
};
use bevy::prelude::{
    default, AlphaMode, App, Assets, ButtonInput, ClearColor, Color, Commands, Entity, EventReader,
    Gizmos, Image, IntoSystemConfigs, KeyCode, Mesh, PerspectiveProjection, Plugin, Query, Res,
    ResMut, Resource, StateScoped, Time, Transform, Update, With,
};
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Buffer, BufferDescriptor, BufferUsages};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::view::NoFrustumCulling;
use bevy::state::state::StateTransitionEvent;

use crate::bindings::{keymap_or_default, Action, KeyMap};
use crate::compute::shallow_water::cells_bytes;
use crate::fluid::jet::Brink;
use crate::fluid::shallow_water::ShallowWater;
use crate::fluid::twin::{
    advect_tracer, cells_of, stats, velocity_at, Cell4, Params, Stats, Tracer,
};
use crate::input::camera::{CameraSettings, OwnSpeed};
use crate::projects::fluids::catalog::FluidExperimentId;
use crate::projects::fluids::constants::{STREAM_CPU_MAX_CELLS, STREAM_MAX_FRAME_S};
use crate::projects::fluids::creek::{creek_setup, CreekSettings};
use crate::projects::fluids::ground::Ground;
use crate::projects::fluids::setup::{cell_within, FluidSetup, Skin};
use crate::projects::fluids::stream::{stream_setup, StreamSettings};
use crate::projects::interstellar::random::Rng;
use crate::render::constants::{
    STREAM_AMBIENT_BRIGHTNESS, STREAM_SUN_ILLUMINANCE_LUX, STREAM_SUN_TOWARDS,
    STREAM_TRACER_LIFETIME_S, STREAM_TRACER_TRAIL_S, STREAM_TRACER_TRAIL_SAMPLES,
    STREAM_TRACER_TRAIL_SPACING_M,
};
use crate::render::showing::{transition, Showing, Switching};
use crate::render::stream_gpu::{step_on_gpu, StreamBackend, StreamDevice, StreamGpu};
use crate::render::surfaces::read_picture;
use crate::render::trail::TrailPath;
use crate::render::water_jet::{jet_material, jet_mesh, FallingSheet, JetView, WaterJetMaterial};
use crate::render::water_surface::{SurfaceGrid, WaterMaterial, WaterSurface};
use crate::time::observer::ObserverClock;

impl Resource for StreamSettings {}
impl Resource for CreekSettings {}

/// What the panel shows of the water.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StreamReadout {
    /// Simulated time, in seconds.
    pub time_s: f64,
    /// The water on the grid, in cubic metres.
    pub volume_m3: f64,
    /// The flow out through the outlet, in `m³/s`: the discharge through the last column of
    /// cells, summed across the width.
    pub outflow_m3_s: f64,
    /// The highest Froude number on the grid: above `1`, some of the water is supercritical.
    pub max_froude: f64,
    /// The fastest water, in metres per second.
    pub max_speed_m_s: f64,
}

impl StreamReadout {
    /// The readout of the [`Stats`] of a grid `params` at `time_s`.
    pub fn from_stats(stats: Stats, params: &Params, time_s: f64) -> Self {
        Self {
            time_s,
            volume_m3: f64::from(stats.depth_sum) * f64::from(params.dx) * f64::from(params.dy),
            outflow_m3_s: f64::from(stats.outflow),
            max_froude: f64::from(stats.max_froude),
            max_speed_m_s: f64::from(stats.max_speed),
        }
    }
}

/// Read `water` for the panel, through the `f32` twin's [`stats`] as the GPU reads its own.
pub fn readout(water: &ShallowWater) -> StreamReadout {
    let params = Params::of(water);
    StreamReadout::from_stats(stats(&cells_of(water), &params), &params, water.time())
}

/// The running experiment: the grid, its clock, the tracers on it and what the panel shows.
#[derive(Resource)]
pub struct Stream {
    /// The water and its bed. On the GPU, the water as it started: the GPU's is not copied back.
    pub water: ShallowWater,
    /// The grid's shape in `f32`, as the twin and the GPU have it.
    pub params: Params,
    /// The cliff its water falls from, if it has one: for the GPU ([`crate::fluid::jet`]).
    pub brink: Option<Brink>,
    /// The experiment's name, for the panel.
    pub name: &'static str,
    /// The water poured in, `m³/s`, for the panel.
    pub inflow_m3_s: f64,
    /// Whether the flow is stopped.
    pub paused: bool,
    /// How much faster than real time it runs before the keys' multiplier.
    pub time_scale: f64,
    /// The time scale's multiplier from the keys (`1` at start).
    pub speed: f64,
    /// The solver steps the last advance took.
    pub steps_last_frame: usize,
    /// The tracers on the water.
    pub tracers: Vec<Tracer>,
    /// Where across the west side new tracers start, `(from, to)` in metres.
    pub inlet: (f32, f32),
    /// What the panel shows.
    pub readout: StreamReadout,
    rng: Rng,
}

impl Stream {
    /// The experiment `setup` describes, its tracers scattered over the water.
    pub fn new(setup: &FluidSetup, name: &'static str, inflow_m3_s: f64) -> Self {
        let water = setup.water.clone();
        let params = Params::of(&water);
        let readout = readout(&water);
        let mut stream = Self {
            water,
            params,
            brink: setup.brink,
            name,
            inflow_m3_s,
            paused: false,
            time_scale: setup.time_scale,
            speed: 1.0,
            steps_last_frame: 0,
            tracers: Vec::with_capacity(setup.tracers),
            inlet: (setup.inlet.0 as f32, setup.inlet.1 as f32),
            readout,
            rng: Rng::new(setup.tracers as u64 + 0x5EED),
        };
        let cells = cells_of(&stream.water);
        for _ in 0..setup.tracers {
            let tracer = stream.scattered_tracer(&cells);
            stream.tracers.push(tracer);
        }
        stream
    }

    /// A tracer anywhere on the water, of a random age so they do not all renew at once.
    fn scattered_tracer(&mut self, cells: &[Cell4]) -> Tracer {
        let (length, width) = self.params.extent();
        for _ in 0..100 {
            let at = [
                self.rng.next_f32_in(0.0, length),
                self.rng.next_f32_in(0.0, width),
            ];
            if velocity_at(cells, &self.params, at[0], at[1]).is_some() {
                let age = self.rng.next_f32_in(0.0, STREAM_TRACER_LIFETIME_S);
                return Tracer::new(at, age);
            }
        }
        self.inlet_tracer()
    }

    /// A new tracer at the inlet, somewhere across it.
    fn inlet_tracer(&mut self) -> Tracer {
        let (from, to) = self.inlet;
        Tracer::new(
            [
                self.rng.next_f32_in(0.0, 2.0 * self.params.dx),
                self.rng.next_f32_in(from, to),
            ],
            0.0,
        )
    }

    /// Start again at the inlet every tracer that ran aground, left the grid, or grew old.
    pub fn renew_tracers(&mut self) {
        for k in 0..self.tracers.len() {
            let tracer = self.tracers[k];
            if !tracer.alive || tracer.age >= STREAM_TRACER_LIFETIME_S {
                self.tracers[k] = self.inlet_tracer();
            }
        }
    }

    /// One frame on the CPU: the `f64` water advanced by `simulated` seconds, then the tracers
    /// moved through its cells by the same time in one step, renewed, and the readout taken.
    /// Returns the water's cells in `f32`, for the surface to draw.
    pub fn step_on_cpu(&mut self, simulated: f64) -> Vec<Cell4> {
        if simulated > 0.0 {
            self.steps_last_frame = self.water.advance(simulated);
        } else {
            self.steps_last_frame = 0;
        }
        let cells = cells_of(&self.water);
        if simulated > 0.0 {
            for k in 0..self.tracers.len() {
                self.tracers[k] =
                    advect_tracer(&cells, &self.params, self.tracers[k], simulated as f32);
            }
            self.renew_tracers();
        }
        self.readout =
            StreamReadout::from_stats(stats(&cells, &self.params), &self.params, self.water.time());
        cells
    }
}

/// The world point of the solver's `(x, y)` at height `z`, with the grid centred on the origin:
/// see the module docs.
pub fn world_point(x: f64, y: f64, z: f64, length: f64, width: f64) -> Vec3 {
    Vec3::new(
        (x - 0.5 * length) as f32,
        z as f32,
        (0.5 * width - y) as f32,
    )
}

/// Triangles over an `columns × rows` grid of vertices, indexed row by row, wound so the faces
/// look up (`+Y`) in the world, where the rows run along `−Z`.
pub fn grid_indices(columns: usize, rows: usize) -> Vec<u32> {
    let mut indices = Vec::with_capacity(6 * columns.saturating_sub(1) * rows.saturating_sub(1));
    for r in 0..rows.saturating_sub(1) {
        for c in 0..columns.saturating_sub(1) {
            let a = (r * columns + c) as u32;
            let b = a + 1;
            let d = a + columns as u32;
            let e = d + 1;
            indices.extend_from_slice(&[a, b, e, a, e, d]);
        }
    }
    indices
}

/// Normals of a `columns × rows` grid of vertex positions, from the differences between each
/// vertex's neighbours.
pub fn grid_normals(positions: &[[f32; 3]], columns: usize, rows: usize) -> Vec<[f32; 3]> {
    let at = |c: usize, r: usize| Vec3::from(positions[r * columns + c]);
    let mut normals = Vec::with_capacity(positions.len());
    for r in 0..rows {
        for c in 0..columns {
            let along = at((c + 1).min(columns - 1), r) - at(c.saturating_sub(1), r);
            let across = at(c, (r + 1).min(rows - 1)) - at(c, r.saturating_sub(1));
            let normal = along.cross(across).normalize_or_zero();
            let normal = if normal.y < 0.0 { -normal } else { normal };
            normals.push(if normal == Vec3::ZERO {
                [0.0, 1.0, 0.0]
            } else {
                normal.into()
            });
        }
    }
    normals
}

/// `at`, the middle of the `k`th of `count` cells, or the grid's edge (`0` or `extent`) if it is the
/// first or the last.
fn out_to_edge(at: f64, k: usize, count: usize, extent: f64) -> f64 {
    if k == 0 {
        0.0
    } else if k == count - 1 {
        extent
    } else {
        at
    }
}

/// The bed's mesh: the cell centres, the outermost moved out to the grid's edge as the water's are
/// ([`crate::render::water_surface`]). Each vertex also says where it lies in the pictures laid over the
/// bed ([`FluidSetup::skin`]), and which way is down the stream.
pub fn bed_mesh(setup: &FluidSetup) -> Mesh {
    let water = &setup.water;
    let (nx, ny) = water.size();
    let (dx, dy) = water.cell();
    let (length, width) = (nx as f64 * dx, ny as f64 * dy);
    let mut positions = Vec::with_capacity(nx * ny);
    let mut places = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        for i in 0..nx {
            let (x, y) = water.centre(i, j);
            let x = out_to_edge(x, i, nx, length);
            let y = out_to_edge(y, j, ny, width);
            positions.push(world_point(x, y, water.bed(i, j), length, width).into());
            // A picture's first row is its top: the left bank.
            places.push([(x / length) as f32, (1.0 - y / width) as f32]);
        }
    }
    let normals = grid_normals(&positions, nx, ny);
    // Down the stream, along the bed. The shader's third axis is then the normal × this: across the
    // stream from the right bank, as the picture of the slopes has it.
    let tangents: Vec<[f32; 4]> = normals
        .iter()
        .map(|n| {
            let along = Vec3::new(n[1], -n[0], 0.0).normalize_or(Vec3::X);
            [along.x, along.y, along.z, 1.0]
        })
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, places)
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(grid_indices(nx, ny)))
}

/// The bed's material: rough, and with its pictures if they can be read. Without its colours it is plain
/// brown.
pub fn bed_material(skin: &Skin, images: Option<&mut Assets<Image>>) -> StandardMaterial {
    let mut material = StandardMaterial {
        perceptual_roughness: 0.95,
        ..default()
    };
    let Some(images) = images else {
        return material;
    };
    // Two at once: each takes a tenth of a second or two to read and shrink.
    let (colours, slopes) = std::thread::scope(|scope| {
        let slopes = scope.spawn(|| read_picture(&skin.slopes, false, false));
        (
            read_picture(&skin.colours, true, false),
            slopes.join().ok().flatten(),
        )
    });
    if colours.is_none() {
        material.base_color = Color::srgb(0.42, 0.37, 0.30);
    }
    material.base_color_texture = colours.map(|image| images.add(image));
    material.normal_map_texture = slopes.map(|image| images.add(image));
    material
}

/// The water's mesh: a flat `nx × ny` grid at the cell centres, the order of the cells, for the
/// surface shader to place. White vertex colours, so Bevy's fragment takes the shader's colour.
pub fn water_mesh(water: &ShallowWater) -> Mesh {
    let (nx, ny) = water.size();
    let (dx, dy) = water.cell();
    let (length, width) = (nx as f64 * dx, ny as f64 * dy);
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        for i in 0..nx {
            let (x, y) = water.centre(i, j);
            positions.push(world_point(x, y, water.bed(i, j), length, width).into());
        }
    }
    let colours = vec![[1.0f32; 4]; nx * ny];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(Indices::U32(grid_indices(nx, ny)))
}

/// The buffer the CPU writes its cells into each frame for the surface to draw, when the water
/// steps on the CPU. Absent when the GPU steps it (the surface reads the GPU's own) or there is
/// no renderer.
#[derive(Resource)]
pub struct WaterBuffer(pub Buffer);

/// The fluid experiments and their view: see the module docs. Expects [`StreamSettings`] and
/// [`CreekSettings`] inserted first (from the config), and uses the defaults otherwise; and
/// [`ShowingPlugin`](crate::render::showing::ShowingPlugin), whose state says which experiment
/// to build.
pub struct StreamViewPlugin;

impl Plugin for StreamViewPlugin {
    fn build(&self, app: &mut App) {
        if app.is_plugin_added::<bevy::render::RenderPlugin>() {
            app.add_plugins((
                MaterialPlugin::<WaterMaterial>::default(),
                MaterialPlugin::<WaterJetMaterial>::default(),
            ));
        }
        app.init_resource::<StreamSettings>()
            .init_resource::<CreekSettings>()
            .init_resource::<TracerTrails>()
            .insert_resource(ObserverClock::new())
            .insert_resource(ClearColor(Color::srgb(0.62, 0.76, 0.90)))
            .insert_resource(AmbientLight {
                color: Color::WHITE,
                brightness: STREAM_AMBIENT_BRIGHTNESS,
            })
            .add_systems(Update, leave_stream_system.in_set(Switching::Leave))
            .add_systems(Update, spawn_stream_system.in_set(Switching::Enter))
            .add_systems(
                Update,
                (
                    stream_keys_system,
                    step_stream_system,
                    record_tracer_trails_system,
                    draw_tracers_system,
                )
                    .chain()
                    .after(Switching::Enter),
            );
    }
}

/// Remove what a fluid experiment inserted, when the app leaves it: its water, its GPU stepper
/// and buffer, and its tracers' trails. Its entities are despawned by
/// [`leave_system`](crate::render::showing::leave_system).
pub fn leave_stream_system(
    mut commands: Commands,
    mut events: EventReader<StateTransitionEvent<Showing>>,
    mut trails: ResMut<TracerTrails>,
) {
    if let Some(StateTransitionEvent {
        exited: Some(Showing::Fluid(_)),
        ..
    }) = transition(&mut events)
    {
        commands.remove_resource::<Stream>();
        commands.remove_resource::<StreamGpu>();
        commands.remove_resource::<WaterBuffer>();
        *trails = TracerTrails::default();
    }
}

/// The water experiment `choice` names, set up from its settings, on a grid of at most
/// `max_cells` cells (coarsened if it asks for more): its setup and inflow. `None` for the gas,
/// which is not water: `render::gas` runs it.
pub fn fluid_setup(
    choice: FluidExperimentId,
    stream: &StreamSettings,
    creek: &CreekSettings,
    max_cells: usize,
) -> Option<(FluidSetup, f64)> {
    Some(match choice {
        FluidExperimentId::Stream => {
            let (length, width) = Ground::stream().extent();
            let cell = cell_within(stream.cell_m, length, width, max_cells);
            let settings = StreamSettings {
                cell_m: cell,
                ..stream.clone()
            };
            (stream_setup(&settings), settings.discharge_m3_s)
        }
        FluidExperimentId::Creek => {
            let (length, width) = Ground::creek().extent();
            let cell = cell_within(creek.cell_m, length, width, max_cells);
            let settings = CreekSettings {
                cell_m: cell,
                ..creek.clone()
            };
            (creek_setup(&settings), settings.discharge_m3_s)
        }
        FluidExperimentId::Gas | FluidExperimentId::Reactor => return None,
    })
}

/// Build the experiment the app has just switched to, if it has switched to one: its meshes, the
/// light and the camera, each scoped to its state; and put its water on the GPU if there is one,
/// or on the CPU at no more than [`STREAM_CPU_MAX_CELLS`] cells.
#[allow(clippy::too_many_arguments)]
pub fn spawn_stream_system(
    mut commands: Commands,
    mut events: EventReader<StateTransitionEvent<Showing>>,
    stream_settings: Res<StreamSettings>,
    creek_settings: Res<CreekSettings>,
    camera: Option<Res<CameraSettings>>,
    device: Option<Res<StreamDevice>>,
    render: Option<Res<RenderDevice>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: Option<ResMut<Assets<Image>>>,
    water_materials: Option<ResMut<Assets<WaterMaterial>>>,
    jet_materials: Option<ResMut<Assets<WaterJetMaterial>>>,
) {
    let Some(StateTransitionEvent {
        entered: Some(showing @ Showing::Fluid(choice)),
        ..
    }) = transition(&mut events)
    else {
        return;
    };
    let scope = StateScoped(showing);
    // A device that has failed is not used again: the water steps on the CPU.
    let gpu_device = device
        .and_then(|device| device.0.clone())
        .filter(|device| !device.has_failed());
    let max_cells = if gpu_device.is_some() {
        usize::MAX
    } else {
        STREAM_CPU_MAX_CELLS
    };
    // The gas is `render::gas`'s.
    let Some((setup, inflow)) = fluid_setup(choice, &stream_settings, &creek_settings, max_cells)
    else {
        return;
    };
    let stream = Stream::new(&setup, choice.name(), inflow);

    commands.spawn((
        PbrBundle {
            mesh: meshes.add(bed_mesh(&setup)),
            material: materials.add(bed_material(&setup.skin, images.as_deref_mut())),
            ..default()
        },
        scope.clone(),
    ));

    // The water: from the GPU's own buffer, or from one the CPU writes.
    let gpu = gpu_device.map(|device| StreamGpu::new(device, &stream));
    let cells_buffer = match (&gpu, &render) {
        (Some(gpu), _) => Some(gpu.stepper.surface_buffer()),
        (None, Some(render)) => {
            let buffer = render.create_buffer(&BufferDescriptor {
                label: Some("stream cells, from the CPU"),
                size: (stream.params.count() * 16) as u64,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            commands.insert_resource(WaterBuffer(buffer.clone()));
            Some(buffer)
        }
        (None, None) => None,
    };
    if let (Some(cells), Some(mut water_materials)) = (cells_buffer, water_materials) {
        commands.spawn((
            MaterialMeshBundle {
                mesh: meshes.add(water_mesh(&stream.water)),
                material: water_materials.add(WaterMaterial {
                    base: StandardMaterial {
                        alpha_mode: AlphaMode::Blend,
                        perceptual_roughness: 0.08,
                        reflectance: 0.6,
                        ..default()
                    },
                    extension: WaterSurface {
                        grid: SurfaceGrid {
                            clear: setup.clear_m as f32,
                            ..SurfaceGrid::of(&stream.params)
                        },
                        cells,
                    },
                }),
                ..default()
            },
            // The flat mesh is not where the water is drawn, so it is not culled by it; and the
            // water casts no shadow.
            NoFrustumCulling,
            NotShadowCaster,
            scope.clone(),
        ));
    }
    if let Some(gpu) = gpu {
        let (length, width) = stream.params.extent();
        if let (Some(parcels), Some(mut materials)) = (gpu.stepper.parcel_buffer(), jet_materials) {
            let view = JetView {
                length,
                width,
                gravity: stream.params.gravity,
                interval: gpu.jet.interval,
                drop: stream.brink.map_or(1.0, |brink| brink.drop_m as f32),
                rows: stream.params.ny,
                slots: gpu.jet.slots,
            };
            commands.spawn((
                MaterialMeshBundle {
                    mesh: meshes.add(jet_mesh(view.rows, view.slots)),
                    material: materials.add(jet_material(view, parcels)),
                    ..default()
                },
                FallingSheet,
                // As the water: placed by its shader, and casting no shadow.
                NoFrustumCulling,
                NotShadowCaster,
                scope.clone(),
            ));
        }
        commands.insert_resource(gpu);
    }

    commands.spawn((
        DirectionalLightBundle {
            directional_light: DirectionalLight {
                illuminance: STREAM_SUN_ILLUMINANCE_LUX,
                shadows_enabled: true,
                ..default()
            },
            transform: Transform::from_translation(Vec3::from_array(STREAM_SUN_TOWARDS))
                .looking_at(Vec3::ZERO, Vec3::Y),
            ..default()
        },
        scope.clone(),
    ));

    let (length, width) = stream.params.extent();
    let (length, width) = (f64::from(length), f64::from(width));
    let [ex, ey, ez] = setup.eye;
    let [tx, ty, tz] = setup.target;
    let eye = world_point(ex, ey, ez, length, width);
    let target = world_point(tx, ty, tz, length, width);
    let (yaw, pitch) = yaw_pitch(target - eye);
    let mut controller = camera
        .map(|settings| settings.controller())
        .unwrap_or_default();
    controller.move_speed = setup.camera_speed_m_s;
    controller.yaw = yaw;
    controller.pitch = pitch;
    commands.spawn((
        Camera3dBundle {
            transform: Transform::from_translation(eye).with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                yaw,
                pitch,
                0.0,
            )),
            projection: PerspectiveProjection {
                near: 0.05,
                far: 2000.0,
                ..default()
            }
            .into(),
            ..default()
        },
        controller,
        // Flies at the experiment's speed, in metres per second, not `camera.toml`'s.
        OwnSpeed,
        scope,
    ));

    commands.insert_resource(stream);
}

/// The yaw and pitch (`YXZ`, as [`FreeFlyController`](crate::input::camera::FreeFlyController) keeps them) that look along `direction`.
pub fn yaw_pitch(direction: Vec3) -> (f32, f32) {
    let d = direction.normalize_or_zero();
    ((-d.x).atan2(-d.z), d.y.clamp(-1.0, 1.0).asin())
}

/// The clock keys, as the space experiments bind them: pause, faster, slower, reset.
pub fn stream_keys_system(
    keys: Res<ButtonInput<KeyCode>>,
    keymap: Option<Res<KeyMap>>,
    stream: Option<ResMut<Stream>>,
) {
    let Some(mut stream) = stream else {
        return;
    };
    let keymap = keymap_or_default(&keymap);
    if keymap.just_pressed(&keys, Action::Pause) {
        stream.paused = !stream.paused;
    }
    if keymap.just_pressed(&keys, Action::TimeFaster) {
        stream.speed = (stream.speed * 2.0).min(16.0);
    }
    if keymap.just_pressed(&keys, Action::TimeSlower) {
        stream.speed = (stream.speed * 0.5).max(1.0 / 16.0);
    }
    if keymap.just_pressed(&keys, Action::TimeReset) {
        stream.speed = 1.0;
    }
}

/// Advance the water by the frame's real time, times the time scale, at most
/// [`STREAM_MAX_FRAME_S`] of real time a frame: on the GPU if it holds the water, on the CPU
/// otherwise. Also ticks the camera's [`ObserverClock`].
#[allow(clippy::too_many_arguments)]
pub fn step_stream_system(
    time: Res<Time>,
    mut observer: ResMut<ObserverClock>,
    stream: Option<ResMut<Stream>>,
    gpu: Option<ResMut<StreamGpu>>,
    buffer: Option<Res<WaterBuffer>>,
    queue: Option<Res<RenderQueue>>,
    sheets: Query<Entity, With<FallingSheet>>,
    mut commands: Commands,
) {
    observer.advance(time.delta_seconds());
    let Some(mut stream) = stream else {
        return;
    };
    let real = (time.delta_seconds() as f64).min(STREAM_MAX_FRAME_S);
    let scale = stream.time_scale * stream.speed;
    let simulated = if stream.paused { 0.0 } else { real * scale };
    if let Some(mut gpu) = gpu {
        if !gpu.stepper.has_failed() {
            let stream = &mut *stream;
            let steps = step_on_gpu(&mut gpu, stream, simulated, STREAM_MAX_FRAME_S * scale);
            if let Some(steps) = steps {
                stream.steps_last_frame = steps as usize;
            } else if stream.paused {
                stream.steps_last_frame = 0;
            }
            return;
        }
        // The device reported an error. The GPU's water is lost to the CPU, which carries on
        // from the water as it started, writing into the buffer the surface already draws.
        bevy::log::warn!("stream: the GPU failed, the water steps on the CPU from its start");
        commands.insert_resource(WaterBuffer(gpu.stepper.surface_buffer()));
        commands.remove_resource::<StreamGpu>();
        // The CPU has no falling sheet: what is left of the GPU's would hang in the air.
        for sheet in &sheets {
            commands.entity(sheet).despawn();
        }
        commands.insert_resource(StreamBackend::Cpu("the GPU failed"));
        return;
    }
    let cells = stream.step_on_cpu(simulated);
    if let (Some(buffer), Some(queue)) = (buffer, queue) {
        queue.write_buffer(&buffer.0, 0, &cells_bytes(&cells));
    }
}

/// How far above the water's surface a tracer and its trail are drawn, in metres: enough to clear
/// the surface's own triangles, which lie a few millimetres either side of the cells' levels.
const TRACER_LIFT_M: f64 = 0.03; // ALGORITHM CONSTANT: drawing clearance

/// The alpha of a tracer's trail at the tracer; it fades to nothing at the trail's far end.
const TRACER_HEAD_ALPHA: f32 = 0.85; // ALGORITHM CONSTANT: the trails' look

/// Every tracer's recent path, a fading curve behind it: one [`TrailPath`] a tracer, as the
/// bodies' trails are drawn ([`crate::render::trail`]).
///
/// A trail is the last [`STREAM_TRACER_TRAIL_S`] of the tracer's travel at its present speed, so
/// fast water draws long trails and slow water short ones. [`TrailPath::record`] takes a point
/// every [`STREAM_TRACER_TRAIL_SPACING_M`] of path, and sooner where the path turns, so a trail
/// bends with the flow round a rock or a bend. Each point is where the tracer was, at the water's
/// surface there, so a trail also follows the surface down a step.
///
/// A tracer renewed at the inlet starts a new trail: a renewed tracer is younger than it was the
/// frame before, and one that has run aground or off the grid has none.
#[derive(Resource, Clone, Debug, Default)]
pub struct TracerTrails {
    paths: Vec<TrailPath>,
    ages: Vec<f32>,
}

impl TracerTrails {
    /// Add each tracer's position to its trail. `extent` is the grid's length and width, for
    /// [`world_point`].
    pub fn record(&mut self, tracers: &[Tracer], extent: (f32, f32)) {
        let (length, width) = (f64::from(extent.0), f64::from(extent.1));
        self.paths.resize_with(tracers.len(), TrailPath::default);
        self.ages.resize(tracers.len(), f32::INFINITY);
        for (k, tracer) in tracers.iter().enumerate() {
            let renewed = !tracer.alive || tracer.age < self.ages[k];
            self.ages[k] = tracer.age;
            if renewed {
                self.paths[k].clear();
            }
            if !tracer.alive {
                continue;
            }
            let [x, y] = tracer.at;
            let [u, v] = tracer.velocity;
            let point = world_point(
                f64::from(x),
                f64::from(y),
                f64::from(tracer.surface) + TRACER_LIFT_M,
                length,
                width,
            );
            let speed = u.hypot(v).hypot(tracer.falling);
            self.paths[k].record(
                point,
                STREAM_TRACER_TRAIL_S * speed,
                STREAM_TRACER_TRAIL_SPACING_M,
                STREAM_TRACER_TRAIL_SAMPLES,
            );
        }
    }

    /// The trail of tracer `k`, if it has one.
    pub fn path(&self, k: usize) -> Option<&TrailPath> {
        self.paths.get(k)
    }

    /// How many tracers it keeps trails for.
    pub fn len(&self) -> usize {
        self.paths.len()
    }

    /// Does it keep no trails at all?
    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }
}

/// Each frame, after the water and its tracers have moved, each tracer's position added to its
/// trail.
pub fn record_tracer_trails_system(stream: Option<Res<Stream>>, mut trails: ResMut<TracerTrails>) {
    let Some(stream) = stream else {
        return;
    };
    trails.record(&stream.tracers, stream.params.extent());
}

/// Each tracer's trail as a white curve on the surface, bright at the tracer and fading behind
/// it.
pub fn draw_tracers_system(trails: Res<TracerTrails>, mut gizmos: Gizmos) {
    for path in trails.paths.iter() {
        let segments = path.segments(TRACER_HEAD_ALPHA, 0.0);
        let Some(first) = segments.first() else {
            continue;
        };
        let white = |alpha: f32| Color::srgba(1.0, 1.0, 1.0, alpha);
        gizmos.linestrip_gradient(
            std::iter::once((first.from, white(first.from_alpha)))
                .chain(segments.iter().map(|s| (s.to, white(s.to_alpha)))),
        );
    }
}

#[cfg(test)]
#[path = "../../tst/render/stream_tests.rs"]
mod tests;
