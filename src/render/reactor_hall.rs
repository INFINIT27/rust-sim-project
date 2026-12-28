//! The turbine hall of our own reactors, drawn: the Blender model of it, the pipes between its parts and the machine, and in them as many streaks as the power
//! they carry ([`crate::projects::fluids::reactor_hall`]). [`crate::render::reactor`] builds it with the machine and writes its streaks each frame.

use std::f64::consts::TAU;

use bevy::math::{DVec3, Vec3};
use bevy::render::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::Buffer;

use crate::compute::device::GpuDevice;
use crate::compute::gas_tracers::SEGMENT_BYTES;
use crate::fluid::gas_mesh::Model;
use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::plant::Yield;
use crate::projects::fluids::constants::REACTOR_STREAK_PIECES;
use crate::projects::fluids::reactor_hall::{
    hall_at_m, hall_streaks, in_hall, pipes, Pipe, Stream,
};
use crate::render::constants::{REACTOR_HALL_PIPE_SIDES, REACTOR_HALL_ROOM};

/// The hall's pipes, and where their streaks are drawn from.
pub struct DrawnHall {
    /// Its pipes and wires.
    pub pipes: Vec<Pipe>,
    /// The streaks of each of [`Stream::ALL`].
    pub buffers: [Buffer; Stream::ALL.len()],
}

impl DrawnHall {
    /// `machine`'s, with nothing flowing yet.
    pub fn new(gpu: &GpuDevice, machine: &Tokamak) -> Self {
        let size = (REACTOR_HALL_ROOM * REACTOR_STREAK_PIECES) as u64 * SEGMENT_BYTES;
        let buffers = Stream::ALL.map(|_| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("turbine hall streaks"),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        Self {
            pipes: pipes(machine),
            buffers,
        }
    }

    /// Write what flows at `clock_s` when the plant makes `made`: nothing without it.
    pub fn write(&self, gpu: &GpuDevice, made: Option<&Yield>, clock_s: f64) {
        for (stream, buffer) in Stream::ALL.into_iter().zip(&self.buffers) {
            let bytes: Vec<u8> =
                hall_streaks(&self.pipes, stream, made, REACTOR_HALL_ROOM, clock_s)
                    .iter()
                    .flat_map(|v| v.to_le_bytes())
                    .collect();
            gpu.queue.write_buffer(buffer, 0, &bytes);
        }
    }
}

/// The corners of `machine`'s hall in the world.
pub fn hall_corners(model: &Model, machine: &Tokamak) -> Vec<Vec3> {
    let at_m = hall_at_m(machine);
    let place = |&corner: &[f64; 3]| Vec3::from_array(in_hall(at_m, corner).map(|v| v as f32));
    model.corners.iter().map(place).collect()
}

/// A pipe `radius_m` wide each way along `points`, two or more, open at its ends.
pub fn pipe_mesh(points: &[[f64; 3]], radius_m: f64) -> Mesh {
    let points: Vec<DVec3> = points.iter().copied().map(DVec3::from_array).collect();
    let n = points.len();
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let mut side = (points[1] - points[0]).any_orthogonal_vector();
    let sides = REACTOR_HALL_PIPE_SIDES;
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
#[path = "../../tst/render/reactor_hall_tests.rs"]
mod tests;
