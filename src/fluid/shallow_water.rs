//! Water over a bed, depth-averaged: the two-dimensional shallow-water (Saint-Venant) equations.
//!
//! # The equations
//!
//! For a depth `h(t, x, y)`, discharges `q = (hu, hv)` and a bed `z_b(x, y)` (Delestre et al.,
//! "FullSWOF: A free software package for the simulation of shallow water flows",
//! arXiv:1401.4125 v3, eq. 1, without rain or infiltration):
//!
//! ```text
//! ∂t h  + ∂x(hu)              + ∂y(hv)              = 0
//! ∂t hu + ∂x(hu² + gh²/2)     + ∂y(huv)             = gh(−∂x z_b − S_fx)
//! ∂t hv + ∂x(huv)             + ∂y(hv² + gh²/2)     = gh(−∂y z_b − S_fy)
//! ```
//!
//! with Manning's friction `S_f = n² u|u| / h^{4/3}` (their eq. 3, `C_f = n²`).
//!
//! # The scheme
//!
//! FullSWOF's, §4, at first order in space and time. That paper was read in arXiv's v3 PDF.
//!
//! - **Finite volume** on a rectangular grid of cells `dx` by `dy` (their eq. 10, in 2D §4.4):
//!   each cell's state changes by what flows through its four faces in a step `dt`.
//! - **The flux through a face** is HLL (Harten, Lax & van Leer 1983, as their eq. 11), with the
//!   wave speeds `c₁ = min(u − √(gh))`, `c₂ = max(u + √(gh))` over the two sides. The tangential
//!   momentum is carried by the mass flux from the upwind side (their §4.4, after Toro's HLLC).
//! - **The hydrostatic reconstruction** (Audusse et al. 2004, as their eq. 13) puts both sides of
//!   a face on the higher of the two beds: `h_L = max(h_i + z_i − max(z_i, z_{i+1}), 0)`, and the
//!   same on the right. Each side then adds `(g/2)(h² − h_L²)` to its own momentum flux (their
//!   §4.3.1). A lake at rest then stays exactly at rest over any bed, and the depth stays positive.
//!   At first order their centred term `Fc` is zero.
//! - **Friction** is semi-implicit, after the convective step (Bristeau & Coussin 2001, as their
//!   §4.3.2): `q ← q* / (1 + g n² dt |qⁿ| / (hⁿ (h*)^{4/3}))`. The PDF's typesetting of that
//!   denominator is ambiguous; this is the reading whose dimensions match the source term
//!   `g n² q|q| / h^{7/3}`, and so the steady uniform flow it gives is Manning's (see the tests).
//! - **The time step** is `C min(dx, dy) / max(|u| + √(gh), |v| + √(gh))`, `C` =
//!   [`SHALLOW_WATER_COURANT`], capped at `C min(dx, dy)` seconds when the water is still (their
//!   eq. 12 and the line after it).
//!
//! # The boundaries
//!
//! Each side of the grid is a [`Boundary`], applied as a ghost cell outside it on the same bed as
//! the cell inside. A subcritical boundary is given one value, a supercritical inflow two (SWASHES,
//! Delestre et al. 2013, §2.2).
//!
//! # Units
//!
//! SI throughout: metres, seconds, `m²/s` for a discharge per unit width. Rows run along `y`
//! (`j`), columns along `x` (`i`). Cell `(i, j)` covers `[i dx, (i + 1) dx] × [j dy, (j + 1) dy]`.

use crate::fluid::constants::{DRY_DEPTH_M, SHALLOW_WATER_COURANT};

