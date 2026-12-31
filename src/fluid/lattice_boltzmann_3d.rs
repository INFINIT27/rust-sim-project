//! Gas past a shape, by the lattice Boltzmann method in three dimensions (D3Q19).
//!
//! The same scheme as [`super::lattice_boltzmann`] (read its documentation first), on a cubic grid
//! whose nodes keep nineteen directions: at rest, the six faces and the twelve edges of a cube. Every
//! choice made there holds here; what differs is written below.
//!
//! Everything is in **lattice units**: the node spacing, the step and the gas's density at rest are
//! `1`, the speed of sound `1/√3`.
//!
//! # What differs from two dimensions, and where it comes from
//!
//! - **Lattice and equilibrium: D3Q19** as Hecht & Harting give it ("Implementation of on-site
//!   velocity boundary conditions for D3Q19 lattice Boltzmann", J. Stat. Mech. (2010) P01018,
//!   arXiv:0811.4593): the velocities are the columns of their Eq. 3, `1`–`6` along the axes,
//!   `7`–`18` along the edges; their rest direction, number `19`, is number `0` here (their
//!   footnote 1 notes that convention). Weights by their Eq. 7: `1/3` at rest, `1/18` along an
//!   axis, `1/36` along an edge; `c_s² = 1/3`; the equilibrium of their Eq. 6, the same
//!   second-order form as in two dimensions.
//! - **Collision:** regularized BGK with Smagorinsky's eddy viscosity, as in two dimensions; the
//!   stress `Π^neq` now has six components. [`relaxation_time`] does not depend on the dimension.
//! - **Inflow and outflow:** Hecht & Harting's on-site condition, written for a wall at `z = 0`
//!   (their Eqs. 13 and 16–26): the density from the known populations, the unknown ones by
//!   bounce-back of their non-equilibrium part, and the *transverse momentum corrections* `N`
//!   (their Eqs. 25–26) that make the node carry exactly the sideways velocity asked of it. Here
//!   turned to face the west (an inlet at a set velocity, as their Eq. 13) and the east (an outlet
//!   at a set density with no sideways flow, as their Eq. 12, "Neumann (or pressure)"); the
//!   rotation, and the form for either end in `open_end`, are ours, checked by a test that the
//!   node gets the moments asked of it. Zou & He's own three-dimensional section (arXiv:
//!   comp-gas/9611001, §5) treats D3Q15 only.
//! - **Shapes:** [`super::gas_shapes`]: a sphere and a cylinder along `z` (the DFG
//!   three-dimensional benchmark's, and a check against the two-dimensional solver when the box is
//!   periodic along `z`), a block, a NACA wing and Ahmed's car-like body.
//! - **Jets:** a [`Jet`] is a nozzle's exit, a disc of wall the gas blows out of. A link into it is
//!   closed by the bounce-back of a moving wall, half-way along the link: what comes back is what
//!   went in less `2 a₁ ρ u_b·c_i` (A. J. C. Ladd, "Numerical simulations of particulate suspensions
//!   via a discretized Boltzmann equation. Part I. Theoretical foundation", arXiv:comp-gas/9306004,
//!   1993, Eq. 3.3, p. 16; for a wall moving along its own normal, p. 21). `a₁ = 3 w_i` in D3Q19, the
//!   equilibrium's coefficient of `ρ u·c_i`. Ladd's wall moves and has gas on both sides, which only
//!   changes places; ours stands still with none behind it, so the gas it gives is new: `ρ u` a
//!   step for each node of the exit's face (`5` links in, `6 Σ w_i (c_i·u) = u`; our algebra). `ρ` is taken
//!   as the gas's at rest, `1`.
//!
//! # Order of a step
//!
//! As in two dimensions: one pass, each gas node pulls what its neighbours sent, closes its links
//! into the shape (Bouzidi), takes Hecht & Harting's condition at an open end, and collides. The
//! CPU splits it into bands of rows of `x`.

use std::thread;

use super::lattice_boltzmann::{
    cores_to_share, relaxation_time, relaxation_time_of, sponge_relaxation_time, Banks,
};

