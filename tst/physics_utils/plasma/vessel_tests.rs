//! Tests for [`crate::physics_utils::plasma::vessel`].
//!
//! Compiled into `src/physics_utils/plasma/vessel.rs` via `#[path]`.

use super::*;

#[test]
fn a_cooled_surface_at_the_divertors_design_heat_is_hot_and_not_melting() {
    // 10 MW/m² through 10 mm at 120 W/(m K) is 833 degrees, and 200 more into the water.
    let surface = cooled_surface_c(10.0e6, 100.0);
    assert!((surface - (100.0 + 833.3 + 200.0)).abs() < 1.0, "{surface}");
    assert_eq!(cooled_surface_c(0.0, 100.0), 100.0);
}

#[test]
fn an_uncooled_tile_warms_as_the_heat_equation_solved_step_by_step() {
    // A block a metre deep, by explicit steps, against the formula for an endless one.
    let (heat, time_s) = (5.0e6, 10.0);
    let (cell_m, cells) = (1.0e-3, 200);
    let spread = TUNGSTEN_W_M_K / TUNGSTEN_HEAT_J_M3_K;
    let step_s = 0.2 * cell_m * cell_m / spread;
    let mut block = vec![20.0_f64; cells];
    for _ in 0..(time_s / step_s) as usize {
        let was = block.clone();
        for i in 0..cells {
            let from_left = if i == 0 {
                heat * cell_m / TUNGSTEN_W_M_K
            } else {
                was[i - 1] - was[i]
            };
            let from_right = if i + 1 == cells {
                0.0
            } else {
                was[i + 1] - was[i]
            };
            block[i] += 0.2 * (from_left + from_right);
        }
    }
    // The first cell's middle is half a cell under the surface.
    let surface = block[0] + 0.5 * heat * cell_m / TUNGSTEN_W_M_K;
    let formula = soaking_surface_c(heat, 20.0, time_s);
    assert!(
        (surface / formula - 1.0).abs() < 0.01,
        "{surface} {formula}"
    );
}

#[test]
fn a_field_of_thirteen_tesla_pushes_like_an_ocean_seven_kilometres_deep() {
    // 13²/(2 × 4π × 10⁻⁷) = 67.2 MPa; sea water at 1025 kg/m³ and 9.81 m/s² comes to 10.06 kPa a metre.
    let pushes = magnetic_pressure_pa(13.0);
    assert!((pushes / 67.2e6 - 1.0).abs() < 1.0e-3, "{pushes}");
    assert!((6500.0..7000.0).contains(&(pushes / (1025.0 * 9.81))));
}
