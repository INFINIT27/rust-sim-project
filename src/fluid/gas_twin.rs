//! The three-dimensional gas solver in `f32`, kernel for kernel as the GPU runs it: the twin of
//! `compute/lattice_boltzmann.wgsl`.
//!
//! # Why a twin
//!
//! A shader cannot be unit-tested. So the GPU solver is written here first, in `f32` like the GPU,
//! function for function as the WGSL is, and held to the `f64` solver, [`GasFlow3d`]
//! (`tst/fluid/gas_twin_tests.rs`). The WGSL is a transcription of this file, and the GPU is held
//! to this file (`tst/compute/lattice_boltzmann_gpu_tests.rs`). The water's twin
//! ([`super::twin`]) is the pattern.
//!
//! # The same scheme
//!
//! Everything [`GasFlow3d`] does, in the same order a step: pull, Bouzidi's rule on the shape's
//! links, Hecht & Harting's condition at an open end, the regularized collision with Smagorinsky's
//! eddy viscosity. The links and the relaxation time of each column are the `f64` solver's own,
//! from its [`GasLayout`]. What differs:
//!
//! - **The populations are stored as their difference from rest**, `f_i − w_i`, the "DDF-shifting"
//!   of Lehmann, Krause, Amati, Sega, Harting & Gekle ("On the accuracy and performance of the
//!   lattice Boltzmann method with 64-bit, 32-bit and novel 16-bit number formats",
//!   arXiv:2112.08926, Phys. Rev. E 106, 015308 (2022), §2.2, Eqs. 1, 3, 4): the stored values
//!   gather round `0`, where floating point is finest, and the density is `1 + Σ(f_i − w_i)`.
//!   They find `f32` so stored as accurate as `f64` in almost every case. Every formula here is
//!   written so that only small quantities are summed: `ρ − 1` rather than `ρ`, `Π − c_s² I`
//!   rather than `Π` (our algebra, noted where it is used).
//! - **Structure of arrays:** direction `i` of node `k` is `f[i N + k]`, so neighbouring GPU
//!   threads read neighbouring words.
//! - **The force is summed in chunks** of [`FORCE_CHUNK`] nodes and then the chunks summed, as
//!   the GPU's workgroups do. The order of the sums within a chunk differs from the GPU's tree, so
//!   the two agree to round-off.
//! - **Each node's density and velocity** after the step are kept ([`GasTwin::fields`]): the GPU
//!   writes them for the views, which read nothing else.

use super::lattice_boltzmann::Banks;
use super::lattice_boltzmann_3d::{
    Ends3d, GasFlow3d, GasLayout, CX, CY, CZ, DIRECTIONS, OPPOSITE, SOUND_SPEED_SQ, VELOCITY,
    WEIGHT,
};

/// Walls at the ends, or on the sides: half-way bounce-back.
pub const SIDE_WALLS: u32 = 0; // ALGORITHM CONSTANT: shader's side kinds
/// The far side joins the near one.
pub const SIDE_PERIODIC: u32 = 1; // ALGORITHM CONSTANT: shader's side kinds
/// Gas in at the west at a velocity, out at the east at a density (the ends only).
pub const SIDE_OPEN: u32 = 2; // ALGORITHM CONSTANT: shader's side kinds
/// A link's `next` or `after` that is not gas.
pub const NO_NODE: u32 = u32::MAX; // ALGORITHM CONSTANT: shader's link format
/// The nodes a force sum covers before it is added to the total: the GPU's workgroup.
pub const FORCE_CHUNK: usize = 256; // ALGORITHM CONSTANT: matches GAS_WORKGROUP

/// Everything about the grid but its arrays: the GPU's uniform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GasParams {
    /// Nodes along `x`, `y`, `z`.
    pub size: [u32; 3],
    /// West and east: [`SIDE_WALLS`], [`SIDE_PERIODIC`] or [`SIDE_OPEN`].
    pub ends: u32,
    /// South and north: [`SIDE_WALLS`] or [`SIDE_PERIODIC`].
    pub banks: u32,
    /// Bottom and top.
    pub lids: u32,
    /// Smagorinsky's constant.
    pub smagorinsky: f32,
    /// The density held at an open outlet.
    pub outflow_density: f32,
    /// The part of the force that does not change, `Σ 2w c` over the links (the rest pressure on
    /// the shape: zero for a shape the gas surrounds), summed once in `f64` and added to each
    /// step's sum, so that the links' own sums hold only small quantities.
    pub rest_force: [f32; 3],
}

