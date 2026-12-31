//! Gas past a shape, by the lattice Boltzmann method in two dimensions (D2Q9).
//!
//! A gas is a cloud of molecules, and the lattice Boltzmann method keeps, per node of a square grid,
//! how many of them move along each of nine directions: at rest, the four sides and the four
//! diagonals. Each step they **collide** (relax towards the mix a gas at that density and velocity
//! has at equilibrium) and **stream** (move one node along their direction). Density, velocity and
//! stress are sums over the nine. In the limit of slow flow this is the Navier–Stokes equations of a
//! nearly incompressible gas with a viscosity set by how fast the collisions relax. That suits wind
//! past a body (well under a fifth of the speed of sound), not shocks.
//!
//! Everything here is in **lattice units**: the node spacing, the step and the gas's density at
//! rest are `1`. A scene scales them to metres, seconds and kilograms. The speed of sound is
//! `1/√3`, so the flow should stay under about `0.1` per step.
//!
//! # The scheme, and where each part comes from
//!
//! - **Lattice and equilibrium:** D2Q9, numbered as Zou & He ("On pressure and velocity boundary
//!   conditions for the lattice Boltzmann BGK model", Phys. Fluids 9, 1591 (1997),
//!   arXiv:comp-gas/9611001, Eq. 3): `0` at rest; `1`–`4` along `+x, +y, −x, −y`, weight `1/9`;
//!   `5`–`8` along `(1,1), (−1,1), (−1,−1), (1,−1)`, weight `1/36`; `4/9` at rest; `c_s² = 1/3`.
//!   The equilibrium is `f_eq = ρ t_i [1 + c_i·u/c_s² + Q_i:uu/(2c_s⁴)]`, `Q_i = c_i c_i − c_s² I`.
//! - **Collision: regularized BGK** (Latt & Chopard, "Lattice Boltzmann method with regularized
//!   pre-collision distribution functions", arXiv:physics/0506157, Math. Comput. Simul. 72, 165
//!   (2006)). The non-equilibrium part is replaced by the part of it the stress carries,
//!   `f⁽¹⁾ = t_i/(2c_s⁴) Q_i:Π^neq`, and the outgoing populations are `f_eq + (1 − ω) f⁽¹⁾`, with
//!   `ν = c_s²(1/ω − 1/2)`. It drops the higher moments that make plain BGK unstable at small
//!   viscosity.
//! - **Small eddies: Smagorinsky's model** (Hou, Sterling, Chen & Doolen, "A lattice Boltzmann
//!   subgrid model for high Reynolds number flows", arXiv:comp-gas/9401004, Fields Inst. Commun. 6,
//!   151 (1996)). The eddy viscosity `C Δ² |S|` is added to the gas's, `τ = 3(ν₀ + C Δ² |S|) + 1/2`,
//!   with `|S|` from the non-equilibrium stress, their Eq. 26:
//!   `Q^½ = (τ₀ + 3CΔ²|S|)(2ρ/3)|S|`, `Q = Π^neq:Π^neq`. Solved for `τ` (our algebra; the root of a
//!   quadratic, see [`relaxation_time`]). `Δ` is taken as one node; the paper's filter width was not
//!   found in it. `C = 0` is the plain gas, as the benchmark tests run it.
//! - **Inflow and outflow: Zou & He.** Their velocity boundary (Eq. 18, written for a south wall)
//!   turned to face the west; their pressure boundary (Eqs. 22–23, written for an inlet) turned to
//!   face the east as the outlet. The rotations are ours, written out on `west_inflow` and
//!   `east_outflow`.
//! - **A viscous layer before the outlet** (Wissocq et al., arXiv:1701.07734, §4): the relaxation
//!   time rises smoothly to `1` over the last columns, so a wake is damped before Zou & He's outlet,
//!   which would turn it back; see [`sponge_relaxation_time`].
//! - **Flat walls: half-way bounce-back**, second order (Zou & He, §2): what leaves towards the wall
//!   comes back reversed in the same step.
//! - **The shape: Bouzidi's quadratic interpolated bounce-back** (Bouzidi, Firdaouss & Lallemand,
//!   Phys. Fluids 13, 3452 (2001); paywalled, read as Peng, Ayala & Wang quote it, "A comparative
//!   study of immersed boundary method and interpolated bounce-back scheme for no-slip boundary
//!   treatment in the lattice Boltzmann method", arXiv:1906.05445, Eq. 11a for `q < 1/2` and 11b for
//!   `q ≥ 1/2`; their simple bounce-back, Eq. 10, where the nodes the interpolation needs are not
//!   gas). `q` is how far along the link from the gas node the surface lies, so a circle is a
//!   circle, not a staircase. The shape does not move.
//! - **The force on the shape: Galilean-invariant momentum exchange** (Wen, Zhang, Tu, Wang & Fang,
//!   J. Comput. Phys. 266, 161 (2014), as Peng et al. give it, Eq. 17a), summed over the shape's
//!   links each step: what reached the surface and what came back from it.
//!
//! # Order of a step
//!
//! The grid holds what left each node in the last collision. A step visits every gas node once and,
//! for it alone: pulls in what its neighbours sent (half-way bounce-back from beyond a wall, the
//! wrap across a periodic side, Bouzidi's rule from the shape, Zou & He's at an open end), adds the
//! shape's links to the force, and collides. One pass, each node written by itself only, which is
//! how a GPU kernel runs it (`compute/`, later) and how the CPU splits it into bands of rows.

