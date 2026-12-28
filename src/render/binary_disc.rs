//! The circumbinary disc: gas orbiting both black holes of a binary, with a cavity in the middle
//! where the binary clears the orbits, and streams falling across it onto the holes.
//!
//! # What is modelled, and how faithfully
//!
//! - **The disc.** Each clump circles the centre of mass on a Keplerian orbit for the total mass,
//!   `Ω = r^{-3/2}` (in total masses, `G = c = M = 1`), in the orbit's plane and the orbit's sense.
//!   Friction carries gas inward, sped up to [`BINARY_DISC_INFLOW_ORBITS_PER_EFOLD`] orbits per
//!   factor `e` in radius so it can be watched: the one rate that is not physical.
//! - **The cavity.** Inside [`circumbinary_stability_radius`] times the separation (Holman &
//!   Wiegert 1999, about `2.42a` for these masses) no orbit round both holes is stable. A clump
//!   drifting past that edge is let go there, at the circular speed, and from then on falls in the two
//!   holes' pull ([`acceleration`]), stepped by leapfrog, still losing angular momentum to the
//!   same sped-up inflow ([`inflow_drag`]), which carries it in to where the binary breaks its orbit.
//!   Some fall onto a hole, some are flung back out: the **streams**. A clump that comes within
//!   [`BINARY_RAY_PHOTON_SPHERE`] of either hole's mass is taken as swallowed; one flung back out
//!   past the edge rejoins the disc ([`fall`]). Each clump let go brings a fresh one in at the
//!   outer edge, so the disc keeps its steady flow ([`BinaryDisc::advance`]).
//! - **Heat.** A steady thin disc with no torque at its inner edge `r_in` radiates, from each face,
//!   `F = (3GMṀ/8πr³)(1 − √(r_in/r))` ([`disc_flux`]), and its surface is at `T = (F/σ)^{1/4}`
//!   ([`temperature_scale_k`]). Derived here: in a steady disc the angular momentum carried in,
//!   `Ṁ√(GMr)`, less the viscous torque `G(r)` carrying it out, is the same at every radius, and with
//!   `G(r_in) = 0` that gives `G = Ṁ√(GM)(√r − √r_in)`; the torque does work on the gas at
//!   `G(−dΩ/dr)/2πr` per unit area, `Ω = √(GM/r³)`, shared between the two faces. This is the
//!   thin disc of Shakura & Sunyaev (1973, A&A 24, 337) and of Frank, King & Raine (2002), "Accretion
//!   Power in Astrophysics", §5.3, neither read at first hand here; the relativistic version the single
//!   hole's disc uses (Page & Thorne 1974, [`crate::physics_utils::relativity::kerr::disc_flux`]) has
//!   this as its limit far from the hole. The disc is fed at [`DISC_EDDINGTON_FRACTION`] of the
//!   pair's Eddington rate, as the single hole's is.
//!
//! # What is left out
//!
//! The gas's own pressure inside the cavity, which shapes real streams (the gas is test particles,
//! its viscosity only the inflow's torque); the binary's torque on the disc's edge (the edge is taken
//! to have none); the holes' motion within one frame (`0.2 M`, against an orbit of hundreds); the
//! post-Newtonian pull on the gas (a few per cent at the cavity's edge, `M/r ≈ 0.03`, more in the
//! streams near the holes); and the disc's decoupling as the inspiral outruns the inflow (here the
//! edge follows the binary in). Real discs reach far beyond [`BINARY_DISC_OUTER_M`].
//!
//! # How it is drawn
//!
//! Each frame the clumps are splatted, each as a streak along the path it took in the last
//! [`BINARY_DISC_STREAK_RAD`] of its orbit, into a texture over the plane round the centre of mass
//! ([`splat_binary_gas`]): how much of it the gas covers, and the gas's velocity there. The binary's
//! shader ([`crate::render::binary_view`]) reads it wherever light crosses the plane.
//!
//! # Axes
//!
//! The plane's `(x, y)` are the Kerr–Schild axes the binary's shader uses: world `(z, x)`, so the
//! orbit's angular momentum, world `+Y`, is `+z` and the gas goes round counter-clockwise.

use bevy::app::{App, Plugin, Update};
use bevy::ecs::schedule::IntoSystemConfigs;
use bevy::ecs::system::{Res, ResMut, Resource};
use bevy::math::DVec2;

