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
//! - **The shape**, a mesh of its signed distance ([`surface_nets`]), lit.
//! - **A coloured slice** across the box at a height, its fragment shader
//!   (`assets/shaders/gas_slice.wgsl`) reading the gas's fields where they are: its speed, its
//!   pressure coefficient, or its vorticity about the vertical. The solid shows grey.
//! - **Smoke**: particles released from a rake upstream at the slice's height, drawn as streaks
//!   ([`crate::compute::gas_tracers`]); they show the streaklines a smoke wind tunnel shows.
//! - **Flow lines**: streamlines of the gas as it is now, from the same rake.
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
    EventReader, Gizmos, IntoSystemConfigs, KeyCode, Mesh, Meshable, PerspectiveProjection,
    Plane3d, Plugin, Query, Res, ResMut, Resource, StateScoped, Transform, Update, Visibility,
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
use crate::compute::gas_tracers::{GpuGasTracers, Rake, TracerSetup};
use crate::compute::lattice_boltzmann::{max_nodes, GpuGas};
use crate::fluid::gas_shapes::Shape3d;
use crate::fluid::gas_twin::GasTwin;
use crate::fluid::lattice_boltzmann::Banks;
use crate::fluid::lattice_boltzmann_3d::{GasLayout, GasSetup3d, SOUND_SPEED_SQ};
use crate::input::camera::{CameraSettings, OwnSpeed};
use crate::projects::fluids::catalog::FluidExperimentId;
use crate::projects::fluids::gas::{
    roshko_strouhal, shedding_frequency, try_build_gas, GasRun, GasSettings, GasShapeKind,
};
use crate::render::constants::{
    GAS_BACKGROUND, GAS_FORCE_HISTORY_STEPS, GAS_LINE_WIDTH_CELLS, GAS_SEGMENTS_SHADER_PATH,
    GAS_SHAPE_MESH_SPACING, GAS_SLICE_SHADER_PATH, GAS_SMOKE_WIDTH_CELLS,
};
use crate::render::showing::{transition, Showing, Switching};
use crate::render::stream::yaw_pitch;
use crate::render::stream_gpu::StreamDevice;

impl Resource for GasSettings {}

/// The most samples [`surface_nets`] takes; a coarser spacing keeps a large shape under it.
const MAX_MESH_SAMPLES: f64 = 4.0e6; // ALGORITHM CONSTANT: bounding the mesh's cost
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
/// The smoke's emitters across the rake, and their rows.
const SMOKE_EMITTERS: [u32; 2] = [32, 3]; // ALGORITHM CONSTANT: the rake's layout
/// How far the rake reaches either side of the shape, in shape sizes, and how far it spreads up
/// and down from the slice.
const RAKE_REACH: (f32, f32) = (2.0, 0.15); // ALGORITHM CONSTANT: the rake's layout
/// A smoke particle's life, in times the wind takes to cross the box.
const SMOKE_LIFE_CROSSINGS: f32 = 1.5; // ALGORITHM CONSTANT: the smoke's reach
/// A streak's length, in steps of the gas's travel.
const STREAK_STEPS: f32 = 24.0; // ALGORITHM CONSTANT: the streaks' look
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

/// A mesh in the lattice's coordinates: positions, normals (outward) and triangles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShapeMesh {
    /// Vertices, in nodes.
    pub positions: Vec<[f64; 3]>,
    /// Their normals: the distance's gradient there.
    pub normals: Vec<[f64; 3]>,
    /// Triangles, three indices each.
    pub indices: Vec<u32>,
}