use std::thread;

/// D2Q9's directions, numbered as Zou & He's Eq. 3.
const DIRECTIONS: usize = 9; // ALGORITHM CONSTANT: D2Q9
/// D2Q9's velocities along `x`, Zou & He's Eq. 3.
const CX: [i32; DIRECTIONS] = [0, 1, 0, -1, 0, 1, -1, -1, 1]; // ALGORITHM CONSTANT: D2Q9
/// D2Q9's velocities along `y`, Zou & He's Eq. 3.
const CY: [i32; DIRECTIONS] = [0, 0, 1, 0, -1, 1, 1, -1, -1]; // ALGORITHM CONSTANT: D2Q9
/// The same, as `[c_x, c_y]` per direction.
const VELOCITY: [[i32; 2]; DIRECTIONS] = pairs(CX, CY); // ALGORITHM CONSTANT: D2Q9
/// D2Q9's weights by `|c|²`, Zou & He's Eq. 3: at rest.
const W0: f64 = 4.0 / 9.0; // ALGORITHM CONSTANT: D2Q9
/// Along a side, `|c|² = 1`.
const W1: f64 = 1.0 / 9.0; // ALGORITHM CONSTANT: D2Q9
/// Along a diagonal, `|c|² = 2`.
const W2: f64 = 1.0 / 36.0; // ALGORITHM CONSTANT: D2Q9
/// The weights per direction.
const WEIGHT: [f64; DIRECTIONS] = [W0, W1, W1, W1, W1, W2, W2, W2, W2]; // ALGORITHM CONSTANT: D2Q9
/// The direction opposite each, for bounce-back.
const OPPOSITE: [usize; DIRECTIONS] = [0, 3, 4, 1, 2, 7, 8, 5, 6]; // ALGORITHM CONSTANT: D2Q9
/// The lattice's speed of sound squared, `c_s² = 1/3`.
const SOUND_SPEED_SQ: f64 = 1.0 / 3.0; // ALGORITHM CONSTANT: D2Q9
/// Below this many nodes a step runs on one thread: spawning costs more (measured).
const NODES_PER_THREAD: usize = 4096; // ALGORITHM CONSTANT: threading

/// `x` and `y` zipped into pairs.
const fn pairs(x: [i32; DIRECTIONS], y: [i32; DIRECTIONS]) -> [[i32; 2]; DIRECTIONS] {
    let mut out = [[0; 2]; DIRECTIONS];
    let mut i = 0;
    while i < DIRECTIONS {
        out[i] = [x[i], y[i]];
        i += 1;
    }
    out
}

/// What lies beyond the west and east sides of the grid.
#[derive(Clone, Debug, PartialEq)]
pub enum Ends {
    /// Walls, without slip: half-way bounce-back.
    Walls,
    /// The east side joins the west.
    Periodic,
    /// Gas comes in at the west at a set velocity, one per row (south first), and leaves at the
    /// east at a set density, flowing straight out.
    Open {
        /// The velocity of each row at the inlet, `[u_x, u_y]` per step, south row first.
        inflow: Vec<[f64; 2]>,
        /// The density at the outlet; its pressure is `c_s²` times it.
        outflow_density: f64,
        /// How many columns before the outlet the gas is made more viscous, to damp a wake before
        /// it reaches the outlet (`0` for none). See [`sponge_relaxation_time`].
        sponge: usize,
    },
}