use crate::core::binary::BinaryHoles;
use crate::core::scene::Scene;
use crate::physics_utils::physics_constants::GRAVITATIONAL_CONSTANT;
use crate::physics_utils::relativity::binary::{
    circumbinary_stability_radius, mass_fractions, OrbitShape,
};
use crate::physics_utils::relativity::constants::SPEED_OF_LIGHT_M_S;
use crate::physics_utils::relativity::kerr::{KerrBlackHole, STEFAN_BOLTZMANN};
use crate::projects::interstellar::binary_black_hole::BinarySettings;
use crate::projects::interstellar::random::Rng;
use crate::render::constants::{
    BINARY_DISC_CLUMP_WIDTH_M, BINARY_DISC_INFLOW_ORBITS_PER_EFOLD, BINARY_DISC_MAX_SUBSTEPS,
    BINARY_DISC_OUTER_M, BINARY_DISC_PARTICLES, BINARY_DISC_SEED, BINARY_DISC_STEP_FRACTION,
    BINARY_DISC_STREAK_RAD, BINARY_RAY_PHOTON_SPHERE, DISC_EDDINGTON_FRACTION,
    DISC_GAS_TEXTURE_HEIGHT, DISC_GAS_TEXTURE_WIDTH,
};
use crate::time::simulation::SimulationClock;

use std::f64::consts::TAU;

/// The two holes as the gas sees them: where they are in the plane and their masses, in total
/// masses, and how far apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneHoles {
    /// Each hole's centre in the plane, from the centre of mass: heavier first.
    pub centres: [DVec2; 2],
    /// Each hole's mass, as a fraction of the total.
    pub masses: [f64; 2],
    /// The size and shape of their orbit.
    pub shape: OrbitShape,
}

impl PlaneHoles {
    /// The holes of `binary`, where its orbit has them now.
    pub fn of(binary: &BinaryHoles) -> PlaneHoles {
        let (heavy_at, light_at) = binary.orbit.positions();
        let (heavy, light) = mass_fractions(binary.orbit.nu);
        // World (x, y, z) to the plane's (x, y) = world (z, x).
        let plane = |v: bevy::math::DVec3| DVec2::new(v.z, v.x);
        PlaneHoles {
            centres: [plane(heavy_at), plane(light_at)],
            masses: [heavy, light],
            shape: binary.orbit.shape(),
        }
    }

    /// The disc's inner edge: [`circumbinary_stability_radius`] times half the orbit's length.
    pub fn inner_edge(&self) -> f64 {
        let mu = self.masses[1] / (self.masses[0] + self.masses[1]);
        circumbinary_stability_radius(mu, self.shape.eccentricity) * self.shape.semi_major
    }

    /// The hole `x` is nearest to in units of each hole's own mass: its distance, and its mass.
    /// Inside the photon sphere of either hole, it is that one.
    pub fn nearest(&self, x: DVec2) -> (f64, f64) {
        let d0 = (x - self.centres[0]).length();
        let d1 = (x - self.centres[1]).length();
        if d0 / self.masses[0] <= d1 / self.masses[1] {
            (d0, self.masses[0])
        } else {
            (d1, self.masses[1])
        }
    }
}

/// The Newtonian pull of both holes at `x`, in total masses: `−Σ mᵢ (x − cᵢ)/|x − cᵢ|³`.
pub fn acceleration(holes: &PlaneHoles, x: DVec2) -> DVec2 {
    let mut total = DVec2::ZERO;
    for (centre, mass) in holes.centres.iter().zip(holes.masses) {
        let offset = x - *centre;
        let r = offset.length();
        total -= mass * offset / (r * r * r);
    }
    total
}

/// One clump of the disc's gas, in the plane, in total masses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinaryClump {
    /// On a circular orbit round the centre of mass, drifting in.
    Orbiting {
        /// Its radius.
        radius: f64,
        /// Where round the orbit, in radians from `+x`.
        azimuth: f64,
    },
    /// Let go at the cavity's edge, falling freely in the holes' pull.
    Falling {
        /// Where it is.
        position: DVec2,
        /// How fast it moves (a fraction of `c`).
        velocity: DVec2,
    },
}

impl BinaryClump {
    /// Where it is and how fast it moves.
    pub fn state(&self) -> (DVec2, DVec2) {
        match *self {
            BinaryClump::Orbiting { radius, azimuth } => {
                let (sin, cos) = azimuth.sin_cos();
                (
                    radius * DVec2::new(cos, sin),
                    radius.powf(-0.5) * DVec2::new(-sin, cos),
                )
            }
            BinaryClump::Falling { position, velocity } => (position, velocity),
        }
    }

