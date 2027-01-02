//! Tests for [`crate::physics_utils::dimensions::strings`].

use super::*;
use crate::physics_utils::plasma::proved::holds;

#[test]
fn the_formulas_are_the_ones_proved_of() {
    holds("dim_twelfth", -1.0 / 12.0);
    holds("dim_string_mass", string_mass_squared(1, 10.0));
    holds(
        "dim_left_over",
        left_over(4.0, 1.5, STRING_GHOSTS + SUPERSTRING_GHOSTS),
    );
    holds(
        "dim_on_circle",
        circle_mass_squared(3, 2, 1.6, 2.5, -2.0).unwrap(),
    );
}

/// Added up term by term. What is left of `-1/12` falls by the square of the fade, by `fade²/240`.
#[test]
fn the_whole_numbers_leave_minus_a_twelfth() {
    for fade in [0.2_f64, 0.05] {
        let sum: f64 = (1..=(50.0 / fade) as u32)
            .map(|n| f64::from(n) * (-fade * f64::from(n)).exp())
            .sum();
        let left = whole_numbers_left(fade).unwrap();
        assert!((sum - 1.0 / (fade * fade) - left).abs() < 1.0e-9, "{fade}");
        assert!(
            ((left + 1.0 / 12.0) / (fade * fade / 240.0) - 1.0).abs() < 0.01,
            "{fade}: {left}"
        );
    }
}

#[test]
fn both_ways_come_to_twenty_six_and_the_superstring_to_ten() {
    assert_eq!(critical_dimensions(false), 26.0);
    assert_eq!(critical_dimensions(true), 10.0);
    assert_eq!(string_mass_squared(1, critical_dimensions(false)), 0.0);
    assert_eq!(left_over(26.0, 1.0, STRING_GHOSTS), 0.0);
    assert!((2..100)
        .filter(|&d| d != 26)
        .all(|d| string_mass_squared(1, f64::from(d)).abs() > 0.04));
}

#[test]
fn a_small_circle_is_a_large_one() {
    for (turns, wound, radius) in [(1, 0, 0.1), (3, -2, 0.7), (0, 5, 12.0)] {
        let size = 1.3;
        let (a, b) = (
            circle_mass_squared(turns, wound, radius, size, 0.0).unwrap(),
            circle_mass_squared(wound, turns, size / radius, size, 0.0).unwrap(),
        );
        assert!((a / b - 1.0).abs() < 1.0e-14, "{a} and {b}");
    }
}

#[test]
fn a_question_with_no_answer_has_none() {
    assert_eq!(whole_numbers_left(0.0), None);
    assert_eq!(circle_mass_squared(1, 1, 0.0, 1.0, 0.0), None);
    assert_eq!(circle_mass_squared(1, 1, 1.0, f64::INFINITY, 0.0), None);
}
