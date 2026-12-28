//! Two black holes orbiting each other: the post-Newtonian inspiral, its end, and what is left.
//!
//! # Units
//!
//! Geometric, in the binary's total mass: `G = c = M = 1`. A length of `1` is `GM/c²`, a time of
//! `1` is `GM/c³`, and a speed of `1` is light's. The scene converts.
//!
//! # The orbit
//!
//! The relative motion `x = x₁ − x₂`, `v = dx/dt`, in the centre-of-mass frame and harmonic
//! coordinates, with `ν = m₁m₂/M²`, `r = |x|`, `n = x/r`, `ṙ = n·v`:
//!
//! ```text
//! a = a_N + a_1PN + a_2PN + a_2.5PN
//! a_N     = −(M/r²) n
//! a_1PN   = −(M/r²) { n [(1 + 3ν)v² − 2(2 + ν)M/r − (3/2)ν ṙ²] − 2(2 − ν) ṙ v }
//! a_2PN   = −(M/r²) { n [(3/4)(12 + 29ν)(M/r)² + ν(3 − 4ν)v⁴ + (15/8)ν(1 − 3ν)ṙ⁴
//!                        − (3/2)ν(3 − 4ν)v²ṙ² − (1/2)ν(13 − 4ν)(M/r)v² − (2 + 25ν + 2ν²)(M/r)ṙ²]
//!                     − (1/2) ṙ v [ν(15 + 4ν)v² − (4 + 41ν + 8ν²)M/r − 3ν(3 + 2ν)ṙ²] }
//! a_2.5PN = (8/5) ν (M²/r³) { ṙ n [18v² + (2/3)M/r − 25ṙ²] − v [6v² − 2M/r − 15ṙ²] }
//! ```
//!
//! Kidder (1995), "Coalescing binary systems of compact objects to (post)^{5/2}-Newtonian order.
//! V. Spin effects", Phys. Rev. D 52, 821–847, doi:10.1103/PhysRevD.52.821, arXiv:gr-qc/9506022,
//! eqs. (3) and (4a, b, d, f), its spin terms (4c, e) left out. Read in arXiv's HTML rendering of
//! v1. The `1PN` and `2PN` terms are, term by term, those of Blanchet's Living Review (2014) in its
//! `A n + B v` form, as remembered rather than read; the `2.5PN` term is in a different gauge from
//! Blanchet's, which changes the path but not what is radiated, and the decay of a wide orbit is
//! held to Peters (1964), "Gravitational Radiation and the Motion of Two Point Masses", Phys. Rev.
//! 136(4B), B1224–B1232, doi:10.1103/PhysRev.136.B1224, instead: `da/dt = −(64/5)ν M³/a³`, its
//! eq. (5.6) as remembered (the paper's title and pages checked at Crossref). The `3PN` and `3.5PN` terms are left out.
//!
//! The holes do not spin before they merge, so no spin terms are needed.
//!
//! # An eccentric orbit
//!
//! [`BinaryOrbit::eccentric`] starts one at its farthest, `a(1 + e)`, at the speed that brings it to `a(1 − e)` at its nearest: found by trying,
//! on the conservative orbit. Kepler's speed there would not do: at `14 M` relativity's stronger pull takes the holes far nearer than
//! was asked, or into each other. So `a` and `e` are those of the nearest and farthest separations in these coordinates, not of a
//! Kepler ellipse, nor of the waves the pair sends out. As the pair radiates, both shrink; the orbit keeps the two separations as it last
//! passed them ([`BinaryOrbit::shape`]).
//!
//! # The end of the inspiral
//!
//! The post-Newtonian series fails as the holes close. The inspiral is ended where the orbital
//! frequency reaches that of the innermost stable circular orbit of a test mass about `M`,
//! `MΩ = 6^{−3/2}` ([`ISCO_FREQUENCY`]), the usual cut of post-Newtonian templates. The plunge, the
//! merger and the ringdown that follow are not modelled: the two holes become one at once.
//!
//! # What is left
//!
//! One Kerr hole ([`remnant`]), from fits to numerical relativity, for holes not spinning before:
//!
//! - **Spin**: `a_f = ν (2√3 + t₂ν + t₃ν²)`, `t₂ = −3.5171`, `t₃ = 2.5763`. Barausse & Rezzolla
//!   (2009), "Predicting the direction of the final spin from the coalescence of two black holes",
//!   ApJ Letters 704, L40–L44, doi:10.1088/0004-637X/704/1/L40, arXiv:0904.2577, eqs. (1)–(3) with
//!   no spins: `0.68646` at `ν = ¼`, within `0.0085` of the 72 simulations it was fitted to.
//! - **Mass**: `M_f = M − E_rad`, `E_rad/M = [1 − Ẽ_ISCO(0)]ν + 4ν²[4p₀ + Ẽ_ISCO(0) − 1]`,
//!   `p₀ = 0.04827`, `Ẽ_ISCO(0) = √(8/9)`, the energy per mass of a test mass at the ISCO. Barausse,
//!   Morozova & Rezzolla (2012), "On the mass radiated by coalescing black-hole binaries", ApJ 758,
//!   63, doi:10.1088/0004-637X/758/1/63, arXiv:1206.3803, eqs. (2) and (18) with no spins; within
//!   `0.005 M` of the simulations. Its erratum (ApJ 786, 76, 2014, doi:10.1088/0004-637X/786/1/76)
//!   was not read. Both papers read in arXiv's HTML renderings.
//! - **Kick**: not applied. Unequal masses kick the remnant (about `60 km/s` at `q = 0.8`), in a
//!   direction set by the phase of the merger, which is not modelled.

