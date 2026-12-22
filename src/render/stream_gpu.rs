//! The fluid experiments stepped on the GPU: [`StreamGpuPlugin`] finds Bevy's GPU, and
//! `render::stream`'s startup hands the water to [`GpuShallowWater`] on it. Without one the water
//! steps on the CPU.
//!
//! # A frame behind
//!
//! Waiting for the GPU every frame would stall the frame on it. So each frame [`step_on_gpu`]
//! takes the advance the GPU has finished, if it has: its tracers into [`Stream::tracers`], and
//! its figures into [`Stream::readout`]. The water itself stays on the GPU, where the surface is
//! drawn from it. It then starts again at the inlet any tracer that ran aground or grew old, hands
//! the tracers back, and queues the next advance with all the simulated time owed since. The time
//! owed is capped at a frame's worth, as the CPU's frame is (`STREAM_MAX_FRAME_S`), so a slow GPU
//! slows the stream rather than falling ever further behind.
//!
//! # The budget
//!
//! The GPU plans its own steps, so the CPU only says how many it may take: the time owed over the
//! last step's length, with [`STREAM_GPU_STEP_MARGIN`] to spare, at most
//! [`STREAM_GPU_MAX_STEPS`]. Steps left over cost two dispatches each and change nothing; time
//! left over is owed to the next frame.

use bevy::app::{App, Plugin};
use bevy::prelude::Resource;

use crate::compute::device::{gpu_physics_enabled, GpuDevice};
use crate::compute::shallow_water::GpuShallowWater;
use crate::fluid::jet::JetParams;
use crate::fluid::twin::cells_of;
use crate::render::constants::{STREAM_GPU_MAX_STEPS, STREAM_GPU_STEP_MARGIN};
use crate::render::stream::{Stream, StreamReadout};

/// Where the stream steps, for its panel: the GPU's name, or why it is the CPU.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub enum StreamBackend {
    /// On this GPU.
    Gpu(String),
    /// On the CPU, for the reason given.
    Cpu(&'static str),
}

impl StreamBackend {
    /// One line for the panel.
    pub fn label(&self) -> String {
        match self {
            Self::Gpu(name) => format!("GPU: {name}"),
            Self::Cpu(reason) => format!("CPU ({reason})"),
        }
    }
}

/// The GPU the water steps on, found when the app starts. `render::stream::spawn_stream_system`
/// hands a handle on it to each fluid experiment it builds.
#[derive(Resource)]
pub struct StreamDevice(pub Option<GpuDevice>);

/// The water on the GPU, and what the frames owe it.
#[derive(Resource)]
pub struct StreamGpu {
    /// The stepper.
    pub stepper: GpuShallowWater,
    /// The falling sheet's brink on its grid, if it has one.
    pub jet: JetParams,
    /// Simulated seconds the frames have asked for and no advance has covered yet.
    pub owed: f64,
    /// The last step's length, `s`, to size the next budget.
    pub last_dt: f32,
}

impl StreamGpu {
    /// `stream`'s water and tracers put on `device`, falling through the air from its brink if it has
    /// one ([`crate::fluid::jet`]).
    pub fn new(device: GpuDevice, stream: &Stream) -> Self {
        let jet = match &stream.brink {
            Some(brink) => JetParams::of(brink, &stream.params),
            None => JetParams::NONE,
        };
        Self {
            stepper: GpuShallowWater::with_jet(
                device,
                stream.params,
                &cells_of(&stream.water),
                stream.water.time(),
                &stream.tracers,
                jet,
            ),
            jet,
            owed: 0.0,
            last_dt: stream.water.stable_step() as f32,
        }
    }
}

/// The steps to queue for `owed` seconds at steps of about `last_dt`: see the module docs.
pub fn gpu_step_budget(owed: f64, last_dt: f32) -> u32 {
    if owed <= 0.0 {
        return 0;
    }
    if last_dt.is_nan() || last_dt <= 0.0 {
        return STREAM_GPU_MAX_STEPS;
    }
    let steps = (owed / f64::from(last_dt) * STREAM_GPU_STEP_MARGIN).ceil() + 1.0;
    steps.min(f64::from(STREAM_GPU_MAX_STEPS)) as u32
}

/// One frame of the water on the GPU: collect the advance the GPU has finished into `stream` (its
/// tracers, renewed where spent, and its readout), and queue the next with `simulated` seconds
/// more (`0` while paused). What is owed is capped at `cap`, a capped frame's simulated time, so a
/// GPU that cannot keep up slows the water instead of falling ever further behind. Returns the
/// steps the collected advance took, or `None` if none finished this frame.
pub fn step_on_gpu(
    gpu: &mut StreamGpu,
    stream: &mut Stream,
    simulated: f64,
    cap: f64,
) -> Option<u32> {
    let collected = gpu.stepper.collect();
    if let Some(done) = collected {
        stream.tracers.clear();
        stream.tracers.extend_from_slice(gpu.stepper.tracers());
        stream.renew_tracers();
        gpu.stepper.set_tracers(&stream.tracers);
        stream.readout =
            StreamReadout::from_stats(gpu.stepper.stats(), &stream.params, gpu.stepper.time());
        if done.last_dt > 0.0 {
            gpu.last_dt = done.last_dt;
        }
        gpu.owed += f64::from(done.left.max(0.0));
    }
    gpu.owed = (gpu.owed + simulated).min(cap);
    if !gpu.stepper.is_pending() && gpu.owed > 0.0 {
        gpu.stepper
            .submit(gpu.owed as f32, gpu_step_budget(gpu.owed, gpu.last_dt));
        gpu.owed = 0.0;
    }
    collected.map(|done| done.steps)
}

/// Finds Bevy's GPU after its renderer has made it and, if `RGA_GPU_PHYSICS` does not say `off`,
/// offers it to the water ([`StreamDevice`]). Always inserts a [`StreamBackend`] saying where the
/// water steps.
///
/// Its own plugin, added by `main.rs`, so an app (or a test) without it steps the water on the CPU
/// and never touches a GPU.
pub struct StreamGpuPlugin;

impl Plugin for StreamGpuPlugin {
    fn build(&self, _app: &mut App) {}

    /// After `RenderPlugin::finish`, which makes the device.
    fn finish(&self, app: &mut App) {
        let world = app.world();
        let shared = (
            world.get_resource::<bevy::render::renderer::RenderDevice>(),
            world.get_resource::<bevy::render::renderer::RenderQueue>(),
            world.get_resource::<bevy::render::renderer::RenderAdapterInfo>(),
        );
        let device = match shared {
            (Some(device), Some(queue), Some(info)) => Some(GpuDevice::from_render(
                device.clone(),
                queue.clone(),
                (*info.0).clone(),
            )),
            _ => None,
        };
        let backend = if !gpu_physics_enabled() {
            StreamBackend::Cpu("RGA_GPU_PHYSICS is off")
        } else if let Some(device) = device {
            let name = device.describe();
            bevy::log::info!("stream: the water steps on the GPU, {name}");
            app.insert_resource(StreamDevice(Some(device)));
            StreamBackend::Gpu(name)
        } else {
            bevy::log::info!("stream: no GPU found, the water steps on the CPU");
            StreamBackend::Cpu("no GPU found")
        };
        app.insert_resource(backend);
    }
}

#[cfg(test)]
#[path = "../../tst/render/stream_gpu_tests.rs"]
mod tests;
