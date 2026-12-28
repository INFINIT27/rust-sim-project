//! Tests for [`crate::physics_utils::plasma::edge`], `#[path]`-included into it.

use super::*;
use crate::physics_utils::plasma::constants::ITER;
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