/// What lies beyond one side of the grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Boundary {
    /// A wall: nothing passes, and the flow reflects.
    Wall,
    /// An open side the flow leaves through freely: the ghost cell copies the one inside. One way:
    /// where the inside cell flows back towards the grid (an eddy at the outlet), the side is a
    /// wall to it, so it cannot draw water in from nowhere.
    Outflow,
    /// Water fed in: `discharge` per unit width into the grid (`m²/s`), at the inside cell's depth,
    /// or at `depth` too where the inflow is supercritical. Moving straight in.
    Inflow {
        /// The discharge in, per unit width, `m²/s`.
        discharge: f64,
        /// The depth it comes in at, or `None` to take the inside cell's.
        depth: Option<f64>,
        /// Where along the side it comes in, `(from, to)` in metres from the side's start (`y` on
        /// the west and east, `x` on the south and north): a river's mouth in a wider valley. The
        /// rest of the side is a wall. `None` for the whole side.
        span: Option<(f64, f64)>,
    },
    /// The depth held at `depth` (a weir, a lake downstream), the velocity the inside cell's.
    Depth {
        /// The depth, `m`.
        depth: f64,
    },
}

impl Boundary {
    /// What this side is at `along` metres from its start: itself, or a wall where it is an inflow
    /// whose span does not reach there. A face belongs to the span if its cell's centre does.
    pub fn at(self, along: f64) -> Boundary {
        match self {
            Boundary::Inflow {
                span: Some((from, to)),
                ..
            } if !(from..to).contains(&along) => Boundary::Wall,
            other => other,
        }
    }
}

/// The four sides of the grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boundaries {
    /// `x = 0`.
    pub west: Boundary,
    /// `x = nx dx`.
    pub east: Boundary,
    /// `y = 0`.
    pub south: Boundary,
    /// `y = ny dy`.
    pub north: Boundary,
}

impl Boundaries {
    /// Walls all round.
    pub const CLOSED: Self = Self {
        west: Boundary::Wall,
        east: Boundary::Wall,
        south: Boundary::Wall,
        north: Boundary::Wall,
    };
}

/// The physical settings of a flow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Physics {
    /// The acceleration of gravity, `m/s²`.
    pub gravity: f64,
    /// Manning's roughness `n`, `s/m^{1/3}`; `0` for none.
    pub manning: f64,
}

/// One cell's state, with its bed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cell {
    h: f64,
    qx: f64,
    qy: f64,
    z: f64,
}

/// The velocity of discharge `q` at depth `h`: `0` where the cell is dry.
fn velocity(h: f64, q: f64) -> f64 {
    if h > DRY_DEPTH_M {
        q / h
    } else {
        0.0
    }
}

/// Water on a rectangular grid over a bed (see the module docs).
#[derive(Clone, Debug, PartialEq)]
pub struct ShallowWater {
    nx: usize,
    ny: usize,
    dx: f64,
    dy: f64,
    physics: Physics,
    boundaries: Boundaries,
    bed: Vec<f64>,
    depth: Vec<f64>,
    discharge_x: Vec<f64>,
    discharge_y: Vec<f64>,
    time: f64,
}

impl ShallowWater {
    /// A dry grid of `nx` by `ny` cells, each `dx` by `dy` metres, on a flat bed at `0`.
    ///
    /// # Panics
    ///
    /// If the grid is empty, a cell size is not positive and finite, or gravity is not.
    pub fn new(
        nx: usize,
        ny: usize,
        dx: f64,
        dy: f64,
        physics: Physics,
        boundaries: Boundaries,
    ) -> Self {
        assert!(nx > 0 && ny > 0, "an empty grid");
        assert!(dx > 0.0 && dx.is_finite() && dy > 0.0 && dy.is_finite());
        assert!(physics.gravity > 0.0 && physics.gravity.is_finite());
        assert!(physics.manning >= 0.0 && physics.manning.is_finite());
        let cells = nx * ny;
        Self {
            nx,
            ny,
            dx,
            dy,
            physics,
            boundaries,
            bed: vec![0.0; cells],
            depth: vec![0.0; cells],
            discharge_x: vec![0.0; cells],
            discharge_y: vec![0.0; cells],
            time: 0.0,
        }
    }

    /// Cells along `x` and along `y`.
    pub fn size(&self) -> (usize, usize) {
        (self.nx, self.ny)
    }

    /// A cell's width along `x` and `y`, `m`.
    pub fn cell(&self) -> (f64, f64) {
        (self.dx, self.dy)
    }

