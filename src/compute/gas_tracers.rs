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
//! [`GpuGasTracers::submit`] queues the passes after the gas's own steps, so they read the fields
//! those steps left. The smoke moves by the steps the gas took (none while it is paused); the
//! flow lines are traced afresh each frame from the rake, through the flow averaged over time or
//! through the gas as it is now. In a turbulent wake the gas now is different every frame, and so is
//! every line downstream of where it changed; the average is what holds still.

use bevy::render::render_resource::Buffer;

use crate::compute::device::GpuDevice;
use crate::compute::lattice_boltzmann::{read_back, GpuGas};
use crate::fluid::gas_twin::GasParams;
use crate::fluid::lattice_boltzmann_3d::Jet;

/// The kernels' source.
pub const TRACER_SHADER: &str = include_str!("gas_tracers.wgsl");

/// The kernels' workgroup size: `WORKGROUP` in the shader.
const TRACER_WORKGROUP: u32 = 64; // ALGORITHM CONSTANT: the shader's workgroup
/// The uniform's size: `Params` in the shader.
const PARAMS_BYTES: u64 = 96; // ALGORITHM CONSTANT: the shader's layout
/// The most workgroups a dispatch may have along one side: WebGPU's default
/// `maxComputeWorkgroupsPerDimension`.
const MAX_GROUPS: u32 = 65_535; // ALGORITHM CONSTANT: WebGPU's default limit
/// The golden ratio's fraction in 32 bits: `GOLDEN` in the shader.
const GOLDEN: u32 = 0x9e37_79b9; // ALGORITHM CONSTANT: spreads the smoke evenly over the rake
/// How fast the average forgets its start: each frame counts this many times its share of the run
/// so far, so the average weighs a moment by how late it came.
const MEAN_RECENCY: f32 = 2.0; // ALGORITHM CONSTANT: leaving out the start-up
/// A segment: `Segment` in the shader, two `vec4<f32>`s.
pub const SEGMENT_BYTES: u64 = 32; // ALGORITHM CONSTANT: the shader's layout

/// Where the smoke comes from and how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TracerSetup {
    /// Smoke particles.
    pub particles: u32,
    /// Bands the smoke is shaded in across the rake. It is released everywhere along it.
    pub bands: u32,
    /// Flow lines.
    pub lines: u32,
    /// Points along each line.
    pub points: u32,
    /// A particle's life, in steps.
    pub life_steps: f32,
    /// A streak's length, in steps of the gas's travel.
    pub streak_steps: f32,
    /// How far back the average flow the lines follow reaches, in steps.
    pub mean_steps: f32,
    /// The wind, nodes a step: how far the smoke has come at the start.
    pub wind: f32,
}

/// The jets' exhaust: how it is released from their exits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExhaustSetup {
    /// Its particles, over all the jets.
    pub particles: u32,
    /// A particle's life, in steps.
    pub life_steps: f32,
}

/// The exhaust's pass and its streaks.
struct Exhaust {
    setup: ExhaustSetup,
    pass: wgpu::ComputePipeline,
    bind_group: wgpu::BindGroup,
    segments: Buffer,
}

/// The rake the smoke and the lines start from, at the inlet, one layer of the gas: `y` from and
/// to, and its height `z`, in nodes. Moved with the slice.
pub type Rake = [f32; 3];