impl GasParams {
    /// How many nodes.
    pub fn count(&self) -> usize {
        self.size.iter().map(|&n| n as usize).product()
    }
}

/// A link into the shape, as the GPU stores it (its node is implied by the per-node offsets).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GasLink {
    /// The direction into the shape.
    pub toward: u32,
    /// Where along the link the surface lies.
    pub q: f32,
    /// The gas node one step away from the shape, or [`NO_NODE`].
    pub next: u32,
    /// Two steps away, or [`NO_NODE`].
    pub after: u32,
}

/// The three-dimensional gas in `f32`, laid out as the GPU holds it.
#[derive(Clone, Debug)]
pub struct GasTwin {
    /// The uniform.
    pub params: GasParams,
    /// What left each node in its last collision, less the weight: `f[i N + k] = f_i − w_i`.
    pub f: Vec<f32>,
    /// `1` for a solid node, `0` for gas.
    pub solid: Vec<u32>,
    /// Node `k`'s links are `links[link_start[k]..link_start[k + 1]]`.
    pub link_start: Vec<u32>,
    /// The links into the shape.
    pub links: Vec<GasLink>,
    /// The relaxation time of each column of `x`.
    pub column_tau: Vec<f32>,
    /// The inflow of each row `(y, z)` at `z ny + y`, `[u_x, u_y, u_z, 0]`.
    pub inflow: Vec<[f32; 4]>,
    /// Each node's `[u_x, u_y, u_z, ρ]` after the last step.
    pub fields: Vec<[f32; 4]>,
    /// The force on the shape in the last step, `[x, y, z, 0]`.
    pub force: [f32; 4],
    /// Steps taken.
    pub steps: u64,
}

/// The side kind of [`Ends3d`].
fn ends_kind(ends: &Ends3d) -> u32 {
    match ends {
        Ends3d::Walls => SIDE_WALLS,
        Ends3d::Periodic => SIDE_PERIODIC,
        Ends3d::Open { .. } => SIDE_OPEN,
    }
}

/// The side kind of [`Banks`].
fn banks_kind(banks: Banks) -> u32 {
    match banks {
        Banks::Walls => SIDE_WALLS,
        Banks::Periodic => SIDE_PERIODIC,
    }
}

/// `Σ 2w_ī c_ī` over the layout's links, in `f64`: [`GasParams::rest_force`].
pub fn rest_force(layout: &GasLayout) -> [f32; 3] {
    let mut sum = [0.0f64; 3];
    for link in &layout.links {
        for (a, c) in VELOCITY[link.toward].into_iter().enumerate() {
            sum[a] += 2.0 * WEIGHT[link.toward] * f64::from(c);
        }
    }
    sum.map(|v| v as f32)
}

impl GasTwin {
    /// The gas `layout` describes, at rest at density `1`.
    pub fn new(layout: &GasLayout) -> Self {
        let [nx, ny, nz] = layout.size;
        let n = layout.count();
        let (inflow, outflow_density) = match &layout.ends {
            Ends3d::Open {
                inflow,
                outflow_density,
                ..
            } => (
                inflow
                    .iter()
                    .map(|u| [u[0] as f32, u[1] as f32, u[2] as f32, 0.0])
                    .collect(),
                *outflow_density as f32,
            ),
            _ => (vec![[0.0; 4]], 1.0),
        };
        let mut links: Vec<GasLink> = layout
            .links
            .iter()
            .map(|link| GasLink {
                toward: link.toward as u32,
                q: link.q as f32,
                next: link.next.map_or(NO_NODE, |k| k as u32),
                after: link.after.map_or(NO_NODE, |k| k as u32),
            })
            .collect();
        // A buffer may not be empty: a grid without a shape has one link no node points at.
        if links.is_empty() {
            links.push(GasLink {
                toward: 0,
                q: 0.5,
                next: NO_NODE,
                after: NO_NODE,
            });
        }
        let mut twin = Self {
            params: GasParams {
                size: [nx as u32, ny as u32, nz as u32],
                ends: ends_kind(&layout.ends),
                banks: banks_kind(layout.banks),
                lids: banks_kind(layout.lids),
                smagorinsky: layout.smagorinsky as f32,
                outflow_density,
                rest_force: rest_force(layout),
            },
            f: vec![0.0; DIRECTIONS * n],
            solid: layout.solid.iter().map(|&s| u32::from(s)).collect(),
            link_start: layout.link_start.iter().map(|&k| k as u32).collect(),
            links,
            column_tau: layout.column_tau.iter().map(|&t| t as f32).collect(),
            inflow,
            fields: vec![[0.0, 0.0, 0.0, 1.0]; n],
            force: [0.0; 4],
            steps: 0,
        };
        twin.refresh_fields();
        twin
    }

