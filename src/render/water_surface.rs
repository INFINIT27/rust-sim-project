//! The water's surface, drawn from the solver's cells where they lie: the `f32` twin of
//! `assets/shaders/water_surface.wgsl`, and the material that runs it.
//!
//! # Why on the GPU
//!
//! The surface has a vertex per cell: `720,000` on the creek. Built on the CPU each
//! frame it was the slowest part of the frame, and it needed the cells copied back from the GPU
//! first (`11 MB` a frame on the creek). Instead the mesh is uploaded once, flat, and its vertex
//! shader reads each vertex's cell, and its neighbours for the normal, from the very buffer the
//! solver steps ([`crate::compute::shallow_water::GpuShallowWater::surface_buffer`]); on the CPU
//! fallback the CPU writes the cells into a buffer of the same layout each frame. The fragment is
//! Bevy's own, through an [`ExtendedMaterial`] of [`StandardMaterial`], so the water is lit, takes
//! the bed's shadows, and blends as before.
//!
//! # The twin
//!
//! [`surface_point`], [`surface_normal`] and [`surface_colour`] are what the shader computes for
//! a vertex, written first here and held to the shader's text (`tst/render/water_surface_tests.rs`).
//! A vertex is its cell's centre at the water's surface; the outermost are moved out to the grid's
//! edge so no strip of bed shows between the water and the bank. A dry cell's vertex, or one
//! with less than a film of [`WATER_SURFACE_FILM_M`] on it, is put at the water's level beside it
//! ([`wet_level`]) but at least [`WATER_SURFACE_SINK_M`] under its own bed, so the water meets the
//! bed at the shore: where a bank rises steeply out of deep water within a cell, the surface runs
//! flat into the bank rather than sloping up it from the water to the bank's top. The normal is from the differences between the neighbouring vertices, as the bed's mesh has it
//! ([`crate::render::stream::grid_normals`]). The colour is by Froude number ([`water_colour`]).

use bevy::asset::Asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, StandardMaterial};
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, Buffer, ShaderRef};

use crate::fluid::constants::TWIN_DRY_DEPTH_M;
use crate::fluid::twin::{Cell4, Params};
use crate::render::constants::{
    WATER_SURFACE_AERATED, WATER_SURFACE_AERATED_ALPHA, WATER_SURFACE_FILM_M,
    WATER_SURFACE_SHADER_PATH, WATER_SURFACE_SINK_M,
};

pub use grid::SurfaceGrid;

/// Wrapper module for [`SurfaceGrid`], for the same `dead_code` reason as
/// [`EclipseUniform`](crate::render::eclipse::EclipseUniform)'s: `#[derive(ShaderType)]` emits
/// a layout-assertion function per field that nothing calls, and only a module-level `allow`
/// reaches them.
mod grid {
    #![allow(dead_code)]

    use bevy::render::render_resource::ShaderType;

    /// The grid, as the surface shader needs it: the uniform.
    #[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
    pub struct SurfaceGrid {
        /// Cells along `x`.
        pub nx: u32,
        /// Cells along `y`.
        pub ny: u32,
        /// A cell's size along `x`, `m`.
        pub dx: f32,
        /// A cell's size along `y`, `m`.
        pub dy: f32,
        /// Gravity, `m/s²`, for the Froude number.
        pub gravity: f32,
        /// How deep the water is where it hides all but `1/e` of what it could of its bed, `m`; `0` if
        /// it hides as much at any depth.
        pub clear: f32,
    }
}

impl SurfaceGrid {
    /// The surface of the grid `params` describes, as hidden at any depth.
    pub fn of(params: &Params) -> Self {
        Self {
            nx: params.nx,
            ny: params.ny,
            dx: params.dx,
            dy: params.dy,
            gravity: params.gravity,
            clear: 0.0,
        }
    }
}

