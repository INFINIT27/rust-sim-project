//! The shallow-water solver on the GPU: [`GpuShallowWater`] runs `shallow_water.wgsl`, the
//! transcription of [`crate::fluid::twin`].
//!
//! # A frame's work
//!
//! [`GpuShallowWater::submit`] queues an advance: up to a budget of steps, two dispatches each (see
//! the shader's header), then the panel's figures, then one copy of the control block, the figures
//! and the tracers to a buffer the CPU can read. The GPU plans each step itself, from the fastest
//! wave and the time still to cover, so nothing comes back between steps, and a step planned at
//! `0` copies the cells through, so the budget can be generous. [`GpuShallowWater::collect`] takes
//! the copy when the GPU has finished, without waiting ([`GpuShallowWater::advance`] waits, for
//! tests). The caller sizes the next budget from the last step's length.
//!
//! # The water stays on the GPU
//!
//! The cells are never copied back in the app: a million cells are `16 MB`. The renderer draws the
//! surface from the cells where they are ([`GpuShallowWater::surface_buffer`]); the tracers move on
//! the GPU and only they come back (`32` bytes each); and the panel's figures are reduced on the
//! GPU to one `vec4` a workgroup. An advance always takes an even number of steps, so the water
//! ends each advance in the buffer it started in, the one the renderer binds.
//! [`GpuShallowWater::read_cells`] copies the cells back, waiting, for tests and tools.
//!
//! # A waterfall's falling sheet
//!
//! A grid with a brink ([`GpuShallowWater::with_jet`]) has a third dispatch a step, for the parcels
//! the water falls as ([`crate::fluid::jet`]). They stay on the GPU too, where the renderer draws
//! them ([`GpuShallowWater::parcel_buffer`]). The panel's figures count the water on the grid, not
//! that in the air.
//!
//! # Agreement with the twin
//!
//! The kernels are the twin's functions, in the same order of operations, and
//! `tst/compute/shallow_water_gpu_tests.rs` holds the GPU to the twin. A GPU's square root,
//! division and `pow` need not round as the CPU's do, and the compiler may fuse a multiply and an
//! add, so the two agree to round-off rather than to the bit.

use bevy::render::render_resource::Buffer;

use crate::compute::constants::SHALLOW_WATER_WORKGROUP;
use crate::compute::device::GpuDevice;
use crate::compute::particles::{map_async, MapState, Mapping};
use crate::fluid::jet::{JetParams, Parcel};
use crate::fluid::twin::{combine, Advanced, Cell4, Params, Stats, Tracer};

/// The kernels' source.
pub const SHALLOW_WATER_SHADER: &str = include_str!("shallow_water.wgsl");

/// The uniform's size: `Params` in the shader.
const PARAMS_BYTES: u64 = 128; // ALGORITHM CONSTANT: the shader's layout
/// The control block's size: `Control` in the shader.
const CONTROL_BYTES: u64 = 32; // ALGORITHM CONSTANT: the shader's layout
/// The part of the control block an advance starts afresh: the rest is the falling sheet's clock,
/// which runs on from one advance to the next.
const CONTROL_FRESH_BYTES: usize = 20; // ALGORITHM CONSTANT: the shader's layout
/// A tracer's size: `Tracer` in the shader.
const TRACER_BYTES: u64 = 32; // ALGORITHM CONSTANT: the shader's layout
/// A parcel's size: `Parcel` in the shader.
const PARCEL_BYTES: u64 = 32; // ALGORITHM CONSTANT: the shader's layout
/// What has landed in a cell: three `i32`s.
const LANDED_BYTES: u64 = 12; // ALGORITHM CONSTANT: the shader's layout
/// A workgroup's share of the figures: a `vec4<f32>`.
const STATS_BYTES: u64 = 16; // ALGORITHM CONSTANT: the shader's layout

