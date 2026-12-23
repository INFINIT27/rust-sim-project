//! Smoke and flow lines through the gas on the GPU: [`GpuGasTracers`] runs `gas_tracers.wgsl`
//! over the fields [`GpuGas`] writes, and leaves its streaks and lines in buffers the renderer
//! draws (`render::gas`). Nothing comes back to the CPU.
//!
//! These are particles, not the gas: they have no `f64` solver or twin to be held to, only the
//! rules they follow, which the GPU tests check on a gas whose flow is known (see
//! `src/compute/README.md` on particle simulations).
//!
//! # A frame's work
//!
//! [`GpuGasTracers::submit`] queues both passes after the gas's own steps, so they read the fields
//! those steps left. The smoke moves by the steps the gas took (none while it is paused); the
//! flow lines are traced afresh each frame from the rake.

use bevy::render::render_resource::Buffer;

use crate::compute::device::GpuDevice;
use crate::compute::lattice_boltzmann::{read_back, GpuGas};
use crate::fluid::gas_twin::GasParams;

/// The kernels' source.
pub const TRACER_SHADER: &str = include_str!("gas_tracers.wgsl");

/// The kernels' workgroup size: `WORKGROUP` in the shader.
const TRACER_WORKGROUP: u32 = 64; // ALGORITHM CONSTANT: the shader's workgroup
/// The uniform's size: `Params` in the shader.
const PARAMS_BYTES: u64 = 80;
/// A segment: `Segment` in the shader, two `vec4<f32>`s.
pub const SEGMENT_BYTES: u64 = 32;

/// Where the smoke comes from and how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TracerSetup {
    /// Smoke particles.
    pub particles: u32,
    /// Emitters across the rake, and rows of them.
    pub emitters: [u32; 2],
    /// Flow lines.
    pub lines: u32,
    /// Points along each line.
    pub points: u32,
    /// A particle's life, in steps.
    pub life_steps: f32,
    /// A streak's length, in steps of the gas's travel.
    pub streak_steps: f32,
    /// The wind, nodes a step: how far the smoke has come at the start.
    pub wind: f32,
}

/// The rake the smoke and the lines start from, at the inlet: `y` from and to, `z` from and to,
/// in nodes. Moved with the slice.
pub type Rake = [f32; 4];

/// The smoke and the lines on the GPU.
pub struct GpuGasTracers {
    gpu: GpuDevice,
    setup: TracerSetup,
    size: [u32; 4],
    sides: [u32; 3],
    params: wgpu::Buffer,
    smoke_pass: wgpu::ComputePipeline,
    line_pass: wgpu::ComputePipeline,
    bind_group: wgpu::BindGroup,
    smoke_segments: Buffer,
    line_segments: Buffer,
    frame: u32,
    _smoke: wgpu::Buffer,
}

