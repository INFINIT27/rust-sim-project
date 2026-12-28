//! The three-dimensional gas on the GPU: [`GpuGas`] runs `lattice_boltzmann.wgsl`, the
//! transcription of [`crate::fluid::gas_twin`].
//!
//! # A frame's work
//!
//! [`GpuGas::submit`] queues `steps` steps, two dispatches each (see the shader's header), and one
//! copy of the force history to a buffer the CPU can read: `16` bytes a step, the drag, lift and
//! side force the live numbers show and the shedding frequency is read from.
//! [`GpuGas::collect`] takes the copy when the GPU has finished, without waiting
//! ([`GpuGas::advance`] waits, for tests).
//!
//! # The gas stays on the GPU
//!
//! Two buffers of populations, `76` bytes a node each, never come back in the app. The views read
//! [`GpuGas::fields_buffer`], each node's `[u, ρ]` after the last step, where it is.
//! [`GpuGas::read_populations`] and [`GpuGas::read_fields`] copy back, waiting, for tests.
//!
//! # Agreement with the twin
//!
//! The kernels are the twin's functions, in the same order of operations, and
//! `tst/compute/lattice_boltzmann_gpu_tests.rs` holds the GPU to the twin. A GPU's square root and
//! division need not round as the CPU's do, the compiler may fuse a multiply and an add, and the
//! force is summed as a tree rather than in order, so the two agree to round-off.

use bevy::render::render_resource::Buffer;

use crate::compute::constants::GAS_WORKGROUP;
use crate::compute::device::GpuDevice;
use crate::compute::particles::{map_async, MapState, Mapping};
use crate::fluid::gas_twin::{GasTwin, SIDE_OPEN};
use crate::fluid::lattice_boltzmann_3d::DIRECTIONS;

/// The kernels' source.
pub const GAS_SHADER: &str = include_str!("lattice_boltzmann.wgsl");

/// The uniform's size: `Params` in the shader.
const PARAMS_BYTES: u64 = 48; // ALGORITHM CONSTANT: the shader's layout
/// A `vec4<f32>`.
const VEC4_BYTES: u64 = 16; // ALGORITHM CONSTANT: WGSL's vec4<f32>
/// A link: `Link` in the shader.
const LINK_BYTES: u64 = 24; // ALGORITHM CONSTANT: the shader's layout
/// The top bit of a node's word: the node is solid.
const SOLID_BIT: u32 = 0x8000_0000; // ALGORITHM CONSTANT: the top bit of a u32
/// The most workgroups a dispatch may have along one dimension (WebGPU's guaranteed minimum).
const DISPATCH_WIDTH: u32 = 65_535; // ALGORITHM CONSTANT: WebGPU's default limit

/// The bytes of `values`, little-endian.
fn bytes_of<T: Copy, const W: usize>(values: &[T], to: impl Fn(T) -> [u8; W]) -> Vec<u8> {
    values.iter().flat_map(|&v| to(v)).collect()
}

/// Floats from little-endian bytes.
fn floats(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect()
}

/// The workgroups `count` nodes take, and the dispatch that covers them: `[x, y]`, `x` at most
/// `DISPATCH_WIDTH`.
pub fn dispatch_of(count: usize) -> (u32, [u32; 2]) {
    let groups = count.div_ceil(GAS_WORKGROUP as usize) as u32;
    let width = groups.clamp(1, DISPATCH_WIDTH);
    (groups, [width, groups.div_ceil(width)])
}