    /// The `f64` gas as it is now, in `f32`.
    pub fn of(flow: &GasFlow3d) -> Self {
        let mut twin = Self::new(&flow.layout());
        let n = twin.params.count();
        for k in 0..n {
            for (i, &value) in flow.populations(k).iter().enumerate() {
                twin.f[i * n + k] = (value - WEIGHT[i]) as f32;
            }
        }
        twin.refresh_fields();
        twin
    }

    /// Sets every gas node to equilibrium at the density and velocity `state(x, y, z)` gives.
    pub fn fill(&mut self, state: impl Fn(usize, usize, usize) -> (f64, [f64; 3])) {
        let [nx, ny, _] = self.params.size.map(|v| v as usize);
        let n = self.params.count();
        for k in 0..n {
            if self.solid[k] == 0 {
                let (density, u) = state(k % nx, (k / nx) % ny, k / (nx * ny));
                let u = u.map(|v| v as f32);
                let shifted = shifted_equilibrium(density as f32 - 1.0, u);
                for (i, &value) in shifted.iter().enumerate() {
                    self.f[i * n + k] = value;
                }
            }
        }
        self.refresh_fields();
    }

    /// Takes `steps` steps.
    pub fn advance(&mut self, steps: u64) {
        for _ in 0..steps {
            self.step();
        }
    }

    /// One step: every node's [`update_node`], into a new array, and the force summed in chunks.
    pub fn step(&mut self) {
        let n = self.params.count();
        let mut next = vec![0.0f32; DIRECTIONS * n];
        let mut total = [0.0f32; 3];
        for chunk in 0..n.div_ceil(FORCE_CHUNK) {
            let mut part = [0.0f32; 3];
            for k in chunk * FORCE_CHUNK..((chunk + 1) * FORCE_CHUNK).min(n) {
                let (out, fields, force) = update_node(&self.view(), k);
                for (i, &value) in out.iter().enumerate() {
                    next[i * n + k] = value;
                }
                self.fields[k] = fields;
                for a in 0..3 {
                    part[a] += force[a];
                }
            }
            for a in 0..3 {
                total[a] += part[a];
            }
        }
        self.f = next;
        let rest = self.params.rest_force;
        self.force = [
            total[0] + rest[0],
            total[1] + rest[1],
            total[2] + rest[2],
            0.0,
        ];
        self.steps += 1;
    }

    /// The density at node `(x, y, z)` after the last step.
    pub fn density(&self, x: usize, y: usize, z: usize) -> f32 {
        self.fields[self.index(x, y, z)][3]
    }

    /// The velocity at node `(x, y, z)` after the last step.
    pub fn velocity(&self, x: usize, y: usize, z: usize) -> [f32; 3] {
        let v = self.fields[self.index(x, y, z)];
        [v[0], v[1], v[2]]
    }

    fn index(&self, x: usize, y: usize, z: usize) -> usize {
        let [nx, ny, _] = self.params.size.map(|v| v as usize);
        (z * ny + y) * nx + x
    }

    /// The fields from the populations, as a step leaves them.
    fn refresh_fields(&mut self) {
        let n = self.params.count();
        for k in 0..n {
            self.fields[k] = if self.solid[k] != 0 {
                [0.0, 0.0, 0.0, 1.0]
            } else {
                let f: [f32; DIRECTIONS] = std::array::from_fn(|i| self.f[i * n + k]);
                let (excess, momentum) = shifted_moments(&f);
                let rho = 1.0 + excess;
                [momentum[0] / rho, momentum[1] / rho, momentum[2] / rho, rho]
            };
        }
    }

