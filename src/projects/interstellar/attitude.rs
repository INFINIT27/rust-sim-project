//! How the Sun, the planets and their moons are turned: where their poles point, how fast they
//! spin, and which side a moon shows its planet.
//!
//! Nothing here is felt by the physics: bodies are points or balls to it. The renderer turns the
//! models by it (`render::surfaces`).
//!
//! # Frames
//!
//! A body's own frame has its north pole along `+Y`, longitude `0` along `+X`, and east
//! anticlockwise seen from the north, so longitude `L` is along `(cos L, 0, −sin L)`: how the models
//! are made (`tools/blender/planets.py`), and the sense the scenes' own longitudes have. A scene's
//! `+Y` is the ecliptic's north and its `+X` the equinox of J2000.
//!
//! # The IAU's angles
//!
//! A pole is given by its right ascension `α` and declination `δ` in the ICRF, and the spin by `W`,
//! the angle along the body's equator from where that rises through the ICRF's to longitude `0`. So
//! the turn from the body to the ICRF is `R_z(α + 90°) R_x(90° − δ) R_z(W)`, and the ecliptic is the
//! ICRF turned by the obliquity about the equinox. The slow drift of the poles, under a degree a
//! century, and the small swings of the moons' are left out.

use bevy::math::{DQuat, DVec3};

use crate::projects::interstellar::constants::{ATTITUDES, OBLIQUITY_DEG};

/// Seconds in a day.
const DAY_S: f64 = 86_400.0; // ALGORITHM CONSTANT: the definition of the day

/// How one body is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attitude {
    /// The body's name in its scene.
    pub name: &'static str,
    /// Its north pole's right ascension, degrees, ICRF.
    pub pole_ra_deg: f64,
    /// Its north pole's declination, degrees, ICRF.
    pub pole_dec_deg: f64,
    /// Its prime meridian's angle `W` at J2000, degrees.
    pub meridian_deg: f64,
    /// How fast `W` grows, degrees a day; negative for a body that spins backwards.
    pub spin_deg_day: f64,
    /// The planet it always shows its longitude `0`, if it is a moon that does.
    pub faces: Option<&'static str>,
}

/// The attitude of the body of this name, if it is one of the Sun's family.
pub fn attitude_of(name: &str) -> Option<&'static Attitude> {
    ATTITUDES.iter().find(|a| a.name == name)
}

/// The turn from the ICRF (`z` to the celestial pole, `x` to the equinox) to a scene.
fn icrf_to_scene() -> DQuat {
    // The ecliptic's own axes, then its `z` to the scene's `+Y`.
    DQuat::from_rotation_x(-std::f64::consts::FRAC_PI_2)
        * DQuat::from_rotation_x(-OBLIQUITY_DEG.to_radians())
}

impl Attitude {
    /// How far it turns in `seconds`, in radians.
    pub fn turned_by(&self, seconds: f64) -> f64 {
        self.spin_deg_day.to_radians() * seconds / DAY_S
    }

    /// The direction of its north pole in a scene.
    pub fn pole(&self) -> DVec3 {
        let (ra, dec) = (
            self.pole_ra_deg.to_radians(),
            self.pole_dec_deg.to_radians(),
        );
        icrf_to_scene() * DVec3::new(dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin())
    }

    /// The turn from the body's own frame to a scene's when its meridian is at `meridian_rad`
    /// (`W`).
    pub fn at_meridian(&self, meridian_rad: f64) -> DQuat {
        let quarter = std::f64::consts::FRAC_PI_2;
        icrf_to_scene()
            * DQuat::from_rotation_z(self.pole_ra_deg.to_radians() + quarter)
            * DQuat::from_rotation_x(quarter - self.pole_dec_deg.to_radians())
            * DQuat::from_rotation_z(meridian_rad)
            // The body's `+Y` pole to the `z` the IAU's angles are about.
            * DQuat::from_rotation_x(quarter)
    }

    /// The turn from the body's own frame to a scene's, `seconds` after J2000.
    pub fn after(&self, seconds: f64) -> DQuat {
        self.at_meridian(self.meridian_deg.to_radians() + self.turned_by(seconds))
    }

    /// The turn that keeps its pole and shows longitude `0` to what lies along `towards`; `None` if
    /// that is along the pole.
    pub fn facing(&self, towards: DVec3) -> Option<DQuat> {
        let pole = self.pole();
        let towards = towards.try_normalize()?;
        let across = towards - pole * towards.dot(pole);
        // Nearer the pole than this there is no telling which way it lies.
        if across.length() < 1e-9 {
            return None;
        }
        let ahead = across.normalize();
        // Its axes in the scene: longitude 0, the pole, and longitude 90° west.
        Some(DQuat::from_mat3(&bevy::math::DMat3::from_cols(
            ahead,
            pole,
            ahead.cross(pole),
        )))
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/interstellar/attitude_tests.rs"]
mod tests;
