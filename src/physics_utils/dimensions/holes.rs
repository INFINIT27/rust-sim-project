//! Circles round a black hole that does not turn, in `d` dimensions of space and time.
//!
//! `f = 1 - (r₀/r)^(d-3)` (Tangherlini 1963; R. Emparan and H. S. Reall, *Living Rev. Relativity* **11**, 6 (2008), arXiv:0801.3471, eq. 29). Distances here are in horizons, `r₀`. A body with spin moves in
//! `V = f (1 + l)`, `l` its spin squared over `r²`, with `c = 1`.
//!
//! In four dimensions circles hold beyond three horizons. **In more, none does at any distance**, so there would be no discs: V. Cardoso et al., *Phys. Rev. D* **79**, 064016 (2009), arXiv:0812.1806, section III.C.1; proved in
//! `proofs/Dimensions/Holes.lean`.

use bevy::math::DVec3;

/// `(r₀/r)^(d-3)`, for a place outside the horizon in four dimensions or more.
fn depth(horizons: f64, spacetime: u32) -> Option<f64> {
    (horizons.is_finite() && horizons > 1.0 && spacetime > 3)
        .then(|| horizons.powi(3 - spacetime as i32))
}

/// `V` at `horizons`, for a body whose spin squared is `spin_squared`, in horizons squared.
pub fn height(horizons: f64, spin_squared: f64, spacetime: u32) -> Option<f64> {
    if !spin_squared.is_finite() || spin_squared < 0.0 {
        return None;
    }
    Some((1.0 - depth(horizons, spacetime)?) * (1.0 + spin_squared / (horizons * horizons)))
}

/// The spin squared over `r²` of a circle at `horizons`. `None` at the circle of light and within, where there is none.
pub fn circle_spin(horizons: f64, spacetime: u32) -> Option<f64> {
    let (p, x) = (f64::from(spacetime) - 3.0, depth(horizons, spacetime)?);
    let left = 2.0 - (p + 2.0) * x;
    (left > 0.0).then(|| p * x / left)
}

/// `r² V''` on a circle at `horizons`: over nought it holds, under nought it does not.
///
/// ```
/// use physics_sandbox::physics_utils::dimensions::holes::circle_curvature;
///
/// assert!(circle_curvature(10.0, 4).unwrap() > 0.0);
/// assert!(circle_curvature(10.0, 5).unwrap() < 0.0);
/// ```
pub fn circle_curvature(horizons: f64, spacetime: u32) -> Option<f64> {
    let (p, x) = (f64::from(spacetime) - 3.0, depth(horizons, spacetime)?);
    let left = 2.0 - (p + 2.0) * x;
    (left > 0.0).then(|| 2.0 * p * x * ((2.0 - p) - (p + 2.0) * x) / left)
}

/// Where light goes round in a circle, in horizons: `((d-1)/2)^(1/(d-3))` (Cardoso et al., eq. 48).
pub fn light_circle(spacetime: u32) -> Option<f64> {
    let d = f64::from(spacetime);
    (spacetime > 3).then(|| ((d - 1.0) / 2.0).powf(1.0 / (d - 3.0)))
}

/// The nearest circle that holds, in horizons: three in four dimensions, and none in more.
pub fn innermost_stable_circle(spacetime: u32) -> Option<f64> {
    (spacetime == 4).then_some(3.0)
}

/// How far from the middle light has to be aimed to just miss being caught, in horizons: how large the hole looks from afar.
///
/// `((d-1)/(d-3))^(1/2)` times [`light_circle`] (N. Tsukamoto et al., *Phys. Rev. D* **90**, 064043 (2014), arXiv:1402.6823, eq. 2.8).
///
/// ```
/// use physics_sandbox::physics_utils::dimensions::holes::shadow_radius;
///
/// assert!((shadow_radius(5).unwrap() - 2.0).abs() < 1e-12);
/// ```
pub fn shadow_radius(spacetime: u32) -> Option<f64> {
    let d = f64::from(spacetime);
    Some(light_circle(spacetime)? * ((d - 1.0) / (d - 3.0)).sqrt())
}

/// How large what is left of a ball of `size` is in a space `aside` from its middle, along a direction that space does not have: `√(size² - aside²)`, and `None` where nothing is left.
///
/// With `size` one it is the hole, and with [`shadow_radius`] it is its shadow from afar: light in that space is at least `aside` off its aim, which is proved in `proofs/Dimensions/Holes.lean`.
///
/// ```
/// use physics_sandbox::physics_utils::dimensions::holes::slice_radius;
///
/// assert!((slice_radius(1.0, 0.6).unwrap() - 0.8).abs() < 1e-12);
/// assert_eq!(slice_radius(1.0, 1.2), None);
/// ```
pub fn slice_radius(size: f64, aside: f64) -> Option<f64> {
    let left = size * size - aside * aside;
    (left > 0.0).then(|| left.sqrt())
}

/// How far a circle at `horizons` turns, in radians, while light goes one horizon, by a clock far away: `(p x / 2)^(1/2)` over the distance.
///
/// In four dimensions it is Kepler's third law. `None` where there is no circle. Its square is proved from [`circle_spin`] in `proofs/Dimensions/Holes.lean`.
pub fn circle_turning(horizons: f64, spacetime: u32) -> Option<f64> {
    circle_spin(horizons, spacetime)?;
    let (p, x) = (f64::from(spacetime) - 3.0, depth(horizons, spacetime)?);
    Some((p * x / 2.0).sqrt() / horizons)
}

/// The rate at which the velocity of a body changes at `place`, per its own clock: both in horizons, with `c = 1` and the hole in the middle.
///
/// It is `-x (m p + (p+2) s) / 2 r²` along `place`, where `s` is the spin squared over `r²` and `m` is one for a body, which has mass, and nought for light. That is `-V'/2` with the outward push
/// of a path that curves taken off, so that it can be followed in plain coordinates in space; a test holds it to the slope of [`height`].
/// Light has no clock: its velocity here is along its path, and one far away.
pub fn pull(place: DVec3, velocity: DVec3, spacetime: u32, has_mass: bool) -> DVec3 {
    let (p, squared) = (f64::from(spacetime) - 3.0, place.length_squared());
    let x = squared.sqrt().powi(3 - spacetime as i32);
    let spin = place.cross(velocity).length_squared() / squared;
    let own = if has_mass { p } else { 0.0 };
    -place * (x * (own + (p + 2.0) * spin) / (2.0 * squared))
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/dimensions/holes_tests.rs"]
mod tests;