/// The surface `distance = 0` between `low` and `high`, sampled every `spacing`, after Gibson's
/// surface nets (Sarah F. Frisken Gibson, "Constrained Elastic SurfaceNets: Generating Smooth
/// Models from Binary Segmented Data", MERL TR99-24, April 1999, §3.1): one node in each cube of
/// eight samples the surface crosses, joined to the nodes of the cubes beside it. She starts each
/// node at its cube's centre and relaxes it, kept inside its cube, because her data are binary;
/// ours are distances, so each node is placed at once at the mean of its cube's edge crossings
/// (each linear between the edge's two samples), with no relaxation. The faces are a quad across
/// each sampled edge the surface crosses, joining the four cubes round it. Its normals are the
/// distance's gradient, so the winding does not matter (the mesh is drawn from both sides).
pub fn surface_nets(
    distance: impl Fn([f64; 3]) -> f64,
    low: [f64; 3],
    high: [f64; 3],
    spacing: f64,
) -> ShapeMesh {
    let span: [f64; 3] = std::array::from_fn(|a| (high[a] - low[a]).max(spacing));
    let volume = span[0] * span[1] * span[2];
    let h = spacing.max((volume / MAX_MESH_SAMPLES).cbrt());
    let n: [usize; 3] = std::array::from_fn(|a| (span[a] / h).ceil() as usize + 1);
    let point = |i: usize, j: usize, k: usize| {
        [
            low[0] + i as f64 * h,
            low[1] + j as f64 * h,
            low[2] + k as f64 * h,
        ]
    };
    let at = |i: usize, j: usize, k: usize| (k * n[1] + j) * n[0] + i;
    let mut value = vec![0.0; n[0] * n[1] * n[2]];
    for k in 0..n[2] {
        for j in 0..n[1] {
            for i in 0..n[0] {
                value[at(i, j, k)] = distance(point(i, j, k));
            }
        }
    }
    let inside = |v: f64| v <= 0.0;
    // A cell's vertex, if the surface crosses it: cell (i, j, k) has corners i..=i+1 and so on.
    let cells = [n[0] - 1, n[1] - 1, n[2] - 1];
    let cell_at = |i: usize, j: usize, k: usize| (k * cells[1] + j) * cells[0] + i;
    let mut vertex = vec![u32::MAX; cells[0] * cells[1] * cells[2]];
    let mut mesh = ShapeMesh::default();
    const EDGES: [[usize; 2]; 12] = [
        [0, 1],
        [2, 3],
        [4, 5],
        [6, 7],
        [0, 2],
        [1, 3],
        [4, 6],
        [5, 7],
        [0, 4],
        [1, 5],
        [2, 6],
        [3, 7],
    ];
    let gradient = |p: [f64; 3]| {
        let e = 0.1 * h;
        let g: [f64; 3] = std::array::from_fn(|a| {
            let (mut plus, mut minus) = (p, p);
            plus[a] += e;
            minus[a] -= e;
            distance(plus) - distance(minus)
        });
        let length = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt().max(1e-300);
        g.map(|v| v / length)
    };
    for k in 0..cells[2] {
        for j in 0..cells[1] {
            for i in 0..cells[0] {
                let corner = |c: usize| (i + (c & 1), j + ((c >> 1) & 1), k + ((c >> 2) & 1));
                let values: [f64; 8] = std::array::from_fn(|c| {
                    let (a, b, d) = corner(c);
                    value[at(a, b, d)]
                });
                let count = values.iter().filter(|v| inside(**v)).count();
                if count == 0 || count == 8 {
                    continue;
                }
                let mut sum = [0.0; 3];
                let mut crossings = 0.0;
                for [a, b] in EDGES {
                    if inside(values[a]) == inside(values[b]) {
                        continue;
                    }
                    let t = values[a] / (values[a] - values[b]);
                    let (pa, pb) = (corner(a), corner(b));
                    let (pa, pb) = (point(pa.0, pa.1, pa.2), point(pb.0, pb.1, pb.2));
                    for axis in 0..3 {
                        sum[axis] += pa[axis] + t * (pb[axis] - pa[axis]);
                    }
                    crossings += 1.0;
                }
                let p = sum.map(|s| s / crossings);
                vertex[cell_at(i, j, k)] = mesh.positions.len() as u32;
                mesh.positions.push(p);
                mesh.normals.push(gradient(p));
            }
        }
    }
    // A quad across each sampled edge the surface crosses, from the four cells that share it.
    for k in 0..n[2] {
        for j in 0..n[1] {
            for i in 0..n[0] {
                let here = inside(value[at(i, j, k)]);
                for axis in 0..3 {
                    let next = [
                        i + (axis == 0) as usize,
                        j + (axis == 1) as usize,
                        k + (axis == 2) as usize,
                    ];
                    if next[0] >= n[0] || next[1] >= n[1] || next[2] >= n[2] {
                        continue;
                    }
                    if here == inside(value[at(next[0], next[1], next[2])]) {
                        continue;
                    }
                    // The other two axes, each stepped back by 0 or 1.
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let base = [i, j, k];
                    if base[u] == 0 || base[v] == 0 || base[u] > cells[u] || base[v] > cells[v] {
                        continue;
                    }
                    let cell = |du: usize, dv: usize| {
                        let mut c = base;
                        c[u] -= du;
                        c[v] -= dv;
                        if c[0] >= cells[0] || c[1] >= cells[1] || c[2] >= cells[2] {
                            return u32::MAX;
                        }
                        vertex[cell_at(c[0], c[1], c[2])]
                    };
                    let quad = [cell(1, 1), cell(0, 1), cell(0, 0), cell(1, 0)];
                    if quad.contains(&u32::MAX) {
                        continue;
                    }
                    mesh.indices
                        .extend([quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]]);
                }
            }
        }
    }
    mesh
}

