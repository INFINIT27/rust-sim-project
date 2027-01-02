//! Tests for [`crate::physics_utils::dimensions::holes`].

use super::*;
use crate::physics_utils::plasma::proved::holds;
use crate::physics_utils::relativity::gravity::{
    innermost_stable_circular_orbit_radius, photon_sphere_radius, schwarzschild_radius,
};

#[test]
fn the_formulas_are_the_ones_proved_of() {
    holds("dim_hole_spin", circle_spin(4.0, 4).unwrap());
    holds("dim_hole_curvature_four", circle_curvature(4.0, 4).unwrap());
    holds("dim_hole_curvature_six", circle_curvature(4.0, 6).unwrap());
    // Squared, and times the distance squared: three horizons off, with five dimensions.
    holds(
        "dim_hole_turning_five",
        (3.0 * circle_turning(3.0, 5).unwrap()).powi(2),
    );
    // Light's own circle with six, where the height is what is left of its spin.
    let light = light_circle(6).unwrap();
    holds(
        "dim_hole_light_six",
        (light / shadow_radius(6).unwrap()).powi(2),
    );
}

/// The slopes the proof takes by the power rule are those of `V` itself.
#[test]
fn a_circle_is_level_and_curves_as_is_said() {
    for spacetime in 4..=10 {
        for r in [2.0, 3.5, 8.0] {
            let Some(l) = circle_spin(r, spacetime) else {
                continue;
            };
            let (h, v) = (1.0e-4 * r, |at: f64| {
                height(at, l * r * r, spacetime).unwrap()
            });
            let slope = r * (v(r + h) - v(r - h)) / (2.0 * h);
            let curve = r * r * (v(r + h) - 2.0 * v(r) + v(r - h)) / (h * h);
            assert!(slope.abs() < 1.0e-6, "{spacetime} at {r}: {slope}");
            assert!(
                (curve - circle_curvature(r, spacetime).unwrap()).abs() < 1.0e-6,
                "{spacetime} at {r}: {curve}"
            );
        }
    }
}

/// With four dimensions they are the circles the rest of the crate has, by formulas of its own.
#[test]
fn with_four_dimensions_they_are_the_ones_we_know() {
    let mass = 2.0e31;
    let horizon = schwarzschild_radius(mass).unwrap();
    let nearest = innermost_stable_circular_orbit_radius(mass).unwrap() / horizon;
    assert!((innermost_stable_circle(4).unwrap() - nearest).abs() < 1.0e-12);
    assert!(
        (light_circle(4).unwrap() - photon_sphere_radius(mass).unwrap() / horizon).abs() < 1.0e-12
    );
    assert!(
        circle_curvature(nearest * 1.001, 4).unwrap() > 0.0
            && circle_curvature(nearest * 0.999, 4).unwrap() < 0.0
    );
}

#[test]
fn with_more_there_is_none_that_holds_from_light_s_own_out_to_a_million_horizons() {
    for spacetime in 5..=11 {
        assert_eq!(innermost_stable_circle(spacetime), None);
        let light = light_circle(spacetime).unwrap();
        assert!(
            circle_spin(light * 0.999, spacetime).is_none()
                && circle_spin(light * 1.001, spacetime).is_some()
        );
        for i in 0..200 {
            let r = light * 1.001 * (1.0e6_f64).powf(f64::from(i) / 199.0);
            assert!(
                circle_curvature(r, spacetime).unwrap() < 0.0,
                "{spacetime} at {r}"
            );
        }
    }
}

/// N. Tsukamoto et al. (2014), section IV: `3 √3 / 2`, `2` and `(27/4)^(1/4)`.
#[test]
fn the_shadow_is_as_large_as_is_published() {
    for (spacetime, published) in [
        (4, 1.5 * 3.0_f64.sqrt()),
        (5, 2.0),
        (7, 6.75_f64.powf(0.25)),
    ] {
        let ours = shadow_radius(spacetime).unwrap();
        assert!((ours - published).abs() < 1.0e-12, "{spacetime}: {ours}");
    }
}

/// The pull is minus half the slope of `V` and the outward push, for a body going any way.
#[test]
fn the_pull_is_the_slope_of_the_height() {
    for spacetime in 4..=10 {
        for r in [1.2, 2.0, 5.0] {
            let place = DVec3::new(0.6, 0.0, 0.8) * r;
            let velocity = DVec3::new(0.1, 0.35, -0.2);
            let spin = place.cross(velocity).length_squared();
            let h = 1.0e-5 * r;
            let slope = (height(r + h, spin, spacetime).unwrap()
                - height(r - h, spin, spacetime).unwrap())
                / (2.0 * h);
            let outward = pull(place, velocity, spacetime, true).dot(place) / r;
            assert!(
                (outward + 0.5 * slope + spin / r.powi(3)).abs() < 1.0e-8,
                "{spacetime} at {r}"
            );
            // Light's is what is left of it without the mass.
            let light = pull(place, velocity, spacetime, false);
            let mass = pull(place, DVec3::ZERO, spacetime, true);
            assert!((light + mass - pull(place, velocity, spacetime, true)).length() < 1.0e-12);
        }
    }
}

#[test]
fn a_question_with_no_answer_has_none() {
    assert_eq!(circle_spin(1.0, 4), None);
    assert_eq!(circle_curvature(5.0, 3), None);
    assert_eq!(height(5.0, -1.0, 4), None);
    assert_eq!(light_circle(3), None);
    assert_eq!(shadow_radius(3), None);
    assert_eq!(circle_turning(1.2, 4), None);
}
