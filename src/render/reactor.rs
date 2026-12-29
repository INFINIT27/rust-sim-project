//! `experiment_14`, the fusion reactor, run and drawn: the vessel cut open, the plasma in it, and the
//! power it makes.
//!
//! [`ReactorViewPlugin`] builds the run on a transition into [`Showing::Fluid`] for
//! [`FluidExperimentId::Reactor`] ([`spawn_reactor_system`]) from [`ReactorSettings`] as they are then, moves
//! it each frame ([`run_reactor_system`]) and removes it when the app leaves. It needs a GPU: without
//! one the panel says so and nothing runs.
//!
//! # A frame
//!
//! 1. The discharge moves on, with the heating, fuelling, pumping, field and current the settings now ask for
//!    ([`Burn::advance`]): pellets go in, burn to helium, and what leaks out is pumped away.
//! 2. If the plasma has warmed or cooled, the ions in flight are sped or slowed to match. As many
//!    deuterium, tritium and spent helium ions are kept in flight as the plasma now holds, each drawn
//!    one standing for the same number ([`ions_drawn`]), and as many reactions as the fusion power says.
//! 3. If its pressure, the field or the current has changed enough, the field that holds it is worked out
//!    again, on another thread ([`hold`]); the ions go on in the old one until it is ready.
//! 4. A pellet shot is seen to fly ([`Flight`]), and the ions it brings come in where it boils. What leaves runs
//!    down to the divertor and off to the pumps as streaks, as many as it is ([`streaks`]).
//! 5. The ions take their steps on the GPU ([`GpuPlasma::submit`]).
//!
//! # What is drawn
//!
//! The machine (its Blender model, scaled for SPARC, whose own vessel is not modelled); the ions' trails
//! and the field lines, ribbons added to the picture; the glow, three of the plasma's surfaces as
//! shining shells, fainter as the plasma thins, and its two legs down to the divertor; the streaks of the fuelling and the
//! exhaust; and a cut through the plasma at each face of the opening, coloured by its
//! temperature, density or fusion.

use std::f64::consts::TAU;
use std::sync::Arc;
use std::time::Instant;

use bevy::asset::{Asset, Assets, Handle};
use bevy::core_pipeline::bloom::BloomSettings;
use bevy::core_pipeline::core_3d::Camera3dBundle;
use bevy::math::{EulerRot, Quat, Vec3, Vec4};
use bevy::pbr::{
    DirectionalLight, DirectionalLightBundle, Material, MaterialMeshBundle, MaterialPipeline,
    MaterialPipelineKey, MaterialPlugin, NotShadowCaster, PbrBundle, PointLight, PointLightBundle,
    StandardMaterial,
};
use bevy::prelude::{
    default, AlphaMode, App, ButtonInput, Camera, ClearColor, Color, Commands, Component,
    DetectChangesMut, EventReader, IntoSystemConfigs, KeyCode, Mesh, PerspectiveProjection, Plugin,
    Query, Real, Res, ResMut, Resource, StateScoped, Time, Transform, Update, Visibility,
};
use bevy::reflect::TypePath;
use bevy::render::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{
    AsBindGroup, Buffer, RenderPipelineDescriptor, ShaderRef, SpecializedMeshPipelineError,
};
use bevy::render::view::NoFrustumCulling;
use bevy::state::state::StateTransitionEvent;
use bevy::tasks::{block_on, AsyncComputeTaskPool, Task};

use crate::bindings::{keymap_or_default, Action, KeyMap};
use crate::compute::device::GpuDevice;
use crate::compute::gas_tracers::SEGMENT_BYTES;
use crate::compute::plasma_ions::{GpuPlasma, IonGroup};
use crate::fluid::gas_mesh::{read_model, Model};
use crate::input::camera::{CameraSettings, FreeFlyController, OwnSpeed};
use crate::input::panel::PanelFocus;
use crate::physics_utils::plasma::constants::PELLET_ARRIVES;
use crate::physics_utils::plasma::constants::{ALPHA, DEUTERON, ITER, TRITON};
use crate::physics_utils::plasma::disruption::{Disruption, Limit};
use crate::physics_utils::plasma::instabilities::natural_share;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::orbit;
use crate::physics_utils::plasma::particles::{Contents, Lifecycle};
use crate::physics_utils::plasma::power::{Discharge, Heat};
use crate::projects::fluids::catalog::FluidExperimentId;
use crate::projects::fluids::constants::{
    REACTOR_BURST_FLASH, REACTOR_CORE_FOLLOWS, REACTOR_DISRUPTION_SLOWED, REACTOR_FULL_POWER_W,
    REACTOR_HALF_CUT_DEG, REACTOR_LOOKED_AT_S, REACTOR_LOOKS_MOST, REACTOR_PELLET_DRAWN_M_S,
    REACTOR_PRODUCT_LIFE_S, REACTOR_STREAK_LONG_M, REACTOR_STREAK_M_S, REACTOR_STREAK_PIECES,
};
use crate::projects::fluids::gas::models_dir;
use crate::projects::fluids::hybrid::{recut, refit};
use crate::projects::fluids::protection::{nearness, Order, Protection};
use crate::projects::fluids::pulse::{Ending, Pulse};
use crate::projects::fluids::reactor::{
    at_speed, fuel_births, hold, ions_drawn, limit_passed, product_speeds_m_s, section_values,
    Burn, HeldPlasma, History, Moment, ReactorSettings,
};
use crate::projects::fluids::reactor_flow::{
    pellet_track, streaks, tube_rad, vessel_scale, Divertor, Flight, Path, Vessel, SEGMENT_FLOATS,
};
use crate::projects::fluids::reactor_parts::{
    harms, loads, machine_failed, Harm, Loads, VesselCut,
};
use crate::projects::fluids::reactor_water::{channels, salt_kg_s, water_pipes, Circuit};
use crate::render::constants::*;
use crate::render::gas::{model_parts, segments_mesh};
use crate::render::hybrid::{hybrid_steel_system, rings_meshes, steel_meshes, HybridSteel};
use crate::render::reactor_magnets::{reactor_magnets_system, DrawnMagnets};
use crate::render::reactor_strain::{reactor_strain_system, ReactorStrain};
use crate::render::reactor_water::{channel_mesh, pipe_mesh, DrawnWater};
use crate::render::showing::{transition, Showing, Switching};
use crate::render::stellarator::{
    begin_stellarator, end_stellarator, finish_stellarator_system, run_stellarator_system,
    stellarator_keys_system,
};
use crate::render::stream::yaw_pitch;
use crate::render::stream_gpu::StreamDevice;

impl Resource for ReactorSettings {}

/// The most steps a frame the keys can ask for.
pub(super) const MAX_STEPS_PER_FRAME: u32 = 512; // ALGORITHM CONSTANT: the settings' own limit
/// The groups of ions, in the order the GPU has them.
pub(super) const DEUTERIUM: usize = 0; // ALGORITHM CONSTANT: an index
pub(super) const TRITIUM: usize = 1; // ALGORITHM CONSTANT: an index
pub(super) const ALPHAS: usize = 2; // ALGORITHM CONSTANT: an index
pub(super) const NEUTRONS: usize = 3; // ALGORITHM CONSTANT: an index
pub(super) const ASH: usize = 4; // ALGORITHM CONSTANT: an index
/// Where the field lines' look is, after the groups'.
pub(super) const LINES: usize = 5; // ALGORITHM CONSTANT: an index
/// The section's colours from none to the most, linear: black through red and orange to white.
const HEAT: [[f32; 3]; 5] = [
    // ALGORITHM CONSTANT: the shader's twin
    [0.004, 0.003, 0.02],
    [0.13, 0.01, 0.15],
    [0.62, 0.05, 0.04],
    [1.0, 0.36, 0.02],
    [1.0, 0.92, 0.62],
]; // ALGORITHM CONSTANT: a colour scale

pub use uniforms::SegmentLook;

/// Wrapper module for the uniform: `ShaderType`'s derive writes a function `clippy` and `rustc` find
/// unused, as for the gas's.
mod uniforms {
    #![allow(dead_code)]

    use bevy::math::Vec4;
    use bevy::render::render_resource::ShaderType;

    /// How the segments are drawn.
    #[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
    pub struct SegmentLook {
        /// `(width in metres, least width in pixels, 1 to show what is cold as such, how much brighter)`.
        pub size: Vec4,
        /// Linear colour, and brightness.
        pub colour: Vec4,
        /// The linear colour of what is warm, and `1` to draw it so.
        pub warm: Vec4,
    }
}

