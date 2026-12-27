//! `experiment_13`, gas past a shape, run and drawn: the box of air, the shape, and four ways of
//! seeing the flow.
//!
//! [`GasViewPlugin`] builds the run on a transition into [`Showing::Fluid`] for
//! [`FluidExperimentId::Gas`] ([`spawn_gas_system`]), from [`GasSettings`] as they are then
//! ([`try_build_gas`]); steps it each frame on the GPU ([`step_gas_system`], [`GpuGas`]); and removes
//! it when the app leaves ([`leave_gas_system`]). The gas needs a GPU: without one, or with one too
//! small for the box, the panel says why and nothing runs.
//!
//! # The views
//!
//! - **The shape**, its Blender model in its materials ([`shape_parts`]), lit.
//! - **A coloured slice** across the box at a height, its fragment shader
//!   (`assets/shaders/gas_slice.wgsl`) reading the gas's fields where they are: its speed, its
//!   pressure coefficient, or its vorticity about the vertical. The solid shows grey.
//! - **Smoke**: one layer of particles, released all along a rake upstream at the slice's height,
//!   drawn as streaks ([`crate::compute::gas_tracers`]) and shaded in bands, as a smoke wind
//!   tunnel's streaklines. The more there are the fainter each ([`smoke_opacity`]).
//! - **Flow lines**: from the same rake, through the flow averaged over time, or through the gas as
//!   it is now ([`GasSettings::average_flow_lines`]).
//!
//! The slice, the smoke and the lines show one layer of the gas, at one height
//! ([`GasSettings::slice_height`]), which the menu and two keys raise and lower
//! ([`gas_layer_keys_system`]). The smoke rides the gas in three dimensions, so a shape can still
//! push it up or down out of the layer it was released in.
//!
//! The smoke and the lines are drawn by one shader (`assets/shaders/gas_segments.wgsl`), a ribbon
//! a segment facing the camera, placed from the GPU's buffers. The views' switches, what the slice
//! shows and its height apply as the menu changes them ([`gas_view_settings_system`]); the rest
//! when the experiment starts again. The live numbers are `ui::gas_hud`'s, from [`GasReadout`].
//!
//! # Coordinates
//!
//! A world unit is a metre. The lattice's `x` (downwind) is world `+X`, its `y` (across) world
//! `−Z`, its `z` (up) world `+Y`, as the water's are ([`GridView::world`]); the box's floor is at
//! `Y = 0` and it is centred across.

use std::collections::VecDeque;
use std::time::Instant;

use bevy::asset::{Asset, Assets, Handle};
use bevy::core_pipeline::core_3d::Camera3dBundle;
use bevy::math::{EulerRot, Quat, Vec3, Vec4};
use bevy::pbr::{
    DirectionalLight, DirectionalLightBundle, Material, MaterialMeshBundle, MaterialPipeline,
    MaterialPipelineKey, MaterialPlugin, NotShadowCaster, PbrBundle, StandardMaterial,
};
use bevy::prelude::{
    default, AlphaMode, App, ButtonInput, ClearColor, Color, Commands, Component, DetectChanges,
    EventReader, Gizmos, IntoSystemConfigs, KeyCode, Local, Mesh, Meshable, PerspectiveProjection,
    Plane3d, Plugin, Query, Real, Res, ResMut, Resource, StateScoped, Time, Transform, Update,
    Visibility,
};
use bevy::reflect::TypePath;
use bevy::render::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{
    AsBindGroup, Buffer, RenderPipelineDescriptor, ShaderRef, SpecializedMeshPipelineError,
};
use bevy::render::view::NoFrustumCulling;
use bevy::state::state::StateTransitionEvent;

use crate::bindings::{keymap_or_default, Action, KeyMap};
use crate::compute::gas_tracers::{ExhaustSetup, GpuGasTracers, Rake, TracerSetup};
use crate::compute::lattice_boltzmann::{max_nodes, GpuGas};
use crate::fluid::gas_mesh::Model;
use crate::fluid::gas_twin::GasTwin;
use crate::fluid::lattice_boltzmann::Banks;
use crate::fluid::lattice_boltzmann_3d::{GasLayout, GasSetup3d, Jet, SOUND_SPEED_SQ};
use crate::input::camera::{CameraSettings, OwnSpeed};
use crate::projects::fluids::catalog::FluidExperimentId;
use crate::projects::fluids::gas::{
    roshko_strouhal, shedding_frequency, try_build_gas, GasRun, GasSettings, GasShapeKind,
};
use crate::render::constants::{
    GAS_BACKGROUND, GAS_FORCE_HISTORY_STEPS, GAS_LINE_WIDTH_CELLS, GAS_SEGMENTS_SHADER_PATH,
    GAS_SLICE_SHADER_PATH, GAS_SMOKE_WIDTH_CELLS, GAS_SMOOTH_EDGE_DEG,
};
use crate::render::showing::{transition, Showing, Switching};
use crate::render::stream::yaw_pitch;
use crate::render::stream_gpu::StreamDevice;

impl Resource for GasSettings {}

