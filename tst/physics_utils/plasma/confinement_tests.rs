//! Tests for [`crate::physics_utils::plasma::confinement`], `#[path]`-included into it.

use super::*;
use crate::physics_utils::plasma::constants::{ITER, SPARC};
use crate::projects::fluids::constants::REACTOR_PLASMA;

#[test]
fn sparc_holds_its_heat_as_long_as_butt_et_al_have_it() {
    // Their Table II: 0.68 s, where IPB98(y,2) has 0.77. The power is what Creely et al. (2020) have cross the edge, some 29 MW.
    let sparc = Discharge {
        machine: SPARC,
        ..REACTOR_PLASMA
    };
    let held_s = sparc.held_by_s(Fit::ThreeLevers, 29.0e6);
    assert!((held_s / 0.68 - 1.0).abs() < 0.03, "{held_s}");
}

#[test]
fn all_of_them_have_iter_hold_its_heat_for_some_seconds() {
    // Which its design counts on: 3.7 s with 87 MW leaking, at 1e20 electrons a cubic metre.
    let iter = Discharge {
        machine: ITER,
        electron_density_m3: 1.0e20,
        ..REACTOR_PLASMA
    };
    for fit in Fit::ALL {
        let held_s = iter.held_by_s(fit, 87.0e6);
        assert!((2.5..4.5).contains(&held_s), "{fit:?} {held_s}");
    }
}
