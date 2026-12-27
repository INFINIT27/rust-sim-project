//! Tests for [`crate::physics_utils::plasma::collisions`].
//!
//! Compiled into `src/physics_utils/plasma/collisions.rs` via `#[path]`.
//!
//! The formulas came second-hand, so each is held to something they were not made from.

use super::*;
use crate::physics_utils::plasma::constants::{ALPHA, DEUTERON};

#[test]
fn the_share_to_ions_is_the_mean_along_the_way_down() {
    // The definition summed: `dE_ions/dE = (E_c/E)^{3/2}/(1 + (E_c/E)^{3/2})`.
    for over in [0.5, 3.0, 12.0, 60.0] {
        let steps = 100_000;
        let mean = (0..steps)
            .map(|k| over * (f64::from(k) + 0.5) / f64::from(steps))
            .map(|e| 1.0 / (1.0 + e.powf(1.5)))
            .sum::<f64>()
            / f64::from(steps);
        let share = share_to_ions(over);
        assert!((share - mean).abs() < 1.0e-6, "{over}: {share} {mean}");
    }
}

#[test]
fn an_alpha_slows_in_vitelas_iter_as_he_says() {
    // Vitela (2004), §2: at an average of 8 keV and 1.01e20 electrons, some 0.18 s from 3.5 MeV down to 0.5, and about
    // 15% of its energy to the ions. Ours is 0.22 s and 16%, at one place with the averages.
    let (density, kev) = (1.01e20, 8.0);
    let critical = critical_energy_kev(ALPHA, kev);
    let slowing = slowing_s(ALPHA, density, kev);
    // The equation of motion solved.
    let above = |e: f64| e.powf(1.5) + critical.powf(1.5);
    let took = slowing / 3.0 * (above(3520.0) / above(500.0)).ln();
    assert!((0.14..0.23).contains(&took), "{took}");
    let share = share_to_ions(3520.0 / critical);
    assert!((share - 0.15).abs() < 0.03, "{share}");
}

#[test]
fn collisions_are_rarer_when_hot_and_oftener_when_dense() {
    let hot = electron_collision_s(1.0e20, 20.0) / electron_collision_s(1.0e20, 5.0);
    // Eight, less what the logarithm takes.
    assert!((7.0..8.0).contains(&hot), "{hot}");
    let dense = electron_collision_s(2.0e20, 5.0) / electron_collision_s(1.0e20, 5.0);
    assert!((0.5..0.53).contains(&dense), "{dense}");
    // Cold beyond the theory it is still a number.
    assert_eq!(coulomb_logarithm(1.0e21, 1.0e-6), 1.0);
    // Per charge squared and by mass.
    let ratio = slowing_s(ALPHA, 1.0e20, 9.0) / slowing_s(DEUTERON, 1.0e20, 9.0);
    assert!((ratio - ALPHA.mass_kg / DEUTERON.mass_kg / 4.0).abs() < 1.0e-9);
}
