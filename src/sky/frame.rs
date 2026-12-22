//! Directions on the sky: equatorial (ICRS) unit vectors, the galactic frame, and carrying a
//! Hipparcos position to the epoch of the others.
//!
//! **The galactic frame** is the one the Hipparcos Catalogue defined and Gaia kept: Gaia DR3
//! documentation, §4.1.7 "Transformations of astrometric data and error propagation" (Butkevich &
//! Lindegren), "Galactic coordinates", Eqs. (4.60)–(4.62), adopting ESA 1997, *The Hipparcos and
//! Tycho Catalogues*, ESA SP-1200, Vol. 1, §1.5.3. The north galactic pole is at ICRS
//! `(α_G, δ_G) = (192.85948°, +27.12825°)`, and the galactic plane first crosses the equator at
//! longitude `l_Ω = 32.93192°`; the page says these three angles "should be treated as exact". Then
//! `r_Gal = A'_G r_ICRS` (Eq. 4.60) with `A'_G = R_z(−l_Ω) R_x(90° − δ_G) R_z(α_G + 90°)` (Eq. 4.61),
//! `R_i(θ)` "a rotation of the coordinate frame by the angle θ about axis i". Its value, Eq. (4.62),
//! is checked in the tests.

use bevy::math::{DMat3, DVec3};

use crate::sky::constants::{
    GALACTIC_NODE_LONGITUDE_DEG, NORTH_GALACTIC_POLE_DEC_DEG, NORTH_GALACTIC_POLE_RA_DEG,
};

/// The unit vector towards right ascension `ra_deg` and declination `dec_deg`, ICRS axes: `x`
/// towards `α = 0, δ = 0`, `z` towards the north celestial pole.
pub fn equatorial(ra_deg: f64, dec_deg: f64) -> DVec3 {
    let (ra, dec) = (ra_deg.to_radians(), dec_deg.to_radians());
    DVec3::new(dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin())
}

/// Right ascension and declination of unit vector `d`, degrees, right ascension in `[0, 360)`.
pub fn ra_dec(d: DVec3) -> (f64, f64) {
    let ra = d.y.atan2(d.x).to_degrees().rem_euclid(360.0);
    let dec = d.z.clamp(-1.0, 1.0).asin().to_degrees();
    (ra, dec)
}

/// A matrix from its rows.
pub fn from_rows(r0: DVec3, r1: DVec3, r2: DVec3) -> DMat3 {
    DMat3::from_cols(r0, r1, r2).transpose()
}

/// `R_x(θ)`: the coordinates of a vector in a frame turned by `θ` about `x`.
fn frame_rotation_x(theta: f64) -> DMat3 {
    let (s, c) = theta.sin_cos();
    from_rows(DVec3::X, DVec3::new(0.0, c, s), DVec3::new(0.0, -s, c))
}

/// `R_z(θ)`: the coordinates of a vector in a frame turned by `θ` about `z`.
fn frame_rotation_z(theta: f64) -> DMat3 {
    let (s, c) = theta.sin_cos();
    from_rows(DVec3::new(c, s, 0.0), DVec3::new(-s, c, 0.0), DVec3::Z)
}

/// `A'_G`, which takes an ICRS vector to galactic axes (`x` towards the galactic centre, `z`
/// towards the north galactic pole): Gaia DR3 documentation Eq. (4.61).
pub fn galactic_from_icrs() -> DMat3 {
    frame_rotation_z(-GALACTIC_NODE_LONGITUDE_DEG.to_radians())
        * frame_rotation_x((90.0 - NORTH_GALACTIC_POLE_DEC_DEG).to_radians())
        * frame_rotation_z((NORTH_GALACTIC_POLE_RA_DEG + 90.0).to_radians())
}

/// `d` (unit, ICRS) at epoch `to_yr`, from its place at `from_yr` and its proper motion
/// (`pm_ra_mas_yr` is `μ_α* = μ_α cos δ`, as Hipparcos gives it; `pm_dec_mas_yr` is `μ_δ`).
///
/// A step along the tangent plane: the star moves `μ Δt` along the local east and north unit
/// vectors. Over the 8.75 years from J1991.25 to J2000 the fastest star moves about 90", so
/// leaving out the curvature (a few milliarcseconds at most) changes nothing at a pixel's size.
pub fn carried(d: DVec3, pm_ra_mas_yr: f64, pm_dec_mas_yr: f64, from_yr: f64, to_yr: f64) -> DVec3 {
    let (ra, dec) = ra_dec(d);
    let (ra, dec) = (ra.to_radians(), dec.to_radians());
    let east = DVec3::new(-ra.sin(), ra.cos(), 0.0);
    let north = DVec3::new(-dec.sin() * ra.cos(), -dec.sin() * ra.sin(), dec.cos());
    let years = to_yr - from_yr;
    let mas_per_rad = 180.0 / std::f64::consts::PI * 3600.0 * 1000.0;
    let moved = d
        + east * (pm_ra_mas_yr * years / mas_per_rad)
        + north * (pm_dec_mas_yr * years / mas_per_rad);
    moved.normalize()
}

#[cfg(test)]
#[path = "../../tst/sky/frame_tests.rs"]
mod tests;