/// The most steps a frame the keys can ask for: the GPU's history holds a submission's forces.
const MAX_STEPS_PER_FRAME: u32 = 256; // ALGORITHM CONSTANT: the force history's size
/// How much of the force history the averages and the shedding frequency are taken over: the later
/// half, after the start has settled.
const SETTLED_FRACTION: f64 = 0.5; // ALGORITHM CONSTANT: leaving out the start-up
/// How many times [`sound_round_steps`] a period of the lift must last to be shown as shedding.
/// The box rings with sound: measured on the sphere, the block, the wing and the car at the
/// shipped `Re 137` (none of which sheds there), their lifts swung every `216`, `223`, `204` and
/// `172` steps, against the `222` sound takes round the `128`-node periodic sides; the cylinder's
/// shedding came every `1650`. Twice the sound's time keeps the ringing out with room to spare,
/// and shedding (a Strouhal number near `0.2` at Mach under `0.1`) lasts many times it.
const SHEDDING_OVER_SOUND: f64 = 2.0; // ALGORITHM CONSTANT: sound is not shedding
/// The bands the smoke is shaded in across the rake.
const SMOKE_BANDS: u32 = 32; // ALGORITHM CONSTANT: the rake's layout
/// How far the rake reaches either side of the shape, in shape sizes.
const RAKE_REACH: f32 = 2.0; // ALGORITHM CONSTANT: the rake's layout
/// How long a layer key is held before the layer sweeps, `s`, and how long the sweep takes from the
/// floor to the lid.
const LAYER_SWEEP_S: (f32, f32) = (0.3, 6.0); // ALGORITHM CONSTANT: the layer keys' feel
/// A smoke particle's life, in times the wind takes to cross the box.
const SMOKE_LIFE_CROSSINGS: f32 = 1.5; // ALGORITHM CONSTANT: the smoke's reach
/// A streak's length, in steps of the gas's travel.
const STREAK_STEPS: f32 = 24.0; // ALGORITHM CONSTANT: the streaks' look
/// How dense the smoke is drawn in the middle of a band, as an optical depth: `1 − e^−1.5` of what
/// is behind it hidden, `78 %`.
const SMOKE_DEPTH: f32 = 1.5; // ALGORITHM CONSTANT: the smoke's look
/// The most opaque one streak is drawn.
const STREAK_OPACITY: f32 = 0.55; // ALGORITHM CONSTANT: the streaks' look
/// The exhaust's particles, over all the engines.
const EXHAUST_PARTICLES: u32 = 120_000; // ALGORITHM CONSTANT: the exhaust's look
/// How dense the exhaust is drawn, as an optical depth, were it spread evenly behind its nozzles.
const EXHAUST_DEPTH: f32 = 2.5; // ALGORITHM CONSTANT: the exhaust's look
/// How far back the average flow reaches, in times the wind takes to pass the shape: some four
/// sheddings at a Strouhal number of `0.2`, so the average hardly swings with them.
const LINE_MEAN_PASSES: f32 = 20.0; // ALGORITHM CONSTANT: the averaged lines' steadiness
/// A flow line's points, per node of the box's length: a line half a node a point runs twice as far
/// as the box is long, for the ones that wind round.
const LINE_POINTS_PER_NODE: f32 = 2.0; // ALGORITHM CONSTANT: the lines' reach
/// Where the camera starts from the shape, in shape sizes: back upwind, above, and to the side.
const CAMERA_OFFSET_SIZES: [f32; 3] = [-5.0, 4.0, 7.0]; // ALGORITHM CONSTANT: the opening view

/// The lattice's grid in the world: see the module docs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridView {
    /// Nodes along `x`, `y`, `z`.
    pub size: [usize; 3],
    /// A node's spacing, `m`.
    pub cell_m: f64,
}

impl GridView {
    /// The lattice point `p` (in nodes) in the world, `m`.
    pub fn world(&self, p: [f64; 3]) -> Vec3 {
        let [nx, ny, _] = self.size.map(|n| n as f64);
        let h = self.cell_m;
        Vec3::new(
            ((p[0] + 0.5 - 0.5 * nx) * h) as f32,
            ((p[2] + 0.5) * h) as f32,
            (-(p[1] + 0.5 - 0.5 * ny) * h) as f32,
        )
    }

    /// The box's size in the world, `m`: length, height, width (world `X`, `Y`, `Z`).
    pub fn extent(&self) -> Vec3 {
        let [nx, ny, nz] = self.size.map(|n| n as f32);
        Vec3::new(nx, nz, ny) * self.cell_m as f32
    }

    /// The node row at a height, a fraction `0..=1` of the box's.
    pub fn row_at(&self, fraction: f64) -> f64 {
        (fraction.clamp(0.0, 1.0) * (self.size[2] as f64 - 1.0)).round()
    }
}

/// The model (in nodes) as Bevy meshes placed in the world by `grid`, one a material, with that
/// material's index. Each corner's normal is the mean, by area, of its faces' that meet within
/// [`GAS_SMOOTH_EDGE_DEG`] of its own, so round parts are smooth and edges stay sharp.
pub fn shape_parts(model: &Model, grid: &GridView) -> Vec<(usize, Mesh)> {
    // Lattice to world is a rotation, so windings hold. In nodes, so a small model's faces do not
    // underflow.
    let world: Vec<Vec3> = model.corners.iter().map(|&c| grid.world(c)).collect();
    model_parts(model, &world, 1.0 / grid.cell_m as f32)
}