    fn view(&self) -> Lattice<'_> {
        Lattice {
            params: &self.params,
            f: &self.f,
            solid: &self.solid,
            link_start: &self.link_start,
            links: &self.links,
            column_tau: &self.column_tau,
            inflow: &self.inflow,
        }
    }
}

/// What a node's update reads: the GPU's bindings.
#[derive(Clone, Copy)]
pub struct Lattice<'a> {
    /// The uniform.
    pub params: &'a GasParams,
    /// The populations, shifted, structure of arrays.
    pub f: &'a [f32],
    /// Solid nodes.
    pub solid: &'a [u32],
    /// Per-node link offsets.
    pub link_start: &'a [u32],
    /// The links.
    pub links: &'a [GasLink],
    /// Per-column relaxation times.
    pub column_tau: &'a [f32],
    /// Per-row inflow.
    pub inflow: &'a [[f32; 4]],
}

/// The excess density `ρ − 1` and the momentum `ρu` of shifted populations: `ρ = 1 + Σ(f − w)`
/// (Lehmann et al., Eq. 4) and `ρu = Σ(f − w)c`, as `Σ w c = 0`.
pub fn shifted_moments(f: &[f32; DIRECTIONS]) -> (f32, [f32; 3]) {
    let mut excess = 0.0;
    let mut momentum = [0.0f32; 3];
    for i in 0..DIRECTIONS {
        excess += f[i];
        momentum[0] += f[i] * CX[i] as f32;
        momentum[1] += f[i] * CY[i] as f32;
        momentum[2] += f[i] * CZ[i] as f32;
    }
    (excess, momentum)
}

/// The equilibrium less the weights at density `1 + excess` and velocity `u`: Lehmann et al.'s
/// Eq. 3, `w ρ (4.5(c·u)² − 1.5u² + 3c·u) + w(ρ − 1)`.
pub fn shifted_equilibrium(excess: f32, u: [f32; 3]) -> [f32; DIRECTIONS] {
    let rho = 1.0 + excess;
    let usq = 1.5 * (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]);
    std::array::from_fn(|i| {
        let cu = CX[i] as f32 * u[0] + CY[i] as f32 * u[1] + CZ[i] as f32 * u[2];
        let w = WEIGHT[i] as f32;
        w * rho * (4.5 * cu * cu - usq + 3.0 * cu) + w * excess
    })
}

/// `at` brought onto `0..n`: wrapped if `periodic`, else `None` when off it.
fn wrap(at: i64, n: u32, periodic: bool) -> Option<u32> {
    let n = i64::from(n);
    if (0..n).contains(&at) {
        Some(at as u32)
    } else if periodic {
        Some(at.rem_euclid(n) as u32)
    } else {
        None
    }
}

/// Node `k`'s step: its new populations (shifted), its `[u, ρ]`, and the force its links put on
/// the shape. The GPU's `step` kernel, line for line.
pub fn update_node(lattice: &Lattice<'_>, k: usize) -> ([f32; DIRECTIONS], [f32; 4], [f32; 3]) {
    let p = lattice.params;
    let n = p.count();
    if lattice.solid[k] != 0 {
        return ([0.0; DIRECTIONS], [0.0, 0.0, 0.0, 1.0], [0.0; 3]);
    }
    let [nx, ny, nz] = p.size;
    let (x, y, z) = (
        (k as u32 % nx) as i64,
        ((k as u32 / nx) % ny) as i64,
        (k as u32 / (nx * ny)) as i64,
    );
    let at = |node: usize, i: usize| lattice.f[i * n + node];
    // Stream: what each neighbour sent this way (as `GasFlow3d`'s `Before::update`).
    let mut f: [f32; DIRECTIONS] = std::array::from_fn(|i| {
        let [cx, cy, cz] = VELOCITY[i].map(i64::from);
        let sx = wrap(x - cx, nx, p.ends == SIDE_PERIODIC);
        let sy = wrap(y - cy, ny, p.banks == SIDE_PERIODIC);
        let sz = wrap(z - cz, nz, p.lids == SIDE_PERIODIC);
        match (sx, sy, sz) {
            (Some(sx), Some(sy), Some(sz)) => at(((sz * ny + sy) * nx + sx) as usize, i),
            (None, Some(_), Some(_)) if p.ends == SIDE_OPEN => at(k, i),
            _ => at(k, OPPOSITE[i]),
        }
    });
    let force = bounce_off_shape(lattice, k, &mut f);
    if p.ends == SIDE_OPEN {
        if x == 0 {
            let u = lattice.inflow[(z * i64::from(ny) + y) as usize];
            open_end(&mut f, 1, Some([u[0], u[1], u[2]]), 0.0);
        } else if x == i64::from(nx) - 1 {
            open_end(&mut f, -1, None, p.outflow_density);
        }
    }
    let (out, fields) = collide(&f, lattice.column_tau[x as usize], p.smagorinsky);
    (out, fields, force)
}

