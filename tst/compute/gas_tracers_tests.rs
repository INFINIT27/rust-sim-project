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
        rest_force: [0.0; 3],
    }
}

#[test]
fn the_smoke_starts_spread_along_its_paths_from_the_rake() {
    let setup = TracerSetup {
        particles: 600,
        emitters: [10, 3],
        lines: 4,
        points: 50,
        life_steps: 1000.0,
        streak_steps: 20.0,
        wind: 0.04,
    };
    let rake = [5.0, 25.0, 8.0, 12.0];
    let smoke = initial_smoke(setup, rake, &params());
    assert_eq!(smoke.len(), 600);
    for (i, p) in smoke.iter().enumerate() {
        let [x, y, z, age] = *p;
        // On its emitter's line downwind, as far as its age has carried it.
        assert!((x - (1.0 + 0.04 * age)).abs() < 1e-4, "{i}: {p:?}");
        assert!((5.0..=25.0).contains(&y) && (8.0..=12.0).contains(&z));
        assert!(age > 0.0 && age < 1000.0);
    }
    // Every emitter's particles span the life evenly.
    let first: Vec<f32> = smoke.iter().step_by(30).map(|p| p[3]).collect();
    assert_eq!(first.len(), 20);
    assert!((first[0] - 25.0).abs() < 1e-3 && (first[19] - 975.0).abs() < 1e-3);
}