/// D3Q19's directions: Hecht & Harting's Eq. 3, the rest direction first.
pub const DIRECTIONS: usize = 19; // ALGORITHM CONSTANT: D3Q19
/// D3Q19's velocities along `x`, Hecht & Harting's Eq. 3.
pub const CX: [i32; DIRECTIONS] = [0, 1, -1, 0, 0, 0, 0, 1, 1, 1, 1, -1, -1, -1, -1, 0, 0, 0, 0]; // ALGORITHM CONSTANT: D3Q19
/// Along `y`.
pub const CY: [i32; DIRECTIONS] = [0, 0, 0, 1, -1, 0, 0, 1, -1, 0, 0, 1, -1, 0, 0, 1, 1, -1, -1]; // ALGORITHM CONSTANT: D3Q19
/// Along `z`.
pub const CZ: [i32; DIRECTIONS] = [0, 0, 0, 0, 0, 1, -1, 0, 0, 1, -1, 0, 0, 1, -1, 1, -1, 1, -1]; // ALGORITHM CONSTANT: D3Q19
/// The same, as `[c_x, c_y, c_z]` per direction.
pub const VELOCITY: [[i32; 3]; DIRECTIONS] = triples(CX, CY, CZ); // ALGORITHM CONSTANT: D3Q19
/// D3Q19's weights, Hecht & Harting's Eq. 7: at rest.
pub const W0: f64 = 1.0 / 3.0; // ALGORITHM CONSTANT: D3Q19
/// Along an axis, `|c|² = 1`.
pub const W1: f64 = 1.0 / 18.0; // ALGORITHM CONSTANT: D3Q19
/// Along an edge, `|c|² = 2`.
pub const W2: f64 = 1.0 / 36.0; // ALGORITHM CONSTANT: D3Q19
/// The weights per direction.
pub const WEIGHT: [f64; DIRECTIONS] = weights(VELOCITY); // ALGORITHM CONSTANT: D3Q19
/// The direction opposite each, for bounce-back.
pub const OPPOSITE: [usize; DIRECTIONS] = opposites(VELOCITY); // ALGORITHM CONSTANT: D3Q19
/// The lattice's speed of sound squared, `c_s² = 1/3` (Hecht & Harting, after Eq. 8).
pub const SOUND_SPEED_SQ: f64 = 1.0 / 3.0; // ALGORITHM CONSTANT: D3Q19
/// Below this many nodes a step runs on one thread: spawning costs more (as in two dimensions).
const NODES_PER_THREAD: usize = 4096; // ALGORITHM CONSTANT: threading

/// `x`, `y` and `z` zipped into triples.
const fn triples(
    x: [i32; DIRECTIONS],
    y: [i32; DIRECTIONS],
    z: [i32; DIRECTIONS],
) -> [[i32; 3]; DIRECTIONS] {
    let mut out = [[0; 3]; DIRECTIONS];
    let mut i = 0;
    while i < DIRECTIONS {
        out[i] = [x[i], y[i], z[i]];
        i += 1;
    }
    out
}

/// Each direction's weight, by its `|c|²`.
const fn weights(c: [[i32; 3]; DIRECTIONS]) -> [f64; DIRECTIONS] {
    let mut out = [0.0; DIRECTIONS];
    let mut i = 0;
    while i < DIRECTIONS {
        let [x, y, z] = c[i];
        out[i] = match x * x + y * y + z * z {
            0 => W0,
            1 => W1,
            _ => W2,
        };
        i += 1;
    }
    out
}

/// Each direction's opposite.
const fn opposites(c: [[i32; 3]; DIRECTIONS]) -> [usize; DIRECTIONS] {
    let mut out = [0; DIRECTIONS];
    let mut i = 0;
    while i < DIRECTIONS {
        let mut j = 0;
        while j < DIRECTIONS {
            if c[j][0] == -c[i][0] && c[j][1] == -c[i][1] && c[j][2] == -c[i][2] {
                out[i] = j;
            }
            j += 1;
        }
        i += 1;
    }
    out
}

/// What lies beyond the west and east sides of the grid.
#[derive(Clone, Debug, PartialEq)]
pub enum Ends3d {
    /// Walls, without slip: half-way bounce-back.
    Walls,
    /// The east side joins the west.
    Periodic,
    /// Gas comes in at the west at a set velocity, one per row of `x`, and leaves at the east at a
    /// set density, flowing straight out.
    Open {
        /// The velocity at the inlet of each row, `[u_x, u_y, u_z]` per step, row `(y, z)` at
        /// `z * ny + y`.
        inflow: Vec<[f64; 3]>,
        /// The density at the outlet; its pressure is `c_s²` times it.
        outflow_density: f64,
        /// How many columns before the outlet the gas is made more viscous (`0` for none), as
        /// [`sponge_relaxation_time`] gives.
        sponge: usize,
    },
}

pub use super::gas_shapes::Shape3d;

/// How far behind its exit a jet's disc is solid, in nodes: more than a link reaches, so no gas
/// comes in from behind.
const JET_PLUG: f64 = 2.0; // ALGORITHM CONSTANT: closes the nozzle
/// How far before its exit a jet is kept clear of the shape, in nodes: a nozzle's lip is thickened
/// to be seen by the lattice (`gas_mesh`), which would cover the exit's rim.
const JET_CLEAR: f64 = 1.0; // ALGORITHM CONSTANT: opens the nozzle

/// A nozzle's exit, blowing gas: a disc. In lattice units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jet {
    /// The disc's middle.
    pub exit: [f64; 3],
    /// The way it blows, a unit vector square to the disc.
    pub along: [f64; 3],
    /// The disc's radius.
    pub radius: f64,
    /// The gas's speed through it, nodes a step.
    pub speed: f64,
}