/// Bouzidi's rule on node `k`'s links, on shifted populations, and their force. Both of Bouzidi's
/// interpolations have weights that sum to one, and a link and its reverse share a weight, so the
/// rule is the same on `f − w` as on `f` (our algebra). The momentum exchange
/// `c_ī (f*_ī + f_i)` is `c_ī (f*_ī − w + f_i − w) + 2w c_ī`; the last part is the same every step
/// and is [`GasParams::rest_force`].
fn bounce_off_shape(lattice: &Lattice<'_>, k: usize, f: &mut [f32; DIRECTIONS]) -> [f32; 3] {
    let n = lattice.params.count();
    let at = |node: u32, i: usize| lattice.f[i * n + node as usize];
    let mut force = [0.0f32; 3];
    let (first, last) = (lattice.link_start[k], lattice.link_start[k + 1]);
    for link in &lattice.links[first as usize..last as usize] {
        let into = link.toward as usize;
        let back = OPPOSITE[into];
        let q = link.q;
        let reached = at(k as u32, into);
        let returned = if link.next != NO_NODE && link.after != NO_NODE && q < 0.5 {
            q * (2.0 * q + 1.0) * reached + (1.0 + 2.0 * q) * (1.0 - 2.0 * q) * at(link.next, into)
                - q * (1.0 - 2.0 * q) * at(link.after, into)
        } else if link.next != NO_NODE && q >= 0.5 {
            reached / (q * (2.0 * q + 1.0)) + (2.0 * q - 1.0) / q * at(k as u32, back)
                - (2.0 * q - 1.0) / (2.0 * q + 1.0) * at(link.next, back)
        } else {
            reached
        };
        f[back] = returned;
        let exchanged = reached + returned;
        for (a, c) in VELOCITY[into].into_iter().enumerate() {
            force[a] += c as f32 * exchanged;
        }
    }
    force
}

/// Hecht & Harting's on-site condition at an end facing `x` ([`super::lattice_boltzmann_3d`]'s
/// `open_end`), on shifted populations: `inward` `+1` at the west, `−1` at the east; `velocity`
/// for an inlet, else the outlet's `density`.
///
/// The sums of the weights that come out (our arithmetic): over `c_x = 0`, `2/3`; over one end's
/// five directions, `1/6`. So `S₀ + 2S₋ = 1 + S'₀ + 2S'₋` in shifted sums, and the density
/// `ρ(1 − s u_x) = 1 + S'₀ + 2S'₋` gives `ρ − 1 = (S'₀ + 2S'₋ + s u_x)/(1 − s u_x)` at an inlet and
/// `s u_x = (ρ − 1 − S'₀ − 2S'₋)/ρ` at an outlet. The sideways sums and the unknowns' differences
/// are the same on `f − w` (opposite directions share a weight).
pub fn open_end(f: &mut [f32; DIRECTIONS], inward: i32, velocity: Option<[f32; 3]>, density: f32) {
    let (mut across, mut leaving) = (0.0f32, 0.0f32);
    let mut sideways = [0.0f32; 2];
    for i in 0..DIRECTIONS {
        if CX[i] == 0 {
            across += f[i];
            sideways[0] += f[i] * CY[i] as f32;
            sideways[1] += f[i] * CZ[i] as f32;
        } else if CX[i] == -inward {
            leaving += f[i];
        }
    }
    let s = inward as f32;
    let known = across + 2.0 * leaving;
    let (rho, u) = match velocity {
        Some(u) => (1.0 + (known + s * u[0]) / (1.0 - s * u[0]), u),
        None => (density, [s * (density - 1.0 - known) / density, 0.0, 0.0]),
    };
    let n = [
        0.5 * sideways[0] - rho * u[1] / 3.0,
        0.5 * sideways[1] - rho * u[2] / 3.0,
    ];
    for i in 0..DIRECTIONS {
        if CX[i] != inward {
            continue;
        }
        let (cy, cz) = (CY[i] as f32, CZ[i] as f32);
        let cu = CX[i] as f32 * u[0] + cy * u[1] + cz * u[2];
        let share = if cy == 0.0 && cz == 0.0 {
            rho / 3.0
        } else {
            rho / 6.0
        };
        f[i] = f[OPPOSITE[i]] + share * cu - (cy * n[0] + cz * n[1]);
    }
}