/// The shader's `Params`, as bytes.
fn params_bytes(params: &Params, jet: &JetParams, groups: u32, tracers: u32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(PARAMS_BYTES as usize);
    for word in [params.nx, params.ny] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    for value in [params.dx, params.dy, params.gravity, params.manning] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    for word in [groups, tracers] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    for word in params.kind {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    let vectors = params
        .discharge
        .into_iter()
        .chain(params.depth)
        .chain(params.span_from)
        .chain(params.span_to);
    for value in vectors {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    for word in [jet.brink, jet.foot, jet.slots] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    bytes.extend_from_slice(&jet.interval.to_le_bytes());
    debug_assert_eq!(bytes.len() as u64, PARAMS_BYTES);
    bytes
}

/// The shader's `Control` at the start of an advance of `duration`.
fn control_bytes(duration: f32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(CONTROL_BYTES as usize);
    for value in [0.0f32, duration, 0.0] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(&0u32.to_le_bytes());
    for _ in 0..4 {
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
    }
    bytes
}

/// The cells as bytes, `[h, qx, qy, z]` each.
pub fn cells_bytes(cells: &[Cell4]) -> Vec<u8> {
    cells
        .iter()
        .flat_map(|cell| cell.iter().flat_map(|value| value.to_le_bytes()))
        .collect()
}

/// The tracers as bytes, eight floats each; at least one tracer's worth, as a buffer may not be
/// empty.
fn tracers_bytes(tracers: &[Tracer]) -> Vec<u8> {
    let mut bytes: Vec<u8> = tracers
        .iter()
        .flat_map(|t| t.to_floats().into_iter().flat_map(f32::to_le_bytes))
        .collect();
    bytes.resize(bytes.len().max(TRACER_BYTES as usize), 0);
    bytes
}

/// Floats from little-endian bytes.
fn floats(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect()
}

/// The steps an advance is given: `budget`, made even (and at least two) so the water ends where
/// it began.
pub fn even_budget(budget: u32) -> u32 {
    let even = budget + budget % 2;
    even.max(2)
}

/// The shallow-water grid on the GPU.
pub struct GpuShallowWater {
    gpu: GpuDevice,
    params: Params,
    groups: u32,
    tracer_count: u32,
    fastest: wgpu::ComputePipeline,
    plan: wgpu::ComputePipeline,
    update: wgpu::ComputePipeline,
    stats_pass: wgpu::ComputePipeline,
    fly: wgpu::ComputePipeline,
    /// The falling sheet's parcels: how many (`0` without a brink), and the workgroups they take.
    parcel_count: u32,
    parcel_groups: u32,
    parcels: Buffer,
    /// The two cell buffers, each the other's input in turn. The water is in the first between
    /// advances.
    cells: [Buffer; 2],
    /// Bind group `b` reads `cells[b]` and writes `cells[1 − b]`.
    bind_groups: [wgpu::BindGroup; 2],
    control: wgpu::Buffer,
    tracers: wgpu::Buffer,
    stats: wgpu::Buffer,
    /// The control block, the figures and the tracers, copied back together.
    readback: wgpu::Buffer,
    readback_state: MapState,
    /// Whether a submitted advance has not been collected yet.
    pending: bool,
    /// The tracers as last read back.
    latest_tracers: Vec<Tracer>,
    /// The figures as last read back.
    latest_stats: Stats,
    /// The simulated time, summed in `f64` from each advance's `f32` elapsed time.
    time: f64,
    _params: wgpu::Buffer,
    _partial: wgpu::Buffer,
    _landed: wgpu::Buffer,
}

impl GpuShallowWater {
    /// The grid `params` with `cells` (`[h, qx, qy, z]` row by row) at `time`, carrying
    /// `tracers`, on `gpu`.
    ///
    /// # Panics
    ///
    /// If `cells` is not `params.nx × params.ny` long, or the shader's workgroup size is not
    /// [`SHALLOW_WATER_WORKGROUP`]: mistakes in the caller or in this crate.
    pub fn new(
        gpu: GpuDevice,
        params: Params,
        cells: &[Cell4],
        time: f64,
        tracers: &[Tracer],
    ) -> Self {
        Self::with_jet(gpu, params, cells, time, tracers, JetParams::NONE)
    }

    /// [`new`](Self::new) on a grid whose water falls from a brink through the air
    /// ([`crate::fluid::jet`]).
    ///
    /// # Panics
    ///
    /// As `new`.
    pub fn with_jet(
        gpu: GpuDevice,
        params: Params,
        cells: &[Cell4],
        time: f64,
        tracers: &[Tracer],
        jet: JetParams,
    ) -> Self {
        assert_eq!(cells.len(), params.count());
        assert!(
            SHALLOW_WATER_SHADER.contains(&format!(
                "const WORKGROUP: u32 = {SHALLOW_WATER_WORKGROUP}u;"
            )),
            "shallow_water.wgsl's WORKGROUP must equal SHALLOW_WATER_WORKGROUP"
        );
        let device = gpu.wgpu();
        let count = cells.len() as u64;
        let groups = count.div_ceil(u64::from(SHALLOW_WATER_WORKGROUP)) as u32;
        let tracer_count = tracers.len() as u32;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shallow water"),
            source: wgpu::ShaderSource::Wgsl(SHALLOW_WATER_SHADER.into()),
        });
        let entry = |binding: u32, ty: wgpu::BufferBindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let storage = wgpu::BufferBindingType::Storage { read_only: false };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shallow water"),
            entries: &[
                entry(0, wgpu::BufferBindingType::Uniform),
                entry(1, wgpu::BufferBindingType::Storage { read_only: true }),
                entry(2, storage),
                entry(3, storage),
                entry(4, storage),
                entry(5, storage),
                entry(6, storage),
                entry(7, storage),
                entry(8, storage),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shallow water"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        // The shader's `JET`: the sheet is compiled in only where there is a brink.
        let constants = std::collections::HashMap::from([(
            "JET".to_string(),
            f64::from(u8::from(jet.brink > 0)),
        )]);
        let pipeline = |entry_point: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point,
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
            })
        };
        let descriptor =
            |label: &'static str, size: u64, usage: wgpu::BufferUsages| wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            };
        let storage_usage = wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_SRC
            | wgpu::BufferUsages::COPY_DST;
        let cell_bytes = count * 16;
        let tracer_bytes = u64::from(tracer_count.max(1)) * TRACER_BYTES;
        let stats_bytes = u64::from(groups) * STATS_BYTES;
        // Bevy's buffers, so the renderer can bind the water where it is.
        let cell_buffers = [
            gpu.device.create_buffer(&descriptor(
                "shallow water cells a",
                cell_bytes,
                storage_usage,
            )),
            gpu.device.create_buffer(&descriptor(
                "shallow water cells b",
                cell_bytes,
                storage_usage,
            )),
        ];
        let parcel_count = jet.parcels(params.ny);
        let parcels = gpu.device.create_buffer(&descriptor(
            "falling water parcels",
            u64::from(parcel_count.max(1)) * PARCEL_BYTES,
            storage_usage,
        ));
        let buffer = |label, size, usage| device.create_buffer(&descriptor(label, size, usage));
        let params_buffer = buffer(
            "shallow water params",
            PARAMS_BYTES,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let partial = buffer(
            "shallow water partial",
            u64::from(groups) * 4,
            storage_usage,
        );
        let control = buffer("shallow water control", CONTROL_BYTES, storage_usage);
        let tracer_buffer = buffer("shallow water tracers", tracer_bytes, storage_usage);
        // A buffer may not be empty, so a grid without a brink has one cell's worth.
        let landed_cells = if parcel_count > 0 { count } else { 1 };
        let landed = buffer(
            "falling water landed",
            landed_cells * LANDED_BYTES,
            storage_usage,
        );
        let stats = buffer("shallow water stats", stats_bytes, storage_usage);
        let readback = buffer(
            "shallow water readback",
            CONTROL_BYTES + stats_bytes + tracer_bytes,
            wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        );
        let bind_group = |from: usize| {
            let resources = [
                params_buffer.as_entire_binding(),
                cell_buffers[from].as_entire_binding(),
                cell_buffers[1 - from].as_entire_binding(),
                partial.as_entire_binding(),
                control.as_entire_binding(),
                tracer_buffer.as_entire_binding(),
                stats.as_entire_binding(),
                parcels.as_entire_binding(),
                landed.as_entire_binding(),
            ];
            let entries: Vec<wgpu::BindGroupEntry> = resources
                .into_iter()
                .enumerate()
                .map(|(binding, resource)| wgpu::BindGroupEntry {
                    binding: binding as u32,
                    resource,
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shallow water"),
                layout: &layout,
                entries: &entries,
            })
        };
        let bind_groups = [bind_group(0), bind_group(1)];
        let queue = &gpu.queue;
        queue.write_buffer(
            &params_buffer,
            0,
            &params_bytes(&params, &jet, groups, tracer_count),
        );
        queue.write_buffer(&cell_buffers[0], 0, &cells_bytes(cells));
        queue.write_buffer(&tracer_buffer, 0, &tracers_bytes(tracers));
        Self {
            fastest: pipeline("fastest_partial"),
            plan: pipeline("plan_step"),
            update: pipeline("update_cells"),
            stats_pass: pipeline("stats_partial"),
            fly: pipeline("fly_parcels"),
            parcel_count,
            parcel_groups: parcel_count.div_ceil(SHALLOW_WATER_WORKGROUP),
            parcels,
            cells: cell_buffers,
            bind_groups,
            control,
            tracers: tracer_buffer,
            stats,
            readback,
            readback_state: MapState::new(),
            pending: false,
            latest_tracers: tracers.to_vec(),
            latest_stats: Stats::default(),
            time,
            params,
            groups,
            tracer_count,
            _params: params_buffer,
            _partial: partial,
            _landed: landed,
            gpu,
        }
    }

    /// The device's name and backend.
    pub fn describe(&self) -> String {
        self.gpu.describe()
    }

    /// Whether the device has been lost or has reported an error.
    pub fn has_failed(&self) -> bool {
        self.gpu.has_failed()
    }

    /// The grid's parameters.
    pub fn params(&self) -> &Params {
        &self.params
    }

    /// The buffer that holds the water between advances, `[h, qx, qy, z]` a cell as
    /// `vec4<f32>`s, row by row: for the renderer to draw from.
    pub fn surface_buffer(&self) -> Buffer {
        self.cells[0].clone()
    }

    /// The buffer that holds the falling sheet's parcels, [`Parcel::to_floats`] each, for the
    /// renderer to draw from: each row's slots in turn, row by row. `None` without a brink.
    pub fn parcel_buffer(&self) -> Option<Buffer> {
        (self.parcel_count > 0).then(|| self.parcels.clone())
    }

    /// The tracers as last read back.
    pub fn tracers(&self) -> &[Tracer] {
        &self.latest_tracers
    }

    /// The panel's figures as last read back.
    pub fn stats(&self) -> Stats {
        self.latest_stats
    }

    /// The simulated time of the water, `s`, as of the last advance collected.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// Whether an advance is on the GPU and not yet collected.
    pub fn is_pending(&self) -> bool {
        self.pending
    }

    /// Replace the tracers (as many as at the start): before the next advance, between advances.
    /// Ignored while one is pending.
    pub fn set_tracers(&mut self, tracers: &[Tracer]) {
        if self.pending {
            return;
        }
        let count = (tracers.len() as u32).min(self.tracer_count) as usize;
        self.gpu
            .queue
            .write_buffer(&self.tracers, 0, &tracers_bytes(&tracers[..count]));
        self.latest_tracers[..count].copy_from_slice(&tracers[..count]);
    }

    /// Queue an advance of `duration` seconds in at most `budget` steps ([`even_budget`]), and the
    /// copy back. Does nothing while an earlier advance is still pending.
    pub fn submit(&mut self, duration: f32, budget: u32) {
        if self.pending {
            return;
        }
        let queue = &self.gpu.queue;
        queue.write_buffer(
            &self.control,
            0,
            &control_bytes(duration)[..CONTROL_FRESH_BYTES],
        );
        let device = self.gpu.wgpu();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("shallow water"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("shallow water"),
                timestamp_writes: None,
            });
            pass.set_bind_group(0, &self.bind_groups[0], &[]);
            pass.set_pipeline(&self.fastest);
            pass.dispatch_workgroups(self.groups, 1, 1);
            let mut current = 0;
            for _ in 0..even_budget(budget) {
                pass.set_bind_group(0, &self.bind_groups[current], &[]);
                pass.set_pipeline(&self.plan);
                pass.dispatch_workgroups(1, 1, 1);
                if self.parcel_groups > 0 {
                    pass.set_pipeline(&self.fly);
                    pass.dispatch_workgroups(self.parcel_groups, 1, 1);
                }
                pass.set_pipeline(&self.update);
                pass.dispatch_workgroups(self.groups, 1, 1);
                current = 1 - current;
            }
            debug_assert_eq!(current, 0);
            pass.set_bind_group(0, &self.bind_groups[0], &[]);
            pass.set_pipeline(&self.stats_pass);
            pass.dispatch_workgroups(self.groups, 1, 1);
        }
        let stats_bytes = u64::from(self.groups) * STATS_BYTES;
        let tracer_bytes = u64::from(self.tracer_count.max(1)) * TRACER_BYTES;
        encoder.copy_buffer_to_buffer(&self.control, 0, &self.readback, 0, CONTROL_BYTES);
        encoder.copy_buffer_to_buffer(&self.stats, 0, &self.readback, CONTROL_BYTES, stats_bytes);
        encoder.copy_buffer_to_buffer(
            &self.tracers,
            0,
            &self.readback,
            CONTROL_BYTES + stats_bytes,
            tracer_bytes,
        );
        queue.submit([encoder.finish()]);
        map_async(
            &self.readback,
            CONTROL_BYTES + stats_bytes + tracer_bytes,
            &self.readback_state,
        );
        self.pending = true;
    }

    /// The pending advance's outcome, if the GPU has finished it, with [`tracers`](Self::tracers),
    /// [`stats`](Self::stats) and [`time`](Self::time) brought up to it. `None` while it is still
    /// running, or if nothing is pending. Does not wait.
    pub fn collect(&mut self) -> Option<Advanced> {
        if !self.pending {
            return None;
        }
        self.gpu.wgpu().poll(wgpu::Maintain::Poll);
        if !matches!(self.readback_state.get(), Mapping::Ready) {
            return None;
        }
        let stats_bytes = u64::from(self.groups) * STATS_BYTES;
        let tracer_bytes = u64::from(self.tracer_count.max(1)) * TRACER_BYTES;
        let length = CONTROL_BYTES + stats_bytes + tracer_bytes;
        let bytes = {
            let view = self.readback.slice(..length).get_mapped_range();
            view.to_vec()
        };
        self.readback.unmap();
        self.readback_state.set(Mapping::Idle);
        self.pending = false;
        let control = &bytes[..CONTROL_BYTES as usize];
        let words = floats(control);
        let advanced = Advanced {
            steps: u32::from_le_bytes([control[12], control[13], control[14], control[15]]),
            elapsed: words[2],
            left: words[1],
            last_dt: words[4],
        };
        let stats_end = (CONTROL_BYTES + stats_bytes) as usize;
        self.latest_stats = floats(&bytes[CONTROL_BYTES as usize..stats_end])
            .chunks_exact(4)
            .map(Stats::from_floats)
            .fold(Stats::default(), combine);
        let tracer_floats = floats(&bytes[stats_end..]);
        for (tracer, values) in self
            .latest_tracers
            .iter_mut()
            .zip(tracer_floats.chunks_exact(8))
        {
            *tracer = Tracer::from_floats(values);
        }
        self.time += f64::from(advanced.elapsed);
        Some(advanced)
    }

    /// [`submit`](Self::submit) and wait for the outcome. For tests and tools: the app collects
    /// without waiting.
    pub fn advance(&mut self, duration: f32, budget: u32) -> Advanced {
        self.submit(duration, budget);
        loop {
            self.gpu.wgpu().poll(wgpu::Maintain::Wait);
            if let Some(advanced) = self.collect() {
                return advanced;
            }
        }
    }

    /// The cells as they are now, copied back, waiting for any advance in flight. For tests and
    /// tools: `16` bytes a cell.
    pub fn read_cells(&mut self) -> Vec<Cell4> {
        self.wait();
        self.read_floats(&self.cells[0], self.params.count() as u64 * 16)
            .chunks_exact(4)
            .map(|v| [v[0], v[1], v[2], v[3]])
            .collect()
    }

    /// The falling sheet's parcels as they are now, as [`read_cells`](Self::read_cells) reads the
    /// cells. None without a brink.
    pub fn read_parcels(&mut self) -> Vec<Parcel> {
        self.wait();
        let count = self.parcel_count as usize;
        self.read_floats(&self.parcels, count.max(1) as u64 * PARCEL_BYTES)
            .chunks_exact(8)
            .take(count)
            .map(Parcel::from_floats)
            .collect()
    }

    /// Replace the first of the falling sheet's parcels. For tests and tools.
    pub fn write_parcels(&mut self, parcels: &[Parcel]) {
        assert!(parcels.len() <= self.parcel_count as usize);
        self.wait();
        let bytes: Vec<u8> = parcels
            .iter()
            .flat_map(|p| p.to_floats().into_iter().flat_map(f32::to_le_bytes))
            .collect();
        self.gpu.queue.write_buffer(&self.parcels, 0, &bytes);
    }

    /// Wait for any advance in flight, and collect it.
    fn wait(&mut self) {
        while self.pending {
            self.gpu.wgpu().poll(wgpu::Maintain::Wait);
            self.collect();
        }
    }

    /// The first `length` bytes of `buffer`, copied back, waiting.
    fn read_floats(&self, buffer: &wgpu::Buffer, length: u64) -> Vec<f32> {
        let device = self.gpu.wgpu();
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shallow water copy back"),
            size: length,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("shallow water copy back"),
        });
        encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, length);
        self.gpu.queue.submit([encoder.finish()]);
        let state = MapState::new();
        map_async(&staging, length, &state);
        loop {
            device.poll(wgpu::Maintain::Wait);
            match state.get() {
                Mapping::Ready => break,
                Mapping::Idle => panic!("the water could not be read back"),
                Mapping::Pending => {}
            }
        }
        let values = {
            let view = staging.slice(..length).get_mapped_range();
            floats(&view)
        };
        staging.unmap();
        values
    }
}

#[cfg(test)]
#[path = "../../tst/compute/shallow_water_tests.rs"]
mod tests;

/// The tests that open a GPU: see the `gpu-tests` feature in `Cargo.toml`.
#[cfg(all(test, feature = "gpu-tests"))]
#[path = "../../tst/compute/shallow_water_gpu_tests.rs"]
mod gpu_tests;