    /// The centre of cell `(i, j)`, `m`.
    pub fn centre(&self, i: usize, j: usize) -> (f64, f64) {
        ((i as f64 + 0.5) * self.dx, (j as f64 + 0.5) * self.dy)
    }

    /// The simulated time, `s`.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// The physical settings.
    pub fn physics(&self) -> Physics {
        self.physics
    }

    /// The boundaries.
    pub fn boundaries(&self) -> Boundaries {
        self.boundaries
    }

    /// Replaces the boundaries, as an inflow that changes.
    pub fn set_boundaries(&mut self, boundaries: Boundaries) {
        self.boundaries = boundaries;
    }

    fn index(&self, i: usize, j: usize) -> usize {
        assert!(
            i < self.nx && j < self.ny,
            "cell ({i}, {j}) outside the grid"
        );
        j * self.nx + i
    }

    /// The bed's height under cell `(i, j)`, `m`.
    pub fn bed(&self, i: usize, j: usize) -> f64 {
        self.bed[self.index(i, j)]
    }

    /// The water's depth in cell `(i, j)`, `m`.
    pub fn depth(&self, i: usize, j: usize) -> f64 {
        self.depth[self.index(i, j)]
    }

    /// The water surface's height over cell `(i, j)`: bed plus depth, `m`.
    pub fn surface(&self, i: usize, j: usize) -> f64 {
        let k = self.index(i, j);
        self.bed[k] + self.depth[k]
    }

    /// The discharge per unit width in cell `(i, j)`, `(hu, hv)`, `m²/s`.
    pub fn discharge(&self, i: usize, j: usize) -> (f64, f64) {
        let k = self.index(i, j);
        (self.discharge_x[k], self.discharge_y[k])
    }

    /// The depth-averaged velocity in cell `(i, j)`, `(u, v)`, `m/s`; `0` where it is dry.
    pub fn velocity(&self, i: usize, j: usize) -> (f64, f64) {
        let k = self.index(i, j);
        let h = self.depth[k];
        (
            velocity(h, self.discharge_x[k]),
            velocity(h, self.discharge_y[k]),
        )
    }

    /// The volume of water on the grid, `m³`.
    pub fn volume(&self) -> f64 {
        self.depth.iter().sum::<f64>() * self.dx * self.dy
    }

    /// Sets the bed under cell `(i, j)`, `m`.
    pub fn set_bed(&mut self, i: usize, j: usize, z: f64) {
        assert!(z.is_finite());
        let k = self.index(i, j);
        self.bed[k] = z;
    }

    /// Sets the water in cell `(i, j)`: its depth (`m`, not negative) and discharge (`m²/s`).
    pub fn set_water(&mut self, i: usize, j: usize, depth: f64, discharge: (f64, f64)) {
        assert!(depth >= 0.0 && depth.is_finite());
        assert!(discharge.0.is_finite() && discharge.1.is_finite());
        let k = self.index(i, j);
        self.depth[k] = depth;
        self.discharge_x[k] = discharge.0;
        self.discharge_y[k] = discharge.1;
    }

    /// Set the simulated time, in seconds: for a copy of the water stepped elsewhere, such as on the
    /// GPU, written back here.
    pub fn set_time(&mut self, time: f64) {
        assert!(time.is_finite());
        self.time = time;
    }

    /// The longest stable time step for the water as it is now (see the module docs), `s`.
    pub fn stable_step(&self) -> f64 {
        let g = self.physics.gravity;
        let mut fastest: f64 = 0.0;
        for k in 0..self.depth.len() {
            let h = self.depth[k];
            let wave = (g * h).sqrt();
            let u = velocity(h, self.discharge_x[k]).abs();
            let v = velocity(h, self.discharge_y[k]).abs();
            fastest = fastest.max(u.max(v) + wave);
        }
        let size = self.dx.min(self.dy);
        // `C min(Δx, Δx / s)` (their eq. 12 and the line after): the first bound only matters for
        // water almost still, where `Δx / s` would grow without limit.
        if fastest > 0.0 {
            SHALLOW_WATER_COURANT * size.min(size / fastest)
        } else {
            SHALLOW_WATER_COURANT * size
        }
    }

