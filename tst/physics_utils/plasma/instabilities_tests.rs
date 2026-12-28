//! Tests for [`crate::physics_utils::plasma::instabilities`]. What the crashes and bursts do to a whole plasma is tested in
//! `particles_tests.rs`.
//!
//! Compiled into `src/physics_utils/plasma/instabilities.rs` via `#[path]`.

use super::*;
use crate::physics_utils::plasma::constants::{ITER, SPARC};

#[test]
fn a_burst_left_to_itself_is_as_large_as_published() {
    // Perillo et al. (2026), §3.2: 4.5% for SPARC at 3e20 and 12% for ITER at 8.5e19.
    let sparc = 100.0 * natural_share(&SPARC, 3.0e20);
    let iter = 100.0 * natural_share(&ITER, 0.85e20);
    assert!((sparc - 4.5).abs() < 0.2, "{sparc}");
    assert!((iter - 12.0).abs() < 0.6, "{iter}");
}

#[test]
fn a_burst_takes_no_more_than_it_is_held_to() {
    let own = Bursts {
        most_j: f64::INFINITY,
    };
    let held = Bursts { most_j: 0.66e6 };
    assert_eq!(held.heat_j(&ITER, 0.85e20, 3.5e8), 0.66e6);
    assert!(own.heat_j(&ITER, 0.85e20, 3.5e8) > 4.0e7);
    // Of next to nothing, next to nothing, and never all of it.
    assert!(held.heat_j(&ITER, 1.0e10, 100.0) <= 50.0);
}

#[test]
fn the_core_goes_from_flat_to_peaked_and_is_as_usual_half_way() {
    let sawteeth = Sawteeth {
        period_s: 40.0,
        inversion_q: 1.5,
    };
    let after = sawteeth.core(0.0, 3.0);
    let half = sawteeth.core(20.0, 3.0);
    let before = sawteeth.core(40.0, 3.0);
    assert!(after.flattened > 0.0 && after.flattened == -before.flattened);
    assert_eq!(half.flattened, 0.0);
    assert!((after.mixed - 0.5).abs() < 1.0e-12);
    // A quarter of the current, and four times the safety factor: a quarter as far out.
    assert!((sawteeth.core(0.0, 12.0).mixed - 0.5 / 16.0).abs() < 1.0e-12);
    assert!(sawteeth.core(0.0, 1.0).mixed < 1.0);
}