impl Jet {
    /// How far `p` lies out of the exit along the jet, if it is within the jet's radius of its axis.
    fn beyond(&self, p: [f64; 3]) -> Option<f64> {
        let d: [f64; 3] = std::array::from_fn(|a| p[a] - self.exit[a]);
        let out = (0..3).map(|a| d[a] * self.along[a]).sum::<f64>();
        let off = d.iter().map(|v| v * v).sum::<f64>() - out * out;
        (off <= self.radius * self.radius).then_some(out)
    }

    /// Whether `p` is in the disc's solid part.
    pub fn plugs(&self, p: [f64; 3]) -> bool {
        self.beyond(p).is_some_and(|s| s <= 0.0 && s > -JET_PLUG)
    }

    /// Whether `p` is where the jet comes out, kept clear of the shape.
    fn clears(&self, p: [f64; 3]) -> bool {
        self.beyond(p).is_some_and(|s| s > 0.0 && s <= JET_CLEAR)
    }

    /// What the disc adds to the population coming back along a link from the gas at `p`, direction
    /// `toward`, into it: `−6 w c·u` (Ladd's Eq. 3.3, see the module docs); `0` from behind its face.
    fn blown(&self, p: [f64; 3], toward: usize) -> f64 {
        let out = |v: [f64; 3]| (0..3).map(|a| v[a] * self.along[a]).sum::<f64>();
        let from: [f64; 3] = std::array::from_fn(|a| p[a] - self.exit[a]);
        if out(from) <= 0.0 {
            return 0.0;
        }
        -6.0 * WEIGHT[toward] * out(VELOCITY[toward].map(f64::from)) * self.speed
    }
}

/// Everything a [`GasFlow3d`] is built from. All in lattice units.
#[derive(Clone, Debug, PartialEq)]
pub struct GasSetup3d {
    /// Nodes along `x`, west to east.
    pub nx: usize,
    /// Nodes along `y`, south to north.
    pub ny: usize,
    /// Nodes along `z`, bottom to top.
    pub nz: usize,
    /// The gas's kinematic viscosity, nodes² per step. Its relaxation time is `3ν + 1/2`.
    pub viscosity: f64,
    /// Smagorinsky's constant `C` (Hou et al.'s, the square of the usual `C_s`); `0` for none.
    pub smagorinsky: f64,
    /// West and east.
    pub ends: Ends3d,
    /// South and north.
    pub banks: Banks,
    /// Bottom and top.
    pub lids: Banks,
    /// The solid in the gas, if any. Nodes inside it are not gas.
    pub shape: Option<Shape3d>,
    /// Nozzles' exits that blow gas, if any.
    pub jets: Vec<Jet>,
}

/// One link from a gas node into the shape, which Bouzidi's rule closes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    /// The gas node.
    pub node: usize,
    /// The direction from it into the shape (`ī`, numbered as [`VELOCITY`]); what comes back
    /// travels the opposite way.
    pub toward: usize,
    /// How far along the link the surface lies, in `(0, 1]`.
    pub q: f64,
    /// The node one step away from the shape (`x_f + c_i`), if it is gas.
    pub next: Option<usize>,
    /// The node two steps away (`x_f + 2c_i`), if it is gas.
    pub after: Option<usize>,
    /// What a jet's face adds to the population that comes back; `0` on the shape.
    pub blow: f64,
    /// Whether its force counts as the shape's: not on a jet's face or the lip it blows past, whose
    /// force is the engine's thrust and what the nozzle takes from it.
    pub felt: bool,
}

/// The grid a setup describes, without its gas: which nodes are solid, the links into the shape,
/// the relaxation time of each column. [`GasFlow3d::new`] builds its own from it, and the GPU
/// solver (`compute::lattice_boltzmann`) and its twin ([`super::gas_twin`]) are built from it, so
/// all three close the same links. Building it costs a pass over the nodes, not the populations'
/// memory.
#[derive(Clone, Debug, PartialEq)]
pub struct GasLayout {
    /// Nodes along `x`, `y`, `z`.
    pub size: [usize; 3],
    /// West and east, as the setup gave them.
    pub ends: Ends3d,
    /// South and north.
    pub banks: Banks,
    /// Bottom and top.
    pub lids: Banks,
    /// The gas's own relaxation time, `3ν + 1/2`.
    pub tau: f64,
    /// Smagorinsky's constant.
    pub smagorinsky: f64,
    /// The relaxation time of each column of `x`: the gas's own, or more before an outlet.
    pub column_tau: Vec<f64>,
    /// Whether each node is inside the shape, `x` fastest, then `y`, `z`.
    pub solid: Vec<bool>,
    /// The links into the shape, in the order of their nodes.
    pub links: Vec<Link>,
    /// Node `k`'s links are `links[link_start[k]..link_start[k + 1]]`.
    pub link_start: Vec<usize>,
}

