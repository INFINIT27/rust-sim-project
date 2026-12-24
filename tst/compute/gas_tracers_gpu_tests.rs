//! Tests for [`crate::compute::gas_tracers`] that open a GPU, `#[path]`-included into it: smoke and
//! flow lines in gas whose flow is known.
//!
//! These fail without a GPU, as the other GPU tests do: lavapipe will do. They are compiled only
//! with the `gpu-tests` feature (the default); see `tst/README.md`.

use super::*;
use crate::fluid::gas_twin::GasTwin;
use crate::fluid::lattice_boltzmann::Banks;
use crate::fluid::lattice_boltzmann_3d::{Ends3d, GasLayout, GasSetup3d, Jet, Shape3d};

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
        jets: Vec::new(),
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
        bands: 4,
        lines,
        points: 40,
        life_steps: 600.0,
        streak_steps: 10.0,
        mean_steps: 1000.0,
        wind: 0.04,
    }
}

/// In a uniform wind a particle moves by the wind times the steps, and its streak trails it by the
/// frame's travel or the streak's length, whichever is longer; a flow line runs straight downwind half a node a segment.
#[test]
fn smoke_and_lines_follow_a_uniform_wind() {
    let (gpu, twin, gas) = blowing(0.04, None);
    let rake = [4.0, 20.0, 8.0];
    let mut tracers = GpuGasTracers::new(gpu.clone(), &gas, &twin.params, setup(64, 3), rake);
    let before = initial_smoke(setup(64, 3), rake, &twin.params);
    tracers.submit(25, rake, false);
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

/// Smoke that runs into the shape is gone until its next release, and a flow line stops there.
#[test]
fn smoke_and_lines_stop_at_the_shape() {
    let block = Shape3d::Block {
        centre: [30.0, 12.0, 8.0],
        half: [3.0, 12.0, 8.0],
        rounding: 0.0,
    };
    let (gpu, twin, gas) = blowing(0.04, Some(block));
    let rake = [6.0, 18.0, 8.0];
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
        tracers.submit(400, rake, false);
    }
    let smoke = tracers.read_smoke();
    // Every streak written (each ends at or past the rake, x = 1), none inside the block, and some of
    // the smoke in sight.
    assert!(smoke.iter().all(|s| s[4] >= 1.0), "smoke not written");
    assert!(smoke.iter().any(|s| s[3] > 0.0), "no smoke in sight");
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

/// Raising the rake raises all the smoke with it at once, paused or not, and leaves no streak up the
/// box; the lines start at the new height; and it is moved once, not every frame after.
#[test]
fn the_smoke_moves_with_the_layer() {
    let (gpu, twin, gas) = blowing(0.04, None);
    let mut tracers = GpuGasTracers::new(
        gpu.clone(),
        &gas,
        &twin.params,
        setup(64, 3),
        [4.0, 20.0, 5.0],
    );
    tracers.submit(25, [4.0, 20.0, 5.0], true);
    assert!(tracers.read_smoke().iter().all(|s| s[6] == 5.0));
    for steps in [0, 25, 25] {
        tracers.submit(steps, [4.0, 20.0, 11.0], true);
        for s in tracers.read_smoke() {
            assert!(
                (s[6] - 11.0).abs() < 1e-4 && (s[2] - 11.0).abs() < 1e-4,
                "{s:?}"
            );
        }
        assert!(tracers
            .read_lines()
            .iter()
            .all(|s| (s[2] - 11.0).abs() < 1e-4));
    }
    assert!(
        !gpu.failed.load(std::sync::atomic::Ordering::Relaxed),
        "the GPU reported an error"
    );
}

/// Smoke is released at the same rate for ever, so it stays as even as it began: no clump forms as
/// it leaves the box or meets the shape and is released again.
#[test]
fn the_smoke_stays_even_after_many_lives() {
    let (gpu, twin, gas) = blowing(0.04, None);
    let rake = [4.0, 20.0, 8.0];
    // A life half as long again as the crossing of 57 nodes.
    let setup = TracerSetup {
        life_steps: 2137.5,
        ..setup(4000, 0)
    };
    let mut tracers = GpuGasTracers::new(gpu.clone(), &gas, &twin.params, setup, rake);
    for _ in 0..300 {
        tracers.submit(37, rake, false);
    }
    // Five lives on: the particles in each tenth of the first 50 nodes, by where they are.
    let mut along = [0; 10];
    let mut across = [0; 8];
    for s in tracers.read_smoke() {
        if s[4] > 1.0 && s[4] < 51.0 {
            along[((s[4] - 1.0) / 5.0) as usize] += 1;
            across[((s[5] - 4.0) / 2.0) as usize] += 1;
        }
    }
    // 4000 over a life's 85.5 nodes: 234 in 5 of them; 50 nodes' 2339 over 8 parts: 292.
    assert!(along.iter().all(|n| (225..=243).contains(n)), "{along:?}");
    assert!(across.iter().all(|n| (280..=305).contains(n)), "{across:?}");
    assert!(
        !gpu.failed.load(std::sync::atomic::Ordering::Relaxed),
        "the GPU reported an error"
    );
}

/// In a gas that swings from side to side the lines through the gas now swing with it, and the
/// lines through its average run straight.
#[test]
fn averaged_lines_hold_still_in_a_gas_that_swings() {
    let (gpu, twin, gas) = blowing(0.04, None);
    let rake = [8.0, 16.0, 8.0];
    let mut tracers = GpuGasTracers::new(gpu.clone(), &gas, &twin.params, setup(1, 3), rake);
    let fields = gas.fields_buffer();
    let swing = |sideways: f32| {
        let node = [0.04, sideways, 0.0, 1.0].map(f32::to_le_bytes).concat();
        gpu.queue
            .write_buffer(&fields, 0, &node.repeat(60 * 24 * 16));
    };
    // How far the lines have gone sideways, at most, in their 19.5 nodes.
    let drift = |tracers: &GpuGasTracers| {
        let lines = tracers.read_lines();
        lines
            .chunks(39)
            .map(|line| (line[38][5] - line[0][1]).abs())
            .fold(0.0, f32::max)
    };
    for frame in 0..400 {
        swing(if frame % 2 == 0 { 0.01 } else { -0.01 });
        tracers.submit(10, rake, true);
    }
    let averaged = drift(&tracers);
    assert!(averaged < 0.05, "{averaged}");
    // The same moment, not averaged: a slope of 1 in 4.
    tracers.submit(0, rake, false);
    let now = drift(&tracers);
    assert!((now - 19.5 / 17f32.sqrt()).abs() < 0.01, "{now}");
    assert!(
        !gpu.failed.load(std::sync::atomic::Ordering::Relaxed),
        "the GPU reported an error"
    );
}

/// The exhaust comes out of its nozzle and goes the way the gas does: in still gas a jet has been
/// blowing into, every particle seen lies ahead of the exit, the first ones over the exit's disc, and
/// the ones in the jet's core go faster than the rest. Without a jet there is none.
#[test]
fn the_exhaust_leaves_its_nozzle_with_the_jet() {
    let jet = Jet {
        exit: [10.5, 12.0, 8.0],
        along: [1.0, 0.0, 0.0],
        radius: 3.0,
        speed: 0.12,
    };
    let twin = GasTwin::new(&GasLayout::new(&GasSetup3d {
        nx: 60,
        ny: 24,
        nz: 16,
        viscosity: 0.02,
        smagorinsky: 0.0,
        ends: Ends3d::Open {
            inflow: vec![[0.02, 0.0, 0.0]; 24 * 16],
            outflow_density: 1.0,
            sponge: 10,
        },
        banks: Banks::Periodic,
        lids: Banks::Periodic,
        shape: None,
        jets: vec![jet],
    }));
    let gpu = device();
    let mut gas = GpuGas::new(gpu.clone(), &twin, 8);
    let wind = TracerSetup {
        wind: 0.02,
        ..setup(64, 0)
    };
    let exhaust = ExhaustSetup {
        particles: 4000,
        life_steps: 800.0,
    };
    let rake = [4.0, 20.0, 8.0];
    let plain = GpuGasTracers::new(gpu.clone(), &gas, &twin.params, wind, rake);
    assert!(plain.exhaust_buffer().is_none() && plain.read_exhaust().is_empty());
    let mut tracers = plain.with_exhaust(&gas, &[jet], exhaust);
    for _ in 0..100 {
        gas.advance(8);
        tracers.submit(8, rake, false);
    }
    assert!(!gpu.has_failed(), "the GPU refused a pass");
    let seen: Vec<[f32; 8]> = tracers
        .read_exhaust()
        .into_iter()
        .filter(|s| s[3] > 0.0)
        .collect();
    assert!(seen.len() > 1000, "{}", seen.len());
    let off = |s: &[f32; 8]| (s[5] - 12.0).hypot(s[6] - 8.0);
    assert!(seen.iter().all(|s| s[4] > 10.5 && s[0] > 10.5));
    let fresh: Vec<_> = seen.iter().filter(|s| s[4] < 13.0).collect();
    assert!(fresh.len() > 20 && fresh.iter().all(|s| off(s) < 3.0));
    // Bright by the nozzle, dimmer downstream.
    let glow = |from: f32, to: f32| {
        let part: Vec<f32> = seen
            .iter()
            .filter(|s| (from..to).contains(&s[4]))
            .map(|s| s[7])
            .collect();
        part.iter().sum::<f32>() / part.len() as f32
    };
    let (near, far) = (glow(12.0, 16.0), glow(35.0, 45.0));
    eprintln!("glow {near} by the nozzle, {far} downstream");
    assert!(near > 0.5 && far < near, "{near} {far}");
}