    /// Advances the water by `duration` seconds in stable steps; returns how many were taken.
    pub fn advance(&mut self, duration: f64) -> usize {
        assert!(duration >= 0.0 && duration.is_finite());
        let mut left = duration;
        let mut steps = 0;
        while left > 0.0 {
            let dt = self.stable_step().min(left);
            self.step(dt);
            left -= dt;
            steps += 1;
        }
        steps
    }

    /// The cell at `(i, j)`, where `i` may be `-1` or `nx` and `j` `-1` or `ny`: a ghost cell
    /// beyond that side's boundary. Not both at once (corners are never needed).
    fn cell_at(&self, i: isize, j: isize) -> Cell {
        let (nx, ny) = (self.nx as isize, self.ny as isize);
        let inside = |i: isize, j: isize| {
            let k = self.index(i as usize, j as usize);
            Cell {
                h: self.depth[k],
                qx: self.discharge_x[k],
                qy: self.discharge_y[k],
                z: self.bed[k],
            }
        };
        if (0..nx).contains(&i) && (0..ny).contains(&j) {
            return inside(i, j);
        }
        // The side, the cell inside it, and the direction pointing into the grid.
        let (boundary, cell, along_x, inward) = if i < 0 {
            (
                self.x_side_at(self.boundaries.west, j),
                inside(0, j),
                true,
                1.0,
            )
        } else if i >= nx {
            let side = self.x_side_at(self.boundaries.east, j);
            (side, inside(nx - 1, j), true, -1.0)
        } else if j < 0 {
            (
                self.y_side_at(self.boundaries.south, i),
                inside(i, 0),
                false,
                1.0,
            )
        } else {
            let side = self.y_side_at(self.boundaries.north, i);
            (side, inside(i, ny - 1), false, -1.0)
        };
        let (normal, tangent) = if along_x {
            (cell.qx, cell.qy)
        } else {
            (cell.qy, cell.qx)
        };
        let (h, normal, tangent) = match boundary {
            Boundary::Wall => (cell.h, -normal, tangent),
            // Out freely; but water the inside cell would draw back in meets a wall.
            Boundary::Outflow if inward * normal > 0.0 => (cell.h, -normal, tangent),
            Boundary::Outflow => (cell.h, normal, tangent),
            Boundary::Inflow {
                discharge, depth, ..
            } => (depth.unwrap_or(cell.h), inward * discharge, 0.0),
            Boundary::Depth { depth } => (
                depth,
                depth * velocity(cell.h, normal),
                depth * velocity(cell.h, tangent),
            ),
        };
        let (qx, qy) = if along_x {
            (normal, tangent)
        } else {
            (tangent, normal)
        };
        Cell {
            h,
            qx,
            qy,
            z: cell.z,
        }
    }

    /// The flux through a boundary face that feeds water in, in the face's frame
    /// `(mass, normal, tangent)` with the normal along `+x`: the physical flux of the water at the
    /// boundary, `(q, q²/h + gh²/2, 0)`, moving straight in with exactly the discharge asked for.
    /// `h` is the boundary's depth, or the inside cell's.
    ///
    /// Imposed as a flux rather than through a ghost cell, as HLL's diffusion between a ghost cell
    /// and the cell inside would let a little less or more through than the discharge (about `0.4%`
    /// in the tests' channels). `None` for a face that is not on an inflow boundary.
    fn boundary_inflow(&self, boundary: Boundary, inside: Cell, inward: f64) -> Option<[f64; 3]> {
        let Boundary::Inflow {
            discharge, depth, ..
        } = boundary
        else {
            return None;
        };
        let h = depth.unwrap_or(inside.h);
        let q = inward * discharge;
        if h <= DRY_DEPTH_M {
            // Water poured onto a dry bed: the mass comes in; its momentum with it once it is wet.
            return Some([q, 0.0, 0.0]);
        }
        Some([q, q * q / h + 0.5 * self.physics.gravity * h * h, 0.0])
    }