/// `model` with its corners at `world`, as [`shape_parts`] makes it: a mesh a material. `per_node` scales
/// the world to lengths near one, for the faces' areas.
pub fn model_parts(model: &Model, world: &[Vec3], per_node: f32) -> Vec<(usize, Mesh)> {
    // Twice each face's area, along its normal.
    let faces: Vec<Vec3> = model
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| world[i as usize] * per_node);
            (b - a).cross(c - a)
        })
        .collect();
    let mut around: Vec<Vec<u32>> = vec![Vec::new(); world.len()];
    for (f, t) in model.triangles.iter().enumerate() {
        for &corner in t {
            around[corner as usize].push(f as u32);
        }
    }
    let smooth = GAS_SMOOTH_EDGE_DEG.to_radians().cos() as f32;
    // A material's positions and normals.
    type Part = (Vec<[f32; 3]>, Vec<[f32; 3]>);
    let mut parts: Vec<Part> = vec![Default::default(); model.materials.len()];
    for (f, t) in model.triangles.iter().enumerate() {
        let own = faces[f].normalize_or_zero();
        let (positions, normals) = &mut parts[model.material_of[f] as usize];
        for &corner in t {
            let sum: Vec3 = around[corner as usize]
                .iter()
                .map(|&g| faces[g as usize])
                .filter(|n| n.normalize_or_zero().dot(own) >= smooth)
                .sum();
            positions.push(world[corner as usize].to_array());
            normals.push(sum.try_normalize().unwrap_or(own).to_array());
        }
    }
    parts
        .into_iter()
        .enumerate()
        .filter(|(_, (positions, _))| !positions.is_empty())
        .map(|(material, (positions, normals))| {
            let mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::RENDER_WORLD,
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
            (material, mesh)
        })
        .collect()
}

/// A mesh of `segments` ribbons, four vertices each, which the segments' shader places from their
/// index alone.
pub fn segments_mesh(segments: u32) -> Mesh {
    let vertices = 4 * segments as usize;
    let indices: Vec<u32> = (0..segments)
        .flat_map(|s| [0, 1, 3, 0, 3, 2].map(|corner| 4 * s + corner))
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; vertices])
    .with_inserted_indices(Indices::U32(indices))
}

pub use uniforms::{SegmentView, SliceView};

/// Wrapper module for the uniforms: `ShaderType`'s derive writes a function `clippy` and `rustc`
/// find unused, as for the water's ([`crate::render::water_surface`]).
mod uniforms {
    #![allow(dead_code)]

    use bevy::math::Vec4;
    use bevy::render::render_resource::ShaderType;

    /// What the slice's shader needs beside the gas: `grid` is `(nx, ny, nz, cell)`; `look` the
    /// row it is drawn at, what it shows ([`SliceQuantity::code`](crate::projects::fluids::gas::SliceQuantity::code)), the wind in nodes
    /// a step, and the shape's size in nodes.
    #[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
    pub struct SliceView {
        /// `(nx, ny, nz, cell)`.
        pub grid: Vec4,
        /// `(row, quantity, wind, size)`.
        pub look: Vec4,
    }

    /// What the segments' shader needs beside them: `grid` as the slice's; `look` the ribbons'
    /// width in metres and what they are (`0` smoke, `1` lines); their colour.
    #[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
    pub struct SegmentView {
        /// `(nx, ny, nz, cell)`.
        pub grid: Vec4,
        /// `(width, kind, -, -)`.
        pub look: Vec4,
        /// Linear RGBA; its alpha scales each segment's own.
        pub colour: Vec4,
    }
}

/// The coloured slice's material: the gas's fields and nodes, where the GPU keeps them.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct GasSliceMaterial {
    /// The grid, and what is shown where.
    #[uniform(0)]
    pub view: SliceView,
    /// Each node's `[u, ρ]`: `GpuGas::fields_buffer`.
    #[storage(1, read_only, buffer, visibility(fragment))]
    pub fields: Buffer,
    /// Each node's word, solid or not: `GpuGas::nodes_buffer`.
    #[storage(2, read_only, buffer, visibility(fragment))]
    pub nodes: Buffer,
}

