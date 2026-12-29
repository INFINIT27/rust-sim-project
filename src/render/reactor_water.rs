//! What cools the reactor, drawn: as many streaks as flow, each as blue or red as the water is cool or warm, or green or orange if it is salt ([`crate::projects::fluids::reactor_water`]). [`crate::render::reactor`] builds its pipes and channels with the machine and writes its streaks each frame.

use std::f64::consts::TAU;

use bevy::math::DVec3;
use bevy::render::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::Buffer;

use crate::compute::device::GpuDevice;
use crate::compute::gas_tracers::SEGMENT_BYTES;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::projects::fluids::constants::REACTOR_WATER_PIECES;
use crate::projects::fluids::reactor::ReactorMachine;
use crate::projects::fluids::reactor_parts::Loads;
use crate::projects::fluids::reactor_water::{courses, water_streaks, Channel, Course};
use crate::render::constants::REACTOR_PIPE_SIDES;

/// The ways of a machine's water, or of its salt, and where its streaks are drawn from.
pub struct DrawnWater {
    /// Whose they are.
    pub machine: ReactorMachine,
    /// Its ways: none of a machine whose cooling is not known.
    pub courses: Vec<Course>,
    /// How many pieces its streaks have together.
    pub count: u32,
    /// Those pieces, if there are any.
    pub segments: Option<Buffer>,
}

impl DrawnWater {
    /// The water of `machine`, which is `tokamak`, or if `salt` its salt, with nothing written yet.
    pub fn new(gpu: &GpuDevice, machine: ReactorMachine, tokamak: &Tokamak, salt: bool) -> Self {
        let mut courses = courses(machine, tokamak);
        courses.retain(|c| c.salt == salt);
        Self::of(gpu, machine, courses)
    }

    /// What goes along `courses` of `machine`, with nothing written yet.
    pub fn of(gpu: &GpuDevice, machine: ReactorMachine, courses: Vec<Course>) -> Self {
        let streaks: usize = courses.iter().map(Course::streaks).sum();
        let count = (streaks * REACTOR_WATER_PIECES) as u32;
        let segments = (count > 0).then(|| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("cooling water streaks"),
                size: u64::from(count) * SEGMENT_BYTES,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        Self {
            machine,
            courses,
            count,
            segments,
        }
    }

    /// Write where it is at `clock_s`, as warm as `loads` makes it: of salt, `salt` kilograms a second.
    pub fn write(&self, gpu: &GpuDevice, loads: &Loads, salt: f64, clock_s: f64) {
        if let Some(buffer) = &self.segments {
            let bytes: Vec<u8> = water_streaks(self.machine, &self.courses, loads, salt, clock_s)
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            gpu.queue.write_buffer(buffer, 0, &bytes);
        }
    }
}

/// A channel as it is drawn: a flat band along its middle, seen from both sides.
pub fn channel_mesh(channel: &Channel) -> Mesh {
    let points: Vec<DVec3> = channel
        .points
        .iter()
        .copied()
        .map(DVec3::from_array)
        .collect();
    let faces = DVec3::from_array(channel.faces);
    let n = points.len();
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for (k, p) in points.iter().enumerate() {
        let way = points[(k + 1).min(n - 1)] - points[k.saturating_sub(1)];
        let side = way.cross(faces).normalize_or_zero() * (0.5 * channel.wide_m);
        positions.extend([*p - side, *p + side].map(|p| p.as_vec3().to_array()));
        if k + 1 < n {
            let at = 2 * k as u32;
            indices.extend([at, at + 1, at + 3, at, at + 3, at + 2]);
        }
    }
    let normals = vec![faces.as_vec3().to_array(); positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}

/// A pipe `radius_m` wide each way along `points`, two or more, open at its ends.
pub fn pipe_mesh(points: &[[f64; 3]], radius_m: f64) -> Mesh {
    let points: Vec<DVec3> = points.iter().copied().map(DVec3::from_array).collect();
    let n = points.len();
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let mut side = (points[1] - points[0]).any_orthogonal_vector();
    let sides = REACTOR_PIPE_SIDES;
    for (k, p) in points.iter().enumerate() {
        let way = (points[(k + 1).min(n - 1)] - points[k.saturating_sub(1)]).normalize_or_zero();
        // Turned as little as it can be from the ring before.
        side = (side - way * side.dot(way)).normalize_or_zero();
        let other = way.cross(side);
        for s in 0..sides {
            let (sin, cos) = (TAU * f64::from(s) / f64::from(sides)).sin_cos();
            let out = side * cos + other * sin;
            positions.push((*p + out * radius_m).as_vec3().to_array());
            normals.push(out.as_vec3().to_array());
            if k + 1 < n {
                let at = |k: usize, s: u32| k as u32 * sides + s % sides;
                let (a, b, c, d) = (at(k, s), at(k, s + 1), at(k + 1, s + 1), at(k + 1, s));
                indices.extend([a, b, c, a, c, d]);
            }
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

#[cfg(test)]
#[path = "../../tst/render/reactor_water_tests.rs"]
mod tests;