/// The trails' or the field lines' material.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct ReactorSegmentsMaterial {
    /// The width and the colour.
    #[uniform(0)]
    pub look: SegmentLook,
    /// `[start, finish]` a segment, in metres.
    #[storage(1, read_only, buffer, visibility(vertex))]
    pub segments: Buffer,
}

impl Material for ReactorSegmentsMaterial {
    fn vertex_shader() -> ShaderRef {
        REACTOR_SEGMENTS_SHADER_PATH.into()
    }

    fn fragment_shader() -> ShaderRef {
        REACTOR_SEGMENTS_SHADER_PATH.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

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

/// A shining surface of the plasma.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct ReactorGlowMaterial {
    /// Linear colour, and brightness face on.
    #[uniform(0)]
    pub colour: Vec4,
}

impl Material for ReactorGlowMaterial {
    fn fragment_shader() -> ShaderRef {
        REACTOR_GLOW_SHADER_PATH.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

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

/// What an entity is, for the views' switches.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReactorPart {
    /// The vessel and the coils.
    Machine,
    /// The piece of them that is cut out.
    Lid,
    /// Deuterium and tritium.
    Fuel,
    /// Helium: nuclei just made, and those spent.
    Alphas,
    /// Neutrons.
    Neutrons,
    /// Pellets, gas, and what leaves for the pumps.
    Exhaust,
    /// Field lines.
    FieldLines,
    /// The field of the coils.
    Magnets,
    /// The piece of it that is where the machine is cut open.
    MagnetsLid,
    /// The glow, and its light.
    Glow,
    /// The coloured cut.
    Section,
    /// What cools the machine, and its pipes.
    Water,
}

/// What the camera can be taken to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The machine, as at the start.
    Machine,
    /// It from outside, where its coils and what braces them are.
    Outside,
}

impl ReactorPart {
    /// Whether `settings` ask for it.
    pub fn is_shown(self, settings: &ReactorSettings) -> bool {
        match self {
            Self::Machine => settings.show_machine,
            Self::Lid => settings.show_machine && !settings.cut_open,
            Self::Fuel => settings.show_fuel,
            Self::Alphas => settings.show_alphas,
            Self::Neutrons => settings.show_neutrons,
            Self::Exhaust => settings.show_exhaust,
            Self::FieldLines => settings.show_field_lines,
            Self::Magnets => settings.show_magnetic_field,
            Self::MagnetsLid => settings.show_magnetic_field && !settings.cut_open,
            Self::Glow => settings.show_glow,
            Self::Section => settings.show_section && settings.cut_open,
            Self::Water => settings.show_water,
        }
    }
}

/// The meshes and buffers that change as the plasma does.
struct Drawn {
    /// Each glowing surface: which, its mesh and its material.
    glow: Vec<(usize, Handle<Mesh>, Handle<ReactorGlowMaterial>)>,
    /// The glow of the inner leg and the outer.
    legs: Vec<(Handle<Mesh>, Handle<ReactorGlowMaterial>)>,
    /// The cut's two faces, and where round the ring each is.
    section: Vec<(f64, Handle<Mesh>)>,
    lines: Buffer,
    /// What leaves (deuterium, tritium, helium), gas, pellets.
    streaks: [Buffer; 5],
}

/// What the field was last worked out for: field, current, pressure.
type Asked = [f64; 3];

/// The running reactor.
#[derive(Resource)]
pub struct ReactorView {
    /// The settings it runs by at this moment: [`asked`](Self::asked), as its pulse has them.
    pub settings: ReactorSettings,
    /// The settings asked for.
    pub asked: ReactorSettings,
    /// Its pulse, unless it runs for as long as wanted.
    pub pulse: Option<Pulse>,
    /// What guards it.
    pub protection: Protection,
    /// The plasma: what is in it, its temperature and its power.
    pub burn: Burn,
    /// What it did since it started.
    pub history: History,
    /// How many ions each fuel or spent helium ion drawn stands for.
    pub ions_each: f64,
    /// The field that holds it.
    pub held: Arc<HeldPlasma>,
    /// Which part of the machine is where, if its model could be read.
    pub cut: Option<Arc<VesselCut>>,
    /// What the plasma does to the machine now.
    pub loads: Loads,
    /// The harm done to it since it was last mended.
    pub harm: Vec<Harm>,
    /// Its ions.
    pub ions: GpuPlasma,
    /// Pellets as they are seen to fly.
    pub flights: Vec<Flight>,
    /// How deep the last pellet got into the plasma, in metres.
    pub pellet_depth_m: Option<f64>,
    /// Why the field could not follow the settings, if it could not.
    pub refused: Option<String>,
    /// Whether it is too hot for what is known of fusion: its temperature is held there.
    pub beyond: bool,
    /// Whether it is stopped.
    pub paused: bool,
    /// Whether a new discharge has been asked for, in the place of this one.
    pub start_again: bool,
    /// The water that cools it.
    pub water: DrawnWater,
    /// The salt of its blanket, if it is one of ours.
    pub salt: DrawnWater,
    /// How hard what holds it together is strained.
    pub strain: ReactorStrain,
    /// The field its coils make, drawn.
    pub magnets: DrawnMagnets,
    /// What the camera has been asked to be taken to.
    pub look: Option<Look>,
    /// Whether its pulse has been asked to end.
    pub end_pulse: bool,
    /// Steps a frame: the settings', changed by the keys.
    pub steps_per_frame: u32,
    /// Seconds of the ions' time a real second, over the last second.
    pub ion_pace: f64,
    gpu: GpuDevice,
    drawn: Drawn,
    solved: Asked,
    working: Option<Task<Result<HeldPlasma, String>>>,
    /// The temperature the ions were last set to.
    ions_kev: f64,
    /// The fuel there was when the cut was last coloured.
    painted_fuel: f64,
    /// How flat its core was then ([`Core::flattened`](crate::physics_utils::plasma::instabilities::Core::flattened)).
    painted_core: f64,
    /// [`ions_each`](Self::ions_each) at the start, which it does not go under.
    least_each: f64,
    /// How bright the glow is now, over its look.
    shining: f32,
    /// And its legs.
    legs_shining: f32,
    /// The clock pellets and streaks are drawn by: real seconds, but for pauses.
    flow_s: f64,
    /// How many of the burn's pellets have been given a flight.
    pellets_seen: u64,
    since: Instant,
    ions_then_s: f64,
}

impl ReactorView {
    /// How many reactions each one drawn stands for: those of [`REACTOR_PRODUCT_LIFE_S`], shared out.
    pub fn reactions_each(&self) -> f64 {
        let full = REACTOR_FULL_POWER_W / self.burn.flow.fusion_w.max(1.0);
        let all = self.burn.reactions_per_s() * REACTOR_PRODUCT_LIFE_S;
        all * full.max(1.0) / f64::from(self.settings.reactions)
    }

