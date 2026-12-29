//! Tests for [`crate::physics_utils::plasma::endurance`], `#[path]`-included into it.

use super::*;
use crate::physics_utils::plasma::constants::ITER;
use crate::physics_utils::plasma::current::Driving;
use crate::physics_utils::plasma::plant::Plant;
use crate::physics_utils::plasma::proved::holds;

/// Fusion that sends `mw_m2` of neutrons through ITER's surface.
fn loaded(mw_m2: f64) -> PowerFlow {
    let neutrons_w = mw_m2 * 1.0e6 * ITER.surface_m2();
    PowerFlow {
        fusion_w: 1.25 * neutrons_w,
        charged_w: 0.25 * neutrons_w,
        escaped_w: 0.0,
        fast_to_electrons_w: 0.0,
        fast_to_ions_w: 0.0,
        exchanged_w: 0.0,
        radiated_w: 0.0,
        leaked_w: 0.0,
        confinement_s: 1.0,
        thermal_j: 1.0,
        driving: Driving::default(),
    }
}

/// The wear of that, in a plant that breeds `breeding` for each it burns.
fn wear(mw_m2: f64, breeding: f64) -> Wear {
    let plant = Plant {
        turbine: 0.4,
        pumps: 0.0,
        heating: 0.5,
        own_w: None,
        breeding,
    };
    let flow = loaded(mw_m2);
    Wear::of(&flow, &ITER, &plant.yields(&flow, 0.0))
}

#[test]
fn demos_wall_wears_as_published() {
    // Stork et al., arXiv:1408.3546, §4.1: some 12 dpa a year for the 1.8 GW DEMO, 15 to be safe. The load there is about 1 MW/m².
    let demo = wear(1.0, 1.1);
    assert!((demo.wall_dpa_year - 12.0).abs() < 1.0e-9);
    assert!((demo.wall_years[0] - 20.0 / 12.0).abs() < 1.0e-9);
    holds("wall_years", wear(0.236, 1.1).wall_years[0]);
}

#[test]
fn a_gentler_burn_spares_the_wall_and_not_the_plates() {
    let (gentle, hard) = (wear(0.25, 1.1), wear(2.5, 1.1));
    assert!((gentle.wall_years[0] / hard.wall_years[0] - 10.0).abs() < 1.0e-9);
    assert_eq!(gentle.plates_years, hard.plates_years);
    assert!((gentle.plates_years[0] - 3.5).abs() < 1.0e-9);
}

#[test]
fn its_first_tritium_is_bred_again_only_if_enough_is_left_over() {
    let years = wear(0.25, 1.1).restocked_years.unwrap();
    // A gigawatt-year burns some 56 kg and needs 10 to begin: 1.8 years at a tenth over, and a little more for what decays.
    assert!((1.8..2.0).contains(&years), "{years}");
    // As long for any power: both go as it.
    assert!((wear(2.5, 1.1).restocked_years.unwrap() - years).abs() < 1.0e-9);
    assert!(wear(0.25, 1.05).restocked_years.unwrap() > 2.0 * years);
    // A hundredth over never comes to it: as much decays.
    assert_eq!(wear(0.25, 1.0).restocked_years, None);
    assert_eq!(wear(0.25, 1.009).restocked_years, None);
}