impl Material for GasSliceMaterial {
    fn fragment_shader() -> ShaderRef {
        GAS_SLICE_SHADER_PATH.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    /// Both faces: the slice is seen from above and below.
    fn specialize(
        _pipeline: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The smoke's or the lines' material: their segments, where the GPU writes them.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct GasSegmentsMaterial {
    /// The grid, the width and the colour.
    #[uniform(0)]
    pub view: SegmentView,
    /// `[start, finish]` a segment: `GpuGasTracers::smoke_buffer` or `line_buffer`.
    #[storage(1, read_only, buffer, visibility(vertex))]
    pub segments: Buffer,
}

impl Material for GasSegmentsMaterial {
    fn vertex_shader() -> ShaderRef {
        GAS_SEGMENTS_SHADER_PATH.into()
    }

    fn fragment_shader() -> ShaderRef {
        GAS_SEGMENTS_SHADER_PATH.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    /// Both faces: a ribbon faces the camera, but its two ends may turn it.
    fn specialize(
        _pipeline: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The entities of each view, for their switches.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GasPart {
    /// The coloured slice.
    Slice,
    /// The smoke.
    Smoke,
    /// The rocket's exhaust.
    Exhaust,
    /// The flow lines.
    Lines,
}

/// What the panel shows of the gas.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GasReadout {
    /// Simulated time, `s`.
    pub time_s: f64,
    /// Steps taken.
    pub steps: u64,
    /// The drag, `N`, and its coefficient, averaged over the settled history.
    pub drag_n: f64,
    /// The drag coefficient.
    pub drag_coefficient: f64,
    /// The lift (along the shape's lift axis), `N`, averaged.
    pub lift_n: f64,
    /// The lift coefficient.
    pub lift_coefficient: f64,
    /// The swing of the lift coefficient, half its range over the settled history.
    pub lift_swing: f64,
    /// The shedding's Strouhal number, from the lift's crossings, once it has swung.
    pub strouhal: Option<f64>,
    /// Million node updates a second, over the last second.
    pub mlups: f64,
    /// Simulated seconds a real second, over the last second.
    pub pace: f64,
    /// Whether the gas has blown up (a force not finite): it is stopped.
    pub blown_up: bool,
}

/// The averages, the swing and the shedding of the forces `history` (one `[x, y, z, 0]` a step, in
/// the lattice's units) for `run`, over its later `SETTLED_FRACTION`; the swing and the shedding
/// from the lift averaged over each two steps; the shedding searched for only at periods of at
/// least `SHEDDING_OVER_SOUND` times [`sound_round_steps`] (shorter is the box ringing).
pub fn force_figures(history: &VecDeque<[f32; 4]>, run: &GasRun) -> GasReadout {
    let settled = ((history.len() as f64) * (1.0 - SETTLED_FRACTION)) as usize;
    let recent: Vec<[f32; 4]> = history.iter().skip(settled).copied().collect();
    if recent.is_empty() {
        return GasReadout::default();
    }
    let mean =
        |axis: usize| recent.iter().map(|f| f64::from(f[axis])).sum::<f64>() / recent.len() as f64;
    // The lift averaged over each two steps running: the force can swing from one step to the next
    // (measured on the car on the floor, a lift whose crossings came every two steps), which no
    // shedding does, and which the mean of two steps takes out exactly.
    let lift: Vec<f64> = recent
        .windows(2)
        .map(|w| 0.5 * (f64::from(w[0][run.lift_axis]) + f64::from(w[1][run.lift_axis])))
        .collect();
    let (low, high) = lift
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &v| {
            (l.min(v), h.max(v))
        });
    let (drag, lift_mean) = (mean(0), mean(run.lift_axis));
    GasReadout {
        drag_n: run.units.force_n(drag),
        drag_coefficient: run.coefficient(drag),
        lift_n: run.units.force_n(lift_mean),
        lift_coefficient: run.coefficient(lift_mean),
        lift_swing: if lift.is_empty() {
            0.0
        } else {
            run.coefficient(0.5 * (high - low))
        },
        strouhal: shedding_frequency(
            &lift,
            1.0 / (SHEDDING_OVER_SOUND * sound_round_steps(&run.setup)),
        )
        .map(|f| run.strouhal(f)),
        ..GasReadout::default()
    }
}

/// The steps sound takes to come back across `setup`'s box sideways (the slower of its two cross
/// directions), at the lattice's sound speed `1/√3` nodes a step: once across periodic sides, there
/// and back between walls.
pub fn sound_round_steps(setup: &GasSetup3d) -> f64 {
    let round = |nodes: usize, sides: Banks| {
        let crossings = match sides {
            Banks::Periodic => 1.0,
            Banks::Walls => 2.0,
        };
        crossings * nodes as f64 / SOUND_SPEED_SQ.sqrt()
    };
    round(setup.ny, setup.banks).max(round(setup.nz, setup.lids))
}

/// The running gas.
#[derive(Resource)]
pub struct GasView {
    /// What it was built from.
    pub run: GasRun,
    /// The grid in the world.
    pub grid: GridView,
    /// The shape's name for the panel.
    pub shape: GasShapeKind,
    /// The gas on the GPU.
    pub gpu: GpuGas,
    /// Its smoke and flow lines.
    pub tracers: GpuGasTracers,
    /// Each step's force, the latest [`GAS_FORCE_HISTORY_STEPS`].
    pub history: VecDeque<[f32; 4]>,
    /// What the panel shows.
    pub readout: GasReadout,
    /// Whether the gas is stopped.
    pub paused: bool,
    /// Steps a frame: the settings', changed by the keys.
    pub steps_per_frame: u32,
    /// Steps a frame as it started.
    pub base_steps_per_frame: u32,
    /// The steps of the last submission.
    submitted: u32,
    /// For the pace: when the last second began, and the steps since.
    since: Instant,
    steps_since: u64,
}

/// Why the gas is not running, for the panel.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct GasProblem(pub String);

/// The background before the gas changed it, to put back when it ends.
#[derive(Resource, Clone, Copy, Debug)]
pub struct GasPreviousClear(pub Color);

/// `experiment_13`'s view: see the module docs. Expects [`GasSettings`] inserted first (from the
/// config), and uses the defaults otherwise; and
/// [`ShowingPlugin`](crate::render::showing::ShowingPlugin), whose state says when to build it.
pub struct GasViewPlugin;

impl Plugin for GasViewPlugin {
    fn build(&self, app: &mut App) {
        if app.is_plugin_added::<bevy::render::RenderPlugin>() {
            app.add_plugins((
                MaterialPlugin::<GasSliceMaterial>::default(),
                MaterialPlugin::<GasSegmentsMaterial>::default(),
            ));
        }
        app.init_resource::<GasSettings>()
            .add_systems(Update, leave_gas_system.in_set(Switching::Leave))
            .add_systems(Update, spawn_gas_system.in_set(Switching::Enter))
            .add_systems(
                Update,
                (
                    gas_keys_system,
                    gas_layer_keys_system,
                    step_gas_system,
                    gas_view_settings_system,
                    draw_gas_box_system,
                )
                    .chain()
                    .after(Switching::Enter),
            );
    }
}

/// Remove what the gas inserted when the app leaves it, and put the background back.
pub fn leave_gas_system(
    mut commands: Commands,
    mut events: EventReader<StateTransitionEvent<Showing>>,
    previous: Option<Res<GasPreviousClear>>,
    mut clear: Option<ResMut<ClearColor>>,
) {
    if let Some(StateTransitionEvent {
        exited: Some(Showing::Fluid(FluidExperimentId::Gas)),
        ..
    }) = transition(&mut events)
    {
        commands.remove_resource::<GasView>();
        commands.remove_resource::<GasProblem>();
        if let (Some(previous), Some(clear)) = (previous, clear.as_mut()) {
            clear.0 = previous.0;
        }
        commands.remove_resource::<GasPreviousClear>();
    }
}

/// The rake at the slice's height, one layer: across `±` `RAKE_REACH` shape sizes of the shape, held
/// inside the box.
pub fn rake_at(run: &GasRun, grid: &GridView, slice_height: f64) -> Rake {
    let y = run.centre[1] as f32;
    let reach = RAKE_REACH * run.size_nodes as f32;
    [
        (y - reach).max(0.5),
        (y + reach).min(grid.size[1] as f32 - 1.5),
        grid.row_at(slice_height) as f32,
    ]
}

/// Build the gas if the app has just switched to it: the run on the GPU, its views, a light and the
/// camera, each scoped to its state. If it cannot run, a [`GasProblem`] says why.
#[allow(clippy::too_many_arguments)]
pub fn spawn_gas_system(
    mut commands: Commands,
    mut events: EventReader<StateTransitionEvent<Showing>>,
    settings: Res<GasSettings>,
    camera: Option<Res<CameraSettings>>,
    device: Option<Res<StreamDevice>>,
    mut clear: Option<ResMut<ClearColor>>,
    mut meshes: ResMut<bevy::prelude::Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    slice_materials: Option<ResMut<Assets<GasSliceMaterial>>>,
    segment_materials: Option<ResMut<Assets<GasSegmentsMaterial>>>,
) {
    let Some(StateTransitionEvent {
        entered: Some(showing @ Showing::Fluid(FluidExperimentId::Gas)),
        ..
    }) = transition(&mut events)
    else {
        return;
    };
    let scope = StateScoped(showing);
    if let Some(clear) = clear.as_mut() {
        commands.insert_resource(GasPreviousClear(clear.0));
        let [r, g, b] = GAS_BACKGROUND;
        clear.0 = Color::srgb(r, g, b);
    }
    // A camera, whatever happens, for the panel to draw over.
    let fail = |commands: &mut Commands, why: String| {
        bevy::log::warn!("gas: {why}");
        commands.spawn((Camera3dBundle::default(), scope.clone()));
        commands.insert_resource(GasProblem(why));
    };
    if let Err(why) = settings.check() {
        return fail(&mut commands, format!("gas.toml: {why}"));
    }
    let Some(gpu) = device
        .and_then(|device| device.0.clone())
        .filter(|device| !device.has_failed())
    else {
        return fail(
            &mut commands,
            "the gas runs on the GPU, and there is none (or RGA_GPU_PHYSICS is off)".into(),
        );
    };
    let run = match try_build_gas(&settings) {
        Ok(run) => run,
        Err(why) => return fail(&mut commands, format!("gas.toml: {why}")),
    };
    let [nx, ny, nz] = settings.nodes();
    let most = max_nodes(&gpu.wgpu().limits());
    if nx * ny * nz > most {
        return fail(
            &mut commands,
            format!(
                "the box is {} nodes, more than this GPU holds ({most}): fewer nodes across the \
                 shape, or a smaller box",
                nx * ny * nz
            ),
        );
    }
    bevy::log::info!(
        "gas: {} at Re {:.0}, {nx} x {ny} x {nz} nodes, on {}",
        settings.shape.label(),
        run.reynolds,
        gpu.info.name
    );
    let layout = GasLayout::new(&run.setup);
    let mut twin = GasTwin::new(&layout);
    twin.fill(|x, y, z| (1.0, run.initial_velocity(x, y, z)));
    let params = twin.params;
    let gas = GpuGas::new(gpu.clone(), &twin, MAX_STEPS_PER_FRAME);
    drop(twin);
    let grid = GridView {
        size: [nx, ny, nz],
        cell_m: run.units.cell_m,
    };
    let speed = run.lattice_speed as f32;
    let tracer_setup = TracerSetup {
        particles: settings.smoke,
        bands: SMOKE_BANDS,
        lines: settings.flow_lines,
        points: (LINE_POINTS_PER_NODE * nx as f32) as u32,
        life_steps: SMOKE_LIFE_CROSSINGS * nx as f32 / speed,
        streak_steps: STREAK_STEPS,
        mean_steps: LINE_MEAN_PASSES * run.size_nodes as f32 / speed,
        wind: speed,
    };
    let rake = rake_at(&run, &grid, settings.slice_height);
    // The exhaust lives as long as the wind takes to carry it from the nozzles out of the box.
    let jets = &run.setup.jets;
    let behind = jets
        .first()
        .map_or(0.0, |jet| nx as f32 - jet.exit[0] as f32);
    let exhaust = ExhaustSetup {
        particles: EXHAUST_PARTICLES,
        life_steps: behind / speed,
    };
    let tracers = GpuGasTracers::new(gpu, &gas, &params, tracer_setup, rake)
        .with_exhaust(&gas, jets, exhaust);
    let cell = run.units.cell_m as f32;
    let grid_uniform = Vec4::new(nx as f32, ny as f32, nz as f32, cell);

    // The shape.
    for (material, mesh) in shape_parts(&run.drawn, &grid) {
        let look = &run.drawn.materials[material];
        let [red, green, blue] = look.colour;
        commands.spawn((
            PbrBundle {
                mesh: meshes.add(mesh),
                material: materials.add(StandardMaterial {
                    base_color: Color::linear_rgb(red, green, blue),
                    perceptual_roughness: look.roughness,
                    metallic: look.metallic,
                    // A user's model may be open, or wound inside out.
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                }),
                ..default()
            },
            scope.clone(),
        ));
    }
    // The slice, a plane over the box's floor plan at its row's height.
    let extent = grid.extent();
    if let Some(mut slice_materials) = slice_materials {
        let row = grid.row_at(settings.slice_height);
        let material = slice_materials.add(GasSliceMaterial {
            view: SliceView {
                grid: grid_uniform,
                look: Vec4::new(
                    row as f32,
                    settings.slice.code() as f32,
                    speed,
                    run.size_nodes as f32,
                ),
            },
            fields: gas.fields_buffer(),
            nodes: gas.nodes_buffer(),
        });
        commands.spawn((
            MaterialMeshBundle {
                mesh: meshes.add(Plane3d::default().mesh().size(extent.x, extent.z)),
                material,
                transform: Transform::from_translation(grid.world([0.0, 0.0, row]) * Vec3::Y),
                visibility: shown(settings.show_slice),
                ..default()
            },
            GasPart::Slice,
            NotShadowCaster,
            scope.clone(),
        ));
    }
    // The smoke and the lines.
    let opacity = smoke_opacity(&tracer_setup, rake, nx);
    if let Some(mut segment_materials) = segment_materials {
        let setup = tracers.setup();
        let blown = tracers.exhaust_buffer().map(|(buffer, count)| {
            let opacity = exhaust_opacity(jets, behind, count);
            (
                GasPart::Exhaust,
                buffer,
                count,
                GAS_SMOKE_WIDTH_CELLS,
                Vec4::new(1.0, 1.0, 1.0, opacity),
                2.0,
            )
        });
        for (part, buffer, count, width, colour, kind) in [
            (
                GasPart::Smoke,
                tracers.smoke_buffer(),
                setup.particles,
                GAS_SMOKE_WIDTH_CELLS,
                Vec4::new(1.0, 1.0, 1.0, opacity),
                0.0,
            ),
            (
                GasPart::Lines,
                tracers.line_buffer(),
                setup.lines * setup.points.saturating_sub(1),
                GAS_LINE_WIDTH_CELLS,
                Vec4::new(1.0, 1.0, 1.0, 0.9),
                1.0,
            ),
        ]
        .into_iter()
        .chain(blown)
        {
            if count == 0 {
                continue;
            }
            let visible = match part {
                GasPart::Smoke => settings.show_smoke,
                GasPart::Exhaust => true,
                _ => settings.show_flow_lines,
            };
            commands.spawn((
                MaterialMeshBundle {
                    mesh: meshes.add(segments_mesh(count)),
                    material: segment_materials.add(GasSegmentsMaterial {
                        view: SegmentView {
                            grid: grid_uniform,
                            look: Vec4::new(width * cell, kind, 0.0, 0.0),
                            colour,
                        },
                        segments: buffer,
                    }),
                    visibility: shown(visible),
                    ..default()
                },
                part,
                // Placed by their shader, not where the mesh says.
                NoFrustumCulling,
                NotShadowCaster,
                scope.clone(),
            ));
        }
    }
    commands.spawn((
        DirectionalLightBundle {
            directional_light: DirectionalLight {
                illuminance: 8000.0,
                shadows_enabled: false,
                ..default()
            },
            transform: Transform::from_translation(Vec3::new(-0.4, 1.0, 0.6))
                .looking_at(Vec3::ZERO, Vec3::Y),
            ..default()
        },
        scope.clone(),
    ));

    // The camera, back upwind of the shape, above it and to the side, looking at it.
    let size = run.size_nodes as f32 * cell;
    let target = grid.world(run.centre);
    let eye = target + Vec3::from_array(CAMERA_OFFSET_SIZES) * size;
    let (yaw, pitch) = yaw_pitch(target - eye);
    let mut controller = camera
        .map(|settings| settings.controller())
        .unwrap_or_default();
    controller.move_speed = settings.camera_speed_m_s;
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
                near: 0.1 * cell,
                far: 50.0 * extent.max_element(),
                ..default()
            }
            .into(),
            ..default()
        },
        controller,
        OwnSpeed,
        scope,
    ));

