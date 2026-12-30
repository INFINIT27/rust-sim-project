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

#[test]
fn murari_et_al_s_fits_give_their_own_table_of_reactors() {
    // Their Tables 5 to 7: ARIES-CS, HSR4/18 and HSR5/22.
    let machines = [
        ((1.7, 7.75), 462.0, 40.0, (5.7, 0.7)),
        ((2.0, 18.0), 486.0, 26.0, (5.0, 0.917)),
        ((1.8, 22.0), 594.0, 21.0, (4.75, 0.947)),
    ];
    let theirs = [[0.83, 1.74, 1.39], [2.28, 2.76, 2.13], [1.67, 1.78, 1.38]];
    for ((size, power_mw, line_e19, field), theirs) in machines.into_iter().zip(theirs) {
        for (fit, held_s) in BentFit::ALL.into_iter().zip(theirs) {
            let ours = fit.held_s(size, power_mw, line_e19, field);
            // Their powers are given to two places, which is worth that much at this size.
            assert!(
                (ours / held_s - 1.0).abs() < 0.035,
                "{fit:?} {ours} {held_s}"
            );
        }
    }
}