impl GpuGasTracers {
    /// Smoke and lines through `gas`, whose grid `params` describes, as `setup` asks; the smoke
    /// spread along its paths from the rake as if it had been released for a whole life, so the
    /// box starts full.
    pub fn new(
        gpu: GpuDevice,
        gas: &GpuGas,
        params: &GasParams,
        setup: TracerSetup,
        rake: Rake,
    ) -> Self {
        let device = gpu.wgpu();
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gas tracers"),
            source: wgpu::ShaderSource::Wgsl(TRACER_SHADER.into()),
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
            label: Some("gas tracers"),
            entries: &[
                entry(0, wgpu::BufferBindingType::Uniform),
                entry(1, read),
                entry(2, read),
                entry(3, write),
                entry(4, write),
                entry(5, write),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("gas tracers"),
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
        let size = [
            params.size[0],
            params.size[1],
            params.size[2],
            params.count() as u32,
        ];
        let particles = setup.particles.max(1);
        let smoke_state = initial_smoke(setup, rake, params);
        let storage = wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC;
        let smoke = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gas smoke"),
            size: u64::from(particles) * 16,
            usage: storage,
            mapped_at_creation: false,
        });
        let bytes: Vec<u8> = smoke_state
            .iter()
            .flat_map(|p| p.iter().flat_map(|v| v.to_le_bytes()))
            .collect();
        gpu.queue.write_buffer(&smoke, 0, &bytes);
        // Bevy's buffers, so the renderer can draw them where they are.
        let segments = |label: &'static str, count: u64| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: count.max(1) * SEGMENT_BYTES,
                usage: storage,
                mapped_at_creation: false,
            })
        };
        let smoke_segments = segments("gas smoke streaks", u64::from(particles));
        let line_segments = segments(
            "gas flow lines",
            u64::from(setup.lines) * u64::from(setup.points.saturating_sub(1)),
        );
        let params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gas tracer params"),
            size: PARAMS_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fields = gas.fields_buffer();
        let nodes = gas.nodes_buffer();
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gas tracers"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: fields.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: nodes.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: smoke.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: smoke_segments.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: line_segments.as_entire_binding(),
                },
            ],
        });
        Self {
            smoke_pass: pipeline("advect_smoke"),
            line_pass: pipeline("trace_lines"),
            gpu,
            setup: TracerSetup { particles, ..setup },
            size,
            sides: [params.ends, params.banks, params.lids],
            params: params_buffer,
            bind_group,
            smoke_segments,
            line_segments,
            frame: 0,
            _smoke: smoke,
        }
    }

    /// The smoke's streaks, a segment a particle, for drawing.
    pub fn smoke_buffer(&self) -> Buffer {
        self.smoke_segments.clone()
    }

    /// The flow lines' segments, `points − 1` a line, for drawing.
    pub fn line_buffer(&self) -> Buffer {
        self.line_segments.clone()
    }

    /// How it was set up.
    pub fn setup(&self) -> TracerSetup {
        self.setup
    }

    /// Queue both passes: the smoke moved by `steps` of the gas (`0` while it is paused), the lines
    /// traced from `rake`. Call it after the gas's own submission.
    pub fn submit(&mut self, steps: u32, rake: Rake) {
        self.frame = self.frame.wrapping_add(1);
        let words = [
            self.size[0],
            self.size[1],
            self.size[2],
            self.size[3],
            self.sides[0],
            self.sides[1],
            self.sides[2],
            self.frame,
            self.setup.particles,
            self.setup.emitters[0].max(1),
            self.setup.emitters[1].max(1),
            self.setup.lines,
        ];
        let floats = [
            rake[0],
            rake[1],
            rake[2],
            rake[3],
            steps as f32,
            self.setup.life_steps,
            self.setup.streak_steps,
            self.setup.points as f32,
        ];
        let mut bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        bytes.extend(floats.iter().flat_map(|f| f.to_le_bytes()));
        debug_assert_eq!(bytes.len() as u64, PARAMS_BYTES);
        self.gpu.queue.write_buffer(&self.params, 0, &bytes);
        let device = self.gpu.wgpu();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("gas tracers"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("gas tracers"),
                timestamp_writes: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_pipeline(&self.smoke_pass);
            pass.dispatch_workgroups(self.setup.particles.div_ceil(TRACER_WORKGROUP), 1, 1);
            if self.setup.lines > 0 && self.setup.points > 1 {
                pass.set_pipeline(&self.line_pass);
                pass.dispatch_workgroups(self.setup.lines.div_ceil(TRACER_WORKGROUP), 1, 1);
            }
        }
        self.gpu.queue.submit([encoder.finish()]);
    }
}

impl GpuGasTracers {
    /// The smoke's streaks as they are now, copied back, waiting: `[start, finish]` a particle. For tests
    /// and tools.
    pub fn read_smoke(&self) -> Vec<[f32; 8]> {
        segments_of(read_back(
            &self.gpu,
            &self.smoke_segments,
            u64::from(self.setup.particles) * SEGMENT_BYTES,
        ))
    }

    /// The flow lines' segments, copied back, waiting. For tests and tools.
    pub fn read_lines(&self) -> Vec<[f32; 8]> {
        let count = u64::from(self.setup.lines) * u64::from(self.setup.points.saturating_sub(1));
        segments_of(read_back(
            &self.gpu,
            &self.line_segments,
            count * SEGMENT_BYTES,
        ))
    }
}

/// Floats eight at a time.
fn segments_of(floats: Vec<f32>) -> Vec<[f32; 8]> {
    floats
        .chunks_exact(8)
        .map(|s| std::array::from_fn(|k| s[k]))
        .collect()
}

/// The smoke at the start: particle `i` from emitter `i mod emitters`, at an age spread evenly over
/// a life, carried that far downwind at the wind's speed: a straight guess the first frames correct.
pub fn initial_smoke(setup: TracerSetup, rake: Rake, params: &GasParams) -> Vec<[f32; 4]> {
    let [across, rows] = setup.emitters.map(|e| e.max(1));
    let emitters = across * rows;
    let wind = setup.wind;
    let reach = params.size[0] as f32 - 2.0;
    (0..setup.particles.max(1))
        .map(|i| {
            let e = i % emitters;
            let (column, row) = (e % across, (e / across) % rows);
            let fy = (column as f32 + 0.5) / across as f32;
            let fz = (row as f32 + 0.5) / rows as f32;
            // Ages spread evenly over a life, the emitters' particles interleaved.
            let age = ((i / emitters) as f32 + 0.5)
                / (setup.particles.max(1) / emitters).max(1) as f32
                * setup.life_steps;
            [
                (1.0 + wind * age).min(reach),
                rake[0] + (rake[1] - rake[0]) * fy,
                rake[2] + (rake[3] - rake[2]) * fz,
                age,
            ]
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tst/compute/gas_tracers_tests.rs"]
mod tests;

/// The tests that open a GPU: see the `gpu-tests` feature in `Cargo.toml`.
#[cfg(all(test, feature = "gpu-tests"))]
#[path = "../../tst/compute/gas_tracers_gpu_tests.rs"]
mod gpu_tests;