impl GasLayout {
    /// The grid `setup` describes.
    ///
    /// # Panics
    ///
    /// If the grid is smaller than `3 × 3 × 3`, the viscosity is not positive, or an open inflow
    /// does not give one velocity per row of `x`.
    pub fn new(setup: &GasSetup3d) -> Self {
        let GasSetup3d {
            nx,
            ny,
            nz,
            viscosity,
            smagorinsky,
            ref ends,
            banks,
            lids,
            ref shape,
            ref jets,
        } = *setup;
        assert!(
            nx >= 3 && ny >= 3 && nz >= 3,
            "a gas needs at least 3 × 3 × 3 nodes"
        );
        assert!(viscosity > 0.0, "the viscosity must be positive");
        if let Ends3d::Open { inflow, .. } = ends {
            assert_eq!(
                inflow.len(),
                ny * nz,
                "an inflow needs one velocity per row"
            );
        }
        let n = nx * ny * nz;
        let tau = relaxation_time_of(viscosity);
        let sponge = match ends {
            Ends3d::Open { sponge, .. } => (*sponge).min(nx),
            _ => 0,
        };
        let column_tau = (0..nx)
            .map(|x| match (x + sponge).checked_sub(nx) {
                Some(into) if sponge > 0 => {
                    sponge_relaxation_time(tau, (into + 1) as f64 / sponge as f64)
                }
                _ => tau,
            })
            .collect();
        let grid = Grid {
            size: [nx, ny, nz],
            periodic: [
                *ends == Ends3d::Periodic,
                banks == Banks::Periodic,
                lids == Banks::Periodic,
            ],
        };
        let solid: Vec<bool> = (0..n)
            .map(|k| {
                let p = grid.point(k);
                jets.iter().any(|jet| jet.plugs(p))
                    || (shape.as_ref().is_some_and(|s| s.contains(p))
                        && !jets.iter().any(|jet| jet.clears(p)))
            })
            .collect();
        let solid = if jets.is_empty() {
            solid
        } else {
            grid.sealed(solid)
        };
        let links = grid.links_into(&solid, shape.as_ref(), jets);
        let mut link_start = vec![0; n + 1];
        for link in &links {
            link_start[link.node + 1] += 1;
        }
        for k in 0..n {
            link_start[k + 1] += link_start[k];
        }
        Self {
            size: [nx, ny, nz],
            ends: ends.clone(),
            banks,
            lids,
            tau,
            smagorinsky,
            column_tau,
            solid,
            links,
            link_start,
        }
    }

    /// How many nodes the grid has.
    pub fn count(&self) -> usize {
        self.size[0] * self.size[1] * self.size[2]
    }
}

/// A grid's size and which of its sides wrap: what finding a node's neighbours needs.
#[derive(Clone, Copy, Debug)]
struct Grid {
    size: [usize; 3],
    periodic: [bool; 3],
}

impl Grid {
    /// Node `k`'s position, in nodes.
    fn point(&self, k: usize) -> [f64; 3] {
        let [nx, ny, _] = self.size;
        [
            (k % nx) as f64,
            ((k / nx) % ny) as f64,
            (k / (nx * ny)) as f64,
        ]
    }

    /// The node `node + c`, wrapped across periodic sides; `None` off the grid.
    fn neighbour(&self, node: usize, c: [i32; 3]) -> Option<usize> {
        let [nx, ny, nz] = self.size;
        let at = [node % nx, (node / nx) % ny, node / (nx * ny)];
        let mut to = [0; 3];
        for a in 0..3 {
            to[a] = wrap(at[a] as i64 + c[a] as i64, self.size[a], self.periodic[a])?;
        }
        debug_assert!(to[2] < nz);
        Some((to[2] * ny + to[1]) * nx + to[0])
    }

    /// `solid` with the gas no link joins to the inlet's column made solid too: what a jet's disc shuts
    /// inside its nozzle, which would slosh there for ever.
    fn sealed(&self, mut solid: Vec<bool>) -> Vec<bool> {
        let nx = self.size[0];
        let mut open = vec![false; solid.len()];
        let mut reached: Vec<usize> = (0..solid.len())
            .step_by(nx)
            .filter(|&k| !solid[k])
            .collect();
        for &k in &reached {
            open[k] = true;
        }
        while let Some(k) = reached.pop() {
            for &c in &VELOCITY[1..] {
                if let Some(to) = self.neighbour(k, c).filter(|&to| !solid[to] && !open[to]) {
                    open[to] = true;
                    reached.push(to);
                }
            }
        }
        for (solid, open) in solid.iter_mut().zip(open) {
            *solid |= !open;
        }
        solid
    }

    /// Every link from a gas node into the shape or a jet, with where its surface lies, node by node.
    fn links_into(&self, solid: &[bool], shape: Option<&Shape3d>, jets: &[Jet]) -> Vec<Link> {
        let mut links = Vec::new();
        for node in 0..solid.len() {
            if solid[node] {
                continue;
            }
            let at = self.point(node);
            let felt = !jets.iter().any(|jet| jet.clears(at));
            for (toward, &c) in VELOCITY.iter().enumerate().skip(1) {
                let Some(wall) = self.neighbour(node, c) else {
                    continue;
                };
                if !solid[wall] {
                    continue;
                }
                let blow = jets
                    .iter()
                    .find(|jet| jet.plugs(self.point(wall)))
                    .map_or(0.0, |jet| jet.blown(at, toward));
                if blow != 0.0 {
                    // Half-way along the link, as Ladd's: nothing to interpolate from.
                    links.push(Link {
                        node,
                        toward,
                        q: 0.5,
                        next: None,
                        after: None,
                        blow,
                        felt: false,
                    });
                    continue;
                }
                let q = shape
                    .and_then(|shape| shape.crossing(at, c.map(f64::from)))
                    .unwrap_or(0.5);
                let gas = |k: Option<usize>| k.filter(|&k| !solid[k]);
                let back = c.map(|v| -v);
                let next = gas(self.neighbour(node, back));
                let after = next.and_then(|k| gas(self.neighbour(k, back)));
                links.push(Link {
                    node,
                    toward,
                    q,
                    next,
                    after,
                    blow: 0.0,
                    felt,
                });
            }
        }
        links
    }
}