/// The relaxation time in a column of the viscous layer before the outlet: from the gas's own
/// `tau0` at its upstream edge up to `1` at the outlet, as `sin²` of the distance in
/// (`depth`, `0` to `1`).
///
/// Zou & He's outlet holds the pressure even across a passing eddy, and turns its sideways flow
/// back into the grid; at small viscosity the wake reaching it grows without limit (seen in
/// DFG 2D-2 at `τ = 0.515`). Wissocq, Gourdain, Malaspinas & Eyssartier ("Regularized
/// characteristic boundary conditions for the lattice-Boltzmann methods at high Reynolds number
/// flows", arXiv:1701.07734, J. Comput. Phys. (2017), §4) put a "viscosity sponge zone" before
/// their outlet, "inside which the relaxation time is increased up to Δt with a sinusoidal shape
/// in order to smoothly increase the numerical dissipation"; their introduction warns that a
/// sudden increase reflects sound back. `Δt` is `1` in lattice units. The `sin²` form (smooth at
/// both edges) is ours. A gas already more viscous (`tau0 > 1`) is left as it is.
pub fn sponge_relaxation_time(tau0: f64, depth: f64) -> f64 {
    let ramp = (0.5 * std::f64::consts::PI * depth.clamp(0.0, 1.0))
        .sin()
        .powi(2);
    tau0 + (tau0.max(1.0) - tau0) * ramp
}

/// What lies beyond the south and north sides of the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Banks {
    /// Walls, without slip: half-way bounce-back.
    Walls,
    /// The north side joins the south.
    Periodic,
}

/// A solid shape in the gas, in the grid's coordinates: node `(x, y)` is at the point `(x, y)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// A circle (a cylinder across the flow).
    Circle {
        /// Its centre, in nodes.
        centre: [f64; 2],
        /// Its radius, in nodes.
        radius: f64,
    },
}

impl Shape {
    /// Whether a point is inside the shape (on the surface counts as inside).
    pub fn contains(&self, point: [f64; 2]) -> bool {
        match *self {
            Shape::Circle { centre, radius } => {
                let (dx, dy) = (point[0] - centre[0], point[1] - centre[1]);
                dx * dx + dy * dy <= radius * radius
            }
        }
    }

    /// Where the segment from `from` (outside) to `from + step` first meets the surface, as a
    /// fraction of the segment in `(0, 1]`; `None` if it does not.
    pub fn crossing(&self, from: [f64; 2], step: [f64; 2]) -> Option<f64> {
        match *self {
            Shape::Circle { centre, radius } => {
                // |m + t d|² = R², m = from − centre: a t² + 2 b t + c = 0, the nearer root.
                let m = [from[0] - centre[0], from[1] - centre[1]];
                let a = step[0] * step[0] + step[1] * step[1];
                let b = m[0] * step[0] + m[1] * step[1];
                let c = m[0] * m[0] + m[1] * m[1] - radius * radius;
                let discriminant = b * b - a * c;
                if a == 0.0 || discriminant < 0.0 {
                    return None;
                }
                let t = (-b - discriminant.sqrt()) / a;
                (t > 0.0 && t <= 1.0).then_some(t)
            }
        }
    }
}

/// Everything a [`GasFlow2d`] is built from. All in lattice units.
#[derive(Clone, Debug, PartialEq)]
pub struct GasSetup {
    /// Nodes along `x`, west to east.
    pub nx: usize,
    /// Nodes along `y`, south to north.
    pub ny: usize,
    /// The gas's kinematic viscosity, nodes² per step. Its relaxation time is `3ν + 1/2`.
    pub viscosity: f64,
    /// Smagorinsky's constant `C` (Hou et al.'s, the square of the usual `C_s`); `0` for none.
    pub smagorinsky: f64,
    /// West and east.
    pub ends: Ends,
    /// South and north.
    pub banks: Banks,
    /// The solid in the gas, if any. Nodes inside it are not gas.
    pub shape: Option<Shape>,
}