use bevy::math::DVec3;

/// `MΩ` at the innermost stable circular orbit of a test mass about `M`: `6^{−3/2}`.
pub const ISCO_FREQUENCY: f64 = 0.068_041_381_743_977_17; // ALGORITHM CONSTANT: 6^(-3/2)

/// Barausse & Rezzolla (2009), eq. (2) and the text after eq. (3): `t₂`.
pub const REMNANT_SPIN_T2: f64 = -3.5171; // ALGORITHM CONSTANT: the published fit's

/// Barausse & Rezzolla (2009), eq. (3): `t₃`.
pub const REMNANT_SPIN_T3: f64 = 2.5763; // ALGORITHM CONSTANT: the published fit's

/// Barausse, Morozova & Rezzolla (2012), eq. (12): `p₀`, the energy an equal-mass binary of holes
/// not spinning radiates, over `M`.
pub const RADIATED_ENERGY_P0: f64 = 0.04827; // ALGORITHM CONSTANT: the published fit's

/// Which post-Newtonian terms [`relative_acceleration`] adds to Newton's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostNewtonian {
    /// The `1PN` term.
    pub first: bool,
    /// The `2PN` term.
    pub second: bool,
    /// The `2.5PN` term: radiation reaction.
    pub radiation: bool,
}

impl PostNewtonian {
    /// Every term: the inspiral.
    pub const ALL: Self = Self {
        first: true,
        second: true,
        radiation: true,
    };

    /// The conservative terms, `1PN` and `2PN`: an orbit that does not decay.
    pub const CONSERVATIVE: Self = Self {
        radiation: false,
        ..Self::ALL
    };

    /// Newton alone.
    pub const NEWTON: Self = Self {
        first: false,
        second: false,
        radiation: false,
    };
}

