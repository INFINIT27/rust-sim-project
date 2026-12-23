//! Tests for [`crate::compute::gas_tracers`] that open a GPU, `#[path]`-included into it: smoke and
//! flow lines in gas whose flow is known.
//!
//! These fail without a GPU, as the other GPU tests do: lavapipe will do. They are compiled only
//! with the `gpu-tests` feature (the default); see `tst/README.md`.

use super::*;
use crate::fluid::gas_twin::GasTwin;
use crate::fluid::lattice_boltzmann::Banks;
use crate::fluid::lattice_boltzmann_3d::{Ends3d, GasLayout, GasSetup3d, Shape3d};

fn device() -> GpuDevice {
    GpuDevice::request().expect("no GPU found: these tests need one (lavapipe will do)")
}

/// A box periodic every way, `60 × 24 × 16` nodes, its gas blowing at `wind` along `x`
/// everywhere, round `shape` if any, and the device it is on (the tracers must share it).
fn blowing(wind: f64, shape: Option<Shape3d>) -> (GpuDevice, GasTwin, GpuGas) {
    let layout = GasLayout::new(&GasSetup3d {
        nx: 60,
        ny: 24,
        nz: 16,
        viscosity: 0.05,
        smagorinsky: 0.0,
        ends: Ends3d::Periodic,
        banks: Banks::Periodic,
        lids: Banks::Periodic,
        shape,
    });
    let mut twin = GasTwin::new(&layout);
    twin.fill(|_, _, _| (1.0, [wind, 0.0, 0.0]));
    let gpu = device();
    let mut gas = GpuGas::new(gpu.clone(), &twin, 8);
    // One step, so the fields hold the gas's velocity.
    gas.advance(1);
    (gpu, twin, gas)
}

fn setup(particles: u32, lines: u32) -> TracerSetup {
    TracerSetup {
        particles,
        emitters: [8, 2],
        lines,
        points: 40,
        life_steps: 600.0,
        streak_steps: 10.0,
        wind: 0.04,
    }
}

/// In a uniform wind a particle moves by the wind times the steps, and its streak trails it by the
/// frame's travel or the streak's length, whichever is longer; a flow line runs straight downwind half a node a segment.
#[test]
fn smoke_and_lines_follow_a_uniform_wind() {
    let (gpu, twin, gas) = blowing(0.04, None);
    let rake = [4.0, 20.0, 6.0, 10.0];
    let mut tracers = GpuGasTracers::new(gpu.clone(), &gas, &twin.params, setup(64, 3), rake);
    let before = initial_smoke(setup(64, 3), rake, &twin.params);
    tracers.submit(25, rake);
    let streaks = tracers.read_smoke();
    let mut moved = 0;
    for (p, s) in before.iter().zip(&streaks) {
        let to = [s[4], s[5], s[6]];
        // Those still alive: carried 25 × 0.04 = 1 node downwind.
        if p[3] + 25.0 < 600.0 && p[0] + 1.0 < 58.0 {
            assert!((to[0] - (p[0] + 1.0)).abs() < 1e-4, "{p:?} → {to:?}");
            assert!((to[1] - p[1]).abs() < 1e-5 && (to[2] - p[2]).abs() < 1e-5);
            // The streak: as long as the frame's travel or the streak's, whichever is longer.
            assert!((s[0] - p[0]).abs() < 1e-4, "{s:?}");
            moved += 1;
        }
    }
    assert!(moved > 50, "{moved}");
    let lines = tracers.read_lines();
    assert_eq!(lines.len(), 3 * 39);
    for (k, s) in lines.iter().enumerate() {
        assert!((s[4] - s[0] - 0.5).abs() < 1e-5, "{k}: {s:?}");
        assert!((s[5] - s[1]).abs() < 1e-5 && (s[6] - s[2]).abs() < 1e-5);
        // The speed over the wind's at the rake: 1.
        assert!((s[7] - 1.0).abs() < 1e-4);
    }
    assert!(
        !gpu.failed.load(std::sync::atomic::Ordering::Relaxed),
        "the GPU reported an error"
    );
}

/// Smoke that runs into the shape starts again at its emitter, and a flow line stops there.
#[test]
fn smoke_and_lines_stop_at_the_shape() {
    let block = Shape3d::Block {
        centre: [30.0, 12.0, 8.0],
        half: [3.0, 12.0, 8.0],
        rounding: 0.0,
    };
    let (gpu, twin, gas) = blowing(0.04, Some(block));
    let rake = [6.0, 18.0, 6.0, 10.0];
    let mut tracers = GpuGasTracers::new(
        gpu.clone(),
        &gas,
        &twin.params,
        // Points enough to reach the block, 26 nodes on, half a node a segment.
        TracerSetup {
            points: 80,
            ..setup(32, 2)
        },
        rake,
    );
    // A frame long enough for any particle to cross the box.
    for _ in 0..4 {
        tracers.submit(400, rake);
    }
    let smoke = tracers.read_smoke();
    // Every streak written (each ends at or past the emitters' plane, x = 1), none inside the block.
    assert!(smoke.iter().all(|s| s[4] >= 1.0), "smoke not written");
    for s in &smoke {
        assert!(s[4] < 27.0 || s[4] > 33.0, "inside the block: {s:?}");
    }
    let lines = tracers.read_lines();
    for s in &lines {
        // A line runs from x = 1 to the block's face and no further.
        assert!(s[4] <= 27.6, "{s:?}");
    }
    // Every line reaches the face: its last drawn segment ends within a step of it.
    for line in lines.chunks(79) {
        let reach = line
            .iter()
            .filter(|s| s[3] > 0.0)
            .map(|s| s[4])
            .fold(0.0, f32::max);
        assert!(reach > 26.5, "a line stopped short at {reach}");
    }
    assert!(
        !gpu.failed.load(std::sync::atomic::Ordering::Relaxed),
        "the GPU reported an error"
    );
}