/// One link from a gas node into the shape, which Bouzidi's rule closes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Link {
    /// The gas node.
    node: usize,
    /// The direction from it into the shape (`ī`); what comes back travels the opposite way.
    toward: usize,
    /// How far along the link the surface lies, in `(0, 1]`.
    q: f64,
    /// The node one step away from the shape (`x_f + c_i`), if it is gas.
    next: Option<usize>,
    /// The node two steps away (`x_f + 2c_i`), if it is gas.
    after: Option<usize>,
}

/// A gas on a two-dimensional lattice, round a shape.
#[derive(Clone, Debug)]
pub struct GasFlow2d {
    nx: usize,
    ny: usize,
    /// What left each node in its last collision, nine per node, row by row (south first).
    f: Vec<f64>,
    /// The next step's, written while `f` is read.
    next: Vec<f64>,
    solid: Vec<bool>,
    /// The links into the shape, in the order of their nodes.
    links: Vec<Link>,
    /// Node `k`'s links are `links[link_start[k]..link_start[k + 1]]`.
    link_start: Vec<usize>,
    ends: Ends,
    banks: Banks,
    /// The gas's own relaxation time, `3ν + 1/2`.
    tau: f64,
    /// The relaxation time of each column: the gas's own, or more in the layer before an outlet.
    column_tau: Vec<f64>,
    smagorinsky: f64,
    /// The force the gas put on the shape in the last step.
    force: [f64; 2],
    steps: u64,
}

/// The relaxation time with Smagorinsky's eddy viscosity added, from the gas's own `tau0`,
/// the constant `c`, the non-equilibrium stress's `Q = Π^neq:Π^neq` and the density.
///
/// Hou et al.'s Eq. 26 gives `|S|` through `Q^½ = τ (2ρ/3) |S|` with `τ = τ₀ + 3CΔ²|S|`: a
/// quadratic in `|S|`, `3CΔ²|S|² + τ₀|S| − 3Q^½/(2ρ) = 0`, whose positive root puts
/// `τ = [τ₀ + √(τ₀² + 18CΔ²Q^½/ρ)]/2` (our algebra), with `Δ = 1`. At `C = 0` it is `τ₀`.
pub fn relaxation_time(tau0: f64, c: f64, q: f64, density: f64) -> f64 {
    0.5 * (tau0 + (tau0 * tau0 + 18.0 * c * q.sqrt() / density).sqrt())
}

/// The relaxation time of a gas of kinematic viscosity `viscosity` (lattice units):
/// `ν = c_s²(τ − 1/2)`.
pub fn relaxation_time_of(viscosity: f64) -> f64 {
    viscosity / SOUND_SPEED_SQ + 0.5
}

/// The equilibrium populations of a gas at `density` and `velocity`.
pub fn equilibrium(density: f64, velocity: [f64; 2]) -> [f64; DIRECTIONS] {
    let usq = velocity[0] * velocity[0] + velocity[1] * velocity[1];
    std::array::from_fn(|i| {
        let cu = VELOCITY[i][0] as f64 * velocity[0] + VELOCITY[i][1] as f64 * velocity[1];
        WEIGHT[i] * density * (1.0 + 3.0 * cu + 4.5 * cu * cu - 1.5 * usq)
    })
}

/// Density and velocity of one node's populations.
fn moments(f: &[f64]) -> (f64, [f64; 2]) {
    let mut density = 0.0;
    let mut momentum = [0.0; 2];
    for i in 0..DIRECTIONS {
        density += f[i];
        momentum[0] += f[i] * VELOCITY[i][0] as f64;
        momentum[1] += f[i] * VELOCITY[i][1] as f64;
    }
    (density, [momentum[0] / density, momentum[1] / density])
}