/// The relative acceleration `d²x/dt²` of a binary of symmetric mass ratio `nu` at separation `x`
/// and relative velocity `v`, in units of `M`, with `terms`. See the module docs.
pub fn relative_acceleration(nu: f64, x: DVec3, v: DVec3, terms: PostNewtonian) -> DVec3 {
    let r = x.length();
    let n = x / r;
    let m = 1.0 / r; // M/r
    let rdot = n.dot(v);
    let v2 = v.length_squared();
    let rd2 = rdot * rdot;
    let newton = -(m / r);
    let mut a = newton * n;
    if terms.first {
        let along = (1.0 + 3.0 * nu) * v2 - 2.0 * (2.0 + nu) * m - 1.5 * nu * rd2;
        let with_v = -2.0 * (2.0 - nu) * rdot;
        a += newton * (along * n + with_v * v);
    }
    if terms.second {
        let along = 0.75 * (12.0 + 29.0 * nu) * m * m
            + nu * (3.0 - 4.0 * nu) * v2 * v2
            + 15.0 / 8.0 * nu * (1.0 - 3.0 * nu) * rd2 * rd2
            - 1.5 * nu * (3.0 - 4.0 * nu) * v2 * rd2
            - 0.5 * nu * (13.0 - 4.0 * nu) * m * v2
            - (2.0 + 25.0 * nu + 2.0 * nu * nu) * m * rd2;
        let with_v = -0.5
            * rdot
            * (nu * (15.0 + 4.0 * nu) * v2
                - (4.0 + 41.0 * nu + 8.0 * nu * nu) * m
                - 3.0 * nu * (3.0 + 2.0 * nu) * rd2);
        a += newton * (along * n + with_v * v);
    }
    if terms.radiation {
        let scale = 1.6 * nu * m * m / r;
        let along = rdot * (18.0 * v2 + 2.0 / 3.0 * m - 25.0 * rd2);
        let with_v = -(6.0 * v2 - 2.0 * m - 15.0 * rd2);
        a += scale * (along * n + with_v * v);
    }
    a
}

/// The relative orbit of a binary: separation and velocity, in units of `M`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BinaryOrbit {
    /// The symmetric mass ratio `ν = m₁m₂/M²`, `(0, ¼]`.
    pub nu: f64,
    /// `x = x₁ − x₂`.
    pub separation: DVec3,
    /// `v = dx/dt`.
    pub velocity: DVec3,
    /// The nearest and the farthest the two were as they last passed them.
    pub apsides: (f64, f64),
}

/// The size and shape of an orbit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitShape {
    /// Half the nearest and farthest separations together.
    pub semi_major: f64,
    /// How far they are from it, as a share of it: `0` for a circle.
    pub eccentricity: f64,
}

impl BinaryOrbit {
    /// A quasi-circular orbit at separation `r` in the `xz` plane, counter-clockwise seen from `+y`
    /// (its angular momentum along `+y`), starting on `+x`, with `terms`.
    ///
    /// The tangential speed makes the conservative acceleration exactly centripetal (with `ṙ = 0`
    /// only the `n` parts of the `1PN` and `2PN` terms are left), solved by fixed-point iteration.
    /// With radiation reaction, the inward speed is Peters's `ṙ = −(64/5) ν (M/r)³`, so the orbit
    /// starts on its inspiral rather than eccentric.
    pub fn circular(nu: f64, r: f64, terms: PostNewtonian) -> Self {
        let m = 1.0 / r;
        let mut v2 = m;
        for _ in 0..100 {
            let mut bracket = 1.0;
            if terms.first {
                bracket += (1.0 + 3.0 * nu) * v2 - 2.0 * (2.0 + nu) * m;
            }
            if terms.second {
                bracket += 0.75 * (12.0 + 29.0 * nu) * m * m + nu * (3.0 - 4.0 * nu) * v2 * v2
                    - 0.5 * nu * (13.0 - 4.0 * nu) * m * v2;
            }
            v2 = m * bracket;
        }
        let inward = if terms.radiation {
            -64.0 / 5.0 * nu * m * m * m
        } else {
            0.0
        };
        Self {
            nu,
            separation: DVec3::X * r,
            // Counter-clockwise from +y: x → −z.
            velocity: DVec3::new(inward, 0.0, -v2.sqrt()),
            apsides: (r, r),
        }
    }

