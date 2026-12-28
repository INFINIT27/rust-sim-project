//! Tests for [`crate::physics_utils::plasma::edge`], `#[path]`-included into it.

use super::*;
use crate::physics_utils::plasma::constants::{ITER, LONG_LEG, SHORT_LEG};
use crate::projects::fluids::constants::REACTOR_PLASMA;

/// ITER's plasma at `density_m3`.
fn iter(density_m3: f64) -> Discharge {
    Discharge {
        machine: ITER,
        volume_m3: 830.0,
        electron_density_m3: density_m3,
        ..REACTOR_PLASMA
    }
}

#[test]
fn iters_edge_is_as_thin_and_as_hot_as_reckoned_elsewhere() {
    let d = iter(0.7e20);
    // Its field round the cross-section, some 1 T.
    assert!((0.9..1.3).contains(&d.poloidal_t()), "{}", d.poloidal_t());
    // Gigawatts a square metre, a hundred times and more what the plates bear.
    let streams = d.streaming_w_m2(100.0e6);
    assert!((5.0e9..30.0e9).contains(&streams), "{streams:e}");
}

#[test]
fn the_neon_goes_as_the_simulations_do() {
    let (thin, dense) = (iter(0.4e20), iter(0.8e20));
    let ratio = thin.neon_asked(1.0e8) / dense.neon_asked(1.0e8);
    assert!((ratio - 2.0_f64.powf(1.0 / 0.435)).abs() < 1.0e-9);
    let ratio = thin.neon_asked(2.0e8) / thin.neon_asked(1.0e8);
    assert!((ratio - 2.0_f64.powf(0.552 / 0.435)).abs() < 1.0e-9);
    assert_eq!(thin.neon_asked(-1.0), 0.0);
}

#[test]
fn arcs_leg_ends_where_its_heat_is_spread_over_a_third_more() {
    // Kuang et al. (2018), §5.3: a factor of 1.3, for a plasma of 3.3 by 1.13 m leaning by 0.375.
    let arc = Tokamak {
        major_radius_m: 3.3,
        minor_radius_m: 1.13,
        triangularity: 0.375,
        ..ITER
    };
    assert!((LONG_LEG.spreads(&arc) - 1.3).abs() < 0.03);
}

#[test]
fn a_long_leg_takes_less_neon_and_most_of_that_is_from_going_outwards() {
    let d = iter(0.7e20);
    let relief = LONG_LEG.relief(&d);
    assert!((0.65..0.8).contains(&relief), "{relief}");
    let short = SHORT_LEG;
    assert!((short.relief(&d) - 1.0).abs() < 1.0e-12);
    let down = OuterLeg {
        outwards: SHORT_LEG.outwards,
        ..LONG_LEG
    };
    assert!((relief..1.0).contains(&down.relief(&d)));
    assert!(1.0 - down.relief(&d) < 0.5 * (1.0 - relief));
}

#[test]
fn the_leg_is_the_one_proved_of() {
    use crate::physics_utils::plasma::proved::holds;
    let leg = OuterLeg {
        length: 1.0,
        outwards: 0.7,
    };
    // Its leg starts 8.84 m out.
    let machine = Tokamak {
        major_radius_m: 10.04,
        minor_radius_m: 2.4,
        triangularity: 0.5,
        ..ITER
    };
    holds("leg_spreads", leg.spreads(&machine));
    holds("leg_room", room_m(40.0, 0.84, 150.0));
}
