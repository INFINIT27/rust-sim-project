//! Tests for [`crate::physics_utils::dimensions::hidden`].

use super::*;
use crate::physics_utils::plasma::proved::holds;

#[test]
fn the_formulas_are_the_ones_proved_of() {
    holds("dim_rung", rung_mass_squared(0.5, 1.6, 3).unwrap());
    holds("dim_ladder", ladder(0.3));
    // `coth(ln 2 / 2)`, where the fade is a half: three.
    holds("dim_ladder_half", gravity_gain(2.0_f64.ln()).unwrap());
    holds("dim_planck", planck_mass_squared(2.5, 1.2, 3).unwrap());
}

/// Gravity spread over a circle is that of a row of bodies, one circle's length apart, in a space of one dimension more. Added up one by one, they give what the ladder of particles does.
#[test]
fn the_ladder_is_a_row_of_bodies_in_one_dimension_more() {
    for radii in [0.05, 0.5, 2.0, 6.0] {
        let around = 2.0 * PI;
        // Potential `1/ρ²` each, scaled so that far off it is `1/r`: `2R/r²` for one alone. What is past the last is an integral.
        let count = 20_000;
        let row: f64 = (-count..=count)
            .map(|k| 2.0 / (radii * radii + (f64::from(k) * around).powi(2)))
            .sum();
        let past = 2.0 * 2.0 / (around * around * (f64::from(count) + 0.5));
        let gain = (row + past) * radii;
        assert!(
            (gain / gravity_gain(radii).unwrap() - 1.0).abs() < 1.0e-9,
            "{radii}: {gain}"
        );
    }
}

/// From afar the pull falls by the square, and from close by the cube: the slopes of the potential are one and two.
#[test]
fn gravity_goes_from_the_cube_to_the_square() {
    let falls = |r: f64| {
        let v = |r: f64| gravity_gain(r).unwrap() / r;
        -(v(r * 1.001) / v(r / 1.001)).ln() / (2.0 * 1.001_f64.ln())
    };
    assert!((falls(0.01) - 2.0).abs() < 1.0e-4);
    assert!((falls(30.0) - 1.0).abs() < 1.0e-9);
    assert!(falls(2.0) > 1.0 && falls(2.0) < 2.0);
}

/// Some way off it is Newton's and a Yukawa term, as searches have it, of strength two.
#[test]
fn some_way_off_it_is_a_yukawa_term_of_strength_two() {
    let radii = 8.0;
    let strength = (gravity_gain(radii).unwrap() - 1.0) * radii.exp();
    assert!(
        (strength - newtonian_strength(1)).abs() < 1.0e-3,
        "{strength}"
    );
    // The Particle Data Group's figure for two circles, eq. 84.12, and Adelberger et al.'s for one.
    assert!((graviton_strength(2) - 16.0 / 3.0).abs() < 1.0e-15);
    assert!((graviton_strength(1) - 8.0 / 3.0).abs() < 1.0e-15);
}

/// Published figures: the Particle Data Group's Planck mass, `2.4e18 GeV`, and M. Montero, C. Vafa and I. Valenzuela (2022), arXiv:2205.12293, eq. 3.2: gravity tested to `30 µm` is a step of `6.6 meV`.
#[test]
fn sizes_and_energies_are_the_published_ones() {
    assert!((reduced_planck_mass_gev() / 2.4e18 - 1.0).abs() < 0.02);
    assert!((step_gev(30.0e-6).unwrap() * 1.0e12 - 6.6).abs() < 0.05);
}

/// The Particle Data Group's `4.0 TeV` for two circles of `30 µm` has no `2π`; ours has one for each circle.
#[test]
fn the_reviews_scale_is_ours_without_the_two_pi() {
    let ours = own_scale_gev(30.0e-6, 2).unwrap();
    assert!(
        (ours * (2.0 * PI).sqrt() / 4.0e3 - 1.0).abs() < 0.02,
        "{ours}"
    );
    let around = 2.0 * PI * 30.0e-6 / HBAR_C_GEV_M;
    let seen = planck_mass_squared(around * around, ours, 2)
        .unwrap()
        .sqrt();
    assert!((seen / reduced_planck_mass_gev() - 1.0).abs() < 1.0e-12);
}

#[test]
fn a_question_with_no_answer_has_none() {
    assert_eq!(rung_mass_squared(0.0, 0.0, 1), None);
    assert_eq!(step_gev(-1.0), None);
    assert_eq!(gravity_gain(0.0), None);
    assert_eq!(planck_mass_squared(1.0, f64::NAN, 1), None);
    assert_eq!(own_scale_gev(1.0e-6, 0), None);
}