/// The regularized collision with Smagorinsky's model on shifted populations, and the node's
/// `[u, ρ]`. `Π^neq = Σ(f − w)cc − (ρ − 1)c_s² I − ρuu`, as `Σ w cc = c_s² I` (our algebra); the
/// outgoing populations, less their weights, are
/// `w[ρ(3c·u + 4.5(c·u)² − 1.5u²) + (ρ − 1) + 4.5(1 − 1/τ) Q:Π^neq]`.
pub fn collide(
    f: &[f32; DIRECTIONS],
    tau0: f32,
    smagorinsky: f32,
) -> ([f32; DIRECTIONS], [f32; 4]) {
    let cs2 = SOUND_SPEED_SQ as f32;
    let (excess, momentum) = shifted_moments(f);
    let rho = 1.0 + excess;
    let u = momentum.map(|m| m / rho);
    let mut stress = [0.0f32; 6]; // xx, yy, zz, xy, xz, yz
    for i in 0..DIRECTIONS {
        let (cx, cy, cz) = (CX[i] as f32, CY[i] as f32, CZ[i] as f32);
        stress[0] += f[i] * cx * cx;
        stress[1] += f[i] * cy * cy;
        stress[2] += f[i] * cz * cz;
        stress[3] += f[i] * cx * cy;
        stress[4] += f[i] * cx * cz;
        stress[5] += f[i] * cy * cz;
    }
    let neq = [
        stress[0] - excess * cs2 - rho * u[0] * u[0],
        stress[1] - excess * cs2 - rho * u[1] * u[1],
        stress[2] - excess * cs2 - rho * u[2] * u[2],
        stress[3] - rho * u[0] * u[1],
        stress[4] - rho * u[0] * u[2],
        stress[5] - rho * u[1] * u[2],
    ];
    let tau = if smagorinsky == 0.0 {
        tau0
    } else {
        let q = neq[0] * neq[0]
            + neq[1] * neq[1]
            + neq[2] * neq[2]
            + 2.0 * (neq[3] * neq[3] + neq[4] * neq[4] + neq[5] * neq[5]);
        // `relaxation_time`'s closed form, in f32 as the shader has it.
        0.5 * (tau0 + (tau0 * tau0 + 18.0 * smagorinsky * q.sqrt() / rho).sqrt())
    };
    let keep = 4.5 * (1.0 - 1.0 / tau);
    let usq = 1.5 * (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]);
    let out = std::array::from_fn(|i| {
        let (cx, cy, cz) = (CX[i] as f32, CY[i] as f32, CZ[i] as f32);
        let cu = cx * u[0] + cy * u[1] + cz * u[2];
        let q_pi = (cx * cx - cs2) * neq[0]
            + (cy * cy - cs2) * neq[1]
            + (cz * cz - cs2) * neq[2]
            + 2.0 * (cx * cy * neq[3] + cx * cz * neq[4] + cy * cz * neq[5]);
        let w = WEIGHT[i] as f32;
        w * (rho * (3.0 * cu + 4.5 * cu * cu - usq) + excess + keep * q_pi)
    });
    (out, [u[0], u[1], u[2], rho])
}

#[cfg(test)]
#[path = "../../tst/fluid/gas_twin_tests.rs"]
mod tests;