/// The most nodes a device can hold: the population buffer, `19 × 4` bytes a node, must fit one
/// storage binding and one buffer.
pub fn max_nodes(limits: &wgpu::Limits) -> usize {
    let binding = u64::from(limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
    (binding / (DIRECTIONS as u64 * 4)) as usize
}

/// The gas on the GPU.
pub struct GpuGas {
    gpu: GpuDevice,
    count: usize,
    dispatch: [u32; 2],
    step_pass: wgpu::ComputePipeline,
    sum_pass: wgpu::ComputePipeline,
    /// The two population buffers; `current` holds the gas between submissions.
    populations: [wgpu::Buffer; 2],
    /// Bind group `b` reads `populations[b]` and writes the other.
    bind_groups: [wgpu::BindGroup; 2],
    current: usize,
    fields: Buffer,
    nodes: Buffer,
    history: wgpu::Buffer,
    /// How many steps' forces the history holds: the most one submission may take.
    capacity: u32,
    readback: wgpu::Buffer,
    readback_state: MapState,
    /// The steps of the submission in flight, or `None`.
    pending: Option<u32>,
    steps: u64,
    _buffers: Vec<wgpu::Buffer>,
}

impl GpuGas {
    /// The twin's gas, as it is, on `gpu`, for submissions of up to `capacity` steps.
    ///
    /// # Panics
    ///
    /// If the grid has more nodes than [`max_nodes`] allows on this device, or the shader's
    /// workgroup size is not [`GAS_WORKGROUP`]: mistakes in the caller or in this crate.
    pub fn new(gpu: GpuDevice, twin: &GasTwin, capacity: u32) -> Self {
        assert!(
            GAS_SHADER.contains(&format!("const WORKGROUP: u32 = {GAS_WORKGROUP}u;")),
            "lattice_boltzmann.wgsl's WORKGROUP must equal GAS_WORKGROUP"
        );
        let count = twin.params.count();
        assert!(
            count <= max_nodes(&gpu.wgpu().limits()),
            "{count} nodes are more than this GPU can hold"
        );
        let capacity = capacity.max(1);
        let device = gpu.wgpu();
        let (groups, dispatch) = dispatch_of(count);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gas"),
            source: wgpu::ShaderSource::Wgsl(GAS_SHADER.into()),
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
        let read = wgpu::BufferBindingType::Storage { read_only: true };
        let write = wgpu::BufferBindingType::Storage { read_only: false };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gas"),
            entries: &[
                entry(0, wgpu::BufferBindingType::Uniform),
                entry(1, read),
                entry(2, write),
                entry(3, read),
                entry(4, read),
                entry(5, read),
                entry(6, write),
                entry(7, write),
                entry(8, write),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("gas"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = |entry_point: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point,
                compilation_options: Default::default(),
            })
        };
        let usage = wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_SRC
            | wgpu::BufferUsages::COPY_DST;
        let made = |label: &'static str, bytes: &[u8], usage: wgpu::BufferUsages| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes.len() as u64,
                usage,
                mapped_at_creation: false,
            });
            gpu.queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        let p = &twin.params;
        let mut params = Vec::with_capacity(PARAMS_BYTES as usize);
        let words = [
            p.size[0],
            p.size[1],
            p.size[2],
            count as u32,
            p.ends,
            p.banks,
            p.lids,
            dispatch[0],
        ];
        params.extend(bytes_of(&words, u32::to_le_bytes));
        let values = [p.smagorinsky, p.outflow_density, 0.0, 0.0];
        params.extend(bytes_of(&values, f32::to_le_bytes));
        debug_assert_eq!(params.len() as u64, PARAMS_BYTES);
        let params_buffer = made(
            "gas params",
            &params,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let population_bytes = bytes_of(&twin.f, f32::to_le_bytes);
        let populations = [
            made("gas populations a", &population_bytes, usage),
            made("gas populations b", &population_bytes, usage),
        ];
        let node_words: Vec<u32> = (0..=count)
            .map(|k| {
                let solid = k < count && twin.solid[k] != 0;
                twin.link_start[k] | if solid { SOLID_BIT } else { 0 }
            })
            .collect();
        // Bevy's buffer, as the fields are, so the slice can tell the shape from the gas.
        let nodes = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gas nodes"),
            size: (node_words.len() * 4) as u64,
            usage,
            mapped_at_creation: false,
        });
        gpu.queue
            .write_buffer(&nodes, 0, &bytes_of(&node_words, u32::to_le_bytes));
        let link_bytes: Vec<u8> = twin
            .links
            .iter()
            .flat_map(|link| {
                let mut b = Vec::with_capacity(LINK_BYTES as usize);
                b.extend(link.toward.to_le_bytes());
                b.extend(link.q.to_le_bytes());
                b.extend(link.next.to_le_bytes());
                b.extend(link.after.to_le_bytes());
                b.extend(link.blow.to_le_bytes());
                b.extend(link.felt.to_le_bytes());
                b
            })
            .collect();
        let links = made("gas links", &link_bytes, usage);
        let rows = (p.size[1] * p.size[2]) as usize;
        let mut boundary: Vec<[f32; 4]> = if p.ends == SIDE_OPEN {
            twin.inflow.clone()
        } else {
            vec![[0.0; 4]; rows]
        };
        boundary.extend(twin.column_tau.iter().map(|&tau| [tau, 0.0, 0.0, 0.0]));
        let boundary_bytes: Vec<u8> = boundary
            .iter()
            .flat_map(|v| bytes_of(v, f32::to_le_bytes))
            .collect();
        let boundary = made("gas boundary", &boundary_bytes, usage);
        let field_bytes: Vec<u8> = twin
            .fields
            .iter()
            .flat_map(|v| bytes_of(v, f32::to_le_bytes))
            .collect();
        // Bevy's buffer, so the renderer can bind the fields where they are.
        let fields = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gas fields"),
            size: field_bytes.len() as u64,
            usage,
            mapped_at_creation: false,
        });
        gpu.queue.write_buffer(&fields, 0, &field_bytes);
        let partial = made(
            "gas partial forces",
            &vec![0u8; (u64::from(groups) * VEC4_BYTES) as usize],
            usage,
        );
        let history_bytes = (1 + u64::from(capacity)) * VEC4_BYTES;
        let history = made(
            "gas force history",
            &vec![0u8; history_bytes as usize],
            usage,
        );
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gas force readback"),
            size: history_bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = |from: usize| {
            let resources = [
                params_buffer.as_entire_binding(),
                populations[from].as_entire_binding(),
                populations[1 - from].as_entire_binding(),
                nodes.as_entire_binding(),
                links.as_entire_binding(),
                boundary.as_entire_binding(),
                fields.as_entire_binding(),
                partial.as_entire_binding(),
                history.as_entire_binding(),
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
                label: Some("gas"),
                layout: &layout,
                entries: &entries,
            })
        };
        let bind_groups = [bind_group(0), bind_group(1)];
        Self {
            step_pass: pipeline("step"),
            sum_pass: pipeline("sum_force"),
            count,
            dispatch,
            populations,
            bind_groups,
            current: 0,
            fields,
            nodes,
            history,
            capacity,
            readback,
            readback_state: MapState::new(),
            pending: None,
            steps: twin.steps,
            _buffers: vec![params_buffer, links, boundary, partial],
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

    /// Nodes on the grid.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Steps taken, as of the last submission (collected or not).
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// The most steps one submission takes.
    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    /// Each node's `[u_x, u_y, u_z, ρ]` after the last step, as `vec4<f32>`s, `x` fastest: for the
    /// views to read from.
    pub fn fields_buffer(&self) -> Buffer {
        self.fields.clone()
    }

    /// Each node's first link, its top bit set for a solid node, `nodes[k + 1]` one past its last:
    /// for the views to tell the shape from the gas.
    pub fn nodes_buffer(&self) -> Buffer {
        self.nodes.clone()
    }

    /// Whether a submission is on the GPU and not yet collected.
    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Queue `steps` steps (at most [`capacity`](Self::capacity)) and the copy back of their
    /// forces. Does nothing while an earlier submission is pending, or for `0` steps.
    pub fn submit(&mut self, steps: u32) {
        let steps = steps.min(self.capacity);
        if self.pending.is_some() || steps == 0 {
            return;
        }
        let queue = &self.gpu.queue;
        queue.write_buffer(&self.history, 0, &[0u8; VEC4_BYTES as usize]);
        let device = self.gpu.wgpu();
        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("gas") });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("gas"),
                timestamp_writes: None,
            });
            for _ in 0..steps {
                pass.set_bind_group(0, &self.bind_groups[self.current], &[]);
                pass.set_pipeline(&self.step_pass);
                pass.dispatch_workgroups(self.dispatch[0], self.dispatch[1], 1);
                pass.set_pipeline(&self.sum_pass);
                pass.dispatch_workgroups(1, 1, 1);
                self.current = 1 - self.current;
            }
        }
        let length = (1 + u64::from(steps)) * VEC4_BYTES;
        encoder.copy_buffer_to_buffer(&self.history, 0, &self.readback, 0, length);
        queue.submit([encoder.finish()]);
        map_async(&self.readback, length, &self.readback_state);
        self.pending = Some(steps);
        self.steps += u64::from(steps);
    }

    /// The pending submission's forces, one `[x, y, z, 0]` a step in order, if the GPU has
    /// finished. `None` while it is still running, or if nothing is pending. Does not wait.
    pub fn collect(&mut self) -> Option<Vec<[f32; 4]>> {
        let steps = self.pending?;
        self.gpu.wgpu().poll(wgpu::Maintain::Poll);
        if !matches!(self.readback_state.get(), Mapping::Ready) {
            return None;
        }
        let length = (1 + u64::from(steps)) * VEC4_BYTES;
        let values = {
            let view = self.readback.slice(..length).get_mapped_range();
            floats(&view)
        };
        self.readback.unmap();
        self.readback_state.set(Mapping::Idle);
        self.pending = None;
        Some(
            values[4..]
                .chunks_exact(4)
                .map(|v| [v[0], v[1], v[2], v[3]])
                .collect(),
        )
    }

    /// [`submit`](Self::submit) and wait for the forces. For tests and tools.
    pub fn advance(&mut self, steps: u32) -> Vec<[f32; 4]> {
        self.submit(steps);
        self.wait().unwrap_or_default()
    }

    /// The populations as they are now (shifted, `f[i N + k]`), copied back, waiting for any
    /// submission in flight. For tests and tools.
    pub fn read_populations(&mut self) -> Vec<f32> {
        self.wait();
        let length = (DIRECTIONS * self.count * 4) as u64;
        self.read_floats(&self.populations[self.current], length)
    }

    /// Each node's `[u, ρ]` after the last step, copied back, waiting. For tests and tools.
    pub fn read_fields(&mut self) -> Vec<[f32; 4]> {
        self.wait();
        self.read_floats(&self.fields, self.count as u64 * VEC4_BYTES)
            .chunks_exact(4)
            .map(|v| [v[0], v[1], v[2], v[3]])
            .collect()
    }

    /// Wait for any submission in flight; its forces.
    fn wait(&mut self) -> Option<Vec<[f32; 4]>> {
        while self.pending.is_some() {
            self.gpu.wgpu().poll(wgpu::Maintain::Wait);
            if let Some(forces) = self.collect() {
                return Some(forces);
            }
        }
        None
    }

    /// The first `length` bytes of `buffer`, copied back, waiting.
    fn read_floats(&self, buffer: &wgpu::Buffer, length: u64) -> Vec<f32> {
        read_back(&self.gpu, buffer, length)
    }
}

/// The first `length` bytes of `buffer` on `gpu`, as floats, copied back, waiting. For tests and
/// tools.
pub fn read_back(gpu: &GpuDevice, buffer: &wgpu::Buffer, length: u64) -> Vec<f32> {
    {
        let device = gpu.wgpu();
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gas copy back"),
            size: length,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("gas copy back"),
        });
        encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, length);
        gpu.queue.submit([encoder.finish()]);
        let state = MapState::new();
        map_async(&staging, length, &state);
        loop {
            device.poll(wgpu::Maintain::Wait);
            match state.get() {
                Mapping::Ready => break,
                Mapping::Idle => panic!("the gas could not be read back"),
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
#[path = "../../tst/compute/lattice_boltzmann_tests.rs"]
mod tests;

/// The tests that open a GPU: see the `gpu-tests` feature in `Cargo.toml`.
#[cfg(all(test, feature = "gpu-tests"))]
#[path = "../../tst/compute/lattice_boltzmann_gpu_tests.rs"]
mod gpu_tests;
