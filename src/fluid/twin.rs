//! The shallow-water solver in `f32`, kernel for kernel as the GPU runs it: the twin of
//! `compute/shallow_water.wgsl`.
//!
//! # Why a twin
//!
//! A shader cannot be unit-tested. So the GPU solver is written here first, in `f32` like the GPU,
//! function for function as the WGSL is, and held to the `f64` solver, [`ShallowWater`], and to
//! SWASHES's exact solutions (`tst/fluid/twin_tests.rs`). The WGSL is a transcription of this file,
//! and the GPU is held to this file (`tst/compute/shallow_water_gpu_tests.rs`).
//!
//! # The same scheme, gathered
//!
//! The scheme is the `f64` solver's exactly: FullSWOF's first order (Delestre et al.,
//! arXiv:1401.4125 v3), with HLL fluxes, the hydrostatic reconstruction, semi-implicit Manning
//! friction, and the same boundaries. Its docs give the equations and sources. What differs is
//! the shape of the work:
//!
//! - **Gathered, not scattered.** The `f64` solver visits each face once and adds its flux to the
//!   cells on both sides. A GPU thread may only write its own cell, so here each cell
//!   ([`update`]) computes the fluxes through its own four faces. Each face is then computed
//!   twice, once from each side, to the same value. The sums are taken in the `f64` solver's order
//!   (west, east, south, north).
//! - **The time step on the device.** [`fastest`] is a maximum over the cells, and [`plan`] turns
//!   it into the step: the stable one, or what is left of the time asked for, whichever is
//!   shorter. On the GPU each workgroup of the update takes the maximum of the [`speed`]s of the
//!   cells it has just written, so the next step's plan needs no pass of its own. Nothing goes
//!   back to the CPU between steps.
//! - **`f32`**, with [`TWIN_DRY_DEPTH_M`] as the dry depth (see its docs for why it is not the
//!   `f64` solver's).
//!
//! # What rides along
//!
//! - **Tracers** ([`Tracer`]): motes carried by the flow, moved each step by [`advect_tracer`]
//!   through the cells as they were at the step's start, by the step's `dt`. On the GPU the
//!   planning pass moves them, once it has the step, so they cost no pass of their own.
//! - **The panel's figures** ([`Stats`]): the water's volume, the flow out of the east side, the
//!   fastest water and the highest Froude number, summed and maximised over the cells
//!   ([`cell_stats`], [`combine`]) once an advance is done.
//!
//! # Layout
//!
//! A cell is `[h, qx, qy, z]`, a `vec4<f32>` on the GPU, at index `k = j nx + i`. The sides are
//! numbered [`WEST`], [`EAST`], [`SOUTH`], [`NORTH`], and their kinds are [`WALL`], [`OUTFLOW`],
//! [`INFLOW`] and [`DEPTH`].

use crate::fluid::constants::{SHALLOW_WATER_COURANT, TWIN_DRY_DEPTH_M, TWIN_FIGURE_DEPTH_M};
use crate::fluid::shallow_water::{Boundaries, Boundary, ShallowWater};

/// The side at `x = 0`.
pub const WEST: usize = 0; // ALGORITHM CONSTANT: the shader's code for it
/// The side at `x = nx dx`.
pub const EAST: usize = 1; // ALGORITHM CONSTANT: the shader's code for it
/// The side at `y = 0`.
pub const SOUTH: usize = 2; // ALGORITHM CONSTANT: the shader's code for it
/// The side at `y = ny dy`.
pub const NORTH: usize = 3; // ALGORITHM CONSTANT: the shader's code for it

/// A wall: [`Boundary::Wall`].
pub const WALL: u32 = 0; // ALGORITHM CONSTANT: the shader's code for it
/// Free outflow: [`Boundary::Outflow`].
pub const OUTFLOW: u32 = 1; // ALGORITHM CONSTANT: the shader's code for it
/// Water fed in: [`Boundary::Inflow`].
pub const INFLOW: u32 = 2; // ALGORITHM CONSTANT: the shader's code for it
/// A held depth: [`Boundary::Depth`].
pub const DEPTH: u32 = 3; // ALGORITHM CONSTANT: the shader's code for it

/// An inflow's span when it has none: the whole side, however long. `f32`'s range is far beyond
/// any grid.
pub const WHOLE_SIDE: f32 = 1.0e30; // ALGORITHM CONSTANT: a sentinel, not a length

