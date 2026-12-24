//! Tests for [`crate::compute::gas_tracers`], `#[path]`-included into it: without a GPU. The
//! shader's constants against the crate's, and the smoke the run starts with.

use super::*;
use crate::fluid::gas_twin::SIDE_PERIODIC;

/// The text of the `const name: ... = value;` line.
fn constant_line(name: &str) -> String {
    TRACER_SHADER
        .replace('\r', "")
        .lines()
        .find(|line| line.starts_with(&format!("const {name}:")))
        .unwrap_or_else(|| panic!("no const {name}"))
        .to_string()
}

#[test]
fn the_shader_s_constants_are_the_crate_s() {
    assert!(constant_line("WORKGROUP").contains(&format!("= {TRACER_WORKGROUP}u;")));
    assert!(constant_line("SOLID_BIT").contains("= 0x80000000u;"));
    assert!(constant_line("GOLDEN").contains(&format!("= {GOLDEN:#x}u;")));
    assert!(constant_line("SIDE_PERIODIC").contains(&format!("= {SIDE_PERIODIC}u;")));
}

fn params() -> GasParams {
    GasParams {
        size: [80, 30, 20],
        ends: 2,
        banks: 1,
        lids: 1,
        smagorinsky: 0.0,
        outflow_density: 1.0,
    }
}

#[test]
fn the_smoke_starts_spread_evenly_over_the_layer_and_none_of_it_bunched() {
    let setup = TracerSetup {
        particles: 6000,
        bands: 10,
        lines: 4,
        points: 50,
        // Half as long again as the wind takes to cross the box.
        life_steps: 3000.0,
        streak_steps: 20.0,
        mean_steps: 100.0,
        wind: 0.04,
    };
    let rake = [5.0, 25.0, 9.0];
    let smoke = initial_smoke(setup, rake, &params());
    assert_eq!(smoke.len(), 6000);
    let mut cells = [[0; 7]; 10];
    let mut waiting = 0;
    for (i, p) in smoke.iter().enumerate() {
        let [x, y, z, age] = *p;
        assert!((5.0..=25.0).contains(&y) && z == 9.0);
        assert!(age > 0.0 && age < 3000.0);
        if x < 0.0 {
            // Old enough to have left: waiting for its release, not heaped up at the outlet.
            assert!(1.0 + 0.04 * age >= 78.0, "{i}: {p:?}");
            waiting += 1;
        } else {
            assert!((x - (1.0 + 0.04 * age)).abs() < 1e-4, "{i}: {p:?}");
            let (a, b) = (((y - 5.0) / 2.0) as usize, ((x - 1.0) / 11.0) as usize);
            cells[a.min(9)][b.min(6)] += 1;
        }
    }
    // 77 nodes of the 120 a life would carry it.
    assert!((waiting as f32 / 6000.0 - (1.0 - 77.0 / 120.0)).abs() < 1e-3);
    // Every tenth of the rake's width, every 11 nodes along: 55 particles, give or take a few.
    for count in cells.iter().flatten() {
        assert!((50..=60).contains(count), "{cells:?}");
    }
}

#[test]
fn the_average_starts_with_the_gas_and_then_reaches_back_its_window() {
    // The first frame is the average.
    assert_eq!(mean_weight(16, 16, 32_000.0), 1.0);
    // Then twice its share of the run so far, and in a long run its share of the window.
    assert_eq!(mean_weight(16, 1600, 32_000.0), 0.02);
    assert_eq!(mean_weight(16, 1 << 30, 32_000.0), 16.0 / 32_000.0);
    assert_eq!(mean_weight(0, 0, 32_000.0), 0.0);
}