/// One node's collision: regularized BGK at the relaxation time Smagorinsky's model gives.
fn collide_node(f: &[f64; DIRECTIONS], out: &mut [f64], tau0: f64, smagorinsky: f64) {
    // The moments, written out for D2Q9's velocities (the loops are the same sums, slower).
    let diagonals = f[5] + f[6] + f[7] + f[8];
    let density = f[0] + f[1] + f[2] + f[3] + f[4] + diagonals;
    let u = [
        (f[1] - f[3] + f[5] - f[6] - f[7] + f[8]) / density,
        (f[2] - f[4] + f[5] + f[6] - f[7] - f[8]) / density,
    ];
    // Π^neq = Π − Π^eq, Π^eq = ρ c_s² I + ρ u u (exact for D2Q9's second-order equilibrium).
    let neq = [
        f[1] + f[3] + diagonals - density * (SOUND_SPEED_SQ + u[0] * u[0]),
        f[5] - f[6] + f[7] - f[8] - density * u[0] * u[1],
        f[2] + f[4] + diagonals - density * (SOUND_SPEED_SQ + u[1] * u[1]),
    ];
    let tau = if smagorinsky == 0.0 {
        tau0
    } else {
        let q = neq[0] * neq[0] + 2.0 * neq[1] * neq[1] + neq[2] * neq[2];
        relaxation_time(tau0, smagorinsky, q, density)
    };
    let keep = 4.5 * (1.0 - 1.0 / tau);
    let usq = 1.5 * (u[0] * u[0] + u[1] * u[1]);
    let out: &mut [f64; DIRECTIONS] = out.try_into().expect("nine populations a node");
    for i in 0..DIRECTIONS {
        let (cx, cy) = (VELOCITY[i][0] as f64, VELOCITY[i][1] as f64);
        let cu = cx * u[0] + cy * u[1];
        let eq = density * (1.0 + 3.0 * cu + 4.5 * cu * cu - usq);
        // Q_i:Π^neq, Q_i = c_i c_i − c_s² I; t_i/(2c_s⁴) = 4.5 t_i.
        let q_pi = (cx * cx - SOUND_SPEED_SQ) * neq[0]
            + 2.0 * cx * cy * neq[1]
            + (cy * cy - SOUND_SPEED_SQ) * neq[2];
        out[i] = WEIGHT[i] * (eq + keep * q_pi);
    }
}

/// Zou & He's velocity boundary, their Eq. 18 turned from the south side to the west: the
/// unknowns are `f1, f5, f8`, and the node gets exactly the velocity `u`.
///
/// `ρ = [f0 + f2 + f4 + 2(f3 + f6 + f7)]/(1 − u_x)`, `f1 = f3 + (2/3)ρu_x`,
/// `f5 = f7 − (f2 − f4)/2 + ρu_x/6 + ρu_y/2`, `f8 = f6 + (f2 − f4)/2 + ρu_x/6 − ρu_y/2`.
fn west_inflow(f: &mut [f64; DIRECTIONS], [ux, uy]: [f64; 2]) {
    let rho = (f[0] + f[2] + f[4] + 2.0 * (f[3] + f[6] + f[7])) / (1.0 - ux);
    let half_cross = 0.5 * (f[2] - f[4]);
    f[1] = f[3] + 2.0 / 3.0 * rho * ux;
    f[5] = f[7] - half_cross + rho * ux / 6.0 + 0.5 * rho * uy;
    f[8] = f[6] + half_cross + rho * ux / 6.0 - 0.5 * rho * uy;
}

/// Zou & He's pressure boundary, their Eqs. 22–23 turned from the inlet to the outlet at the east:
/// `u_y = 0`, the unknowns are `f3, f6, f7`, and the node gets exactly the density `rho`.
///
/// `u_x = [f0 + f2 + f4 + 2(f1 + f5 + f8)]/ρ − 1`, `f3 = f1 − (2/3)ρu_x`,
/// `f7 = f5 + (f2 − f4)/2 − ρu_x/6`, `f6 = f8 − (f2 − f4)/2 − ρu_x/6`.
fn east_outflow(f: &mut [f64; DIRECTIONS], rho: f64) {
    let ux = (f[0] + f[2] + f[4] + 2.0 * (f[1] + f[5] + f[8])) / rho - 1.0;
    let half_cross = 0.5 * (f[2] - f[4]);
    f[3] = f[1] - 2.0 / 3.0 * rho * ux;
    f[7] = f[5] + half_cross - rho * ux / 6.0;
    f[6] = f[8] - half_cross - rho * ux / 6.0;
}

/// `at` brought onto `0..n`: wrapped if `periodic`, else `None` when off it.
fn wrap(at: i64, n: usize, periodic: bool) -> Option<usize> {
    let n = n as i64;
    if (0..n).contains(&at) {
        Some(at as usize)
    } else if periodic {
        Some(at.rem_euclid(n) as usize)
    } else {
        None
    }
}