/// One cell: `[h, qx, qy, z]`.
pub type Cell4 = [f32; 4];

/// Everything about the grid but its cells: the GPU's uniform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Cells along `x`.
    pub nx: u32,
    /// Cells along `y`.
    pub ny: u32,
    /// A cell's size along `x`, `m`.
    pub dx: f32,
    /// A cell's size along `y`, `m`.
    pub dy: f32,
    /// Gravity, `m/s²`.
    pub gravity: f32,
    /// Manning's `n`, `s/m^{1/3}`.
    pub manning: f32,
    /// Each side's kind, by [`WEST`] to [`NORTH`].
    pub kind: [u32; 4],
    /// Each side's inflow discharge per unit width, `m²/s` (only [`INFLOW`] reads it).
    pub discharge: [f32; 4],
    /// Each side's depth, `m`: the held depth of [`DEPTH`], or an [`INFLOW`]'s; negative for an
    /// inflow at the inside cell's depth.
    pub depth: [f32; 4],
    /// Where each side's inflow starts along it, `m` ([`Boundary::Inflow`]'s span).
    pub span_from: [f32; 4],
    /// Where each side's inflow ends along it, `m`.
    pub span_to: [f32; 4],
}

impl Params {
    /// The parameters of `water`, in `f32`.
    pub fn of(water: &ShallowWater) -> Self {
        let (nx, ny) = water.size();
        let (dx, dy) = water.cell();
        let physics = water.physics();
        let Boundaries {
            west,
            east,
            south,
            north,
        } = water.boundaries();
        let mut params = Self {
            nx: nx as u32,
            ny: ny as u32,
            dx: dx as f32,
            dy: dy as f32,
            gravity: physics.gravity as f32,
            manning: physics.manning as f32,
            kind: [WALL; 4],
            discharge: [0.0; 4],
            depth: [-1.0; 4],
            span_from: [-WHOLE_SIDE; 4],
            span_to: [WHOLE_SIDE; 4],
        };
        for (side, boundary) in [west, east, south, north].into_iter().enumerate() {
            let (kind, discharge, depth) = match boundary {
                Boundary::Wall => (WALL, 0.0, -1.0),
                Boundary::Outflow => (OUTFLOW, 0.0, -1.0),
                Boundary::Inflow {
                    discharge,
                    depth,
                    span,
                } => {
                    if let Some((from, to)) = span {
                        params.span_from[side] = from as f32;
                        params.span_to[side] = to as f32;
                    }
                    (INFLOW, discharge, depth.unwrap_or(-1.0))
                }
                Boundary::Depth { depth } => (DEPTH, 0.0, depth),
            };
            params.kind[side] = kind;
            params.discharge[side] = discharge as f32;
            params.depth[side] = depth as f32;
        }
        params
    }

    /// The number of cells.
    pub fn count(&self) -> usize {
        self.nx as usize * self.ny as usize
    }

    /// The grid's length along `x` and width along `y`, `m`.
    pub fn extent(&self) -> (f32, f32) {
        (self.nx as f32 * self.dx, self.ny as f32 * self.dy)
    }
}

/// The fluxes through one face, as the cell on each side takes them, in the face's frame
/// `(mass, normal, tangent)`, or turned back to `(mass, x, y)` by [`y_face`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// As the cell on the low side (west or south) loses it.
    pub left: [f32; 3],
    /// As the cell on the high side (east or north) gains it.
    pub right: [f32; 3],
}

/// The velocity of discharge `q` at depth `h`: `0` where the cell is dry.
pub fn velocity(h: f32, q: f32) -> f32 {
    if h > TWIN_DRY_DEPTH_M {
        q / h
    } else {
        0.0
    }
}

/// The HLL flux between two states given by depth, normal and tangential velocity, with the
/// tangential momentum carried upwind: the `f64` solver's `hll`.
#[allow(clippy::too_many_arguments)]
pub fn hll(g: f32, hl: f32, ul: f32, vl: f32, hr: f32, ur: f32, vr: f32) -> [f32; 3] {
    let cl = (g * hl).sqrt();
    let cr = (g * hr).sqrt();
    let c1 = (ul - cl).min(ur - cr);
    let c2 = (ul + cl).max(ur + cr);
    let fl = [hl * ul, hl * ul * ul + 0.5 * g * hl * hl];
    let fr = [hr * ur, hr * ur * ur + 0.5 * g * hr * hr];
    let mut f = [0.0f32; 2];
    if c1 >= 0.0 {
        f = fl;
    } else if c2 <= 0.0 {
        f = fr;
    } else if c2 - c1 > 0.0 {
        let span = c2 - c1;
        f[0] = (c2 * fl[0] - c1 * fr[0]) / span + c1 * c2 / span * (hr - hl);
        f[1] = (c2 * fl[1] - c1 * fr[1]) / span + c1 * c2 / span * (hr * ur - hl * ul);
    }
    let carried = if ul + ur > 0.0 { vl } else { vr };
    [f[0], f[1], carried * f[0]]
}