/// The water's colour at Froude number `froude`, where its surface's normal has the upward part
/// `upright` (`1` level, `0` vertical): deep blue still, lighter as it quickens, white foam from
/// critical (`1`) to twice it. Linear RGBA, mostly opaque, so the bed shows faintly through.
///
/// Where the surface tilts steeply (from [`WATER_SURFACE_AERATED`]'s first `1 − upright` to its
/// second) the water is falling, full of air: it whitens, and turns nearly opaque
/// ([`WATER_SURFACE_AERATED_ALPHA`]), whatever its Froude number.
pub fn water_colour(froude: f32, upright: f32) -> [f32; 4] {
    let deep = [0.02, 0.12, 0.30];
    let quick = [0.10, 0.38, 0.62];
    let foam = [0.90, 0.95, 1.0];
    let f = froude.max(0.0);
    let (a, b, t) = if f < 1.0 {
        (deep, quick, f)
    } else {
        (quick, foam, (f - 1.0).min(1.0))
    };
    let rgb = [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ];
    let (from, to) = WATER_SURFACE_AERATED;
    let s = ((1.0 - upright - from) / (to - from)).clamp(0.0, 1.0);
    let aerated = s * s * (3.0 - 2.0 * s);
    [
        rgb[0] + (foam[0] - rgb[0]) * aerated,
        rgb[1] + (foam[1] - rgb[1]) * aerated,
        rgb[2] + (foam[2] - rgb[2]) * aerated,
        0.88 + (WATER_SURFACE_AERATED_ALPHA - 0.88) * aerated,
    ]
}

/// The world point of the solver's `(x, y)` at height `z`, for a grid of `length × width`: the
/// grid centred on the origin, `x` along world `+X`, `y` along world `−Z`, up `+Y`.
pub fn world(x: f32, y: f32, z: f32, length: f32, width: f32) -> [f32; 3] {
    [x - 0.5 * length, z, 0.5 * width - y]
}

/// The surface's vertex for cell `(i, j)` (clamped to the grid), in the world: see the module
/// docs.
pub fn surface_point(cells: &[Cell4], grid: &SurfaceGrid, i: i32, j: i32) -> [f32; 3] {
    let nx = grid.nx as i32;
    let ny = grid.ny as i32;
    let i = i.clamp(0, nx - 1);
    let j = j.clamp(0, ny - 1);
    let length = grid.nx as f32 * grid.dx;
    let width = grid.ny as f32 * grid.dy;
    let mut x = (i as f32 + 0.5) * grid.dx;
    let mut y = (j as f32 + 0.5) * grid.dy;
    if i == 0 {
        x = 0.0;
    }
    if i == nx - 1 {
        x = length;
    }
    if j == 0 {
        y = 0.0;
    }
    if j == ny - 1 {
        y = width;
    }
    let c = cells[(j * nx + i) as usize];
    let mut z = c[3] - WATER_SURFACE_SINK_M;
    if c[0] > WATER_SURFACE_FILM_M {
        z = c[0] + c[3];
    } else {
        let level = wet_level(cells, grid, i, j);
        if level > -WATER_SURFACE_NO_LEVEL {
            z = z.min(level);
        }
    }
    world(x, y, z, length, width)
}

/// What [`wet_level`] answers, negated, where no water lies beside a cell: below any level.
const WATER_SURFACE_NO_LEVEL: f32 = 1.0e30; // ALGORITHM CONSTANT: a sentinel, not a depth

/// The highest water surface among the eight cells round `(i, j)` (the diagonals too: a vertex
/// shares triangles with them) that hold more than a film, or
/// `−1e30` where none does. A dry vertex goes at the lower of this and its bed less the sink: the
/// water's level carried flat into a bank that rises above it, so the surface meets the bank where
/// the bank reaches it rather than sloping up it; and just under the bed where the dry ground lies
/// lower than the water beside it.
pub fn wet_level(cells: &[Cell4], grid: &SurfaceGrid, i: i32, j: i32) -> f32 {
    let nx = grid.nx as i32;
    let ny = grid.ny as i32;
    let mut level = -WATER_SURFACE_NO_LEVEL;
    for (di, dj) in [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (-1, 1),
        (1, -1),
        (-1, -1),
    ] {
        let a = (i + di).clamp(0, nx - 1);
        let b = (j + dj).clamp(0, ny - 1);
        let c = cells[(b * nx + a) as usize];
        if c[0] > WATER_SURFACE_FILM_M {
            level = level.max(c[0] + c[3]);
        }
    }
    level
}