    /// [`Self::boundary_inflow`] for the face normal to `x` at `(i, j)`, between `i − 1` and `i`.
    fn inflow_flux(&self, i: isize, j: isize) -> Option<[f64; 3]> {
        let nx = self.nx as isize;
        let at = |i: isize| self.cell_at(i, j);
        if i == 0 {
            let side = self.x_side_at(self.boundaries.west, j);
            self.boundary_inflow(side, at(0), 1.0)
        } else if i == nx {
            let side = self.x_side_at(self.boundaries.east, j);
            self.boundary_inflow(side, at(nx - 1), -1.0)
        } else {
            None
        }
    }

    /// [`Self::boundary_inflow`] for the face normal to `y` at `(i, j)`, between `j − 1` and `j`,
    /// in that face's frame `(mass, y, x)`, as [`face_flux`] gives it there.
    fn inflow_flux_y(&self, i: isize, j: isize) -> Option<[f64; 3]> {
        let ny = self.ny as isize;
        let at = |j: isize| self.cell_at(i, j);
        if j == 0 {
            let side = self.y_side_at(self.boundaries.south, i);
            self.boundary_inflow(side, at(0), 1.0)
        } else if j == ny {
            let side = self.y_side_at(self.boundaries.north, i);
            self.boundary_inflow(side, at(ny - 1), -1.0)
        } else {
            None
        }
    }

    /// The west or east side as it is beside row `j` ([`Boundary::at`], along `y`).
    fn x_side_at(&self, side: Boundary, j: isize) -> Boundary {
        side.at((j as f64 + 0.5) * self.dy)
    }

    /// The south or north side as it is beside column `i` ([`Boundary::at`], along `x`).
    fn y_side_at(&self, side: Boundary, i: isize) -> Boundary {
        side.at((i as f64 + 0.5) * self.dx)
    }

    /// One step of `dt` seconds: the convective step, then friction.
    pub fn step(&mut self, dt: f64) {
        assert!(dt > 0.0 && dt.is_finite());
        let g = self.physics.gravity;
        let (nx, ny) = (self.nx as isize, self.ny as isize);
        let mut change = vec![[0.0; 3]; self.depth.len()];

        // Faces normal to x: between (i − 1, j) and (i, j), i = 0..=nx.
        for j in 0..ny {
            for i in 0..=nx {
                let (l, r) = (self.cell_at(i - 1, j), self.cell_at(i, j));
                let (left, right) = if let Some(flux) = self.inflow_flux(i, j) {
                    (flux, flux)
                } else {
                    face_flux(g, [l.h, l.qx, l.qy, l.z], [r.h, r.qx, r.qy, r.z])
                };
                let scale = dt / self.dx;
                if i > 0 {
                    let k = self.index((i - 1) as usize, j as usize);
                    change[k] = sub(change[k], scale, left);
                }
                if i < nx {
                    let k = self.index(i as usize, j as usize);
                    change[k] = add(change[k], scale, right);
                }
            }
        }
        // Faces normal to y: between (i, j − 1) and (i, j), j = 0..=ny. The normal discharge is qy.
        for j in 0..=ny {
            for i in 0..nx {
                let (b, t) = (self.cell_at(i, j - 1), self.cell_at(i, j));
                let (below, above) = if let Some(flux) = self.inflow_flux_y(i, j) {
                    (flux, flux)
                } else {
                    face_flux(g, [b.h, b.qy, b.qx, b.z], [t.h, t.qy, t.qx, t.z])
                };
                // Back from (mass, normal, tangent) to (mass, x, y).
                let (below, above) = (
                    [below[0], below[2], below[1]],
                    [above[0], above[2], above[1]],
                );
                let scale = dt / self.dy;
                if j > 0 {
                    let k = self.index(i as usize, (j - 1) as usize);
                    change[k] = sub(change[k], scale, below);
                }
                if j < ny {
                    let k = self.index(i as usize, j as usize);
                    change[k] = add(change[k], scale, above);
                }
            }
        }

        let manning = self.physics.manning;
        for (k, delta) in change.iter().enumerate() {
            let (h0, qx0, qy0) = (self.depth[k], self.discharge_x[k], self.discharge_y[k]);
            let h = (h0 + delta[0]).max(0.0);
            let (mut qx, mut qy) = (qx0 + delta[1], qy0 + delta[2]);
            if h <= DRY_DEPTH_M {
                qx = 0.0;
                qy = 0.0;
            } else if manning > 0.0 && h0 > DRY_DEPTH_M {
                let q0 = qx0.hypot(qy0);
                let factor = 1.0 + g * manning * manning * dt * q0 / (h0 * h.powf(4.0 / 3.0));
                qx /= factor;
                qy /= factor;
            }
            self.depth[k] = h;
            self.discharge_x[k] = qx;
            self.discharge_y[k] = qy;
        }
        self.time += dt;
    }
}