/// The flux through one face between `left` and `right`, each `[h, q_normal, q_tangent, z]`: the
/// hydrostatic reconstruction, HLL, and each side's pressure correction. The `f64` solver's
/// `face_flux`.
pub fn face_flux(g: f32, left: Cell4, right: Cell4) -> Face {
    let unl = velocity(left[0], left[1]);
    let utl = velocity(left[0], left[2]);
    let unr = velocity(right[0], right[1]);
    let utr = velocity(right[0], right[2]);
    let top = left[3].max(right[3]);
    let hl = (left[0] + left[3] - top).max(0.0);
    let hr = (right[0] + right[3] - top).max(0.0);
    let flux = hll(g, hl, unl, utl, hr, unr, utr);
    let correction_left = 0.5 * g * (left[0] * left[0] - hl * hl);
    let correction_right = 0.5 * g * (right[0] * right[0] - hr * hr);
    Face {
        left: [flux[0], flux[1] + correction_left, flux[2]],
        right: [flux[0], flux[1] + correction_right, flux[2]],
    }
}

/// What `side` is at `along` metres from its start: its kind, or [`WALL`] where it is an inflow
/// whose span does not reach there. [`Boundary::at`].
pub fn side_kind(p: &Params, side: usize, along: f32) -> u32 {
    let kind = p.kind[side];
    if kind == INFLOW && !(along >= p.span_from[side] && along < p.span_to[side]) {
        return WALL;
    }
    kind
}

/// How far along its side the cell beside a west or east face in row `j` is: its centre's `y`.
pub fn along_x_side(p: &Params, j: i32) -> f32 {
    (j as f32 + 0.5) * p.dy
}

/// How far along its side the cell beside a south or north face in column `i` is: its centre's `x`.
pub fn along_y_side(p: &Params, i: i32) -> f32 {
    (i as f32 + 0.5) * p.dx
}

/// The ghost cell beyond `side`, next to `inside` (`[h, qx, qy, z]`), `along` metres along the
/// side: the `f64` solver's `cell_at` off the grid. A wall reflects the normal discharge; outflow
/// copies, but reflects what the inside would draw back in; an inflow comes straight in at its
/// discharge and depth (or the inside's); a held depth keeps the inside velocity at its own depth.
pub fn ghost(p: &Params, side: usize, inside: Cell4, along: f32) -> Cell4 {
    let along_x = side == WEST || side == EAST;
    let inward = if side == WEST || side == SOUTH {
        1.0
    } else {
        -1.0
    };
    let normal = if along_x { inside[1] } else { inside[2] };
    let tangent = if along_x { inside[2] } else { inside[1] };
    let mut h = inside[0];
    let mut n = normal;
    let mut t = tangent;
    let kind = side_kind(p, side, along);
    if kind == WALL || (kind == OUTFLOW && inward * normal > 0.0) {
        n = -normal;
    } else if kind == INFLOW {
        if p.depth[side] >= 0.0 {
            h = p.depth[side];
        }
        n = inward * p.discharge[side];
        t = 0.0;
    } else if kind == DEPTH {
        h = p.depth[side];
        n = h * velocity(inside[0], normal);
        t = h * velocity(inside[0], tangent);
    }
    if along_x {
        [h, n, t, inside[3]]
    } else {
        [h, t, n, inside[3]]
    }
}

/// The flux an inflow side feeds through its face, in the face's frame: the boundary water's own
/// flux, `(q, q²/h + gh²/2, 0)`, so exactly the discharge asked for comes in. The `f64` solver's
/// `boundary_inflow`.
pub fn inflow(p: &Params, side: usize, inside: Cell4) -> [f32; 3] {
    let inward = if side == WEST || side == SOUTH {
        1.0
    } else {
        -1.0
    };
    let h = if p.depth[side] >= 0.0 {
        p.depth[side]
    } else {
        inside[0]
    };
    let q = inward * p.discharge[side];
    if h <= TWIN_DRY_DEPTH_M {
        return [q, 0.0, 0.0];
    }
    [q, q * q / h + 0.5 * p.gravity * h * h, 0.0]
}