    /// The streak it is drawn as: the points along the path it took in the last
    /// [`BINARY_DISC_STREAK_RAD`] of its orbit, oldest first, ending where it is. Round the centre
    /// of mass in the disc; in a stream, straight back along its velocity for the time that much of
    /// an orbit round the nearer hole takes, and no longer than that much arc round it.
    pub fn streak(&self, holes: &PlaneHoles) -> Vec<DVec2> {
        match *self {
            BinaryClump::Orbiting { radius, azimuth } => (0..=6)
                .map(|k| {
                    let phi = azimuth - BINARY_DISC_STREAK_RAD * (1.0 - f64::from(k) / 6.0);
                    radius * DVec2::new(phi.cos(), phi.sin())
                })
                .collect(),
            BinaryClump::Falling { position, velocity } => {
                let (r, m) = holes.nearest(position);
                let time = BINARY_DISC_STREAK_RAD * r.powf(1.5) / m.sqrt();
                // No longer than that much arc round the hole: a clump flung out fast would
                // otherwise draw a long straight spike where its path really curves.
                let back = velocity * time;
                let most = BINARY_DISC_STREAK_RAD * r;
                let back = if back.length() > most {
                    back * (most / back.length())
                } else {
                    back
                };
                vec![position - back, position]
            }
        }
    }
}

/// The disc: every clump and the random state that places new ones.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct BinaryDisc {
    clumps: Vec<BinaryClump>,
    rng: Rng,
    swallowed: u64,
    rejoined: u64,
}

impl Default for BinaryDisc {
    fn default() -> Self {
        BinaryDisc {
            clumps: Vec::new(),
            rng: Rng::new(BINARY_DISC_SEED),
            swallowed: 0,
            rejoined: 0,
        }
    }
}

