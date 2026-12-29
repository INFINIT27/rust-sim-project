//! A tokamak's ions on the GPU: [`GpuPlasma`] runs `plasma_ions.wgsl` over groups of them, each ion on
//! its own orbit in the plasma's field, and leaves their trails in buffers a renderer can draw.
//! Nothing comes back to the CPU.
//!
//! # What is and is not simulated
//!
//! Each ion is followed exactly, gyration and all, by Boris's step in the field of an
//! [`Equilibrium`](crate::physics_utils::plasma::equilibrium::Equilibrium): so what holds it, how it drifts,
//! and whether it is turned back as it nears the machine's middle all come out of the force on it. The
//! ions do not feel each other, and do not change the field. Over the microseconds this can show that
//! is close to true: at these temperatures an ion goes round the machine many times before collisions
//! turn it.
//!
//! No `f64` twin, as every particle simulation here (`src/compute/README.md`): the GPU tests hold single
//! orbits to the `f64` ones of [`crate::physics_utils::plasma::orbit`], and the crowd to what must be kept.
//!
//! # Reactions
//!
//! Two groups with the same `seed`, `count` and `life_steps`, the places of their `births` in the same
//! order, and one of them `opposite`, are the two products of the same reactions: born together, at
//! one place, in opposite directions. A group with a life starts with none in flight and fills over
//! the first one.

use bevy::render::render_resource::Buffer;

use crate::compute::constants::{GPU_WORKGROUP_SIZE, MAX_PLASMA_IONS};
use crate::compute::device::GpuDevice;
use crate::compute::gas_tracers::SEGMENT_BYTES;
use crate::compute::lattice_boltzmann::read_back;
use crate::physics_utils::plasma::tables::FieldTable;

/// The kernels' source.
pub const PLASMA_SHADER: &str = include_str!("plasma_ions.wgsl");

/// The uniform's size: `Params` in the shader.
const PARAMS_BYTES: u64 = 128; // ALGORITHM CONSTANT: the shader's layout
/// An ion's size: `Ion` in the shader.
const ION_BYTES: u64 = 48; // ALGORITHM CONSTANT: the shader's layout
/// `THERMAL`, `OPPOSITE` and `CONFINED` in the shader.
const THERMAL: u32 = 1; // ALGORITHM CONSTANT: a bit
const OPPOSITE: u32 = 2; // ALGORITHM CONSTANT: a bit
const CONFINED: u32 = 4; // ALGORITHM CONSTANT: a bit

/// Many particles of one kind.
#[derive(Clone, Debug, PartialEq)]
pub struct IonGroup {
    /// How many.
    pub count: u32,
    /// Their charge over their mass, in C/kg: `0` for neutrons, which fly straight.
    pub charge_per_mass: f64,
    /// Where they may be born, one as likely as another: `R`, `Z` and a speed.
    pub births: Vec<[f32; 3]>,
    /// How far round one of the parts of the ring that are alike each of those is, in radians. Empty: they are born anywhere round it.
    pub around: Vec<f32>,
    /// Whether the births' speed is the spread of a hot gas along each axis, `√(T/m)`. If not, it is
    /// the speed of every one.
    pub thermal: bool,
    /// How long each lives, in steps, before another takes its place, lost or not. `0`: until it is
    /// lost, and then at once.
    pub life_steps: u32,
    /// Whether it is lost on leaving the plasma. If not, on leaving the field's table.
    pub confined: bool,
    /// Whether it goes the opposite way to the same draw in a group that is not.
    pub opposite: bool,
    /// Which random numbers it draws.
    pub seed: u32,
    /// Steps between the points of its trail.
    pub sample_steps: u32,
    /// Points in its trail: at least `2`.
    pub trail_points: u32,
    /// The speed whose segments carry the number `1`. `0`: they carry an ion's speed over what it will be once warm,
    /// `1` for all but those that came in cold ([`GpuPlasma::set_cold`]).
    pub unit_speed_m_s: f64,
}

impl IonGroup {
    /// Segments in one ion's trail.
    pub fn segments(&self) -> u32 {
        self.trail_points.saturating_sub(1)
    }