/// The cell at `(i, j)`, where `i` may be `−1` or `nx` and `j` `−1` or `ny`: a [`ghost`] beyond
/// that side.
pub fn cell(cells: &[Cell4], p: &Params, i: i32, j: i32) -> Cell4 {
    let (nx, ny) = (p.nx as i32, p.ny as i32);
    let at = |i: i32, j: i32| cells[(j * nx + i) as usize];
    if i < 0 {
        ghost(p, WEST, at(0, j), along_x_side(p, j))
    } else if i >= nx {
        ghost(p, EAST, at(nx - 1, j), along_x_side(p, j))
    } else if j < 0 {
        ghost(p, SOUTH, at(i, 0), along_y_side(p, i))
    } else if j >= ny {
        ghost(p, NORTH, at(i, ny - 1), along_y_side(p, i))
    } else {
        at(i, j)
    }
}

/// The face normal to `x` between `(i − 1, j)` and `(i, j)`, `i` from `0` to `nx`, in `(mass, x,
/// y)`.
pub fn x_face(cells: &[Cell4], p: &Params, i: i32, j: i32) -> Face {
    let nx = p.nx as i32;
    let along = along_x_side(p, j);
    if i == 0 && side_kind(p, WEST, along) == INFLOW {
        let f = inflow(p, WEST, cell(cells, p, 0, j));
        return Face { left: f, right: f };
    }
    if i == nx && side_kind(p, EAST, along) == INFLOW {
        let f = inflow(p, EAST, cell(cells, p, nx - 1, j));
        return Face { left: f, right: f };
    }
    let l = cell(cells, p, i - 1, j);
    let r = cell(cells, p, i, j);
    face_flux(p.gravity, l, r)
}

/// The face normal to `y` between `(i, j − 1)` and `(i, j)`, `j` from `0` to `ny`, turned from its
/// frame `(mass, y, x)` to `(mass, x, y)`.
pub fn y_face(cells: &[Cell4], p: &Params, i: i32, j: i32) -> Face {
    let ny = p.ny as i32;
    let along = along_y_side(p, i);
    let mut face;
    if j == 0 && side_kind(p, SOUTH, along) == INFLOW {
        let f = inflow(p, SOUTH, cell(cells, p, i, 0));
        face = Face { left: f, right: f };
    } else if j == ny && side_kind(p, NORTH, along) == INFLOW {
        let f = inflow(p, NORTH, cell(cells, p, i, ny - 1));
        face = Face { left: f, right: f };
    } else {
        let b = cell(cells, p, i, j - 1);
        let t = cell(cells, p, i, j);
        face = face_flux(
            p.gravity,
            [b[0], b[2], b[1], b[3]],
            [t[0], t[2], t[1], t[3]],
        );
    }
    face.left = [face.left[0], face.left[2], face.left[1]];
    face.right = [face.right[0], face.right[2], face.right[1]];
    face
}

/// Cell `k` a step `dt` on: what flows through its four faces, then friction. The `f64` solver's
/// `step` for one cell. `dt = 0` leaves it as it is.
pub fn update(cells: &[Cell4], p: &Params, k: usize, dt: f32) -> Cell4 {
    let c = cells[k];
    if dt <= 0.0 {
        return c;
    }
    let i = (k as u32 % p.nx) as i32;
    let j = (k as u32 / p.nx) as i32;
    let sx = dt / p.dx;
    let sy = dt / p.dy;
    let west = x_face(cells, p, i, j).right;
    let east = x_face(cells, p, i + 1, j).left;
    let south = y_face(cells, p, i, j).right;
    let north = y_face(cells, p, i, j + 1).left;
    let mut change = [0.0f32; 3];
    for a in 0..3 {
        change[a] += sx * west[a];
        change[a] += -sx * east[a];
        change[a] += sy * south[a];
        change[a] += -sy * north[a];
    }
    let h0 = c[0];
    let h = (h0 + change[0]).max(0.0);
    let mut qx = c[1] + change[1];
    let mut qy = c[2] + change[2];
    if h <= TWIN_DRY_DEPTH_M {
        qx = 0.0;
        qy = 0.0;
    } else if p.manning > 0.0 && h0 > TWIN_DRY_DEPTH_M {
        let q0 = (c[1] * c[1] + c[2] * c[2]).sqrt();
        let factor = 1.0 + p.gravity * p.manning * p.manning * dt * q0 / (h0 * h.powf(4.0 / 3.0));
        qx /= factor;
        qy /= factor;
    }
    [h, qx, qy, c[3]]
}