/// What a step reads: the lattice as the last step left it.
struct Before<'a> {
    nx: usize,
    ny: usize,
    f: &'a [f64],
    solid: &'a [bool],
    links: &'a [Link],
    link_start: &'a [usize],
    ends: &'a Ends,
    banks: Banks,
    column_tau: &'a [f64],
    smagorinsky: f64,
}

impl Before<'_> {
    fn at(&self, node: usize, i: usize) -> f64 {
        self.f[node * DIRECTIONS + i]
    }

    /// Node `node`'s next state, into `out`; returns the force its links put on the shape.
    fn update(&self, node: usize, x: i64, y: i64, out: &mut [f64]) -> [f64; 2] {
        if self.solid[node] {
            out.copy_from_slice(&equilibrium(1.0, [0.0, 0.0]));
            return [0.0; 2];
        }
        let (nx, ny) = (self.nx, self.ny);
        let open = matches!(self.ends, Ends::Open { .. });
        // Stream: what each neighbour sent this way. From beyond a wall, the node's own, reversed
        // (half-way bounce-back); from beyond an open end, a stand-in Zou & He replace.
        let inside = x > 0 && y > 0 && x < nx as i64 - 1 && y < ny as i64 - 1;
        let mut f: [f64; DIRECTIONS] = std::array::from_fn(|i| {
            let [cx, cy] = VELOCITY[i];
            if inside {
                return self.at((y - cy as i64) as usize * nx + (x - cx as i64) as usize, i);
            }
            let sy = wrap(y - cy as i64, ny, self.banks == Banks::Periodic);
            let sx = wrap(x - cx as i64, nx, *self.ends == Ends::Periodic);
            match (sx, sy) {
                (Some(sx), Some(sy)) => self.at(sy * nx + sx, i),
                (None, Some(_)) if open => self.at(node, i),
                _ => self.at(node, OPPOSITE[i]),
            }
        });
        let force = self.bounce_off_shape(node, &mut f);
        if let Ends::Open {
            inflow,
            outflow_density,
            ..
        } = self.ends
        {
            if x == 0 {
                west_inflow(&mut f, inflow[y as usize]);
            } else if x as usize == nx - 1 {
                east_outflow(&mut f, *outflow_density);
            }
        }
        collide_node(&f, out, self.column_tau[x as usize], self.smagorinsky);
        force
    }

    /// Bouzidi's quadratic interpolated bounce-back on the node's links into the shape, and the
    /// force they put on it (Wen et al.'s momentum exchange, the shape at rest).
    fn bounce_off_shape(&self, node: usize, f: &mut [f64; DIRECTIONS]) -> [f64; 2] {
        let mut force = [0.0; 2];
        for link in &self.links[self.link_start[node]..self.link_start[node + 1]] {
            let into = link.toward; // ī, towards the shape
            let back = OPPOSITE[into]; // i, away from it
            let q = link.q;
            let reached = self.at(node, into);
            let returned = match (link.next, link.after) {
                // Peng et al. Eq. 11a: f*_ī at x_f, x_ff and x_fff.
                (Some(next), Some(after)) if q < 0.5 => {
                    q * (2.0 * q + 1.0) * reached
                        + (1.0 + 2.0 * q) * (1.0 - 2.0 * q) * self.at(next, into)
                        - q * (1.0 - 2.0 * q) * self.at(after, into)
                }
                // Eq. 11b: f_i(x_ff, t+1) = f*_i(x_f), f_i(x_fff, t+1) = f*_i(x_ff).
                (Some(next), _) if q >= 0.5 => {
                    reached / (q * (2.0 * q + 1.0)) + (2.0 * q - 1.0) / q * self.at(node, back)
                        - (2.0 * q - 1.0) / (2.0 * q + 1.0) * self.at(next, back)
                }
                // Eq. 10: simple bounce-back.
                _ => reached,
            };
            f[back] = returned;
            // Eq. 17a with u_w = 0: e_ī f*_ī − e_i f_i = e_ī (f*_ī + f_i).
            let [cx, cy] = VELOCITY[into];
            force[0] += cx as f64 * (reached + returned);
            force[1] += cy as f64 * (reached + returned);
        }
        force
    }
}

/// How many cores a gas's step may share itself over: all of them, but one in unit tests, which run a
/// test on each core already. Sharing there made the slowest of them six times slower (measured
/// 2026-12-31 on 16 threads). [`by_rows`]'s own test shares.
pub(super) fn cores_to_share() -> usize {
    if cfg!(test) {
        1
    } else {
        thread::available_parallelism().map_or(1, |n| n.get())
    }
}