/// A uniform random number in `[0, 1)`.
fn unit(rng: &mut Rng) -> f64 {
    (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64
}

/// The inflow's torque on a falling clump at `x`, as an acceleration: the same sped-up loss of
/// angular momentum that drifts the disc in ([`BINARY_DISC_INFLOW_ORBITS_PER_EFOLD`]), carried on
/// inside the cavity, standing in for the viscosity of the gas there.
///
/// A circular orbit about the centre of mass drifting in as `dr/dt = −r/(N 2π r^{3/2})` loses
/// angular momentum `L = √r` at `dL/dt = −1/(4πN r)`: a backward push along the orbit of
/// `1/(4πN r²)`. Without it, gas let go just inside the stable orbits takes thousands of the
/// binary's orbits to break up (Holman & Wiegert integrated for `10⁴`), far longer than the inspiral.
pub fn inflow_drag(x: DVec2) -> DVec2 {
    let r = x.length();
    let along = DVec2::new(-x.y, x.x) / r;
    -along / (4.0 * std::f64::consts::PI * BINARY_DISC_INFLOW_ORBITS_PER_EFOLD * r * r)
}

/// One leapfrog (kick–drift–kick) step of `h` for a clump at `x` moving at `v`, in the holes' pull
/// with `drag` ([`inflow_drag`]) or without it.
pub fn leapfrog(holes: &PlaneHoles, x: DVec2, v: DVec2, h: f64, drag: bool) -> (DVec2, DVec2) {
    let pull = |x: DVec2| {
        let a = acceleration(holes, x);
        if drag {
            a + inflow_drag(x)
        } else {
            a
        }
    };
    let half = v + 0.5 * h * pull(x);
    let moved = x + h * half;
    (moved, half + 0.5 * h * pull(moved))
}

impl BinaryDisc {
    /// The clumps.
    pub fn clumps(&self) -> &[BinaryClump] {
        &self.clumps
    }

    /// How many clumps the holes have swallowed.
    pub fn swallowed(&self) -> u64 {
        self.swallowed
    }

    /// How many clumps the binary has flung back out into the disc ([`Fate::Rejoined`]).
    pub fn rejoined(&self) -> u64 {
        self.rejoined
    }

    /// Remove the disc.
    pub fn clear(&mut self) {
        *self = BinaryDisc::default();
    }

    /// Build the disc round `holes`: [`BINARY_DISC_PARTICLES`] clumps from its inner edge to
    /// [`BINARY_DISC_OUTER_M`], with the steady inflow's density. The drift speed falls as
    /// `r/(N 2π r^{3/2}) ∝ r^{-1/2}`, so in a steady flow the number per unit radius rises as `r^{1/2}`.
    pub fn build(&mut self, holes: &PlaneHoles) {
        self.clumps.clear();
        let inner = holes.inner_edge();
        let (low, high) = (inner.powf(1.5), BINARY_DISC_OUTER_M.powf(1.5));
        for _ in 0..BINARY_DISC_PARTICLES {
            let radius = (low + unit(&mut self.rng) * (high - low)).powf(2.0 / 3.0);
            let azimuth = TAU * unit(&mut self.rng);
            self.clumps.push(BinaryClump::Orbiting { radius, azimuth });
        }
    }

    /// Advance every clump by `dt` total masses of time round `holes`, building the disc first if
    /// there is none.
    ///
    /// The disc is kept in its steady flow: each clump let go at the inner edge brings a fresh one in
    /// at the outer edge (within its outer `3%`, so they do not draw a ring), as the inflow carries
    /// gas in from beyond it. Clumps the holes swallow are removed, and so are those the binary flings
    /// back out into the disc ([`Fate::Rejoined`]), whose gas the steady disc already holds. The
    /// streams so add to the disc's clumps, up to as many again: gas let go at the edge takes about
    /// an orbit of its own to drift in to where the binary breaks it up, so several thousand are in
    /// flight at once.
    pub fn advance(&mut self, holes: &PlaneHoles, dt: f64) {
        if self.clumps.is_empty() {
            self.build(holes);
        }
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let inner = holes.inner_edge();
        let most = BINARY_DISC_PARTICLES as usize * 2;
        let mut kept = Vec::with_capacity(self.clumps.len() + 16);
        let mut fresh = 0usize;
        for clump in std::mem::take(&mut self.clumps) {
            match clump {
                BinaryClump::Orbiting { radius, azimuth } => {
                    let period = TAU * radius.powf(1.5);
                    let radius =
                        radius * (-dt / (BINARY_DISC_INFLOW_ORBITS_PER_EFOLD * period)).exp();
                    let azimuth = (azimuth + dt * radius.powf(-1.5)).rem_euclid(TAU);
                    let orbiting = BinaryClump::Orbiting { radius, azimuth };
                    if radius < inner {
                        let (position, velocity) = orbiting.state();
                        kept.push(BinaryClump::Falling { position, velocity });
                        fresh += 1;
                    } else {
                        kept.push(orbiting);
                    }
                }
                BinaryClump::Falling { position, velocity } => {
                    match fall(holes, inner, position, velocity, dt) {
                        Fate::Falling(clump) => kept.push(clump),
                        Fate::Swallowed => self.swallowed += 1,
                        Fate::Rejoined => self.rejoined += 1,
                    }
                }
            }
        }
        for _ in 0..fresh {
            if kept.len() >= most {
                break;
            }
            kept.push(BinaryClump::Orbiting {
                radius: BINARY_DISC_OUTER_M * (1.0 - 0.03 * unit(&mut self.rng)),
                azimuth: TAU * unit(&mut self.rng),
            });
        }
        self.clumps = kept;
    }
}

/// What became of a falling clump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fate {
    /// Still falling, here.
    Falling(BinaryClump),
    /// A hole swallowed it: it came within [`BINARY_RAY_PHOTON_SPHERE`] of that hole's mass.
    Swallowed,
    /// The binary flung it back out past [`REJOIN_EDGE`] times the inner edge, where it runs into the
    /// disc's gas and is part of it again.
    Rejoined,
}

/// How far past the inner edge, as a multiple of it, a clump flung back out rejoins the disc.
///
/// A little outside the edge, so a clump that only grazes it is not counted back at once.
pub const REJOIN_EDGE: f64 = 1.1; // ALGORITHM CONSTANT: where two pictures of the gas meet