/// The fastest wave a cell carries, `max(|u|, |v|) + √(gh)`.
pub fn speed(p: &Params, c: Cell4) -> f32 {
    let u = velocity(c[0], c[1]).abs();
    let v = velocity(c[0], c[2]).abs();
    u.max(v) + (p.gravity * c[0]).sqrt()
}

/// The fastest wave on the grid: the maximum of [`speed`], which the GPU takes a workgroup at a
/// time and then over the workgroups. A maximum is exact, so the order does not matter.
pub fn fastest(cells: &[Cell4], p: &Params) -> f32 {
    cells.iter().fold(0.0, |most, &c| most.max(speed(p, c)))
}

/// The step to take: the stable step for `fastest` (`C min(Δx, Δx/s)`, as the `f64` solver's
/// `stable_step`), or `remaining` if that is shorter; `0` once nothing remains.
pub fn plan(p: &Params, fastest: f32, remaining: f32) -> f32 {
    if remaining <= 0.0 {
        return 0.0;
    }
    let size = p.dx.min(p.dy);
    let courant = SHALLOW_WATER_COURANT as f32;
    let stable = if fastest > 0.0 {
        courant * size.min(size / fastest)
    } else {
        courant * size
    };
    stable.min(remaining)
}

/// A mote carried by the flow. Eight floats on the GPU: `[x, y, u, v]` and
/// `[age, surface, alive, falling]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tracer {
    /// Where it is, `m` in the solver's frame.
    pub at: [f32; 2],
    /// The velocity it last moved at, `m/s`: its streak is drawn along it.
    pub velocity: [f32; 2],
    /// Simulated seconds since it was placed.
    pub age: f32,
    /// The water's surface where it is, or its own height in a falling sheet, `m`, for drawing it.
    pub surface: f32,
    /// Whether it is still on the water. One that runs aground or off the grid stops, and the CPU
    /// places it again.
    pub alive: bool,
    /// Its vertical velocity in a waterfall's falling sheet, `m/s`: below `0` there, `0` on the
    /// water. Only the GPU has the sheet ([`crate::fluid::jet`]), so the twin leaves it alone.
    pub falling: f32,
}

impl Tracer {
    /// A new tracer at `at`, `age` seconds old.
    pub fn new(at: [f32; 2], age: f32) -> Self {
        Self {
            at,
            velocity: [0.0; 2],
            age,
            surface: 0.0,
            alive: true,
            falling: 0.0,
        }
    }

    /// Its eight floats, as the GPU keeps it.
    pub fn to_floats(&self) -> [f32; 8] {
        let alive = if self.alive { 1.0 } else { 0.0 };
        [
            self.at[0],
            self.at[1],
            self.velocity[0],
            self.velocity[1],
            self.age,
            self.surface,
            alive,
            self.falling,
        ]
    }

    /// A tracer from its eight floats.
    pub fn from_floats(f: &[f32]) -> Self {
        Self {
            at: [f[0], f[1]],
            velocity: [f[2], f[3]],
            age: f[4],
            surface: f[5],
            alive: f[6] > 0.5,
            falling: f[7],
        }
    }
}

/// The index of the cell under `(x, y)`, or `None` off the grid.
pub fn cell_under(p: &Params, x: f32, y: f32) -> Option<usize> {
    let ci = (x / p.dx).floor();
    let cj = (y / p.dy).floor();
    if ci < 0.0 || cj < 0.0 || ci >= p.nx as f32 || cj >= p.ny as f32 {
        return None;
    }
    Some(cj as usize * p.nx as usize + ci as usize)
}