/// Runs `work(first_node, band)` over `out` in bands of whole rows, on as many of `cores` threads as
/// pay, and sums what the bands return.
fn by_rows<W>(cores: usize, out: &mut [f64], nx: usize, ny: usize, work: W) -> [f64; 2]
where
    W: Fn(usize, &mut [f64]) -> [f64; 2] + Sync,
{
    let threads = cores.min((nx * ny) / NODES_PER_THREAD).clamp(1, ny);
    if threads == 1 {
        return work(0, out);
    }
    let rows = ny.div_ceil(threads);
    let work = &work;
    thread::scope(|scope| {
        let bands: Vec<_> = out
            .chunks_mut(rows * nx * DIRECTIONS)
            .enumerate()
            .map(|(band, chunk)| scope.spawn(move || work(band * rows * nx, chunk)))
            .collect();
        bands.into_iter().fold([0.0; 2], |sum, band| {
            let part = band.join().expect("a band of the gas panicked");
            [sum[0] + part[0], sum[1] + part[1]]
        })
    })
}

impl GasFlow2d {
    /// A gas at rest at density `1`, round the setup's shape.
    ///
    /// # Panics
    ///
    /// If the grid is smaller than `3 × 3`, the viscosity is not positive, or an open inflow
    /// does not give one velocity per row.
    pub fn new(setup: GasSetup) -> Self {
        let GasSetup {
            nx,
            ny,
            viscosity,
            smagorinsky,
            ends,
            banks,
            shape,
        } = setup;
        assert!(nx >= 3 && ny >= 3, "a gas needs at least 3 × 3 nodes");
        assert!(viscosity > 0.0, "the viscosity must be positive");
        if let Ends::Open { inflow, .. } = &ends {
            assert_eq!(inflow.len(), ny, "an inflow needs one velocity per row");
        }
        let n = nx * ny;
        let tau = relaxation_time_of(viscosity);
        let sponge = match &ends {
            Ends::Open { sponge, .. } => (*sponge).min(nx),
            _ => 0,
        };
        // The layer's depth at column x: 0 at its upstream edge, 1 at the outlet column.
        let column_tau = (0..nx)
            .map(|x| match (x + sponge).checked_sub(nx) {
                Some(into) if sponge > 0 => {
                    sponge_relaxation_time(tau, (into + 1) as f64 / sponge as f64)
                }
                _ => tau,
            })
            .collect();
        let solid: Vec<bool> = (0..n)
            .map(|k| shape.is_some_and(|s| s.contains([(k % nx) as f64, (k / nx) as f64])))
            .collect();
        let rest = equilibrium(1.0, [0.0, 0.0]);
        let f: Vec<f64> = (0..n).flat_map(|_| rest).collect();
        let mut gas = Self {
            nx,
            ny,
            next: f.clone(),
            f,
            solid,
            links: Vec::new(),
            link_start: vec![0; n + 1],
            ends,
            banks,
            tau,
            column_tau,
            smagorinsky,
            force: [0.0; 2],
            steps: 0,
        };
        if let Some(shape) = shape {
            gas.links = gas.links_into(&shape);
            for link in &gas.links {
                gas.link_start[link.node + 1] += 1;
            }
            for k in 0..n {
                gas.link_start[k + 1] += gas.link_start[k];
            }
        }
        gas
    }

    /// Nodes along `x`.
    pub fn nx(&self) -> usize {
        self.nx
    }

    /// Nodes along `y`.
    pub fn ny(&self) -> usize {
        self.ny
    }

    /// Steps taken.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// The gas's own relaxation time, `3ν + 1/2`.
    pub fn relaxation_time(&self) -> f64 {
        self.tau
    }

    /// Whether node `(x, y)` is inside the shape.
    pub fn is_solid(&self, x: usize, y: usize) -> bool {
        self.solid[y * self.nx + x]
    }

    /// The density at node `(x, y)`; its pressure is `c_s² = 1/3` times it. (A collision keeps
    /// density and momentum, so what left the node has the gas's.)
    pub fn density(&self, x: usize, y: usize) -> f64 {
        moments(self.node(y * self.nx + x)).0
    }