fn add(a: [f64; 3], scale: f64, b: [f64; 3]) -> [f64; 3] {
    [
        a[0] + scale * b[0],
        a[1] + scale * b[1],
        a[2] + scale * b[2],
    ]
}

fn sub(a: [f64; 3], scale: f64, b: [f64; 3]) -> [f64; 3] {
    add(a, -scale, b)
}

/// The flux through one face, in the face's frame: `(mass, normal momentum, tangential momentum)`.
/// Each side is `[h, q_normal, q_tangent, z]`. Returns the flux as the left cell loses it and as the
/// right cell gains it, which differ by the hydrostatic reconstruction's pressure corrections
/// (FullSWOF §4.3.1, `F_{i+1/2 L}` and `F_{i+1/2 R}`).
pub fn face_flux(g: f64, left: [f64; 4], right: [f64; 4]) -> ([f64; 3], [f64; 3]) {
    let [h_left, qn_left, qt_left, z_left] = left;
    let [h_right, qn_right, qt_right, z_right] = right;
    let (un_left, ut_left) = (velocity(h_left, qn_left), velocity(h_left, qt_left));
    let (un_right, ut_right) = (velocity(h_right, qn_right), velocity(h_right, qt_right));
    // The hydrostatic reconstruction: both sides on the higher bed.
    let top = z_left.max(z_right);
    let hl = (h_left + z_left - top).max(0.0);
    let hr = (h_right + z_right - top).max(0.0);
    let flux = hll(g, hl, un_left, ut_left, hr, un_right, ut_right);
    let correction =
        |h: f64, h_reconstructed: f64| 0.5 * g * (h * h - h_reconstructed * h_reconstructed);
    (
        [flux[0], flux[1] + correction(h_left, hl), flux[2]],
        [flux[0], flux[1] + correction(h_right, hr), flux[2]],
    )
}

/// The HLL flux between two states given by depth, normal and tangential velocity (FullSWOF eq. 11),
/// with the tangential momentum carried upwind (their §4.4).
fn hll(g: f64, hl: f64, ul: f64, vl: f64, hr: f64, ur: f64, vr: f64) -> [f64; 3] {
    let (cl, cr) = ((g * hl).sqrt(), (g * hr).sqrt());
    let c1 = (ul - cl).min(ur - cr);
    let c2 = (ul + cl).max(ur + cr);
    let physical = |h: f64, u: f64| [h * u, h * u * u + 0.5 * g * h * h];
    let (fl, fr) = (physical(hl, ul), physical(hr, ur));
    let mass_momentum = if c1 >= 0.0 {
        fl
    } else if c2 <= 0.0 {
        fr
    } else if c2 - c1 <= 0.0 {
        [0.0, 0.0]
    } else {
        let w = [hl, hl * ul];
        let e = [hr, hr * ur];
        let blend = |a: f64, b: f64, wa: f64, wb: f64| {
            (c2 * a - c1 * b) / (c2 - c1) + c1 * c2 / (c2 - c1) * (wb - wa)
        };
        [
            blend(fl[0], fr[0], w[0], e[0]),
            blend(fl[1], fr[1], w[1], e[1]),
        ]
    };
    let carried = if ul + ur > 0.0 { vl } else { vr };
    [
        mass_momentum[0],
        mass_momentum[1],
        carried * mass_momentum[0],
    ]
}

#[cfg(test)]
#[path = "../../tst/fluid/shallow_water_tests.rs"]
mod tests;