/// The water's velocity at `(x, y)`, interpolated between the four nearest cell centres; `None`
/// where the cell under it is dry or it is off the grid.
pub fn velocity_at(cells: &[Cell4], p: &Params, x: f32, y: f32) -> Option<[f32; 2]> {
    let under = cell_under(p, x, y)?;
    if cells[under][0] <= TWIN_DRY_DEPTH_M {
        return None;
    }
    let (nx, ny) = (p.nx as i32, p.ny as i32);
    let fx = (x / p.dx - 0.5).clamp(0.0, (nx - 1) as f32);
    let fy = (y / p.dy - 0.5).clamp(0.0, (ny - 1) as f32);
    let i0 = fx.floor() as i32;
    let j0 = fy.floor() as i32;
    let i1 = (i0 + 1).min(nx - 1);
    let j1 = (j0 + 1).min(ny - 1);
    let tx = fx - i0 as f32;
    let ty = fy - j0 as f32;
    let v = |i: i32, j: i32| {
        let c = cells[(j * nx + i) as usize];
        [velocity(c[0], c[1]), velocity(c[0], c[2])]
    };
    let lerp =
        |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    let low = lerp(v(i0, j0), v(i1, j0), tx);
    let high = lerp(v(i0, j1), v(i1, j1), tx);
    Some(lerp(low, high, ty))
}

/// `tracer` a step `dt` on: the midpoint (second-order Runge–Kutta) step through [`velocity_at`],
/// older by `dt`. One that is not alive stays as it is; one whose path meets dry bed or leaves the
/// grid stops where it was and is no longer alive.
pub fn advect_tracer(cells: &[Cell4], p: &Params, tracer: Tracer, dt: f32) -> Tracer {
    if !tracer.alive || dt <= 0.0 {
        return tracer;
    }
    let mut out = tracer;
    out.age = tracer.age + dt;
    let [x, y] = tracer.at;
    let Some(first) = velocity_at(cells, p, x, y) else {
        out.alive = false;
        return out;
    };
    let mx = x + 0.5 * dt * first[0];
    let my = y + 0.5 * dt * first[1];
    let Some(middle) = velocity_at(cells, p, mx, my) else {
        out.alive = false;
        return out;
    };
    let nx = x + dt * middle[0];
    let ny = y + dt * middle[1];
    let Some(under) = cell_under(p, nx, ny) else {
        out.alive = false;
        return out;
    };
    out.at = [nx, ny];
    out.velocity = middle;
    out.surface = cells[under][0] + cells[under][3];
    out
}

/// The panel's figures for a grid: see [`cell_stats`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// The sum of the depths, `m`: times a cell's area, the water's volume.
    pub depth_sum: f32,
    /// The flow out through the east side, `m³/s`: `qx dy` summed down the last column.
    pub outflow: f32,
    /// The fastest water, `m/s`.
    pub max_speed: f32,
    /// The highest Froude number, `|u| / √(gh)`.
    pub max_froude: f32,
}

impl Stats {
    /// As the GPU keeps it: `[depth_sum, outflow, max_speed, max_froude]`.
    pub fn to_floats(&self) -> [f32; 4] {
        [
            self.depth_sum,
            self.outflow,
            self.max_speed,
            self.max_froude,
        ]
    }

    /// From the GPU's four floats.
    pub fn from_floats(f: &[f32]) -> Self {
        Self {
            depth_sum: f[0],
            outflow: f[1],
            max_speed: f[2],
            max_froude: f[3],
        }
    }
}

/// Cell `k`'s share of the [`Stats`]: its depth, its flow out if it is in the last column, its
/// speed and its Froude number (both `0` in water shallower than [`TWIN_FIGURE_DEPTH_M`], a film at
/// a wet edge).
pub fn cell_stats(p: &Params, k: usize, c: Cell4) -> Stats {
    let i = k as u32 % p.nx;
    let (speed, froude) = if c[0] >= TWIN_FIGURE_DEPTH_M {
        let u = velocity(c[0], c[1]);
        let v = velocity(c[0], c[2]);
        let speed = (u * u + v * v).sqrt();
        (speed, speed / (p.gravity * c[0]).sqrt())
    } else {
        (0.0, 0.0)
    };
    let outflow = if i == p.nx - 1 { c[1] * p.dy } else { 0.0 };
    Stats {
        depth_sum: c[0],
        outflow,
        max_speed: speed,
        max_froude: froude,
    }
}

/// Two shares of the [`Stats`] together: sums summed, maxima maximised.
pub fn combine(a: Stats, b: Stats) -> Stats {
    Stats {
        depth_sum: a.depth_sum + b.depth_sum,
        outflow: a.outflow + b.outflow,
        max_speed: a.max_speed.max(b.max_speed),
        max_froude: a.max_froude.max(b.max_froude),
    }
}