    /// Why it cannot be run, if it cannot.
    fn problem(&self) -> Option<&'static str> {
        let speeds = self.births.iter().flatten().all(|v| v.is_finite());
        if self.count == 0 || self.count > MAX_PLASMA_IONS {
            Some("the number of ions is out of range")
        } else if self.births.is_empty() || !speeds {
            Some("there is nowhere for the ions to be born")
        } else if !self.around.is_empty() && self.around.len() != self.births.len() {
            Some("each place to be born needs its place round the ring")
        } else if self.sample_steps == 0 || self.trail_points < 2 {
            Some("a trail needs at least two points, a step or more apart")
        } else if !self.charge_per_mass.is_finite() || !self.unit_speed_m_s.is_finite() {
            Some("an ion's charge, mass or speed is not a number")
        } else {
            None
        }
    }
}

/// An ion as it is on the GPU.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IonState {
    /// Its place, half a step ahead of its velocity.
    pub position_m: [f32; 3],
    /// Steps since its life began.
    pub age: u32,
    /// Its velocity; nothing when it is gone.
    pub velocity_m_s: [f32; 3],
    /// How many times it has been born.
    pub births: u32,
    /// Its speed over what it will be once warm: `1` but for one that came in cold, `0` when it is gone.
    pub warmth: f32,
}

/// One group's buffers.
struct Group {
    setup: IonGroup,
    /// How many are let be born.
    active: u32,
    /// What the next steps multiply every speed by first.
    warming: f64,
    /// Where those newly let be born come in.
    cloud: [f32; 4],
    /// How cold those are, and how long they stay so.
    cold: [f32; 4],
    /// How fast the plasma turns, and how fast those in flight were last made to.
    turning: [f64; 2],
    places: wgpu::Buffer,
    params: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    ions: wgpu::Buffer,
    segments: Buffer,
}

/// Groups of ions in one field. See the module docs.
pub struct GpuPlasma {
    gpu: GpuDevice,
    table: wgpu::Buffer,
    push: wgpu::ComputePipeline,
    draw: wgpu::ComputePipeline,
    groups: Vec<Group>,
    size: [u32; 2],
    grid: [f32; 4],
    round: [u32; 2],
    step_s: f64,
    taken: u64,
}

/// `values`' bytes.
fn bytes_of(values: impl IntoIterator<Item = f32>) -> Vec<u8> {
    values.into_iter().flat_map(f32::to_le_bytes).collect()
}

/// `births` as the shader reads them.
fn place_bytes(births: &[[f32; 3]], around: &[f32]) -> Vec<u8> {
    let around = around.iter().copied().chain(std::iter::repeat(0.0));
    bytes_of(
        births
            .iter()
            .zip(around)
            .flat_map(|(b, at)| [b[0], b[1], b[2], at]),
    )
}

/// How far round one of the `alike` parts of the ring each of `count` places is that may be anywhere in it: each a golden section on from the last, which leaves no gap for any number of them.
fn anywhere(count: usize, alike: usize) -> Vec<f32> {
    let part = std::f64::consts::TAU / alike.max(1) as f64;
    let golden = 0.5 * (5.0_f64.sqrt() - 1.0);
    (0..count)
        .map(|k| (part * (k as f64 * golden).fract()) as f32)
        .collect()
}

/// `field`'s corner and spacing, as the shader reads them.
fn grid_of(field: &FieldTable) -> [f32; 4] {
    let ([r, z], [across, up]) = (field.corner_m, field.spacing_m);
    [r, z, across, up].map(|v| v as f32)
}