/// A gas on a three-dimensional lattice, round a shape.
#[derive(Clone, Debug)]
pub struct GasFlow3d {
    nx: usize,
    ny: usize,
    nz: usize,
    /// What left each node in its last collision, nineteen per node, `x` fastest, then `y`, `z`.
    f: Vec<f64>,
    /// The next step's, written while `f` is read.
    next: Vec<f64>,
    solid: Vec<bool>,
    /// The links into the shape, in the order of their nodes.
    links: Vec<Link>,
    /// Node `k`'s links are `links[link_start[k]..link_start[k + 1]]`.
    link_start: Vec<usize>,
    ends: Ends3d,
    banks: Banks,
    lids: Banks,
    /// The gas's own relaxation time, `3ν + 1/2`.
    tau: f64,
    /// The relaxation time of each column of `x`: the gas's own, or more before an outlet.
    column_tau: Vec<f64>,
    smagorinsky: f64,
    /// The force the gas put on the shape in the last step.
    force: [f64; 3],
    steps: u64,
}

/// The equilibrium populations of a gas at `density` and `velocity` (Hecht & Harting's Eq. 6).
pub fn equilibrium(density: f64, velocity: [f64; 3]) -> [f64; DIRECTIONS] {
    let usq = velocity[0] * velocity[0] + velocity[1] * velocity[1] + velocity[2] * velocity[2];
    std::array::from_fn(|i| {
        let cu =
            CX[i] as f64 * velocity[0] + CY[i] as f64 * velocity[1] + CZ[i] as f64 * velocity[2];
        WEIGHT[i] * density * (1.0 + 3.0 * cu + 4.5 * cu * cu - 1.5 * usq)
    })
}

/// Density and velocity of one node's populations.
fn moments(f: &[f64]) -> (f64, [f64; 3]) {
    let mut density = 0.0;
    let mut momentum = [0.0; 3];
    for i in 0..DIRECTIONS {
        density += f[i];
        momentum[0] += f[i] * CX[i] as f64;
        momentum[1] += f[i] * CY[i] as f64;
        momentum[2] += f[i] * CZ[i] as f64;
    }
    (density, momentum.map(|m| m / density))
}

/// One node's collision: regularized BGK at the relaxation time Smagorinsky's model gives.
fn collide_node(f: &[f64; DIRECTIONS], out: &mut [f64], tau0: f64, smagorinsky: f64) {
    // The moments, written out for D3Q19's velocities (the loops are the same sums, slower).
    let density = f.iter().sum::<f64>();
    let u = [
        (f[1] - f[2] + f[7] + f[8] + f[9] + f[10] - f[11] - f[12] - f[13] - f[14]) / density,
        (f[3] - f[4] + f[7] - f[8] + f[11] - f[12] + f[15] + f[16] - f[17] - f[18]) / density,
        (f[5] - f[6] + f[9] - f[10] + f[13] - f[14] + f[15] - f[16] + f[17] - f[18]) / density,
    ];
    // Π^neq = Π − Π^eq, Π^eq = ρ c_s² I + ρ u u: [xx, yy, zz, xy, xz, yz].
    let (xy_edges, xz_edges, yz_edges) = (
        f[7] + f[8] + f[11] + f[12],
        f[9] + f[10] + f[13] + f[14],
        f[15] + f[16] + f[17] + f[18],
    );
    let neq = [
        f[1] + f[2] + xy_edges + xz_edges - density * (SOUND_SPEED_SQ + u[0] * u[0]),
        f[3] + f[4] + xy_edges + yz_edges - density * (SOUND_SPEED_SQ + u[1] * u[1]),
        f[5] + f[6] + xz_edges + yz_edges - density * (SOUND_SPEED_SQ + u[2] * u[2]),
        f[7] - f[8] - f[11] + f[12] - density * u[0] * u[1],
        f[9] - f[10] - f[13] + f[14] - density * u[0] * u[2],
        f[15] - f[16] - f[17] + f[18] - density * u[1] * u[2],
    ];
    let tau = if smagorinsky == 0.0 {
        tau0
    } else {
        let q = neq[0] * neq[0]
            + neq[1] * neq[1]
            + neq[2] * neq[2]
            + 2.0 * (neq[3] * neq[3] + neq[4] * neq[4] + neq[5] * neq[5]);
        relaxation_time(tau0, smagorinsky, q, density)
    };
    let keep = 4.5 * (1.0 - 1.0 / tau);
    let usq = 1.5 * (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]);
    let out: &mut [f64; DIRECTIONS] = out.try_into().expect("nineteen populations a node");
    for i in 0..DIRECTIONS {
        let (cx, cy, cz) = (CX[i] as f64, CY[i] as f64, CZ[i] as f64);
        let cu = cx * u[0] + cy * u[1] + cz * u[2];
        let eq = density * (1.0 + 3.0 * cu + 4.5 * cu * cu - usq);
        // Q_i:Π^neq, Q_i = c_i c_i − c_s² I; t_i/(2c_s⁴) = 4.5 t_i.
        let q_pi = (cx * cx - SOUND_SPEED_SQ) * neq[0]
            + (cy * cy - SOUND_SPEED_SQ) * neq[1]
            + (cz * cz - SOUND_SPEED_SQ) * neq[2]
            + 2.0 * (cx * cy * neq[3] + cx * cz * neq[4] + cy * cz * neq[5]);
        out[i] = WEIGHT[i] * (eq + keep * q_pi);
    }
}