/// The shape's mesh, sampled every [`GAS_SHAPE_MESH_SPACING`] nodes within the box.
pub fn shape_mesh(shape: &Shape3d, size: [usize; 3]) -> ShapeMesh {
    let (low, high) = shape.bounds();
    let pad = 2.0 * GAS_SHAPE_MESH_SPACING;
    let low: [f64; 3] = std::array::from_fn(|a| (low[a] - pad).max(-0.5));
    let high: [f64; 3] = std::array::from_fn(|a| (high[a] + pad).min(size[a] as f64 - 0.5));
    surface_nets(|p| shape.distance(p), low, high, GAS_SHAPE_MESH_SPACING)
}

/// A Bevy mesh of `mesh` placed in the world by `grid`.
pub fn bevy_mesh(mesh: &ShapeMesh, grid: &GridView) -> Mesh {
    let positions: Vec<[f32; 3]> = mesh
        .positions
        .iter()
        .map(|p| grid.world(*p).to_array())
        .collect();
    // Lattice to world turns `(x, y, z)` to `(X, −Z, Y)`, a rotation: normals turn the same.
    let normals: Vec<[f32; 3]> = mesh
        .normals
        .iter()
        .map(|n| [n[0] as f32, n[2] as f32, -n[1] as f32])
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(mesh.indices.clone()))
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

/// The rake at the slice's height: across `±` `RAKE_REACH` shape sizes of the shape, held inside
/// the box, and a little up and down from the slice.
pub fn rake_at(run: &GasRun, grid: &GridView, slice_height: f64) -> Rake {
    let [_, ny, nz] = grid.size.map(|n| n as f32);
    let size = run.size_nodes as f32;
    let y = run.centre[1] as f32;
    let z = grid.row_at(slice_height) as f32;
    let (reach, spread) = (RAKE_REACH.0 * size, RAKE_REACH.1 * size);
    [
        (y - reach).max(0.5),
        (y + reach).min(ny - 1.5),
        (z - spread).max(0.0),
        (z + spread).min(nz - 1.0),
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
        emitters: SMOKE_EMITTERS,
        lines: settings.flow_lines,
        points: (LINE_POINTS_PER_NODE * nx as f32) as u32,
        life_steps: SMOKE_LIFE_CROSSINGS * nx as f32 / speed,
        streak_steps: STREAK_STEPS,
        wind: speed,
    };
    let rake = rake_at(&run, &grid, settings.slice_height);
    let tracers = GpuGasTracers::new(gpu, &gas, &params, tracer_setup, rake);
    let cell = run.units.cell_m as f32;
    let grid_uniform = Vec4::new(nx as f32, ny as f32, nz as f32, cell);

    // The shape.
    if let Some(shape) = &run.setup.shape {
        commands.spawn((
            PbrBundle {
                mesh: meshes.add(bevy_mesh(&shape_mesh(shape, grid.size), &grid)),
                material: materials.add(StandardMaterial {
                    base_color: Color::srgb(0.72, 0.72, 0.75),
                    perceptual_roughness: 0.55,
                    metallic: 0.1,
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
    if let Some(mut segment_materials) = segment_materials {
        let setup = tracers.setup();
        for (part, buffer, count, width, colour, kind) in [
            (
                GasPart::Smoke,
                tracers.smoke_buffer(),
                setup.particles,
                GAS_SMOKE_WIDTH_CELLS,
                Vec4::new(1.0, 1.0, 1.0, 0.55),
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
        ] {
            if count == 0 {
                continue;
            }
            let visible = match part {
                GasPart::Smoke => settings.show_smoke,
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
    view.tracers.submit(view.submitted, rake);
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