/// The smoke and the lines on the GPU.
pub struct GpuGasTracers {
    gpu: GpuDevice,
    setup: TracerSetup,
    size: [u32; 4],
    sides: [u32; 3],
    params: wgpu::Buffer,
    smoke_pass: wgpu::ComputePipeline,
    line_pass: wgpu::ComputePipeline,
    mean_pass: wgpu::ComputePipeline,
    /// The average's workgroups, across and down.
    mean_dispatch: [u32; 2],
    /// The steps averaged so far.
    averaged_steps: u64,
    bind_group: wgpu::BindGroup,
    exhaust: Option<Exhaust>,
    smoke_segments: Buffer,
    line_segments: Buffer,
    /// The rake's height at the last submission: the smoke is moved by what it has changed.
    height: f32,
    /// The gas's average velocity at each node.
    mean: wgpu::Buffer,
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
                entry(6, write),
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
        // As many nodes as the gas, if there are lines to follow it.
        let mean = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gas average flow"),
            size: 16
                * if setup.lines > 0 {
                    u64::from(size[3])
                } else {
                    1
                },
            usage: storage,
            mapped_at_creation: false,
        });
        let groups = size[3].div_ceil(TRACER_WORKGROUP);
        let across = groups.clamp(1, MAX_GROUPS);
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
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: mean.as_entire_binding(),
                },
            ],
        });
        Self {
            smoke_pass: pipeline("advect_smoke"),
            line_pass: pipeline("trace_lines"),
            mean_pass: pipeline("average_flow"),
            mean_dispatch: [across, groups.div_ceil(across)],
            averaged_steps: 0,
            gpu,
            setup: TracerSetup { particles, ..setup },
            size,
            sides: [params.ends, params.banks, params.lids],
            params: params_buffer,
            bind_group,
            exhaust: None,
            smoke_segments,
            line_segments,
            height: rake[2],
            mean,
            _smoke: smoke,
        }
    }

    /// With `setup`'s exhaust blown from `jets` into `gas`, the gas these tracers were made on. None
    /// if there is no jet or no particle. It starts unseen, each particle released in its turn.
    pub fn with_exhaust(mut self, gas: &GpuGas, jets: &[Jet], setup: ExhaustSetup) -> Self {
        if jets.is_empty() || setup.particles == 0 {
            return self;
        }
        let device = self.gpu.wgpu();
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gas exhaust"),
            source: wgpu::ShaderSource::Wgsl(TRACER_SHADER.into()),
        });
        let uniform = wgpu::BufferBindingType::Uniform;
        let storage = |read_only| wgpu::BufferBindingType::Storage { read_only };
        let entries = [
            (0, uniform),
            (1, storage(true)),
            (2, storage(true)),
            (6, storage(false)),
            (7, storage(false)),
            (8, storage(false)),
            (9, storage(true)),
        ]
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gas exhaust"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("gas exhaust"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let usage = wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC;
        let made = |label: &'static str, floats: &[f32]| {
            let bytes: Vec<u8> = floats.iter().flat_map(|v| v.to_le_bytes()).collect();
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes.len() as u64,
                usage,
                mapped_at_creation: false,
            });
            self.gpu.queue.write_buffer(&buffer, 0, &bytes);
            buffer
        };
        let count = setup.particles;
        let start: Vec<f32> = (0..count)
            .flat_map(|i| {
                let age = (i as f32 + 0.5) / count as f32 * setup.life_steps;
                [-1.0, 0.0, 0.0, age]
            })
            .collect();
        let particles = made("gas exhaust", &start);
        let nozzles: Vec<f32> = jets
            .iter()
            .flat_map(|jet| {
                let ([x, y, z], [a, b, c]) = (jet.exit, jet.along);
                [x, y, z, jet.radius, a, b, c, jet.speed].map(|v| v as f32)
            })
            .collect();
        let nozzles = made("gas jets", &nozzles);
        let segments = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gas exhaust streaks"),
            size: u64::from(count) * SEGMENT_BYTES,
            usage,
            mapped_at_creation: false,
        });
        let (fields, nodes) = (gas.fields_buffer(), gas.nodes_buffer());
        let resources = [
            (0, self.params.as_entire_binding()),
            (1, fields.as_entire_binding()),
            (2, nodes.as_entire_binding()),
            // Not read here, but the kernels' velocity can be asked for it.
            (6, self.mean.as_entire_binding()),
            (7, particles.as_entire_binding()),
            (8, segments.as_entire_binding()),
            (9, nozzles.as_entire_binding()),
        ]
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gas exhaust"),
            layout: &layout,
            entries: &resources,
        });
        let pass = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("advect_exhaust"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: "advect_exhaust",
            compilation_options: Default::default(),
        });
        self.exhaust = Some(Exhaust {
            setup,
            pass,
            bind_group,
            segments,
        });
        self
    }

    /// The exhaust's streaks, a segment a particle, for drawing, and how many; `None` without jets.
    pub fn exhaust_buffer(&self) -> Option<(Buffer, u32)> {
        self.exhaust
            .as_ref()
            .map(|e| (e.segments.clone(), e.setup.particles))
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

    /// Queue the passes: the smoke moved by `steps` of the gas (`0` while it is paused), the average
    /// flow brought up to date, the lines traced from `rake` through that average if `averaged`, else
    /// through the gas as it is now. If the rake has been raised or lowered since the last call, the smoke
    /// already in the box is moved with it, so all of it shows the one layer; until the wind has
    /// blown it out (a crossing of the box), its sideways place is still from the layer it left.
    /// Call it after the gas's own submission.
    pub fn submit(&mut self, steps: u32, rake: Rake, averaged: bool) {
        let average = steps > 0 && self.setup.lines > 0;
        if average {
            self.averaged_steps += u64::from(steps);
        }
        // Nothing averaged yet: the gas as it is.
        let averaged = averaged && self.averaged_steps > 0;
        let raised = rake[2] - self.height;
        self.height = rake[2];
        let words = [
            self.size[0],
            self.size[1],
            self.size[2],
            self.size[3],
            self.sides[0],
            self.sides[1],
            self.sides[2],
            u32::from(averaged),
            self.setup.particles,
            self.setup.bands,
            self.setup.lines,
            self.mean_dispatch[0],
        ];
        let floats = [
            rake[0],
            rake[1],
            rake[2],
            raised,
            steps as f32,
            self.setup.life_steps,
            self.setup.streak_steps,
            self.setup.points as f32,
            mean_weight(steps, self.averaged_steps, self.setup.mean_steps),
            self.exhaust
                .as_ref()
                .map_or(0.0, |e| e.setup.particles as f32),
            self.exhaust.as_ref().map_or(0.0, |e| e.setup.life_steps),
            self.setup.wind,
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
            if let Some(exhaust) = &self.exhaust {
                pass.set_bind_group(0, &exhaust.bind_group, &[]);
                pass.set_pipeline(&exhaust.pass);
                let groups = exhaust.setup.particles.div_ceil(TRACER_WORKGROUP);
                pass.dispatch_workgroups(groups, 1, 1);
                pass.set_bind_group(0, &self.bind_group, &[]);
            }
            if average {
                pass.set_pipeline(&self.mean_pass);
                pass.dispatch_workgroups(self.mean_dispatch[0], self.mean_dispatch[1], 1);
            }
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

    /// The exhaust's streaks, copied back, waiting; none without jets. For tests and tools.
    pub fn read_exhaust(&self) -> Vec<[f32; 8]> {
        self.exhaust.as_ref().map_or_else(Vec::new, |e| {
            segments_of(read_back(
                &self.gpu,
                &e.segments,
                u64::from(e.setup.particles) * SEGMENT_BYTES,
            ))
        })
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

/// How much the gas now counts for in its average, after `steps` more of the `averaged` in all: a
/// share that favours the late over the early ([`MEAN_RECENCY`]) until the run is long, then what
/// makes the average reach `window` steps back.
fn mean_weight(steps: u32, averaged: u64, window: f32) -> f32 {
    let share = (MEAN_RECENCY / averaged.max(1) as f32).max(1.0 / window.max(1.0));
    (steps as f32 * share).min(1.0)
}

/// Where along the rake particle `i` is released, in `[0, 1)`: `release_at` in the shader.
fn release_at(i: u32) -> f32 {
    (i.wrapping_mul(GOLDEN) >> 8) as f32 / 16_777_216.0
}

/// The smoke at the start: each particle at its own place along the rake and at an age, the ages
/// spread evenly over a life, carried that far downwind at the wind's speed: a straight guess the
/// first frames correct. One old enough to have left the box waits out of sight (`x` below `0`)
/// for its next release.
pub fn initial_smoke(setup: TracerSetup, rake: Rake, params: &GasParams) -> Vec<[f32; 4]> {
    let particles = setup.particles.max(1);
    let reach = params.size[0] as f32 - 2.0;
    (0..particles)
        .map(|i| {
            let age = (i as f32 + 0.5) / particles as f32 * setup.life_steps;
            let x = 1.0 + setup.wind * age;
            [
                if x < reach { x } else { -1.0 },
                rake[0] + (rake[1] - rake[0]) * release_at(i),
                rake[2],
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