/// What an open end holds a node to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    /// The velocity (an inlet); the density follows.
    Velocity([f64; 3]),
    /// The density, with no sideways flow (an outlet); the velocity along `x` follows.
    Density(f64),
}

/// Hecht & Harting's on-site condition at an end of the grid facing `x`: `inward` is `+1` at the
/// west (the unknown populations are those with `c_x = +1`) and `−1` at the east.
///
/// Their Eqs. 13 and 16–26 for a wall at `z = 0`, turned to face `x` (ours): with `S₀` the sum of
/// the populations with `c_x = 0` and `S₋` of those leaving through the end (`c_x = −inward`),
/// `ρ(1 − s u_x) = S₀ + 2S₋` (`s = inward`), which gives `ρ` from `u_x` or `u_x` from `ρ`. Each
/// unknown `f_i` is its opposite plus the equilibrium's difference, `(ρ/3) c_i·u` along the axis
/// and `(ρ/6) c_i·u` along an edge, less `c_i·N` along an edge, where
/// `N_a = ½ Σ_{c_x = 0} f_j c_ja − (ρ/3) u_a` for `a = y, z` (their Eqs. 25–26) puts the sideways
/// momentum where it was asked. The node then carries exactly `ρ` and `u`.
fn open_end(f: &mut [f64; DIRECTIONS], inward: i32, held: Held) {
    let (mut across, mut leaving) = (0.0, 0.0);
    let mut sideways = [0.0; 2];
    for i in 0..DIRECTIONS {
        if CX[i] == 0 {
            across += f[i];
            sideways[0] += f[i] * CY[i] as f64;
            sideways[1] += f[i] * CZ[i] as f64;
        } else if CX[i] == -inward {
            leaving += f[i];
        }
    }
    let s = inward as f64;
    let (rho, u) = match held {
        Held::Velocity(u) => ((across + 2.0 * leaving) / (1.0 - s * u[0]), u),
        Held::Density(rho) => (rho, [s * (1.0 - (across + 2.0 * leaving) / rho), 0.0, 0.0]),
    };
    let n = [
        0.5 * sideways[0] - rho * u[1] / 3.0,
        0.5 * sideways[1] - rho * u[2] / 3.0,
    ];
    for i in 0..DIRECTIONS {
        if CX[i] != inward {
            continue;
        }
        let (cy, cz) = (CY[i] as f64, CZ[i] as f64);
        let cu = CX[i] as f64 * u[0] + cy * u[1] + cz * u[2];
        let axis = cy == 0.0 && cz == 0.0;
        f[i] = f[OPPOSITE[i]] + if axis { rho / 3.0 } else { rho / 6.0 } * cu
            - (cy * n[0] + cz * n[1]);
    }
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
    nz: usize,
    f: &'a [f64],
    solid: &'a [bool],
    links: &'a [Link],
    link_start: &'a [usize],
    ends: &'a Ends3d,
    banks: Banks,
    lids: Banks,
    column_tau: &'a [f64],
    smagorinsky: f64,
}