/// A falling clump at `x` moving at `v`, `dt` later, round `holes` with the disc's inner edge at
/// `inner`.
pub fn fall(holes: &PlaneHoles, inner: f64, x: DVec2, v: DVec2, dt: f64) -> Fate {
    let swallowed = |x: DVec2| {
        let (r, m) = holes.nearest(x);
        r <= f64::from(BINARY_RAY_PHOTON_SPHERE) * m
    };
    let (mut x, mut v, mut left) = (x, v, dt);
    for _ in 0..BINARY_DISC_MAX_SUBSTEPS {
        if left <= 0.0 {
            break;
        }
        if swallowed(x) {
            return Fate::Swallowed;
        }
        if x.length() > REJOIN_EDGE * inner {
            return Fate::Rejoined;
        }
        let (r, m) = holes.nearest(x);
        let h = left.min(BINARY_DISC_STEP_FRACTION * r.powf(1.5) / m.sqrt());
        (x, v) = leapfrog(holes, x, v, h, true);
        left -= h;
    }
    if swallowed(x) {
        return Fate::Swallowed;
    }
    Fate::Falling(BinaryClump::Falling {
        position: x,
        velocity: v,
    })
}

/// The flux a steady thin disc with no torque at its inner edge `inner` radiates from each face at
/// radius `r`, over `3GMṀ/8π` (both in the same unit of length): `r⁻³(1 − √(inner/r))`; `0`
/// inside the edge. See the module docs.
pub fn disc_flux(r: f64, inner: f64) -> f64 {
    if r <= inner {
        return 0.0;
    }
    (1.0 - (inner / r).sqrt()) / (r * r * r)
}

/// `T_s` in `T(r) = T_s [x³(1 − √x)]^{1/4}`, `x = r_in/r`, in kelvin: `T_s⁴ = 3GMṀ/(8πσ R_in³)`, for a
/// pair of `total_mass_kg` fed at [`DISC_EDDINGTON_FRACTION`] of Eddington (with a non-spinning
/// hole's efficiency), and an inner edge `inner_m` total masses out. `None` for an unusable mass.
pub fn temperature_scale_k(total_mass_kg: f64, inner_m: f64) -> Option<f64> {
    let hole = KerrBlackHole::new(total_mass_kg, 0.0)?;
    let accretion = hole.accretion_rate_kg_s(DISC_EDDINGTON_FRACTION)?;
    let inner = inner_m * GRAVITATIONAL_CONSTANT * total_mass_kg / (SPEED_OF_LIGHT_M_S.powi(2));
    let t4 = 3.0 * GRAVITATIONAL_CONSTANT * total_mass_kg * accretion
        / (8.0 * std::f64::consts::PI * STEFAN_BOLTZMANN * inner.powi(3));
    (t4.is_finite() && t4 > 0.0).then(|| t4.powf(0.25))
}

/// Where the gas texture is read for the point `p` of the plane: `x` the turn round the centre of
/// mass (wrapping), `y = √(r/outer)`, so the cavity and the streams get the most texels.
pub fn gas_coordinates(p: DVec2, outer: f64) -> DVec2 {
    let turn = p.y.atan2(p.x) / TAU;
    DVec2::new(
        turn - turn.floor(),
        (p.length() / outer).clamp(0.0, 1.0).sqrt(),
    )
}