/// The surface's normal at cell `(i, j)`: the cross product of the differences between its
/// neighbours along and across, turned up, or straight up where they coincide.
pub fn surface_normal(cells: &[Cell4], grid: &SurfaceGrid, i: i32, j: i32) -> [f32; 3] {
    let nx = grid.nx as i32;
    let ny = grid.ny as i32;
    let east = surface_point(cells, grid, (i + 1).min(nx - 1), j);
    let west = surface_point(cells, grid, (i - 1).max(0), j);
    let north = surface_point(cells, grid, i, (j + 1).min(ny - 1));
    let south = surface_point(cells, grid, i, (j - 1).max(0));
    let along = [east[0] - west[0], east[1] - west[1], east[2] - west[2]];
    let across = [
        north[0] - south[0],
        north[1] - south[1],
        north[2] - south[2],
    ];
    let mut n = [
        along[1] * across[2] - along[2] * across[1],
        along[2] * across[0] - along[0] * across[2],
        along[0] * across[1] - along[1] * across[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if length <= 0.0 {
        return [0.0, 1.0, 0.0];
    }
    n = [n[0] / length, n[1] / length, n[2] / length];
    if n[1] < 0.0 {
        n = [-n[0], -n[1], -n[2]];
    }
    n
}

/// The surface's colour at cell `(i, j)`, whose normal is `normal` ([`surface_normal`]):
/// [`water_colour`] of its Froude number (`0` where dry) and of the normal's upward part. Where the water
/// is clear ([`SurfaceGrid::clear`]) it hides its bed by `1 − e^{−h/clear}` of that, as light fades in it
/// (Beer and Lambert's law), but for the white in it, which is air and hides the bed at any depth.
pub fn surface_colour(
    cells: &[Cell4],
    grid: &SurfaceGrid,
    i: i32,
    j: i32,
    normal: [f32; 3],
) -> [f32; 4] {
    let c = cells[(j * grid.nx as i32 + i) as usize];
    let mut froude = 0.0;
    if c[0] > TWIN_DRY_DEPTH_M {
        let u = c[1] / c[0];
        let v = c[2] / c[0];
        froude = (u * u + v * v).sqrt() / (grid.gravity * c[0]).sqrt();
    }
    let mut colour = water_colour(froude, normal[1]);
    if grid.clear > 0.0 {
        let white = ((colour[0] - 0.10) / (0.90 - 0.10)).clamp(0.0, 1.0);
        colour[3] *= 1.0 - (-c[0].max(0.0) / grid.clear).exp() * (1.0 - white);
    }
    colour
}

/// The water's material: Bevy's [`StandardMaterial`] for the light, with the surface shader
/// placing each vertex from [`WaterSurface::cells`].
pub type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterSurface>;

/// What the surface shader reads: the grid, and the cells.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct WaterSurface {
    /// The grid's shape.
    #[uniform(100)]
    pub grid: SurfaceGrid,
    /// The cells, `[h, qx, qy, z]` a `vec4<f32>`, row by row: the solver's buffer, or the CPU's
    /// copy of its water.
    #[storage(101, read_only, buffer, visibility(vertex))]
    pub cells: Buffer,
}

impl MaterialExtension for WaterSurface {
    fn vertex_shader() -> ShaderRef {
        WATER_SURFACE_SHADER_PATH.into()
    }
}

#[cfg(test)]
#[path = "../../tst/render/water_surface_tests.rs"]
mod tests;
