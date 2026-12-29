//! Tests for [`crate::physics_utils::plasma::plant`]: against the ARC design's heat and electricity, and what a gigawatt burns.
//!
//! Compiled into `src/physics_utils/plasma/plant.rs` via `#[path]`.

use super::*;
use crate::physics_utils::plasma::current::Driving;

/// A steady plasma that makes `fusion_w` and is given `heating_w`: all it is given leaves it.
fn steady(fusion_w: f64, heating_w: f64) -> PowerFlow {
    let charged_w = fusion_w * Reaction::DeuteriumTritium.charged_fraction();
    let radiated_w = 0.3 * (charged_w + heating_w);
    PowerFlow {
        fusion_w,
        charged_w,
        escaped_w: 0.0,
        fast_to_electrons_w: charged_w,
        fast_to_ions_w: 0.0,
        exchanged_w: 0.0,
        radiated_w,
        leaked_w: charged_w + heating_w - radiated_w,
        confinement_s: 1.0,
        thermal_j: 1.0e8,
        driving: Driving::default(),
    }
}

/// A plant with every figure written out.
fn plant(own_w: Option<f64>) -> Plant {
    Plant {
        turbine: 0.4,
        pumps: 0.0,
        heating: 0.5,
        own_w,
        breeding: 1.1,
    }
}

#[test]
fn arcs_heat_and_electricity_come_out_as_published() {
    // Sorbom et al. (2015), arXiv:1409.3540, Table 1: 525 MW of fusion and 25 + 13.6 of heating make 708 of heat, and 283 of electricity.
    let arc = plant(None).yields(&steady(525.0e6, 38.6e6), 38.6e6);
    assert!((arc.heat_w / 708.0e6 - 1.0).abs() < 0.01, "{}", arc.heat_w);
    assert!(
        (arc.electric_w / 283.0e6 - 1.0).abs() < 0.01,
        "{}",
        arc.electric_w
    );
    // And 190 for the grid once its heating has its 69.6 + 19 MW (Table 2 and §3.6).
    let left = arc.electric_w - 88.6e6;
    assert!((left / 190.0e6 - 1.0).abs() < 0.04, "{left}");
}

#[test]
fn what_it_takes_comes_off_what_it_makes() {
    let flow = steady(500.0e6, 50.0e6);
    let known = plant(Some(80.0e6)).yields(&flow, 50.0e6);
    assert!((known.heating_w - 100.0e6).abs() < 1.0);
    assert!((known.grid_w() - (known.electric_w - 180.0e6)).abs() < 1.0);
    let not_known = plant(None).yields(&flow, 50.0e6);
    assert!((not_known.grid_w() - known.grid_w() - 80.0e6).abs() < 1.0);
    // A plasma that makes nothing leaves the plant a load.
    assert!(plant(Some(80.0e6)).yields(&steady(0.0, 0.0), 0.0).grid_w() < -79.0e6);
}

#[test]
fn a_gigawatt_burns_a_nucleus_of_tritium_for_each_17_6_mev() {
    let year_s = 365.25 * 86_400.0;
    let made = plant(None).yields(&steady(1.0e9, 0.0), 0.0);
    // By hand: 1e9 / (17.6 MeV × 1.602e-13 J) × 5.007e-27 kg × a year = 56.0 kg.
    let burned = made.burned_kg_s * year_s;
    assert!((burned - 56.0).abs() < 0.2, "{burned}");
    assert!((made.bred_kg_s / made.burned_kg_s - 1.1).abs() < 1e-12);
    // 5.6 kg a year over, 5.63% of the stock decaying a year: 99 kg.
    let stock = made.most_stock_kg();
    assert!((stock - 99.4).abs() < 0.6, "{stock}");
    let short = Plant {
        breeding: 0.9,
        ..plant(None)
    };
    assert_eq!(short.yields(&steady(1.0e9, 0.0), 0.0).most_stock_kg(), 0.0);
}

#[test]
fn it_gives_to_the_grid_past_the_gain_that_is_proved() {
    // `gain_for_the_grid` in `proofs/Reactor/Energy.lean`, of a plasma that is settled: what leaves it is what heats it.
    let plant = Plant {
        turbine: 0.31,
        pumps: 0.0,
        heating: 0.5,
        own_w: Some(88.2e6),
        breeding: 1.1,
    };
    let heating_w = 90.0e6;
    let made = 1.0 + BREEDING_KEV * JOULES_PER_KEV / Reaction::DeuteriumTritium.energy_j();
    let least = (heating_w / plant.heating + 88.2e6 - plant.turbine * heating_w)
        / (plant.turbine * made * heating_w);
    for (gain, gives) in [(0.999 * least, false), (1.001 * least, true)] {
        let flow = steady(gain * heating_w, heating_w);
        assert_eq!(
            plant.yields(&flow, heating_w).grid_w() > 0.0,
            gives,
            "{gain}"
        );
    }
    assert!((6.0..8.0).contains(&least), "{least}");
}

#[test]
fn nothing_of_the_heat_is_lost_from_sight() {
    let plant = Plant {
        turbine: 0.44,
        pumps: 0.0147,
        heating: 0.5,
        own_w: Some(4.0e7),
        breeding: 1.1,
    };
    let made = plant.yields(&steady(5.0e8, 9.0e7), 9.0e7);
    let goes = made.grid_w() + made.pumps_w + made.heating_w + 4.0e7 + made.waste_w();
    assert!((goes / made.heat_w - 1.0).abs() < 1.0e-12);
    // Of 404 of heat, what `proofs/Reactor/Energy.lean` has left between the turbine and the pumps.
    let left = (made.electric_w - made.pumps_w) * 404.0 / made.heat_w;
    crate::physics_utils::plasma::proved::holds("left", left);
}