/// The [`Stats`] of a whole grid.
pub fn stats(cells: &[Cell4], p: &Params) -> Stats {
    cells
        .iter()
        .enumerate()
        .fold(Stats::default(), |all, (k, &c)| {
            combine(all, cell_stats(p, k, c))
        })
}

/// The water in `f32`, stepped as the GPU steps it.
#[derive(Clone, Debug, PartialEq)]
pub struct ShallowWaterTwin {
    /// The grid's parameters.
    pub params: Params,
    /// The cells, `[h, qx, qy, z]`, row by row.
    pub cells: Vec<Cell4>,
    /// The tracers it carries.
    pub tracers: Vec<Tracer>,
    /// The simulated time, `s`, summed in `f64` from each advance's `f32` time.
    pub time: f64,
}

/// What one [`ShallowWaterTwin::advance`] did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Advanced {
    /// The steps taken.
    pub steps: u32,
    /// The time the steps covered, `s`.
    pub elapsed: f32,
    /// The time asked for that the step budget did not reach, `s`; `0` when it all was.
    pub left: f32,
    /// The last step's length, `s`.
    pub last_dt: f32,
}

/// `water`'s cells in `f32`, `[h, qx, qy, z]` row by row.
pub fn cells_of(water: &ShallowWater) -> Vec<Cell4> {
    let (nx, ny) = water.size();
    let mut cells = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        for i in 0..nx {
            let (qx, qy) = water.discharge(i, j);
            cells.push([
                water.depth(i, j) as f32,
                qx as f32,
                qy as f32,
                water.bed(i, j) as f32,
            ]);
        }
    }
    cells
}

impl ShallowWaterTwin {
    /// `water` in `f32`, carrying no tracers.
    pub fn of(water: &ShallowWater) -> Self {
        Self {
            params: Params::of(water),
            cells: cells_of(water),
            tracers: Vec::new(),
            time: water.time(),
        }
    }

    /// One step of `dt`: the tracers moved through the cells as they were, then every cell
    /// [`update`]d from them.
    pub fn step(&mut self, dt: f32) {
        for k in 0..self.tracers.len() {
            self.tracers[k] = advect_tracer(&self.cells, &self.params, self.tracers[k], dt);
        }
        let next: Vec<Cell4> = (0..self.cells.len())
            .map(|k| update(&self.cells, &self.params, k, dt))
            .collect();
        self.cells = next;
    }

    /// Advance by `duration` seconds in at most `budget` steps, as the GPU does in one frame:
    /// each step [`plan`]ned from [`fastest`] and the time left, in `f32`.
    pub fn advance(&mut self, duration: f32, budget: u32) -> Advanced {
        let mut done = Advanced {
            steps: 0,
            elapsed: 0.0,
            left: duration,
            last_dt: 0.0,
        };
        for _ in 0..budget {
            let dt = plan(&self.params, fastest(&self.cells, &self.params), done.left);
            if dt <= 0.0 {
                break;
            }
            self.step(dt);
            done.left -= dt;
            done.elapsed += dt;
            done.steps += 1;
            done.last_dt = dt;
        }
        self.time += f64::from(done.elapsed);
        done
    }

    /// The [`Stats`] of the water as it is.
    pub fn stats(&self) -> Stats {
        stats(&self.cells, &self.params)
    }

    /// Write the water back into `water` (same grid), with the time.
    pub fn write_into(&self, water: &mut ShallowWater) {
        write_cells(&self.cells, self.params.nx as usize, self.time, water);
    }
}

/// Write `cells` (`[h, qx, qy, z]` row by row, `nx` across) and `time` into `water`, which must be
/// the same grid. The bed is not written: it does not change.
pub fn write_cells(cells: &[Cell4], nx: usize, time: f64, water: &mut ShallowWater) {
    assert_eq!(water.size().0, nx);
    assert_eq!(water.size().0 * water.size().1, cells.len());
    for (k, c) in cells.iter().enumerate() {
        water.set_water(
            k % nx,
            k / nx,
            f64::from(c[0].max(0.0)),
            (f64::from(c[1]), f64::from(c[2])),
        );
    }
    water.set_time(time);
}

#[cfg(test)]
#[path = "../../tst/fluid/twin_tests.rs"]
mod tests;