impl Before<'_> {
    fn at(&self, node: usize, i: usize) -> f64 {
        self.f[node * DIRECTIONS + i]
    }

    /// Node `node`'s next state, into `out`; returns the force its links put on the shape.
    fn update(&self, node: usize, [x, y, z]: [i64; 3], out: &mut [f64]) -> [f64; 3] {
        if self.solid[node] {
            out.copy_from_slice(&equilibrium(1.0, [0.0; 3]));
            return [0.0; 3];
        }
        let (nx, ny, nz) = (self.nx, self.ny, self.nz);
        let open = matches!(self.ends, Ends3d::Open { .. });
        // Stream: what each neighbour sent this way. From beyond a wall, the node's own, reversed
        // (half-way bounce-back); from beyond an open end, a stand-in the condition replaces.
        let inside =
            x > 0 && y > 0 && z > 0 && x < nx as i64 - 1 && y < ny as i64 - 1 && z < nz as i64 - 1;
        let mut f: [f64; DIRECTIONS] = std::array::from_fn(|i| {
            let [cx, cy, cz] = VELOCITY[i].map(i64::from);
            if inside {
                let from = (((z - cz) as usize * ny) + (y - cy) as usize) * nx + (x - cx) as usize;
                return self.at(from, i);
            }
            let sx = wrap(x - cx, nx, *self.ends == Ends3d::Periodic);
            let sy = wrap(y - cy, ny, self.banks == Banks::Periodic);
            let sz = wrap(z - cz, nz, self.lids == Banks::Periodic);
            match (sx, sy, sz) {
                (Some(sx), Some(sy), Some(sz)) => self.at((sz * ny + sy) * nx + sx, i),
                (None, Some(_), Some(_)) if open => self.at(node, i),
                _ => self.at(node, OPPOSITE[i]),
            }
        });
        let force = self.bounce_off_shape(node, &mut f);
        if let Ends3d::Open {
            inflow,
            outflow_density,
            ..
        } = self.ends
        {
            if x == 0 {
                open_end(
                    &mut f,
                    1,
                    Held::Velocity(inflow[z as usize * ny + y as usize]),
                );
            } else if x as usize == nx - 1 {
                open_end(&mut f, -1, Held::Density(*outflow_density));
            }
        }
        collide_node(&f, out, self.column_tau[x as usize], self.smagorinsky);
        force
    }

    /// Bouzidi's quadratic interpolated bounce-back on the node's links into the shape, and the
    /// force they put on it (Wen et al.'s momentum exchange, the shape at rest); as in two
    /// dimensions, where the equations are cited. A jet's links add what it blows, and with its
    /// lip's are left out of the force: that is the drag, without the jets' thrust.
    fn bounce_off_shape(&self, node: usize, f: &mut [f64; DIRECTIONS]) -> [f64; 3] {
        let mut force = [0.0; 3];
        for link in &self.links[self.link_start[node]..self.link_start[node + 1]] {
            let into = link.toward;
            let back = OPPOSITE[into];
            let q = link.q;
            let reached = self.at(node, into);
            let returned = match (link.next, link.after) {
                (Some(next), Some(after)) if q < 0.5 => {
                    q * (2.0 * q + 1.0) * reached
                        + (1.0 + 2.0 * q) * (1.0 - 2.0 * q) * self.at(next, into)
                        - q * (1.0 - 2.0 * q) * self.at(after, into)
                }
                (Some(next), _) if q >= 0.5 => {
                    reached / (q * (2.0 * q + 1.0)) + (2.0 * q - 1.0) / q * self.at(node, back)
                        - (2.0 * q - 1.0) / (2.0 * q + 1.0) * self.at(next, back)
                }
                _ => reached,
            };
            f[back] = returned + link.blow;
            if !link.felt {
                continue;
            }
            for (a, c) in VELOCITY[into].into_iter().enumerate() {
                force[a] += c as f64 * (reached + returned - 2.0 * WEIGHT[into]);
            }
        }
        force
    }
}

/// Runs `work(first_node, band)` over `out` in bands of whole rows of `x` (`rows` of them), on as
/// many of `cores` threads as pay, and sums what the bands return.
fn by_rows<W>(cores: usize, out: &mut [f64], nx: usize, rows: usize, work: W) -> [f64; 3]
where
    W: Fn(usize, &mut [f64]) -> [f64; 3] + Sync,
{
    let threads = cores.min((nx * rows) / NODES_PER_THREAD).clamp(1, rows);
    if threads == 1 {
        return work(0, out);
    }
    let per_band = rows.div_ceil(threads);
    let work = &work;
    thread::scope(|scope| {
        let bands: Vec<_> = out
            .chunks_mut(per_band * nx * DIRECTIONS)
            .enumerate()
            .map(|(band, chunk)| scope.spawn(move || work(band * per_band * nx, chunk)))
            .collect();
        bands.into_iter().fold([0.0; 3], |sum, band| {
            let part = band.join().expect("a band of the gas panicked");
            [sum[0] + part[0], sum[1] + part[1], sum[2] + part[2]]
        })
    })
}

impl GasFlow3d {
    /// A gas at rest at density `1`, round the setup's shape.
    ///
    /// # Panics
    ///
    /// If the grid is smaller than `3 × 3 × 3`, the viscosity is not positive, or an open inflow
    /// does not give one velocity per row of `x`.
    pub fn new(setup: GasSetup3d) -> Self {
        let GasLayout {
            size: [nx, ny, nz],
            ends,
            banks,
            lids,
            tau,
            smagorinsky,
            column_tau,
            solid,
            links,
            link_start,
        } = GasLayout::new(&setup);
        let rest = equilibrium(1.0, [0.0; 3]);
        let f: Vec<f64> = (0..nx * ny * nz).flat_map(|_| rest).collect();
        Self {
            nx,
            ny,
            nz,
            next: f.clone(),
            f,
            solid,
            links,
            link_start,
            ends,
            banks,
            lids,
            tau,
            column_tau,
            smagorinsky,
            force: [0.0; 3],
            steps: 0,
        }
    }