    /// An orbit of `shape`, as [`circular`](Self::circular) but starting at its farthest. `None` if no speed there makes one: the holes would
    /// fall together before they turned. See the module docs.
    pub fn eccentric(nu: f64, shape: OrbitShape, terms: PostNewtonian) -> Option<Self> {
        let OrbitShape {
            semi_major,
            eccentricity,
        } = shape;
        if eccentricity == 0.0 {
            return Some(Self::circular(nu, semi_major, terms));
        }
        let (nearest, farthest) = (
            semi_major * (1.0 - eccentricity),
            semi_major * (1.0 + eccentricity),
        );
        let conservative = PostNewtonian {
            radiation: false,
            ..terms
        };
        let round = Self::circular(nu, farthest, conservative);
        let at = |speed: f64| Self {
            velocity: DVec3::NEG_Z * speed,
            apsides: (nearest, farthest),
            ..round
        };
        // The slower it is there, the nearer it comes: no faster than round, and halved in on.
        let (mut slow, mut fast) = (0.0, round.velocity.length());
        for _ in 0..50 {
            let speed = 0.5 * (slow + fast);
            match at(speed).next_nearest(conservative) {
                Some(r) if r > nearest => fast = speed,
                _ => slow = speed,
            }
        }
        let start = at(0.5 * (slow + fast));
        let reached = start.next_nearest(conservative)?;
        ((reached / nearest - 1.0).abs() < 1.0e-3).then_some(start)
    }

    /// How near the two next come, from an orbit that is closing in or at its farthest. `None` if they fall together first.
    fn next_nearest(mut self, terms: PostNewtonian) -> Option<f64> {
        const STEPS_A_PERIOD: f64 = 1.0e-3; // ALGORITHM CONSTANT: the integrator's step
        loop {
            let r = self.separation.length();
            if r < 2.0 || !r.is_finite() {
                return None;
            }
            let next = self.step(STEPS_A_PERIOD * std::f64::consts::TAU * r.powf(1.5), terms);
            if self.closing() < 0.0 && next.closing() >= 0.0 {
                return Some(next.apsides.0);
            }
            self = next;
        }
    }

    /// `ṙ`: how fast they draw apart.
    fn closing(&self) -> f64 {
        self.separation.dot(self.velocity) / self.separation.length()
    }

    /// Its size and shape, as it last passed its nearest and its farthest. Once it is nearer than that nearest, as at the end of an
    /// inspiral or on a circle that shrinks, its size is what has that for its nearest.
    pub fn shape(&self) -> OrbitShape {
        let (nearest, farthest) = self.apsides;
        let eccentricity = (farthest - nearest) / (farthest + nearest);
        let now = self.separation.length();
        OrbitShape {
            semi_major: now.min(nearest) / (1.0 - eccentricity),
            eccentricity,
        }
    }

    /// The orbital angular frequency `Ω = |x × v|/r²`.
    pub fn frequency(&self) -> f64 {
        self.separation.cross(self.velocity).length() / self.separation.length_squared()
    }

    /// Whether the inspiral has ended ([`ISCO_FREQUENCY`]).
    pub fn has_ended(&self) -> bool {
        self.frequency() >= ISCO_FREQUENCY
    }

    /// The orbit a time `h` later: one fourth-order Runge–Kutta step.
    pub fn step(&self, h: f64, terms: PostNewtonian) -> Self {
        let nu = self.nu;
        let rate = |x: DVec3, v: DVec3| (v, relative_acceleration(nu, x, v, terms));
        let (x, v) = (self.separation, self.velocity);
        let k1 = rate(x, v);
        let k2 = rate(x + 0.5 * h * k1.0, v + 0.5 * h * k1.1);
        let k3 = rate(x + 0.5 * h * k2.0, v + 0.5 * h * k2.1);
        let k4 = rate(x + h * k3.0, v + h * k3.1);
        let mut next = Self {
            nu,
            separation: x + h / 6.0 * (k1.0 + 2.0 * k2.0 + 2.0 * k3.0 + k4.0),
            velocity: v + h / 6.0 * (k1.1 + 2.0 * k2.1 + 2.0 * k3.1 + k4.1),
            apsides: self.apsides,
        };
        // Nothing to pass on an orbit that is a circle but for roundings.
        if self.apsides.0 < self.apsides.1 {
            let r = next.separation.length();
            match (self.closing(), next.closing()) {
                (before, after) if before < 0.0 && after >= 0.0 => {
                    // How far they will go is not known yet: as much less as this is.
                    next.apsides = (r, self.apsides.1 * r / self.apsides.0);
                }
                (before, after) if before > 0.0 && after <= 0.0 => next.apsides.1 = r,
                _ => {}
            }
        }
        next
    }