    /// The velocity at node `(x, y)`, nodes per step.
    pub fn velocity(&self, x: usize, y: usize) -> [f64; 2] {
        moments(self.node(y * self.nx + x)).1
    }

    /// The gas's total mass, over every node that is not solid.
    pub fn mass(&self) -> f64 {
        (0..self.nx * self.ny)
            .filter(|&k| !self.solid[k])
            .map(|k| self.node(k).iter().sum::<f64>())
            .sum()
    }

    /// The force the gas put on the shape in the last step, `[drag along x, lift along y]`,
    /// momentum per step (per unit depth).
    pub fn force(&self) -> [f64; 2] {
        self.force
    }

    /// Sets every gas node to equilibrium at the density and velocity `state(x, y)` gives.
    pub fn fill(&mut self, state: impl Fn(usize, usize) -> (f64, [f64; 2])) {
        for k in 0..self.nx * self.ny {
            if !self.solid[k] {
                let (density, velocity) = state(k % self.nx, k / self.nx);
                self.f[k * DIRECTIONS..(k + 1) * DIRECTIONS]
                    .copy_from_slice(&equilibrium(density, velocity));
            }
        }
    }

    /// Takes `steps` steps.
    pub fn advance(&mut self, steps: u64) {
        for _ in 0..steps {
            self.step();
        }
    }

    /// One step: every gas node pulls in what reached it, and collides.
    pub fn step(&mut self) {
        let before = Before {
            nx: self.nx,
            ny: self.ny,
            f: &self.f,
            solid: &self.solid,
            links: &self.links,
            link_start: &self.link_start,
            ends: &self.ends,
            banks: self.banks,
            column_tau: &self.column_tau,
            smagorinsky: self.smagorinsky,
        };
        let nx = self.nx;
        self.force = by_rows(
            cores_to_share(),
            &mut self.next,
            nx,
            self.ny,
            |first, band| {
                let mut force = [0.0; 2];
                for (row, cells) in band.chunks_mut(nx * DIRECTIONS).enumerate() {
                    let y = (first / nx + row) as i64;
                    for (x, out) in cells.chunks_mut(DIRECTIONS).enumerate() {
                        let node = first + row * nx + x;
                        let part = before.update(node, x as i64, y, out);
                        force[0] += part[0];
                        force[1] += part[1];
                    }
                }
                force
            },
        );
        std::mem::swap(&mut self.f, &mut self.next);
        self.steps += 1;
    }

    fn node(&self, k: usize) -> &[f64] {
        &self.f[k * DIRECTIONS..(k + 1) * DIRECTIONS]
    }

    /// The node `(x + dx, y + dy)`, wrapped across periodic sides; `None` off the grid.
    fn neighbour(&self, node: usize, dx: i32, dy: i32) -> Option<usize> {
        let x = wrap(
            (node % self.nx) as i64 + dx as i64,
            self.nx,
            self.ends == Ends::Periodic,
        )?;
        let y = wrap(
            (node / self.nx) as i64 + dy as i64,
            self.ny,
            self.banks == Banks::Periodic,
        )?;
        Some(y * self.nx + x)
    }

    /// Every link from a gas node into the shape, with where its surface lies, node by node.
    fn links_into(&self, shape: &Shape) -> Vec<Link> {
        let mut links = Vec::new();
        for node in 0..self.nx * self.ny {
            if self.solid[node] {
                continue;
            }
            let at = [(node % self.nx) as f64, (node / self.nx) as f64];
            for (toward, &[cx, cy]) in VELOCITY.iter().enumerate().skip(1) {
                let Some(wall) = self.neighbour(node, cx, cy) else {
                    continue;
                };
                if !self.solid[wall] {
                    continue;
                }
                let q = shape.crossing(at, [cx as f64, cy as f64]).unwrap_or(0.5);
                let gas = |k: Option<usize>| k.filter(|&k| !self.solid[k]);
                let next = gas(self.neighbour(node, -cx, -cy));
                let after = next.and_then(|k| gas(self.neighbour(k, -cx, -cy)));
                links.push(Link {
                    node,
                    toward,
                    q,
                    next,
                    after,
                });
            }
        }
        links
    }
}

#[cfg(test)]
#[path = "../../tst/fluid/lattice_boltzmann_tests.rs"]
mod tests;
