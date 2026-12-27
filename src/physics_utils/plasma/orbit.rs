//! One charged particle in a magnetic and an electric field.
//!
//! A charge circles a field line and slides along it. The circle's radius is the gyroradius
//! ([`gyroradius_m`]): millimetres for the fuel in a tokamak, centimetres for the alpha particles it
//! makes. Where the field curves or weakens the circles do not quite close, and the particle drifts
//! across the field; the twist of a tokamak's field ([`super::equilibrium`]) turns that drift back on
//! itself, so the particle stays.
//!
//! # The step
//!
//! Boris's: half the electric kick, the magnetic rotation, the other half, then the move.
//!
//! ```text
//! v⁻ = v + (q/m)E h/2      t = (q/m)B h/2      s = 2t/(1 + t²)
//! v′ = v⁻ + v⁻ × t         v⁺ = v⁻ + v′ × s    v = v⁺ + (q/m)E h/2     x += v h
//! ```
//!
//! Boris (1970), as given at <https://www.particleincell.com/2011/vxb-rotation/>, read 2026-12-26. Qin et
//! al. (2013), "Why is Boris algorithm so good?", Phys. Plasmas 20(8), doi:10.1063/1.4818428 (abstract
//! read): it keeps phase-space volume, and so its energy error stays bounded however long it runs. In a
//! magnetic field alone the step is a pure rotation and the speed is kept to rounding.
//!
//! `x` is half a step ahead of `v` (leapfrog); [`Particle::new`] sets that up. Not relativistic: an
//! alpha at `3.5 MeV` moves at `0.043c`, which is `0.1%` in its mass. Electrons at `10 keV` are at
//! `0.2c` and would be `2%` off.

use bevy::math::DVec3;

use super::constants::STEPS_PER_TURN;

/// A kind of particle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Species {
    /// Its mass.
    pub mass_kg: f64,
    /// Its charge, signed.
    pub charge_c: f64,
}

/// The radius of the circle a particle makes round a field of `field_t`, with `speed_m_s` across it.
pub fn gyroradius_m(species: Species, speed_m_s: f64, field_t: f64) -> f64 {
    species.mass_kg * speed_m_s / (species.charge_c.abs() * field_t)
}

/// How many radians a second it circles at.
pub fn gyrofrequency_rad_s(species: Species, field_t: f64) -> f64 {
    species.charge_c.abs() * field_t / species.mass_kg
}

/// The step to push it by where the field is at most `strongest_t`: [`STEPS_PER_TURN`] to a turn.
pub fn step_s(species: Species, strongest_t: f64) -> f64 {
    std::f64::consts::TAU / (STEPS_PER_TURN * gyrofrequency_rad_s(species, strongest_t))
}

/// The speed of a particle with `energy_j` of kinetic energy, by Newton's formula.
pub fn speed_m_s(species: Species, energy_j: f64) -> f64 {
    (2.0 * energy_j / species.mass_kg).sqrt()
}

/// A particle being followed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    /// What it is.
    pub species: Species,
    /// Where it is, half a step ahead of `velocity_m_s`.
    pub position_m: DVec3,
    /// Its velocity.
    pub velocity_m_s: DVec3,
}

impl Particle {
    /// A particle at `position_m` moving at `velocity_m_s`, to be stepped by `step_s`.
    pub fn new(species: Species, position_m: DVec3, velocity_m_s: DVec3, step_s: f64) -> Self {
        Self {
            species,
            position_m: position_m + 0.5 * step_s * velocity_m_s,
            velocity_m_s,
        }
    }

    /// Where it is at the same moment as its velocity, for a step of `step_s`.
    pub fn centred_position_m(&self, step_s: f64) -> DVec3 {
        self.position_m - 0.5 * step_s * self.velocity_m_s
    }

    /// Its kinetic energy.
    pub fn energy_j(&self) -> f64 {
        0.5 * self.species.mass_kg * self.velocity_m_s.length_squared()
    }

    /// One Boris step of `step_s`, in the fields where it now is.
    pub fn step(&mut self, step_s: f64, electric_v_m: DVec3, magnetic_t: DVec3) {
        let half = 0.5 * step_s * self.species.charge_c / self.species.mass_kg;
        let before = self.velocity_m_s + half * electric_v_m;
        let t = half * magnetic_t;
        let s = 2.0 * t / (1.0 + t.length_squared());
        let after = before + (before + before.cross(t)).cross(s);
        self.velocity_m_s = after + half * electric_v_m;
        self.position_m += step_s * self.velocity_m_s;
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/orbit_tests.rs"]
mod tests;