    /// The orbit a time `duration` later, in steps of at most `fraction` of an orbital period
    /// `2π r^{3/2}`, stopping early where the inspiral ends. Returns it, and the time it went on.
    pub fn advance(mut self, duration: f64, fraction: f64, terms: PostNewtonian) -> (Self, f64) {
        let mut done = 0.0;
        while done < duration && !self.has_ended() {
            let period = std::f64::consts::TAU * self.separation.length().powf(1.5);
            let h = (fraction * period).min(duration - done);
            self = self.step(h, terms);
            done += h;
        }
        (self, done)
    }

    /// Where each hole is relative to the centre of mass, `(x₁, x₂)`, for masses `m₁ ≥ m₂`
    /// (`m₁ = X₁M`): `x₁ = X₂ x`, `x₂ = −X₁ x`. The Newtonian relation; the `1PN` correction to it
    /// is left out.
    pub fn positions(&self) -> (DVec3, DVec3) {
        let (heavy, light) = mass_fractions(self.nu);
        (light * self.separation, -heavy * self.separation)
    }

    /// Each hole's velocity relative to the centre of mass, as [`positions`](Self::positions).
    pub fn velocities(&self) -> (DVec3, DVec3) {
        let (heavy, light) = mass_fractions(self.nu);
        (light * self.velocity, -heavy * self.velocity)
    }
}

/// `(X₁, X₂) = (m₁/M, m₂/M)`, `X₁ ≥ X₂`, from `ν = X₁X₂`.
pub fn mass_fractions(nu: f64) -> (f64, f64) {
    let spread = (1.0 - 4.0 * nu).max(0.0).sqrt();
    (0.5 * (1.0 + spread), 0.5 * (1.0 - spread))
}

/// The smallest orbit round both holes that stays stable, as a multiple of their separation `a`:
/// inside it a test particle's orbit is broken up by the binary and it is flung out or falls in.
///
/// Holman & Wiegert (1999), "Long-Term Stability of Planets in Binary Systems", Astron. J. 117,
/// 621–628, doi:10.1086/300695 (from arXiv's record of astro-ph/9809315), eq. (3), read in arXiv's
/// HTML: `a_c/a = 1.60 + 5.10e − 2.22e² + 4.12μ − 4.27eμ − 5.09μ² + 4.61e²μ²`, with
/// `μ = m₂/(m₁ + m₂)`, a fit to numerical orbits good to `3%` typically and `6%` at worst. Their
/// outer-region data cover `0.1 ≤ μ ≤ 0.5` and `0 ≤ e ≤ 0.7`; `μ` above `0.5` is the same system
/// with the holes swapped, so it is folded back below `0.5` here. Newtonian, for a binary that
/// does not shrink.
pub fn circumbinary_stability_radius(mu: f64, eccentricity: f64) -> f64 {
    let mu = mu.min(1.0 - mu).clamp(0.0, 0.5);
    let e = eccentricity;
    1.60 + 5.10 * e - 2.22 * e * e + 4.12 * mu - 4.27 * e * mu - 5.09 * mu * mu
        + 4.61 * e * e * mu * mu
}

/// `ν = q/(1 + q)²` for mass ratio `q = m₂/m₁`.
pub fn symmetric_mass_ratio(q: f64) -> f64 {
    q / ((1.0 + q) * (1.0 + q))
}

/// The hole two holes of symmetric mass ratio `nu`, not spinning, become: its mass over `M` and
/// its dimensionless spin. See the module docs.
pub fn remnant(nu: f64) -> (f64, f64) {
    let spin = nu * (2.0 * 3.0_f64.sqrt() + REMNANT_SPIN_T2 * nu + REMNANT_SPIN_T3 * nu * nu);
    // Barausse, Morozova & Rezzolla (2012), eq. (2) at r̃_ISCO = 6.
    let isco_energy = (8.0_f64 / 9.0).sqrt();
    let radiated =
        (1.0 - isco_energy) * nu + 4.0 * nu * nu * (4.0 * RADIATED_ENERGY_P0 + isco_energy - 1.0);
    (1.0 - radiated, spin)
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/relativity/binary_tests.rs"]
mod tests;
