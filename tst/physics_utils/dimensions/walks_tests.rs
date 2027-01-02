//! Tests for [`crate::physics_utils::dimensions::walks`].

use super::*;
use crate::physics_utils::plasma::proved::holds;

#[test]
fn the_formulas_are_the_ones_proved_of() {
    // In five dimensions, four times as long after, the chance is over `2⁵`: the proof's own two values.
    let proved = |name: &str| -> f64 {
        include_str!("../../../proofs/values.csv")
            .lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(','))
            .unwrap()
            .trim()
            .parse()
            .unwrap()
    };
    let seen =
        spectral_dimension(proved("dim_back_sooner"), proved("dim_back_later"), 4.0).unwrap();
    assert!((seen - 5.0).abs() < 1.0e-12, "{seen}");
    holds("dim_back_sooner", 0.7 / 1.5_f64.powi(5));
}

/// A sheet that is long one way and `20` cells the other has two dimensions for a short walk and one for a long one: a dimension small enough is not noticed.
#[test]
fn a_narrow_sheet_has_two_dimensions_near_and_one_far() {
    let back = |time: f64| ring_return(4_001, time).unwrap() * ring_return(20, time).unwrap();
    let seen = |time: f64| spectral_dimension(back(time), back(1.1 * time), 1.1).unwrap();
    assert!((seen(10.0) - 2.0).abs() < 0.05, "{}", seen(10.0));
    assert!((seen(1_000.0) - 1.0).abs() < 0.01, "{}", seen(1_000.0));
    let between = seen(40.0);
    assert!(between > 1.1 && between < 1.9, "{between}");
}

/// The chance is what comes of stepping: a ring's worth of chance passed to its neighbours, a little at a time.
#[test]
fn the_chance_to_be_back_is_that_of_stepping() {
    let (cells, step, steps) = (12_usize, 1.0e-4, 20_000);
    let mut here = vec![0.0; cells];
    here[0] = 1.0;
    for _ in 0..steps {
        here = (0..cells)
            .map(|i| {
                here[i]
                    + step * (here[(i + 1) % cells] + here[(i + cells - 1) % cells] - 2.0 * here[i])
            })
            .collect();
    }
    let said = ring_return(12, step * f64::from(steps)).unwrap();
    // The steps are of the first order, so out by about one of them.
    assert!((here[0] - said).abs() < 1.0e-4, "{} for {said}", here[0]);
}

#[test]
fn a_question_with_no_answer_has_none() {
    assert_eq!(ring_return(0, 1.0), None);
    assert_eq!(ring_return(5, -1.0), None);
    assert_eq!(spectral_dimension(0.5, 0.0, 2.0), None);
    assert_eq!(spectral_dimension(0.5, 0.4, 1.0), None);
}