    /// The grid this gas is on, as [`GasLayout::new`] built it.
    pub fn layout(&self) -> GasLayout {
        GasLayout {
            size: [self.nx, self.ny, self.nz],
            ends: self.ends.clone(),
            banks: self.banks,
            lids: self.lids,
            tau: self.tau,
            smagorinsky: self.smagorinsky,
            column_tau: self.column_tau.clone(),
            solid: self.solid.clone(),
            links: self.links.clone(),
            link_start: self.link_start.clone(),
        }
    }

    /// Node `node`'s populations, what left it in the last collision; `x` fastest, then `y`, `z`.
    pub fn populations(&self, node: usize) -> &[f64] {
        self.node(node)
    }

    /// Nodes along `x`.
    pub fn nx(&self) -> usize {
        self.nx
    }

    /// Nodes along `y`.
    pub fn ny(&self) -> usize {
        self.ny
    }

    /// Nodes along `z`.
    pub fn nz(&self) -> usize {
        self.nz
    }

    /// Steps taken.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// The gas's own relaxation time, `3ν + 1/2`.
    pub fn relaxation_time(&self) -> f64 {
        self.tau
    }

    /// Whether node `(x, y, z)` is inside the shape.
    pub fn is_solid(&self, x: usize, y: usize, z: usize) -> bool {
        self.solid[self.index(x, y, z)]
    }

    /// The density at node `(x, y, z)`; its pressure is `c_s² = 1/3` times it.
    pub fn density(&self, x: usize, y: usize, z: usize) -> f64 {
        moments(self.node(self.index(x, y, z))).0
    }

    /// The velocity at node `(x, y, z)`, nodes per step.
    pub fn velocity(&self, x: usize, y: usize, z: usize) -> [f64; 3] {
        moments(self.node(self.index(x, y, z))).1
    }

    /// The gas's total mass, over every node that is not solid.
    pub fn mass(&self) -> f64 {
        (0..self.nx * self.ny * self.nz)
            .filter(|&k| !self.solid[k])
            .map(|k| self.node(k).iter().sum::<f64>())
            .sum()
    }

    /// The force the gas put on the shape in the last step, `[x, y, z]`, momentum per step: its
    /// friction, and its pressure above the gas's at rest (density `1`). The rest pressure pushes
    /// equally all round a shape the gas surrounds; but no gas reaches under one that stands on the
    /// floor, and counting it there would press the shape down by the whole atmosphere.
    pub fn force(&self) -> [f64; 3] {
        self.force
    }

    /// Sets every gas node to equilibrium at the density and velocity `state(x, y, z)` gives.
    pub fn fill(&mut self, state: impl Fn(usize, usize, usize) -> (f64, [f64; 3])) {
        let (nx, ny) = (self.nx, self.ny);
        for k in 0..nx * ny * self.nz {
            if !self.solid[k] {
                let (density, velocity) = state(k % nx, (k / nx) % ny, k / (nx * ny));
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
            nz: self.nz,
            f: &self.f,
            solid: &self.solid,
            links: &self.links,
            link_start: &self.link_start,
            ends: &self.ends,
            banks: self.banks,
            lids: self.lids,
            column_tau: &self.column_tau,
            smagorinsky: self.smagorinsky,
        };
        let (nx, ny) = (self.nx, self.ny);
        self.force = by_rows(
            cores_to_share(),
            &mut self.next,
            nx,
            ny * self.nz,
            |first, band| {
                let mut force = [0.0; 3];
                for (r, cells) in band.chunks_mut(nx * DIRECTIONS).enumerate() {
                    let row = first / nx + r;
                    let (y, z) = ((row % ny) as i64, (row / ny) as i64);
                    for (x, out) in cells.chunks_mut(DIRECTIONS).enumerate() {
                        let node = row * nx + x;
                        let part = before.update(node, [x as i64, y, z], out);
                        for a in 0..3 {
                            force[a] += part[a];
                        }
                    }
                }
                force
            },
        );
        std::mem::swap(&mut self.f, &mut self.next);
        self.steps += 1;
    }

    fn index(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.ny + y) * self.nx + x
    }

    fn node(&self, k: usize) -> &[f64] {
        &self.f[k * DIRECTIONS..(k + 1) * DIRECTIONS]
    }

    /// The node `node + c`, wrapped across periodic sides; `None` off the grid.
    #[cfg(test)]
    fn neighbour(&self, node: usize, c: [i32; 3]) -> Option<usize> {
        Grid {
            size: [self.nx, self.ny, self.nz],
            periodic: [
                self.ends == Ends3d::Periodic,
                self.banks == Banks::Periodic,
                self.lids == Banks::Periodic,
            ],
        }
        .neighbour(node, c)
    }
}

#[cfg(test)]
#[path = "../../tst/fluid/lattice_boltzmann_3d_tests.rs"]
mod tests;
