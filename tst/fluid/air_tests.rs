//! Tests for [`crate::fluid::air`], `#[path]`-included into it: the U.S. Standard Atmosphere 1976's
//! sea-level values (its Table 10, p. 20) from its own equations.

use super::*;
use crate::physics_utils::physics_constants::{SEA_LEVEL_PRESSURE_PA, SEA_LEVEL_TEMPERATURE_K};

/// Within half a unit of the table's last printed digit.
fn close(value: f64, table: f64, last_digit: f64) {
    assert!(
        (value - table).abs() <= 0.5 * last_digit,
        "{value} against the table's {table}"
    );
}

#[test]
fn the_standard_s_sea_level_air_comes_from_its_equations() {
    let (p, t) = (SEA_LEVEL_PRESSURE_PA, SEA_LEVEL_TEMPERATURE_K);
    close(density_kg_m3(p, t), 1.2250, 1e-4);
    close(viscosity_pa_s(t), 1.7894e-5, 1e-9);
    close(kinematic_viscosity_m2_s(p, t), 1.4607e-5, 1e-9);
    close(sound_speed_m_s(t), 340.294, 1e-3);
}

#[test]
fn warmer_air_is_thinner_more_viscous_and_carries_sound_faster() {
    let p = SEA_LEVEL_PRESSURE_PA;
    let (cold, warm) = (273.15, 303.15);
    assert!(density_kg_m3(p, warm) < density_kg_m3(p, cold));
    assert!(viscosity_pa_s(warm) > viscosity_pa_s(cold));
    assert!(sound_speed_m_s(warm) > sound_speed_m_s(cold));
    // Half the pressure, half the density and twice the kinematic viscosity; the same μ.
    let ratio = kinematic_viscosity_m2_s(0.5 * p, warm) / kinematic_viscosity_m2_s(p, warm);
    assert!((ratio - 2.0).abs() < 1e-12);
}