impl GpuPlasma {
    /// `groups` in `field`, to be moved `step_s` at a time
    /// ([`orbit::step_s`](crate::physics_utils::plasma::orbit::step_s)).
    ///
    /// # Errors
    ///
    /// Why, if a group cannot be run or needs more memory than the device allows one buffer.
    pub fn new(
        gpu: GpuDevice,
        field: &FieldTable,
        step_s: f64,
        groups: Vec<IonGroup>,
    ) -> Result<Self, &'static str> {
        if !step_s.is_finite() || step_s <= 0.0 {
            return Err("the step must be more than nothing");
        }
        let device = gpu.wgpu();
        let limits = device.limits();
        let largest = u64::from(limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
        for group in &groups {
            if let Some(problem) = group.problem() {
                return Err(problem);
            }
            if u64::from(group.count) * u64::from(group.segments()) * SEGMENT_BYTES > largest {
                return Err("the trails are too long for the GPU");
            }
        }
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("plasma ions"),
            source: wgpu::ShaderSource::Wgsl(PLASMA_SHADER.into()),
        });
        let read = wgpu::BufferBindingType::Storage { read_only: true };
        let write = wgpu::BufferBindingType::Storage { read_only: false };
        let uniform = wgpu::BufferBindingType::Uniform;
        let entries = [uniform, read, read, write, write, write];
        let entries: Vec<_> = (0..)
            .zip(entries)
            .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("plasma ions"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("plasma ions"),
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
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC;
        let filled = |label: &'static str, bytes: &[u8]| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes.len() as u64,
                usage,
                mapped_at_creation: false,
            });
            gpu.queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        let table = filled(
            "plasma field",
            &bytes_of(field.nodes.iter().flatten().copied()),
        );
        let made = groups
            .into_iter()
            .map(|mut setup| {
                if field.layers > 1 && setup.around.is_empty() {
                    setup.around = anywhere(setup.births.len(), field.alike);
                }
                let places = filled("plasma births", &place_bytes(&setup.births, &setup.around));
                let ions = filled("plasma ions", &starting_ions(&setup));
                // No point belongs to a birth yet.
                let points = setup.count as usize * setup.trail_points as usize;
                let trails = filled(
                    "plasma trails",
                    &bytes_of((0..points).flat_map(|_| [0.0, 0.0, 0.0, -1.0])),
                );
                // Bevy's buffer, so the renderer can draw it where it is.
                let segments = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("plasma trail segments"),
                    size: u64::from(setup.count) * u64::from(setup.segments()) * SEGMENT_BYTES,
                    usage,
                    mapped_at_creation: false,
                });
                let params = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("plasma params"),
                    size: PARAMS_BYTES,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let resources = [
                    params.as_entire_binding(),
                    table.as_entire_binding(),
                    places.as_entire_binding(),
                    ions.as_entire_binding(),
                    trails.as_entire_binding(),
                    segments.as_entire_binding(),
                ];
                let entries: Vec<_> = (0..)
                    .zip(resources)
                    .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
                    .collect();
                let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("plasma ions"),
                    layout: &layout,
                    entries: &entries,
                });
                Group {
                    active: setup.count,
                    warming: 1.0,
                    cloud: [0.0; 4],
                    cold: [1.0, 0.0, 0.0, 0.0],
                    turning: [0.0; 2],
                    places,
                    setup,
                    params,
                    bind_group,
                    ions,
                    segments,
                }
            })
            .collect();
        Ok(Self {
            table,
            push: pipeline("push"),
            draw: pipeline("draw_trails"),
            groups: made,
            size: field.size.map(|n| n as u32),
            grid: grid_of(field),
            round: [field.layers, field.alike].map(|n| n as u32),
            step_s,
            taken: 0,
            gpu,
        })
    }

    /// Queue `steps` more for every group, and their trails written.
    pub fn submit(&mut self, steps: u32) {
        let device = self.gpu.wgpu();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("plasma ions"),
        });
        for group in &self.groups {
            let bytes = self.params(group, steps);
            self.gpu.queue.write_buffer(&group.params, 0, &bytes);
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("plasma ions"),
                timestamp_writes: None,
            });
            let threads = group.setup.count.div_ceil(GPU_WORKGROUP_SIZE);
            pass.set_bind_group(0, &group.bind_group, &[]);
            if steps > 0 {
                pass.set_pipeline(&self.push);
                pass.dispatch_workgroups(threads, 1, 1);
            }
            pass.set_pipeline(&self.draw);
            pass.dispatch_workgroups(threads, 1, 1);
        }
        self.gpu.queue.submit([encoder.finish()]);
        self.taken += u64::from(steps);
        if steps > 0 {
            for group in &mut self.groups {
                group.warming = 1.0;
                group.turning[1] = group.turning[0];
            }
        }
    }

    /// `group`'s uniform for the next `steps`.
    fn params(&self, group: &Group, steps: u32) -> Vec<u8> {
        let setup = &group.setup;
        // Only which slot of the ring is next depends on the steps taken: wrapped at a whole number
        // of rings, so it can go on for ever.
        let ring = u64::from(setup.sample_steps) * u64::from(setup.trail_points);
        let bit = |on: bool, bit: u32| if on { bit } else { 0 };
        let words = [
            self.size[0],
            self.size[1],
            setup.count,
            setup.births.len() as u32,
            steps,
            (self.taken % ring) as u32,
            setup.sample_steps,
            setup.trail_points,
            setup.life_steps,
            setup.seed,
            group.active,
            bit(setup.thermal, THERMAL)
                | bit(setup.opposite, OPPOSITE)
                | bit(setup.confined, CONFINED),
        ];
        let motion = [
            0.5 * self.step_s * setup.charge_per_mass,
            self.step_s,
            setup.unit_speed_m_s,
            group.warming,
        ];
        let mut bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        bytes.extend(bytes_of(self.grid));
        bytes.extend(bytes_of(motion.map(|v| v as f32)));
        bytes.extend(bytes_of(group.cloud));
        // Warming quickens their turning with the rest.
        let [turning, had] = group.turning;
        let [share, over, ..] = group.cold;
        let faster = turning - group.warming * had;
        bytes.extend(bytes_of([share, over, faster as f32, turning as f32]));
        let [layers, alike] = self.round;
        bytes.extend([layers, alike, 0, 0].iter().flat_map(|w| w.to_le_bytes()));
        debug_assert_eq!(bytes.len() as u64, PARAMS_BYTES);
        bytes
    }

    /// Change the field to `field`, for the ions already in flight too.
    ///
    /// # Errors
    ///
    /// If its grid has another number of nodes.
    pub fn set_field(&mut self, field: &FieldTable) -> Result<(), &'static str> {
        if field.size.map(|n| n as u32) != self.size
            || [field.layers, field.alike].map(|n| n as u32) != self.round
        {
            return Err("the new field's grid is another size");
        }
        self.grid = grid_of(field);
        let bytes = bytes_of(field.nodes.iter().flatten().copied());
        self.gpu.queue.write_buffer(&self.table, 0, &bytes);
        Ok(())
    }

    /// Change where group `index`'s ions are born from now on.
    ///
    /// # Errors
    ///
    /// If there is no such group, or not as many places as it had.
    pub fn set_births(&mut self, index: usize, births: Vec<[f32; 3]>) -> Result<(), &'static str> {
        let group = self.groups.get_mut(index).ok_or("no such group of ions")?;
        if births.len() != group.setup.births.len() {
            return Err("as many places to be born as before are needed");
        }
        let bytes = place_bytes(&births, &group.setup.around);
        self.gpu.queue.write_buffer(&group.places, 0, &bytes);
        group.setup.births = births;
        Ok(())
    }

    /// Let only about `active` of group `index` be born from now on. In a group with a life those in
    /// flight live it out: how a reaction's rate is shown. In one without, those too many vanish: how
    /// much there is of it. Two groups of one seed and count let the same ones.
    pub fn set_active(&mut self, index: usize, active: u32) {
        if let Some(group) = self.groups.get_mut(index) {
            group.active = active.min(group.setup.count);
        }
    }

    /// Have ions of group `index` that [`set_active`](Self::set_active) lets in from now on come in round one
    /// place: `[R, Z, the angle about the axis from x towards z, the spread]`, in metres and radians. `None`:
    /// at the places of [`IonGroup::births`], as those that take a lost one's place always do. Only for groups
    /// without a life.
    pub fn set_cloud(&mut self, index: usize, cloud: Option<[f32; 4]>) {
        if let Some(group) = self.groups.get_mut(index) {
            group.cloud = cloud.unwrap_or_default();
        }
    }

    /// Have those that come in at a cloud ([`set_cloud`](Self::set_cloud)) from now on do so at `share` of the
    /// speed they will have, and their energy rise to that over `steps`. `0` steps: they come in warm.
    pub fn set_cold(&mut self, index: usize, share: f64, steps: u32) {
        if let Some(group) = self.groups.get_mut(index) {
            group.cold = [share as f32, steps as f32, 0.0, 0.0];
        }
    }

    /// Have the ions of group `index`, those in flight and those yet to be born, go round the machine's axis at `rad_s` on
    /// top of their own ways, from +z towards +x: the way the plasma's current goes. Only for hot groups. Those in
    /// flight are pushed by the difference, which is right on average and not for each: one that the field turns back
    /// loses it again.
    pub fn turn(&mut self, index: usize, rad_s: f64) {
        if let Some(group) = self.groups.get_mut(index) {
            group.turning[0] = rad_s;
        }
    }

    /// Multiply the speed of every ion of group `index` now in flight by `factor`, before the next
    /// step: the root of how much hotter the plasma has become.
    pub fn warm(&mut self, index: usize, factor: f64) {
        if let Some(group) = self.groups.get_mut(index) {
            group.warming *= factor;
        }
    }

    /// Whether the device has been lost or has reported an error.
    pub fn has_failed(&self) -> bool {
        self.gpu.has_failed()
    }

    /// How long the plasma has run.
    pub fn time_s(&self) -> f64 {
        self.taken as f64 * self.step_s
    }

    /// The groups, as they were asked for.
    pub fn groups(&self) -> impl Iterator<Item = &IonGroup> {
        self.groups.iter().map(|g| &g.setup)
    }

    /// Group `index`'s trails for drawing, [`IonGroup::segments`] an ion, laid out as the gas's
    /// ([`crate::compute::gas_tracers`]) but in metres, about the machine's middle.
    pub fn trail_buffer(&self, index: usize) -> Option<Buffer> {
        self.groups.get(index).map(|g| g.segments.clone())
    }

    /// Group `index`'s ions, copied back, waiting. For tests and tools.
    pub fn read_ions(&self, index: usize) -> Vec<IonState> {
        let Some(group) = self.groups.get(index) else {
            return Vec::new();
        };
        let length = u64::from(group.setup.count) * ION_BYTES;
        read_back(&self.gpu, &group.ions, length)
            .chunks_exact(12)
            .map(|v| IonState {
                position_m: [v[0], v[1], v[2]],
                age: v[3].to_bits(),
                velocity_m_s: [v[4], v[5], v[6]],
                births: v[7].to_bits(),
                warmth: if v[9] > 0.0 { v[8] / v[9] } else { 0.0 },
            })
            .collect()
    }

    /// Group `index`'s trails, copied back, waiting: `[start, opacity, end, number]` a segment. For
    /// tests and tools.
    pub fn read_trails(&self, index: usize) -> Vec<[f32; 8]> {
        let Some(group) = self.groups.get(index) else {
            return Vec::new();
        };
        let count = u64::from(group.setup.count) * u64::from(group.setup.segments());
        read_back(&self.gpu, &group.segments, count * SEGMENT_BYTES)
            .chunks_exact(8)
            .map(|s| std::array::from_fn(|k| s[k]))
            .collect()
    }
}

/// The ions before the first step: none in flight. Those with a life are spread evenly through it, so
/// they are born in turn.
fn starting_ions(setup: &IonGroup) -> Vec<u8> {
    let (count, life) = (u64::from(setup.count), u64::from(setup.life_steps));
    (0..count)
        .flat_map(|i| {
            let age = (i * life / count) as u32;
            [0, 0, 0, age, 0, 0, 0, 0, 0, 0, 0, 0]
        })
        .flat_map(u32::to_le_bytes)
        .collect()
}

#[cfg(test)]
#[path = "../../tst/compute/plasma_ions_tests.rs"]
mod tests;

/// The tests that open a GPU: see the `gpu-tests` feature in `Cargo.toml`.
#[cfg(all(test, feature = "gpu-tests"))]
#[path = "../../tst/compute/plasma_ions_gpu_tests.rs"]
mod gpu_tests;