    /// Whether a new field is being worked out.
    pub fn is_working(&self) -> bool {
        self.working.is_some()
    }
}

/// Why the reactor is not running, for the panel.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct ReactorProblem(pub String);

/// The background before the reactor changed it, to put back when it ends.
#[derive(Resource, Clone, Copy, Debug)]
pub struct ReactorPreviousClear(pub Color);

/// `experiment_14`'s view: see the module docs. Expects [`ReactorSettings`] inserted first (from the
/// config), and uses the defaults otherwise; and
/// [`ShowingPlugin`](crate::render::showing::ShowingPlugin), whose state says when to build it.
pub struct ReactorViewPlugin;

impl Plugin for ReactorViewPlugin {
    fn build(&self, app: &mut App) {
        if app.is_plugin_added::<bevy::render::RenderPlugin>() {
            app.add_plugins((
                MaterialPlugin::<ReactorSegmentsMaterial>::default(),
                MaterialPlugin::<ReactorGlowMaterial>::default(),
            ));
        }
        app.init_resource::<ReactorSettings>()
            .add_systems(Update, leave_reactor_system.in_set(Switching::Leave))
            .add_systems(Update, spawn_reactor_system.in_set(Switching::Enter))
            .add_systems(
                Update,
                (
                    reactor_keys_system,
                    run_reactor_system,
                    reactor_strain_system,
                    hybrid_steel_system,
                    reactor_magnets_system,
                    reactor_glow_system,
                    reactor_view_settings_system,
                    reactor_look_system,
                )
                    .chain()
                    .after(Switching::Enter),
            )
            .add_systems(
                Update,
                (
                    finish_stellarator_system,
                    stellarator_keys_system,
                    run_stellarator_system,
                )
                    .chain()
                    .after(Switching::Enter),
            );
    }
}

/// Remove what the reactor inserted when the app leaves it, and put the background back.
pub fn leave_reactor_system(
    mut commands: Commands,
    mut events: EventReader<StateTransitionEvent<Showing>>,
    previous: Option<Res<ReactorPreviousClear>>,
    mut clear: Option<ResMut<ClearColor>>,
) {
    if let Some(StateTransitionEvent {
        exited: Some(Showing::Fluid(FluidExperimentId::Reactor)),
        ..
    }) = transition(&mut events)
    {
        commands.remove_resource::<ReactorView>();
        commands.remove_resource::<HybridSteel>();
        commands.remove_resource::<ReactorProblem>();
        end_stellarator(&mut commands);
        if let (Some(previous), Some(clear)) = (previous, clear.as_mut()) {
            clear.0 = previous.0;
        }
        commands.remove_resource::<ReactorPreviousClear>();
    }
}

/// How many of `reactions` are let happen at `fusion_w`.
pub fn reactions_shown(reactions: u32, fusion_w: f64) -> u32 {
    let share = (fusion_w / REACTOR_FULL_POWER_W).clamp(0.0, 1.0);
    (f64::from(reactions) * share).round() as u32
}

/// The most deuterium, tritium and spent helium ions there is room to draw, for `fuel_ions` of fuel as
/// the plasma is meant to be.
pub fn ion_room(fuel_ions: u32) -> [u32; 3] {
    REACTOR_ION_ROOM.map(|share| ((f64::from(fuel_ions) * share) as u32).max(1))
}

/// The ions of a plasma at `kev`, held by `held`: deuterium, tritium, the helium nuclei and neutrons
/// of the same reactions, and helium that has given up its energy, as hot and spread as the fuel.
pub fn ion_groups(
    settings: &ReactorSettings,
    discharge: &Discharge,
    held: &HeldPlasma,
    kev: f64,
    step_s: f64,
) -> Vec<IonGroup> {
    let [alpha_speed, neutron_speed] = product_speeds_m_s();
    groups_of(
        settings,
        step_s,
        Births {
            warm: [DEUTERON, TRITON, ALPHA]
                .map(|species| fuel_births(held, discharge, species, kev)),
            made: [alpha_speed, neutron_speed].map(|speed| at_speed(&held.reactions, speed)),
            around: [Vec::new(), Vec::new()],
        },
    )
}

/// Where a plasma's ions are born.
pub struct Births {
    /// Deuterium, tritium and spent helium: `(R, Z)` and how fast.
    pub warm: [Vec<[f32; 3]>; 3],
    /// The helium nuclei and neutrons just made.
    pub made: [Vec<[f32; 3]>; 2],
    /// How far round the ring each place of the former is, and of the latter; nothing, where all ways round are alike.
    pub around: [Vec<f32>; 2],
}

/// The groups of [`ion_groups`], born there.
pub fn groups_of(settings: &ReactorSettings, step_s: f64, births: Births) -> Vec<IonGroup> {
    let [fuel_trail, alpha_trail, neutron_trail] = REACTOR_TRAILS;
    let room = ion_room(settings.fuel_ions);
    let [deuterium, tritium, ash] = births.warm;
    let [alphas_from, neutrons_from] = births.made;
    let [fuel_around, made_around] = births.around;
    let warm = |species: orbit::Species, count: u32, seed: u32, from: Vec<[f32; 3]>| IonGroup {
        count,
        charge_per_mass: species.charge_c / species.mass_kg,
        births: from,
        around: fuel_around.clone(),
        thermal: true,
        life_steps: 0,
        confined: true,
        opposite: false,
        seed,
        sample_steps: fuel_trail.0,
        trail_points: fuel_trail.1,
        unit_speed_m_s: 0.0,
    };
    let alphas = IonGroup {
        count: settings.reactions,
        charge_per_mass: ALPHA.charge_c / ALPHA.mass_kg,
        births: alphas_from,
        around: made_around,
        thermal: false,
        life_steps: (REACTOR_PRODUCT_LIFE_S / step_s) as u32,
        confined: true,
        opposite: false,
        seed: 3,
        sample_steps: alpha_trail.0,
        trail_points: alpha_trail.1,
        unit_speed_m_s: 0.0,
    };
    let neutrons = IonGroup {
        charge_per_mass: 0.0,
        births: neutrons_from,
        confined: false,
        opposite: true,
        sample_steps: neutron_trail.0,
        trail_points: neutron_trail.1,
        ..alphas.clone()
    };
    vec![
        warm(DEUTERON, room[0], 1, deuterium),
        warm(TRITON, room[1], 2, tritium),
        alphas,
        neutrons,
        // The products' seed is 3, and which are let be born goes by the next number.
        warm(ALPHA, room[2], 5, ash),
    ]
}

/// The step the ions of `held` take: a helium nucleus's, which turns fastest where the field is
/// strongest (deuterium's turn is within a hundredth of it).
pub fn ion_step_s(held: &HeldPlasma) -> f64 {
    orbit::step_s(ALPHA, held.table.strongest_t())
}

/// The model's corners in the world: its `z` up made `y`, and each as far out as `vessel` has it.
pub fn machine_corners(model: &Model, vessel: &Vessel) -> Vec<Vec3> {
    model
        .corners
        .iter()
        .map(|&[x, y, z]| {
            let out = x.hypot(y);
            let (r, up) = vessel.place((out, z));
            // What stands on the axis stays there.
            let further = if out > 1.0e-6 { r / out } else { 0.0 };
            Vec3::new((x * further) as f32, up as f32, (-y * further) as f32)
        })
        .collect()
}

/// A place at `(R, Z)`, `around` from `+X` towards `+Z`.
pub(super) fn placed(r: f64, z: f64, around: f64) -> [f32; 3] {
    [r * around.cos(), z, r * around.sin()].map(|v| v as f32)
}

/// A closed curve of `(R, Z)` points swept all the way round, with its normals.
pub fn ring_mesh(surface: &[(f64, f64)]) -> Mesh {
    swept_mesh(surface, true)
}

/// A curve of `(R, Z)` points, two or more, swept all the way round, its end joined to its start if `closed`.
pub fn swept_mesh(surface: &[(f64, f64)], closed: bool) -> Mesh {
    let (n, rings) = (surface.len(), REACTOR_RING_PIECES);
    let mut positions = Vec::with_capacity(n * rings);
    let mut normals = Vec::with_capacity(n * rings);
    let mut indices = Vec::with_capacity(6 * n * rings);
    for k in 0..rings {
        let around = TAU * k as f64 / rings as f64;
        for (i, &(r, z)) in surface.iter().enumerate() {
            let (before, after) = if closed {
                (surface[(i + n - 1) % n], surface[(i + 1) % n])
            } else {
                (surface[i.saturating_sub(1)], surface[(i + 1).min(n - 1)])
            };
            let (dr, dz) = (after.0 - before.0, after.1 - before.1);
            let length = dr.hypot(dz).max(f64::MIN_POSITIVE);
            positions.push(placed(r, z, around));
            normals.push(placed(dz / length, -dr / length, around));
            if !closed && i == n - 1 {
                continue;
            }
            let at = |k: usize, i: usize| ((k % rings) * n + i % n) as u32;
            let (a, b, c, d) = (at(k, i), at(k, i + 1), at(k + 1, i + 1), at(k + 1, i));
            indices.extend([a, b, c, a, c, d]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}

/// `value`, from `0` to `1`, as a colour.
pub fn heat_colour(value: f64) -> [f32; 4] {
    let place = value.clamp(0.0, 1.0) as f32 * (HEAT.len() - 1) as f32;
    let k = (place as usize).min(HEAT.len() - 2);
    let t = place - k as f32;
    let mixed: [f32; 3] = std::array::from_fn(|i| HEAT[k][i] * (1.0 - t) + HEAT[k + 1][i] * t);
    [mixed[0], mixed[1], mixed[2], 1.0]
}

/// The cut through the plasma at the angle `around`: its middle and its surfaces, coloured by
/// `values` ([`section_values`]).
pub fn section_mesh(held: &HeldPlasma, values: &[f64], around: f64) -> Mesh {
    let n = held.surfaces[0].len();
    let mut positions = vec![placed(
        held.equilibrium.axis_radius_m(),
        held.equilibrium.axis_height_m(),
        around,
    )];
    let mut colours = vec![heat_colour(values[0])];
    for (surface, &value) in held.surfaces.iter().zip(&values[1..]) {
        positions.extend(surface.iter().map(|&(r, z)| placed(r, z, around)));
        colours.extend(std::iter::repeat_n(heat_colour(value), n));
    }
    let mut indices = Vec::new();
    for i in 0..n {
        let next = (i + 1) % n;
        indices.extend([0, 1 + i, 1 + next].map(|v| v as u32));
        for ring in 1..held.surfaces.len() {
            let (inner, outer) = (1 + (ring - 1) * n, 1 + ring * n);
            let (a, b) = (inner + i, inner + next);
            let (c, d) = (outer + next, outer + i);
            indices.extend([a, d, c, a, c, b].map(|v| v as u32));
        }
    }
    let normals = vec![placed(1.0, 0.0, around - 0.25 * TAU); positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(Indices::U32(indices))
}

/// The field lines as segments, for the shader.
pub fn line_segments(held: &HeldPlasma) -> Vec<f32> {
    held.lines
        .iter()
        .flat_map(|(level, line)| line.windows(2).map(move |pair| (level, pair)))
        .flat_map(|(level, pair)| {
            let ([a, b, c], [x, y, z]) = (pair[0], pair[1]);
            [a, b, c, 1.0, x, y, z, *level].map(|v| v as f32)
        })
        .collect()
}

/// What is seen to be in the plasma: all but what pellets still flying hold.
pub fn landed(contents: &Contents, flights: &[Flight], tritium_share: f64) -> Contents {
    let flying: f64 = flights.iter().map(|f| f.ions * f.share_left()).sum();
    let held = Contents::mixed(flying, tritium_share);
    Contents {
        deuterium: (contents.deuterium - held.deuterium).max(0.0),
        tritium: (contents.tritium - held.tritium).max(0.0),
        helium: contents.helium,
    }
}

/// How many streaks to draw of what leaves the plasma (deuterium, tritium, helium) and of gas.
pub fn streak_counts(settings: &ReactorSettings, life: &Lifecycle, leaving: &Contents) -> [u32; 4] {
    let each = life.fuel_for(life.supply.wanted_m3).fuel() * REACTOR_STREAK_SHARE;
    let [d, t, he, gas, _] = REACTOR_STREAK_ROOM;
    let ([d, t, he], _) = ions_drawn(leaving, each, [d, t, he]);
    let usual = settings.machine.operation().gas_pa_m3_s;
    let blown = (REACTOR_GAS_STREAKS * settings.gas_pa_m3_s / usual).round() as u32;
    [d, t, he, blown.min(gas)]
}

/// Where the streaks of what goes in and out are drawn from: what leaves (deuterium, tritium, helium), gas, pellets.
pub fn streak_buffers(gpu: &GpuDevice) -> [Buffer; 5] {
    REACTOR_STREAK_ROOM.map(|room| {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("reactor streaks"),
            size: u64::from(room * REACTOR_STREAK_PIECES as u32) * SEGMENT_BYTES,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    })
}

/// Write the streaks and the pellets to `buffers` as they are at `flow_s`: so many of each on their `[exhaust, gas]` ways, in a machine `scale` times ITER, cut open or not.
pub fn write_streaks(
    gpu: &GpuDevice,
    buffers: &[Buffer; 5],
    ways: [&[Path]; 2],
    flights: &[Flight],
    counts: [u32; 4],
    (flow_s, scale, cut_open): (f64, f64, bool),
) {
    let (long_m, pellet_m) = REACTOR_STREAK_LONG_M;
    let write = |buffer: &Buffer, floats: &[f32]| {
        let bytes: Vec<u8> = floats.iter().flat_map(|v| v.to_le_bytes()).collect();
        gpu.queue.write_buffer(buffer, 0, &bytes);
    };
    for (kind, count) in counts.into_iter().enumerate() {
        let paths = ways[usize::from(kind == 3)];
        let room = REACTOR_STREAK_ROOM[kind] as usize;
        let segments = streaks(
            paths,
            count as usize,
            room,
            kind,
            flow_s,
            (REACTOR_STREAK_M_S * scale, long_m * scale),
            cut_open,
        );
        write(&buffers[kind], &segments);
    }
    let room = REACTOR_STREAK_ROOM[4] as usize;
    let mut pellets: Vec<f32> = flights
        .iter()
        .rev()
        .take(room)
        .flat_map(|f| f.segments(pellet_m * scale))
        .collect();
    pellets.resize(room * REACTOR_STREAK_PIECES * SEGMENT_FLOATS, 0.0);
    write(&buffers[4], &pellets);
}

/// Write `held`'s field lines where they are drawn from.
fn write_lines(gpu: &GpuDevice, buffer: &Buffer, held: &HeldPlasma) {
    let bytes: Vec<u8> = line_segments(held)
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    gpu.queue.write_buffer(buffer, 0, &bytes);
}

/// Where the camera stands to see that of `machine`, and what it looks at.
fn seen_from(look: Look, machine: &Tokamak) -> (Vec3, Vec3) {
    let scale = vessel_scale(machine) as f32;
    match look {
        Look::Machine | Look::Outside => {
            let (eye, target) = if look == Look::Machine {
                REACTOR_CAMERA
            } else {
                REACTOR_OUTSIDE_CAMERA
            };
            (
                Vec3::from_array(eye) * scale,
                Vec3::from_array(target) * scale,
            )
        }
    }
}

/// Take the camera to what the panel asked for.
pub fn reactor_look_system(
    view: Option<ResMut<ReactorView>>,
    mut cameras: Query<(&mut Transform, &mut FreeFlyController)>,
) {
    let Some(mut view) = view else {
        return;
    };
    if view.look.is_none() {
        return;
    }
    let machine = view.burn.discharge.machine;
    let Some(look) = view.look.take() else {
        return;
    };
    let (eye, target) = seen_from(look, &machine);
    let (yaw, pitch) = yaw_pitch(target - eye);
    for (mut place, mut controller) in &mut cameras {
        controller.yaw = yaw;
        controller.pitch = pitch;
        *place = Transform::from_translation(eye).with_rotation(Quat::from_euler(
            EulerRot::YXZ,
            yaw,
            pitch,
            0.0,
        ));
    }
}

/// Shown or hidden.
pub(super) fn shown(visible: bool) -> Visibility {
    if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// What the field depends on, for `discharge` as hot as `heat`.
fn asks(discharge: &Discharge, heat: Heat) -> Asked {
    let machine = discharge.machine;
    [
        machine.field_t,
        machine.current_a,
        discharge.mean_pressure_pa(heat),
    ]
}

/// The daylight in a machine `scale` times as large as ITER, and a camera at the first of `seen` that looks at the second.
fn light_and_watch(
    commands: &mut Commands,
    settings: &ReactorSettings,
    camera: Option<Res<CameraSettings>>,
    (eye, target): (Vec3, Vec3),
    scale: f32,
    scope: &StateScoped<Showing>,
) {
    for (from, lux) in [
        (Vec3::new(1.0, 0.9, 0.7), 5000.0),
        (Vec3::new(0.3, 0.4, -1.0), 1500.0),
    ] {
        commands.spawn((
            DirectionalLightBundle {
                directional_light: DirectionalLight {
                    illuminance: lux,
                    shadows_enabled: false,
                    ..default()
                },
                transform: Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y),
                ..default()
            },
            scope.clone(),
        ));
    }

    let (yaw, pitch) = yaw_pitch(target - eye);
    let mut controller = camera
        .map(|settings| settings.controller())
        .unwrap_or_default();
    controller.move_speed = settings.camera_speed_m_s * scale;
    controller.yaw = yaw;
    controller.pitch = pitch;
    commands.spawn((
        Camera3dBundle {
            camera: Camera {
                hdr: true,
                ..default()
            },
            transform: Transform::from_translation(eye).with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                yaw,
                pitch,
                0.0,
            )),
            projection: PerspectiveProjection {
                near: 0.02 * scale,
                far: 400.0 * scale,
                ..default()
            }
            .into(),
            ..default()
        },
        BloomSettings::NATURAL,
        controller,
        OwnSpeed,
        scope.clone(),
    ));
}

/// Build the reactor if the app has just switched to it. If it cannot run, a [`ReactorProblem`] says
/// why.
#[allow(clippy::too_many_arguments)]
pub fn spawn_reactor_system(
    mut commands: Commands,
    mut events: EventReader<StateTransitionEvent<Showing>>,
    settings: Res<ReactorSettings>,
    camera: Option<Res<CameraSettings>>,
    device: Option<Res<StreamDevice>>,
    mut clear: Option<ResMut<ClearColor>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    segment_materials: Option<ResMut<Assets<ReactorSegmentsMaterial>>>,
    glow_materials: Option<ResMut<Assets<ReactorGlowMaterial>>>,
) {
    let Some(StateTransitionEvent {
        entered: Some(showing @ Showing::Fluid(FluidExperimentId::Reactor)),
        ..
    }) = transition(&mut events)
    else {
        return;
    };
    let scope = StateScoped(showing);
    if let Some(clear) = clear.as_mut() {
        commands.insert_resource(ReactorPreviousClear(clear.0));
        let [r, g, b] = REACTOR_BACKGROUND;
        clear.0 = Color::srgb(r, g, b);
    }
    // A camera, whatever happens, for the panel to draw over.
    let fail = |commands: &mut Commands, why: String| {
        bevy::log::warn!("reactor: {why}");
        commands.spawn((Camera3dBundle::default(), scope.clone()));
        commands.insert_resource(ReactorProblem(why));
    };
    if let Err(why) = settings.check() {
        return fail(&mut commands, format!("reactor.toml: {why}"));
    }
    let Some(gpu) = device
        .and_then(|device| device.0.clone())
        .filter(|device| !device.has_failed())
    else {
        return fail(
            &mut commands,
            "the reactor's ions run on the GPU, and there is none (or RGA_GPU_PHYSICS is off)"
                .into(),
        );
    };
    let (eye, target) = seen_from(Look::Machine, &settings.tokamak());
    let scale = vessel_scale(&settings.tokamak()) as f32;
    if settings.machine.is_stellarator() {
        // It has a scene of its own, once it has been worked out.
        light_and_watch(
            &mut commands,
            &settings,
            camera,
            (eye, target),
            scale,
            &scope,
        );
        return begin_stellarator(&mut commands, &settings, gpu, scope);
    }
    // The plasma's volume is its shape's, whatever its field and pressure: any balance gives it.
    let kev = settings.start_kev;
    let shape =
        crate::physics_utils::plasma::equilibrium::Equilibrium::new(settings.tokamak(), 0.0);
    let Some(shape) = shape else {
        return fail(&mut commands, "the machine holds no plasma".into());
    };
    let (pulse, now) = begin(&settings);
    let life = now.lifecycle(shape.volume_m3());
    let Some(burn) = Burn::new(&life, first_fill(&settings), kev) else {
        return fail(&mut commands, "reactor.toml: `start_kev` is too hot".into());
    };
    let discharge = burn.discharge;
    let least_each = settings.ions_each(shape.volume_m3());
    let (drawn_ions, ions_each) =
        ions_drawn(burn.contents(), least_each, ion_room(settings.fuel_ions));
    let held = match hold(&discharge, burn.heat) {
        Ok(held) => Arc::new(held),
        Err(why) => return fail(&mut commands, why),
    };
    let step_s = ion_step_s(&held);
    let groups = ion_groups(&settings, &discharge, &held, kev, step_s);
    let mut ions = match GpuPlasma::new(gpu.clone(), &held.table, step_s, groups) {
        Ok(ions) => ions,
        Err(why) => return fail(&mut commands, format!("reactor.toml: {why}")),
    };
    for group in [ALPHAS, NEUTRONS] {
        ions.set_active(
            group,
            reactions_shown(settings.reactions, burn.flow.fusion_w),
        );
    }
    for (group, count) in [DEUTERIUM, TRITIUM, ASH].into_iter().zip(drawn_ions) {
        ions.set_active(group, count);
    }
    let vessel = Vessel::of(&discharge.machine);
    bevy::log::info!(
        "reactor: {}, {} fuel ions, a step of {:.2e} s, on {}",
        settings.machine.label(),
        settings.fuel_ions,
        step_s,
        gpu.info.name
    );

    // The machine.
    let mut cut = None;
    let models = Divertor::of(&discharge.machine).models;
    for (file, part) in models
        .into_iter()
        .zip([ReactorPart::Machine, ReactorPart::Lid])
    {
        let model = match read_model(&models_dir().join(file).to_string_lossy()) {
            Ok(model) => model,
            // The plasma can be watched without it.
            Err(why) => {
                bevy::log::warn!("reactor: {why}");
                continue;
            }
        };
        if part == ReactorPart::Machine {
            cut = Some(Arc::new(VesselCut::new(&model)));
        }
        let model = if discharge.machine.is_hybrid() {
            Arc::new(refit(&model, &discharge.machine))
        } else {
            model
        };
        let corners = machine_corners(&model, &vessel);
        for (material, mesh) in model_parts(&model, &corners, 1.0 / scale) {
            let look = &model.materials[material];
            let [red, green, blue] = look.colour;
            commands.spawn((
                PbrBundle {
                    mesh: meshes.add(mesh),
                    material: materials.add(StandardMaterial {
                        base_color: Color::linear_rgb(red, green, blue),
                        perceptual_roughness: look.roughness,
                        metallic: look.metallic,
                        ..default()
                    }),
                    visibility: shown(part.is_shown(&settings)),
                    ..default()
                },
                part,
                scope.clone(),
            ));
        }
    }

    // The hybrid's coils are its own.
    if discharge.machine.is_hybrid() {
        cut = cut.map(|cut| Arc::new(recut(&cut, &discharge.machine)));
        let steel = steel_meshes(None).map(|mesh| meshes.add(mesh));
        let solid = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.55,
            double_sided: true,
            cull_mode: None,
            ..default()
        });
        let [rings, rings_lid] = rings_meshes().map(|mesh| meshes.add(mesh));
        let [beside, lid] = steel.clone();
        for (mesh, part) in [
            (beside, ReactorPart::Machine),
            (lid, ReactorPart::Lid),
            (rings, ReactorPart::Machine),
            (rings_lid, ReactorPart::Lid),
        ] {
            commands.spawn((
                PbrBundle {
                    mesh,
                    material: solid.clone(),
                    visibility: shown(part.is_shown(&settings)),
                    ..default()
                },
                part,
                scope.clone(),
            ));
        }
        commands.insert_resource(HybridSteel::new(steel));
    }

    // The water that cools it.
    let [water, salt] =
        [false, true].map(|s| DrawnWater::new(&gpu, settings.machine, &settings.tokamak(), s));
    let look_of = |circuit: Circuit| {
        if circuit.is_salt(settings.machine) {
            REACTOR_SALT_LOOK
        } else {
            REACTOR_WATER_LOOK
        }
    };
    for pipe in water_pipes(settings.machine, &settings.tokamak()) {
        let (([red, green, blue, _], _), warm) = look_of(pipe.circuit);
        // The vessel's goes as cool as it comes.
        let warmed = pipe.back && pipe.circuit != Circuit::Vessel;
        let [red, green, blue] = if warmed { warm } else { [red, green, blue] };
        commands.spawn((
            PbrBundle {
                mesh: meshes.add(pipe_mesh(&pipe.points, pipe.radius_m)),
                material: materials.add(StandardMaterial {
                    base_color: Color::linear_rgba(red, green, blue, REACTOR_PIPE_HIDES),
                    alpha_mode: AlphaMode::Blend,
                    perceptual_roughness: 0.3,
                    ..default()
                }),
                visibility: shown(ReactorPart::Water.is_shown(&settings)),
                ..default()
            },
            ReactorPart::Water,
            scope.clone(),
        ));
    }

    // Beside the opening, what it goes in inside the machine.
    for channel in channels(settings.machine, &settings.tokamak()) {
        let (([red, green, blue, _], _), _) = look_of(channel.circuit);
        commands.spawn((
            PbrBundle {
                mesh: meshes.add(channel_mesh(&channel)),
                material: materials.add(StandardMaterial {
                    base_color: Color::linear_rgba(red, green, blue, REACTOR_PIPE_HIDES),
                    alpha_mode: AlphaMode::Blend,
                    perceptual_roughness: 0.6,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                }),
                visibility: shown(ReactorPart::Water.is_shown(&settings)),
                ..default()
            },
            ReactorPart::Water,
            NotShadowCaster,
            scope.clone(),
        ));
    }

    // The trails and the field lines.
    let line_count = held.lines.iter().map(|l| l.1.len() - 1).sum::<usize>() as u32;
    let lines = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("reactor field lines"),
        size: u64::from(line_count) * SEGMENT_BYTES,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    write_lines(&gpu, &lines, &held);
    let magnets = DrawnMagnets::new(&settings.tokamak(), &mut meshes);
    let pieces = REACTOR_STREAK_PIECES as u32;
    let streak_buffers = streak_buffers(&gpu);
    if let Some(mut segment_materials) = segment_materials {
        let crowd = (REACTOR_LOOK_IONS / settings.fuel_ions as f32).min(4.0);
        let trails = [
            (DEUTERIUM, ReactorPart::Fuel, crowd),
            (TRITIUM, ReactorPart::Fuel, crowd),
            (ALPHAS, ReactorPart::Alphas, 1.0),
            (NEUTRONS, ReactorPart::Neutrons, 1.0),
            (ASH, ReactorPart::Alphas, crowd),
        ]
        .into_iter()
        .filter_map(|(index, part, share)| {
            let group = ions.groups().nth(index)?;
            let count = group.count * group.segments();
            let buffer = ions.trail_buffer(index)?;
            Some((buffer, count, part, REACTOR_LOOKS[index], share))
        })
        .collect::<Vec<_>>();
        let flows = streak_buffers
            .iter()
            .zip(REACTOR_STREAK_ROOM)
            .zip(REACTOR_STREAK_LOOKS)
            .map(|((buffer, room), look)| {
                (
                    buffer.clone(),
                    room * pieces,
                    ReactorPart::Exhaust,
                    look,
                    1.0,
                )
            });
        let field = (
            lines.clone(),
            line_count,
            ReactorPart::FieldLines,
            REACTOR_LOOKS[LINES],
            1.0,
        );
        let cooling = [(&water, REACTOR_WATER_LOOK), (&salt, REACTOR_SALT_LOOK)];
        let cooling = cooling.iter().flat_map(|(drawn, (look, warm))| {
            let buffer = drawn.segments.iter();
            buffer.map(|b| {
                (
                    b.clone(),
                    drawn.count,
                    ReactorPart::Water,
                    *look,
                    1.0,
                    *warm,
                )
            })
        });
        for (buffer, count, part, look, share, warm) in trails
            .into_iter()
            .chain(flows)
            .chain([field])
            .map(|(buffer, count, part, look, share)| (buffer, count, part, look, share, [0.0; 3]))
            .chain(cooling)
        {
            let ([r, g, b, bright], [width, pixels]) = look;
            let cold = if part == ReactorPart::Fuel { 1.0 } else { 0.0 };
            commands.spawn((
                MaterialMeshBundle {
                    mesh: meshes.add(segments_mesh(count)),
                    material: segment_materials.add(ReactorSegmentsMaterial {
                        look: SegmentLook {
                            size: Vec4::new(width * scale, pixels, cold, REACTOR_COLD_SHINES),
                            colour: Vec4::new(r, g, b, bright * share),
                            warm: if part == ReactorPart::Water {
                                Vec3::from_array(warm).extend(1.0)
                            } else {
                                Vec4::ZERO
                            },
                        },
                        segments: buffer,
                    }),
                    visibility: shown(part.is_shown(&settings)),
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

    // The glow, and its light on the walls.
    let mut glow = Vec::new();
    let mut legs = Vec::new();
    if let Some(mut glow_materials) = glow_materials {
        let mut shine = |mesh: Handle<Mesh>, colour: [f32; 4], part: ReactorPart| {
            let material = glow_materials.add(ReactorGlowMaterial {
                colour: Vec4::from_array(colour),
            });
            commands.spawn((
                MaterialMeshBundle {
                    mesh: mesh.clone(),
                    material: material.clone(),
                    visibility: shown(part.is_shown(&settings)),
                    ..default()
                },
                part,
                NoFrustumCulling,
                NotShadowCaster,
                scope.clone(),
            ));
            (mesh, material)
        };
        for (surface, colour) in REACTOR_GLOW {
            let (mesh, material) = shine(
                meshes.add(ring_mesh(&held.surfaces[surface - 1])),
                colour,
                ReactorPart::Glow,
            );
            glow.push((surface, mesh, material));
        }
        for leg in &held.legs {
            let mesh = meshes.add(swept_mesh(leg, false));
            legs.push(shine(mesh, REACTOR_LEG_GLOW, ReactorPart::Glow));
        }
        for (mesh, part) in magnets
            .meshes
            .iter()
            .zip([ReactorPart::Magnets, ReactorPart::MagnetsLid])
        {
            shine(mesh.clone(), [1.0, 1.0, 1.0, REACTOR_FIELD_SHINES], part);
        }
    }
    let (lights, lumens) = REACTOR_LIGHTS;
    for k in 0..lights {
        let around = TAU * (k as f64 + 0.5) / lights as f64;
        let at = placed(discharge.machine.major_radius_m, 0.0, around);
        commands.spawn((
            PointLightBundle {
                point_light: PointLight {
                    color: Color::linear_rgb(1.0, 0.35, 0.42),
                    intensity: lumens * scale * scale,
                    range: 14.0 * scale,
                    radius: 0.8 * scale,
                    ..default()
                },
                transform: Transform::from_translation(Vec3::from_array(at)),
                visibility: shown(settings.show_glow),
                ..default()
            },
            ReactorPart::Glow,
            scope.clone(),
        ));
    }

    // The cut, on each face of the opening.
    let values = section_values(
        &held,
        &discharge,
        kev,
        settings.section,
        fullest_m3(&settings),
    );
    let section: Vec<(f64, Handle<Mesh>)> = [-REACTOR_HALF_CUT_DEG, REACTOR_HALF_CUT_DEG]
        .into_iter()
        .map(|degrees| {
            let around = degrees.to_radians();
            (around, meshes.add(section_mesh(&held, &values, around)))
        })
        .collect();
    let paint = materials.add(StandardMaterial {
        unlit: true,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    for (_, mesh) in &section {
        commands.spawn((
            PbrBundle {
                mesh: mesh.clone(),
                material: paint.clone(),
                visibility: shown(ReactorPart::Section.is_shown(&settings)),
                ..default()
            },
            ReactorPart::Section,
            NoFrustumCulling,
            NotShadowCaster,
            scope.clone(),
        ));
    }

    light_and_watch(
        &mut commands,
        &settings,
        camera,
        (eye, target),
        scale,
        &scope,
    );

    let does = loads(&now, &held, &life, &burn);
    commands.insert_resource(ReactorView {
        loads: does,
        harm: Vec::new(),
        settings: now,
        asked: settings.clone(),
        pulse,
        burn,
        history: History::default(),
        ions_each,
        cut,
        ions,
        flights: Vec::new(),
        pellet_depth_m: None,
        flow_s: 0.0,
        pellets_seen: 0,
        refused: None,
        beyond: false,
        paused: false,
        start_again: false,
        water,
        salt,
        strain: ReactorStrain::default(),
        magnets,
        look: None,
        end_pulse: false,
        protection: Protection::default(),
        steps_per_frame: settings.steps_per_frame,
        ion_pace: 0.0,
        gpu,
        drawn: Drawn {
            glow,
            legs,
            section,
            lines,
            streaks: streak_buffers,
        },
        solved: asks(&discharge, burn.heat),
        working: None,
        ions_kev: kev,
        painted_fuel: burn.contents().fuel(),
        painted_core: 0.0,
        least_each,
        shining: 1.0,
        legs_shining: 1.0,
        since: Instant::now(),
        ions_then_s: 0.0,
        held,
    });
}

/// The clock keys, as the other experiments bind them: pause, and more or fewer of the ions' steps a
/// frame.
pub fn reactor_keys_system(
    keys: Res<ButtonInput<KeyCode>>,
    keymap: Option<Res<KeyMap>>,
    panel: Option<Res<PanelFocus>>,
    view: Option<ResMut<ReactorView>>,
) {
    let Some(mut view) = view else {
        return;
    };
    // A number typed into the panel is not a key pressed.
    if panel.is_some_and(|panel| panel.keyboard) {
        return;
    }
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
        view.steps_per_frame = view.settings.steps_per_frame;
    }
}

/// The pulse `settings` ask for, if they do, and the settings it begins with.
fn begin(settings: &ReactorSettings) -> (Option<Pulse>, ReactorSettings) {
    let pulse = settings.pulse.then(|| Pulse::new(settings));
    let now = pulse.map_or_else(|| settings.clone(), |p| p.run(settings));
    (pulse, now)
}

/// How full of the fuel asked for it starts: a pulse has all its little current is to have.
fn first_fill(settings: &ReactorSettings) -> f64 {
    if settings.pulse {
        1.0
    } else {
        settings.start_fill
    }
}

/// Whether any of `now` is further than `share` from `then`. Pressures under
/// [`REACTOR_LEAST_PRESSURE_PA`] are all one.
fn has_moved(now: Asked, then: Asked, share: f64) -> bool {
    let held = |asked: Asked| [asked[0], asked[1], asked[2].max(REACTOR_LEAST_PRESSURE_PA)];
    held(now)
        .iter()
        .zip(held(then))
        .any(|(n, t)| (n - t).abs() > share * t.abs())
}

/// The densest the fuel is where the plasma is as `settings` ask, before there is any helium.
fn fullest_m3(settings: &ReactorSettings) -> f64 {
    let life = settings.lifecycle(1.0);
    life.discharge_of(&life.fuel_for(life.supply.wanted_m3))
        .fuel_density_at_m3(0.0)
}

impl ReactorView {
    /// Set what is run at this moment, by where the pulse is and what the protection lets through: the plasma's life by it.
    fn settle(&mut self, guarded: bool) -> Lifecycle {
        self.settings = match &self.pulse {
            Some(pulse) => pulse.run(&self.asked),
            None => self.asked.clone(),
        };
        if guarded {
            self.settings = self.protection.hold_back(self.settings.clone(), 0.0);
        }
        self.settings.lifecycle(self.held.equilibrium.volume_m3())
    }
}

/// One frame: see the module docs.
pub fn run_reactor_system(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<ReactorSettings>,
    view: Option<ResMut<ReactorView>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(mut view) = view else {
        return;
    };
    if view.ions.has_failed() {
        commands.insert_resource(ReactorProblem(
            "the GPU failed: the reactor has stopped".into(),
        ));
        commands.remove_resource::<ReactorView>();
        return;
    }
    let view = &mut *view;
    // What the menu can change at once; the machine and the ions are the run's own.
    let mut repaint = view.asked.section != settings.section;
    let before = view.asked.clone();
    view.asked = ReactorSettings {
        machine: before.machine,
        scenario: before.scenario,
        fuel_ions: before.fuel_ions,
        reactions: before.reactions,
        steps_per_frame: before.steps_per_frame,
        ..settings.clone()
    };
    if (settings.machine, settings.scenario) != (before.machine, before.scenario) {
        // Another way to run it has been chosen for the next start: this one keeps its own controls.
        view.asked = view.asked.clone().with_operation(before.operation());
    }
    let again = std::mem::take(&mut view.start_again);
    if again {
        view.pulse = begin(&view.asked).0;
        view.protection = Protection::default();
    }
    if let (true, Some(pulse)) = (std::mem::take(&mut view.end_pulse), &mut view.pulse) {
        pulse.end(Ending::Asked);
    }
    let guarded = view.asked.protection && view.asked.disruptions;
    if !guarded {
        view.protection = Protection::default();
    }
    let mut life = view.settle(guarded);
    // A stall, or a window dragged, is not time to catch up. Paused, no time passes, but the field and the
    // current are still what they are set to.
    let real_s = if view.paused {
        0.0
    } else {
        f64::from(time.delta_seconds()).min(0.1)
    };
    if again {
        // The settings' start was checked when this one began, and is not among what changes at once.
        if let Some(burn) = Burn::new(&life, first_fill(&view.asked), view.asked.start_kev) {
            view.burn = burn;
            view.history = History::default();
            view.pellets_seen = 0;
            view.flights.clear();
            view.refused = None;
            view.harm.clear();
        }
    }
    let ending = view.burn.disruption.is_some_and(|d| !d.is_over());
    let quickened = match &view.pulse {
        _ if ending => 1.0 / REACTOR_DISRUPTION_SLOWED,
        Some(pulse) => pulse.quickened(&view.asked),
        None => 1.0,
    };
    let span = real_s * view.settings.discharge_pace * quickened;
    // At a quick pace a frame is long: its limits are looked at again and again within it.
    let looks = ((span / REACTOR_LOOKED_AT_S).ceil() as usize).clamp(1, REACTOR_LOOKS_MOST);
    let span = (span / looks as f64).min(REACTOR_LOOKED_AT_S);
    for look in 0..looks {
        if look > 0 {
            life = view.settle(guarded);
        }
        let was = (view.burn.disruption.is_some(), view.pulse.map(|p| p.stage));
        view.beyond = !view
            .burn
            .advance(&life, view.settings.heating_mw * 1.0e6, span);
        let plant = view.settings.cooling_plant();
        view.burn.soak(plant, span);
        view.loads = loads(&view.settings, &view.held, &life, &view.burn);
        if view.settings.disruptions {
            let limit = if view.refused.is_some() {
                Some(Limit::Balance)
            } else {
                limit_passed(
                    &view.settings,
                    &view.held,
                    &view.burn.discharge,
                    view.burn.heat,
                )
                .or_else(|| machine_failed(&view.settings, &view.loads))
            };
            if guarded && view.burn.disruption.is_none() {
                let near = nearness(&view.settings, &view.held, &view.burn, &view.loads);
                let burn = view.burn;
                view.protection.ease(&near, &burn, plant);
                match view.protection.watch(&near, limit, span) {
                    Some(Order::ShutDown(limit)) => {
                        let held_s = view.burn.time_s;
                        view.pulse
                            .get_or_insert_with(|| Pulse::of_held(&view.asked, held_s))
                            .end(Ending::Protected(limit));
                    }
                    Some(Order::Mitigate(limit)) => {
                        let current_s = view.asked.machine.mitigated_s();
                        view.burn.mitigate(limit, current_s);
                    }
                    None => {}
                }
            }
            view.burn.watch(limit, span);
            for harm in harms(&view.burn, &view.loads) {
                if !view.harm.contains(&harm) {
                    view.harm.push(harm);
                }
            }
        }
        if let Some(pulse) = &mut view.pulse {
            pulse.advance(&view.asked, &mut view.burn, span);
        }
        // What comes next has a pace of its own.
        if was != (view.burn.disruption.is_some(), view.pulse.map(|p| p.stage)) {
            break;
        }
    }
    let heating_w = view.settings.heating_mw * 1.0e6;
    view.history.note(Moment::of(&view.burn, heating_w));
    let (heat, discharge) = (view.burn.heat, view.burn.discharge);
    // What fuses, and is drawn.
    let kev = heat.ions_kev;

    // A field that is ready.
    if view.working.as_ref().is_some_and(Task::is_finished) {
        if let Some(task) = view.working.take() {
            match block_on(task) {
                Ok(held) => {
                    view.refused = view.ions.set_field(&held.table).err().map(String::from);
                    let [alpha, neutron] = product_speeds_m_s();
                    for (group, speed) in [(ALPHAS, alpha), (NEUTRONS, neutron)] {
                        let places = at_speed(&held.reactions, speed);
                        if let Err(why) = view.ions.set_births(group, places) {
                            bevy::log::warn!("reactor: {why}");
                        }
                    }
                    write_lines(&view.gpu, &view.drawn.lines, &held);
                    for (surface, mesh, _) in &view.drawn.glow {
                        meshes.insert(mesh, ring_mesh(&held.surfaces[surface - 1]));
                    }
                    for (leg, (mesh, _)) in held.legs.iter().zip(&view.drawn.legs) {
                        meshes.insert(mesh, swept_mesh(leg, false));
                    }
                    view.held = Arc::new(held);
                    repaint = true;
                    // The fuel's places are new too.
                    view.ions_kev = 0.0;
                }
                Err(why) => view.refused = Some(why),
            }
        }
    }
    let (ions_follow, field_follows) = REACTOR_FOLLOWS;
    let now = asks(&discharge, heat);
    // What a disruption leaves is held by nothing.
    if view.burn.disruption.is_none()
        && view.working.is_none()
        && has_moved(now, view.solved, field_follows)
    {
        view.solved = now;
        view.working =
            Some(AsyncComputeTaskPool::get().spawn(async move { hold(&discharge, heat) }));
    }

    // Pellets in flight. At a pace that shoots several a frame, one of them is seen.
    let scale = vessel_scale(&discharge.machine);
    view.flow_s += real_s;
    for flight in &mut view.flights {
        flight.gone_m += real_s * REACTOR_PELLET_DRAWN_M_S * scale;
    }
    view.flights.retain(|flight| !flight.is_over());
    if view.burn.pellets > view.pellets_seen {
        view.pellets_seen = view.burn.pellets;
        let ions = PELLET_ARRIVES * life.supply.pellet.atoms();
        let (path, left) = pellet_track(&view.held, &discharge, heat.electrons_kev, ions);
        let flight = Flight {
            path,
            left,
            ions,
            gone_m: 0.0,
        };
        view.pellet_depth_m = Some(flight.depth_m());
        if view.flights.len() < REACTOR_STREAK_ROOM[4] as usize {
            view.flights.push(flight);
        }
    }
    // What is let in comes out of the pellet that is boiling, if one is.
    let cloud = view
        .flights
        .iter()
        .find(|flight| flight.share_left() < 1.0)
        .map(|flight| {
            let [x, y, z] = flight.path.at(flight.gone_m);
            [
                x.hypot(z),
                y,
                tube_rad(&view.settings.tokamak()),
                REACTOR_CLOUD_M * scale,
            ]
            .map(|v| v as f32)
        });
    for group in [DEUTERIUM, TRITIUM] {
        view.ions.set_cloud(group, cloud);
        let share = (REACTOR_COLD_KEV / kev).min(1.0).sqrt();
        view.ions.set_cold(group, share, REACTOR_WARMS_STEPS);
    }
    // Of a plasma that disrupts nothing follows the field to the plates, and the gas is shut off.
    let streaks = if view.burn.disruption.is_some() {
        [0; 4]
    } else {
        let leaving = life.leaving_per_s(&view.burn.plasma);
        streak_counts(&view.settings, &life, &leaving)
    };
    write_streaks(
        &view.gpu,
        &view.drawn.streaks,
        [&view.held.exhaust, &view.held.gas],
        &view.flights,
        streaks,
        (view.flow_s, scale, view.settings.cut_open),
    );
    if view.settings.show_water {
        let made = view
            .burn
            .yields(view.settings.machine, view.settings.heating_mw * 1.0e6);
        let salt = made.map_or(0.0, |made| salt_kg_s(made.heat_w));
        for drawn in [&view.water, &view.salt] {
            drawn.write(&view.gpu, &view.loads, salt, view.flow_s);
        }
    }

    // The ions as many and as hot as the plasma's, and fusing as often.
    let in_it = landed(
        view.burn.contents(),
        &view.flights,
        view.settings.tritium_share,
    );
    let (counts, each) = ions_drawn(&in_it, view.least_each, ion_room(view.settings.fuel_ions));
    view.ions_each = each;
    for (group, count) in [DEUTERIUM, TRITIUM, ASH].into_iter().zip(counts) {
        view.ions.set_active(group, count);
    }
    let core = discharge.core.flattened;
    let mixed = (core - view.painted_core).abs() > REACTOR_CORE_FOLLOWS;
    if mixed || (kev - view.ions_kev).abs() > ions_follow * view.ions_kev {
        view.painted_core = core;
        for (group, species) in [(DEUTERIUM, DEUTERON), (TRITIUM, TRITON), (ASH, ALPHA)] {
            if view.ions_kev > 0.0 {
                view.ions.warm(group, (kev / view.ions_kev).sqrt());
            }
            let places = fuel_births(&view.held, &discharge, species, kev);
            if let Err(why) = view.ions.set_births(group, places) {
                bevy::log::warn!("reactor: {why}");
            }
        }
        view.ions_kev = kev;
        repaint = true;
    }
    for group in [DEUTERIUM, TRITIUM, ASH] {
        view.ions.turn(group, view.burn.turning_rad_s());
    }
    let letting = reactions_shown(view.settings.reactions, view.burn.flow.fusion_w);
    view.ions.set_active(ALPHAS, letting);
    view.ions.set_active(NEUTRONS, letting);
    let fuel = view.burn.contents().fuel();
    repaint |= (fuel - view.painted_fuel).abs() > ions_follow * view.painted_fuel;
    if repaint {
        view.painted_fuel = fuel;
        let values = section_values(
            &view.held,
            &discharge,
            kev,
            view.settings.section,
            fullest_m3(&view.asked),
        );
        for (around, mesh) in &view.drawn.section {
            meshes.insert(mesh, section_mesh(&view.held, &values, *around));
        }
    }
    view.ions
        .submit(if view.paused { 0 } else { view.steps_per_frame });

    let elapsed = view.since.elapsed().as_secs_f64();
    if elapsed >= 1.0 {
        view.ion_pace = (view.ions.time_s() - view.ions_then_s) / elapsed;
        view.ions_then_s = view.ions.time_s();
        view.since = Instant::now();
    }
}

/// How much brighter than it was a plasma shines as it disrupts: most when half its heat is gone.
pub fn flash(disruption: Option<&Disruption>) -> f32 {
    disruption.map_or(1.0, |d| {
        let left = d.heat_left();
        1.0 + REACTOR_FLASH * (4.0 * left * (1.0 - left)) as f32
    })
}

/// How much brighter than it was the way down to the divertor shines after a burst of the plasma's edge: the more the larger it was,
/// against one left to itself.
pub fn burst_flash(burn: &Burn) -> f32 {
    let (brighter, fades_s) = REACTOR_BURST_FLASH;
    let d = &burn.discharge;
    let own_j = natural_share(&d.machine, d.electron_density_m3) * burn.flow.thermal_j;
    let size = (burn.last_burst.heat_j / own_j.max(f64::MIN_POSITIVE)).min(1.0);
    (1.0 + brighter * size * (-burn.since_burst_s / fades_s).exp()) as f32
}

/// The glow and its light, as bright as the plasma is dense: over the density its machine is run at.
pub fn reactor_glow_system(
    view: Option<ResMut<ReactorView>>,
    materials: Option<ResMut<Assets<ReactorGlowMaterial>>>,
    mut lights: Query<(&ReactorPart, &mut PointLight)>,
) {
    let (Some(mut view), Some(mut materials)) = (view, materials) else {
        return;
    };
    let usual = view.settings.machine.operation().density_e20 * 1.0e20;
    let dense = (view.burn.discharge.electron_density_m3 / usual).clamp(0.0, 2.0) as f32;
    let shining = dense * flash(view.burn.disruption.as_ref());
    let legs = shining * burst_flash(&view.burn);
    // Too little to see.
    if (shining - view.shining)
        .abs()
        .max((legs - view.legs_shining).abs())
        < 0.005
    {
        return;
    }
    let looks = REACTOR_GLOW.iter().zip(&view.drawn.glow);
    for ((_, [r, g, b, bright]), (_, _, material)) in looks {
        if let Some(material) = materials.get_mut(material) {
            material.colour = Vec4::new(*r, *g, *b, bright * shining);
        }
    }
    for (_, material) in &view.drawn.legs {
        if let Some(material) = materials.get_mut(material) {
            let [r, g, b, bright] = REACTOR_LEG_GLOW;
            material.colour = Vec4::new(r, g, b, bright * legs);
        }
    }
    let major_m = view.burn.discharge.machine.major_radius_m;
    let scale = (major_m / ITER.major_radius_m) as f32;
    for (part, mut light) in &mut lights {
        if *part == ReactorPart::Glow {
            light.intensity = REACTOR_LIGHTS.1 * scale * scale * shining;
        }
    }
    view.shining = shining;
    view.legs_shining = legs;
}

/// The views' switches, as the menu changes them, but for the field and the cut of a plasma that is no more.
pub fn reactor_view_settings_system(
    settings: Res<ReactorSettings>,
    view: Option<Res<ReactorView>>,
    mut parts: Query<(&ReactorPart, &mut Visibility)>,
) {
    let Some(view) = view else {
        return;
    };
    let gone = view.burn.disruption.is_some_and(|d| d.is_over());
    for (part, mut visibility) in &mut parts {
        let of_plasma = matches!(
            part,
            ReactorPart::FieldLines | ReactorPart::Glow | ReactorPart::Section
        );
        visibility.set_if_neq(shown(part.is_shown(&settings) && !(gone && of_plasma)));
    }
}

#[cfg(test)]
#[path = "../../tst/render/reactor_tests.rs"]
mod tests;

/// The tests that open a GPU: see the `gpu-tests` feature in `Cargo.toml`.
#[cfg(all(test, feature = "gpu-tests"))]
#[path = "../../tst/render/reactor_gpu_tests.rs"]
mod gpu_tests;