/// The gas texture's texels for `clumps` round `holes`: `DISC_GAS_TEXTURE_WIDTH` × `HEIGHT` RGBA
/// bytes, rows by radius. `r` is how much of the texel the gas covers (`0` none, `255` all); `g`
/// and `b` are `½ + ½ c v_x` and `½ + ½ c v_y`, the coverage times the gas's velocity, so that linear
/// filtering averages velocities weighted by gas and the shader divides by the filtered coverage.
///
/// Each streak is cut into pieces no longer than half a texel, each piece's area shared between the
/// four nearest texel centres (wrapping round). Strips overlap at random, so the fraction `τ` of a
/// texel they cover adds up as an optical depth and the coverage is `1 − e^{−τ}`.
pub fn splat_binary_gas(clumps: &[BinaryClump], holes: &PlaneHoles, outer: f64) -> Vec<u8> {
    let (width, height) = (DISC_GAS_TEXTURE_WIDTH, DISC_GAS_TEXTURE_HEIGHT);
    // Each row's texel area: r dr dφ with r = outer y².
    let area: Vec<f64> = (0..height)
        .map(|j| {
            let y = (j as f64 + 0.5) / height as f64;
            let r = outer * y * y;
            let dr = 2.0 * outer * y / height as f64;
            (r * dr * TAU / width as f64).max(1.0e-9)
        })
        .collect();
    let mut depth = vec![0.0f64; width * height];
    let mut flow = vec![DVec2::ZERO; width * height];
    let width_m = f64::from(BINARY_DISC_CLUMP_WIDTH_M);
    for clump in clumps {
        let (_, velocity) = clump.state();
        let points = clump.streak(holes);
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (ua, ub) = (gas_coordinates(a, outer), gas_coordinates(b, outer));
            let mut du = (ub.x - ua.x).abs();
            du = du.min(1.0 - du);
            let texels = (du * width as f64).max((ub.y - ua.y).abs() * height as f64);
            let pieces = ((2.0 * texels).ceil() as usize).clamp(1, 256);
            let length = (b - a).length();
            for k in 0..pieces {
                let t = (k as f64 + 0.5) / pieces as f64;
                let p = a + t * (b - a);
                if p.length() > outer {
                    continue;
                }
                let uv = gas_coordinates(p, outer);
                let fx = uv.x * width as f64 - 0.5;
                let fy = (uv.y * height as f64 - 0.5).clamp(0.0, (height - 1) as f64);
                let (i0, j0) = (fx.floor(), fy.floor());
                let (tx, ty) = (fx - i0, fy - j0);
                let i0 = (i0 as i64).rem_euclid(width as i64) as usize;
                let i1 = (i0 + 1) % width;
                let j0 = j0 as usize;
                let j1 = (j0 + 1).min(height - 1);
                let covered = width_m * length / pieces as f64;
                for (i, j, w) in [
                    (i0, j0, (1.0 - tx) * (1.0 - ty)),
                    (i1, j0, tx * (1.0 - ty)),
                    (i0, j1, (1.0 - tx) * ty),
                    (i1, j1, tx * ty),
                ] {
                    let add = covered * w / area[j];
                    depth[j * width + i] += add;
                    flow[j * width + i] += add * velocity;
                }
            }
        }
    }
    let mut bytes = Vec::with_capacity(width * height * 4);
    for (tau, flow) in depth.into_iter().zip(flow) {
        let coverage = 1.0 - (-tau).exp();
        let velocity = if tau > 0.0 { flow / tau } else { DVec2::ZERO };
        let byte = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        bytes.extend([
            byte(coverage),
            byte(0.5 + 0.5 * coverage * velocity.x),
            byte(0.5 + 0.5 * coverage * velocity.y),
            255,
        ]);
    }
    bytes
}

impl Resource for BinarySettings {}

/// Bevy system that starts the pair again, and its disc, when the settings ask for another orbit than it began on. After the merger there is no pair:
/// they wait for the experiment's next start.
pub fn restart_binary_system(
    settings: Res<BinarySettings>,
    scene: Option<ResMut<Scene>>,
    mut disc: ResMut<BinaryDisc>,
) {
    let Some(mut scene) = scene else {
        return;
    };
    let eccentricity = settings.eccentricity;
    let differs = scene
        .binary
        .as_ref()
        .is_some_and(|binary| binary.start.eccentricity != eccentricity);
    if !differs {
        return;
    }
    if let Some(mut binary) = scene.binary.take() {
        let start = OrbitShape {
            eccentricity,
            ..binary.start
        };
        if binary.restart(start) {
            binary.place(&mut scene);
            disc.clear();
        }
        scene.binary = Some(binary);
    }
}

/// Bevy system that advances the circumbinary disc by this frame's simulated step round the scene's
/// binary black hole, and clears it when there is none (after the merger).
pub fn advance_binary_disc_system(
    scene: Option<Res<Scene>>,
    clock: Option<Res<SimulationClock>>,
    mut disc: ResMut<BinaryDisc>,
) {
    let (Some(scene), Some(clock)) = (scene, clock) else {
        return;
    };
    match scene.binary.as_ref() {
        Some(binary) => disc.advance(
            &PlaneHoles::of(binary),
            clock.last_step().seconds() / binary.seconds_per_mass(),
        ),
        None => {
            if !disc.clumps().is_empty() {
                disc.clear();
            }
        }
    }
}

/// Builds and advances the circumbinary disc round a binary black hole.
///
/// Add it after [`ScenePlugin`](super::plugin::ScenePlugin). The disc advances headless too; it is
/// drawn by [`BinaryViewPlugin`](super::binary_view::BinaryViewPlugin).
pub struct BinaryDiscPlugin;

impl Plugin for BinaryDiscPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BinaryDisc>();
        app.init_resource::<BinarySettings>();
        app.add_systems(
            Update,
            (
                restart_binary_system.before(super::plugin::step_scene_system),
                advance_binary_disc_system.after(super::plugin::step_scene_system),
            ),
        );
    }
}

#[cfg(test)]
#[path = "../../tst/render/binary_disc_tests.rs"]
mod tests;