    commands.insert_resource(GasView {
        shape: run.kind,
        grid,
        gpu: gas,
        tracers,
        history: VecDeque::with_capacity(GAS_FORCE_HISTORY_STEPS),
        readout: GasReadout::default(),
        paused: false,
        steps_per_frame: settings.steps_per_frame,
        base_steps_per_frame: settings.steps_per_frame,
        submitted: 0,
        since: Instant::now(),
        steps_since: 0,
        run,
    });
}

/// Shown or hidden.
fn shown(visible: bool) -> Visibility {
    if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// The clock keys, as the other experiments bind them: pause, and more or fewer steps a frame.
pub fn gas_keys_system(
    keys: Res<ButtonInput<KeyCode>>,
    keymap: Option<Res<KeyMap>>,
    view: Option<ResMut<GasView>>,
) {
    let Some(mut view) = view else {
        return;
    };
    let keymap = keymap_or_default(&keymap);
    if keymap.just_pressed(&keys, Action::Pause) {
        view.paused = !view.paused;
    }
    if keymap.just_pressed(&keys, Action::TimeFaster) {
        view.steps_per_frame = (view.steps_per_frame * 2).min(MAX_STEPS_PER_FRAME);
    }
    if keymap.just_pressed(&keys, Action::TimeSlower) {
        view.steps_per_frame = (view.steps_per_frame / 2).max(1);
    }
    if keymap.just_pressed(&keys, Action::TimeReset) {
        view.steps_per_frame = view.base_steps_per_frame;
    }
}

/// How opaque each streak of the smoke is drawn: the fainter the more there are, so that more
/// particles are finer smoke and not a solid white one. The streaks in the box at the wind's speed,
/// each as long as `streak_steps` carries it and as wide as [`GAS_SMOKE_WIDTH_CELLS`] with soft
/// edges (two thirds of its opacity on average), lie so many deep over the layer; together they come
/// to [`SMOKE_DEPTH`].
pub fn smoke_opacity(setup: &TracerSetup, rake: Rake, nx: usize) -> f32 {
    let layer = (rake[1] - rake[0]).max(1.0) * nx as f32;
    let shown = setup.particles as f32 / SMOKE_LIFE_CROSSINGS;
    let deep = shown * setup.streak_steps * setup.wind * GAS_SMOKE_WIDTH_CELLS / layer;
    (1.5 * SMOKE_DEPTH / deep.max(1e-6)).min(STREAK_OPACITY)
}

/// How opaque each streak of the exhaust is drawn, for `count` particles from `jets` with `behind`
/// nodes of box behind them: as [`smoke_opacity`], to [`EXHAUST_DEPTH`], over a plume as wide as the
/// nozzles stand.
pub fn exhaust_opacity(jets: &[Jet], behind: f32, count: u32) -> f32 {
    let Some(first) = jets.first() else {
        return 0.0;
    };
    let reach = |jet: &Jet| (jet.exit[1] - first.exit[1]).abs() + jet.radius;
    let wide = 2.0 * jets.iter().map(reach).fold(0.0, f64::max) as f32;
    let streak = STREAK_STEPS * first.speed as f32;
    let deep = count as f32 * streak * GAS_SMOKE_WIDTH_CELLS / (wide * behind).max(1.0);
    (1.5 * EXHAUST_DEPTH / deep.max(1e-6)).min(STREAK_OPACITY)
}

/// Where a layer key moves the layer from `height` (a fraction of the box's): up (`1`) or down
/// (`-1`) a row of nodes when it is first pressed, then, `held_s` past the wait, a sweep over the
/// frame's `frame_s`.
pub fn layer_moved(
    grid: &GridView,
    height: f64,
    direction: f64,
    first: bool,
    held_s: f32,
    frame_s: f32,
) -> f64 {
    let top = (grid.size[2] as f64 - 1.0).max(1.0);
    let (wait, sweep) = LAYER_SWEEP_S;
    let moved = if first {
        (grid.row_at(height) + direction) / top
    } else if held_s > wait {
        height + direction * f64::from(frame_s / sweep)
    } else {
        height
    };
    moved.clamp(0.0, 1.0)
}

/// The layer keys: raise or lower the slice, the smoke and the flow lines together, a row a press,
/// or sweeping while held ([`layer_moved`]). Works while the gas is paused.
pub fn gas_layer_keys_system(
    keys: Res<ButtonInput<KeyCode>>,
    keymap: Option<Res<KeyMap>>,
    time: Res<Time<Real>>,
    view: Option<Res<GasView>>,
    mut settings: ResMut<GasSettings>,
    mut held_s: Local<f32>,
) {
    let Some(view) = view else {
        return;
    };
    let keymap = keymap_or_default(&keymap);
    let pushed = |action| f64::from(u8::from(keymap.pressed(&keys, action)));
    let direction = pushed(Action::LayerUp) - pushed(Action::LayerDown);
    if direction == 0.0 {
        *held_s = 0.0;
        return;
    }
    let first = keymap.just_pressed(&keys, Action::LayerUp)
        || keymap.just_pressed(&keys, Action::LayerDown);
    let frame_s = time.delta_seconds();
    *held_s = if first { 0.0 } else { *held_s + frame_s };
    let height = layer_moved(
        &view.grid,
        settings.slice_height,
        direction,
        first,
        *held_s,
        frame_s,
    );
    // Written only when it moves, so nothing else sees the settings change.
    if height != settings.slice_height {
        settings.slice_height = height;
    }
}

/// One frame of the gas: take the forces of the steps the GPU has finished, queue the next steps
/// and the smoke and lines after them, and work out the panel's figures.
pub fn step_gas_system(
    mut commands: Commands,
    settings: Res<GasSettings>,
    view: Option<ResMut<GasView>>,
) {
    let Some(mut view) = view else {
        return;
    };
    if view.gpu.has_failed() {
        commands.insert_resource(GasProblem("the GPU failed: the gas has stopped".into()));
        commands.remove_resource::<GasView>();
        return;
    }
    let view = &mut *view;
    if let Some(forces) = view.gpu.collect() {
        for force in forces {
            if !force.iter().all(|v| v.is_finite()) {
                view.readout.blown_up = true;
            }
            if view.history.len() == GAS_FORCE_HISTORY_STEPS {
                view.history.pop_front();
            }
            view.history.push_back(force);
        }
        view.steps_since += u64::from(view.submitted);
        let figures = force_figures(&view.history, &view.run);
        let blown_up = view.readout.blown_up;
        let (mlups, pace) = (view.readout.mlups, view.readout.pace);
        view.readout = GasReadout {
            blown_up,
            mlups,
            pace,
            ..figures
        };
    }
    let elapsed = view.since.elapsed().as_secs_f64();
    if elapsed >= 1.0 {
        let steps = view.steps_since as f64;
        view.readout.mlups = steps * view.gpu.count() as f64 / elapsed / 1e6;
        view.readout.pace = steps * view.run.units.step_s / elapsed;
        view.since = Instant::now();
        view.steps_since = 0;
    }
    view.readout.steps = view.gpu.steps();
    view.readout.time_s = view.gpu.steps() as f64 * view.run.units.step_s;
    if view.gpu.is_pending() {
        return;
    }
    let steps = if view.paused || view.readout.blown_up {
        0
    } else {
        view.steps_per_frame
    };
    view.gpu.submit(steps);
    view.submitted = if view.gpu.is_pending() { steps } else { 0 };
    let rake = rake_at(&view.run, &view.grid, settings.slice_height);
    view.tracers
        .submit(view.submitted, rake, settings.average_flow_lines);
}

/// The views' switches, what the slice shows and its height, as the menu changes them.
pub fn gas_view_settings_system(
    settings: Res<GasSettings>,
    view: Option<Res<GasView>>,
    mut parts: Query<(
        &GasPart,
        &mut Visibility,
        &mut Transform,
        Option<&Handle<GasSliceMaterial>>,
    )>,
    slice_materials: Option<ResMut<Assets<GasSliceMaterial>>>,
) {
    let Some(view) = view else {
        return;
    };
    if !settings.is_changed() {
        return;
    }
    let mut slice_materials = slice_materials;
    let row = view.grid.row_at(settings.slice_height);
    for (part, mut visibility, mut transform, slice) in &mut parts {
        let visible = match part {
            GasPart::Slice => settings.show_slice,
            GasPart::Smoke => settings.show_smoke,
            GasPart::Exhaust => true,
            GasPart::Lines => settings.show_flow_lines,
        };
        *visibility = shown(visible);
        if *part != GasPart::Slice {
            continue;
        }
        transform.translation.y = view.grid.world([0.0, 0.0, row]).y;
        if let (Some(handle), Some(materials)) = (slice, slice_materials.as_mut()) {
            if let Some(material) = materials.get_mut(handle) {
                material.view.look.x = row as f32;
                material.view.look.y = settings.slice.code() as f32;
            }
        }
    }
}

/// The box's edges, faint, so its size reads against the background.
pub fn draw_gas_box_system(view: Option<Res<GasView>>, mut gizmos: Gizmos) {
    let Some(view) = view else {
        return;
    };
    let extent = view.grid.extent();
    gizmos.cuboid(
        Transform::from_translation(Vec3::new(0.0, 0.5 * extent.y, 0.0)).with_scale(extent),
        Color::srgba(0.8, 0.85, 0.95, 0.35),
    );
}

/// Roshko's Strouhal number for the running cylinder, if it is one and his fits cover its
/// Reynolds number.
pub fn expected_strouhal(view: &GasView) -> Option<f64> {
    (view.shape == GasShapeKind::Cylinder)
        .then(|| roshko_strouhal(view.run.reynolds))
        .flatten()
}

#[cfg(test)]
#[path = "../../tst/render/gas_tests.rs"]
mod tests;
