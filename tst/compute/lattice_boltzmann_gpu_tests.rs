//! Tests for [`crate::compute::lattice_boltzmann`] that open a GPU, `#[path]`-included into it: the
//! GPU held to its twin, [`crate::fluid::gas_twin`], which is held to the `f64` solver.
//!
//! # Machines without a GPU
//!
//! These fail without one, as the other GPU tests do: lavapipe will do. They are compiled only
//! with the `gpu-tests` feature (the default); see `tst/README.md`.

use super::*;
use crate::fluid::gas_twin::GasTwin;
use crate::fluid::lattice_boltzmann::Banks;
use crate::fluid::lattice_boltzmann_3d::{Ends3d, GasFlow3d, GasLayout, GasSetup3d, Jet, Shape3d};

fn device() -> GpuDevice {
    GpuDevice::request().expect("no GPU found: these tests need one (lavapipe will do)")
}

/// The twin's channel: open ends with the viscous layer, walls on the sides and the lids,
/// Smagorinsky's model on, a cylinder along `z`.
fn channel() -> GasTwin {
    let (nx, ny, nz) = (48, 19, 7);
    let mean = 0.05;
    let h = ny as f64;
    let profile = |y: usize| 6.0 * mean * (y as f64 + 0.5) * (h - y as f64 - 0.5) / (h * h);
    let mut flow = GasFlow3d::new(GasSetup3d {
        nx,
        ny,
        nz,
        viscosity: 0.01,
        smagorinsky: 0.02,
        ends: Ends3d::Open {
            inflow: (0..ny * nz).map(|r| [profile(r % ny), 0.0, 0.0]).collect(),
            outflow_density: 1.0,
            sponge: 8,
        },
        banks: Banks::Walls,
        lids: Banks::Walls,
        shape: Some(Shape3d::Cylinder {
            axis: [12.3, 9.1],
            radius: 3.6,
        }),
        jets: vec![Jet {
            exit: [16.2, 9.1, 3.0],
            along: [0.8, 0.6, 0.0],
            radius: 1.6,
            speed: 0.1,
        }],
    });
    flow.fill(|_, y, _| (1.0, [profile(y), 0.0, 0.0]));
    GasTwin::of(&flow)
}

/// Step for step the GPU is its twin: after 300 steps of the channel (in submissions of 64, the
/// last part one) the populations, the fields and every step's force agree to round-off.
#[test]
fn the_gpu_steps_as_its_twin_does() {
    let mut twin = channel();
    let mut gpu = GpuGas::new(device(), &twin, 64);
    let mut forces = Vec::new();
    for steps in [64, 64, 64, 64, 44] {
        forces.extend(gpu.advance(steps));
    }
    assert_eq!(forces.len(), 300);
    let mut worst_force: f32 = 0.0;
    for force in &forces {
        twin.step();
        for a in 0..3 {
            worst_force = worst_force.max((force[a] - twin.force[a]).abs());
        }
    }
    let populations = gpu.read_populations();
    let fields = gpu.read_fields();
    let worst_f = populations
        .iter()
        .zip(&twin.f)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    let worst_u = fields
        .iter()
        .zip(&twin.fields)
        .flat_map(|(a, b)| (0..4).map(move |c| (a[c] - b[c]).abs()))
        .fold(0.0f32, f32::max);
    eprintln!(
        "GPU against twin after 300 steps on {}: populations {worst_f:e}, fields {worst_u:e}, \
         force {worst_force:e} of {}",
        gpu.describe(),
        twin.force[0]
    );
    assert!(worst_f < 1e-6, "populations {worst_f}");
    assert!(worst_u < 1e-5, "fields {worst_u}");
    assert!(
        worst_force < 1e-4 * twin.force[0].abs(),
        "force {worst_force}"
    );
    assert_eq!(gpu.steps(), 300);
}

#[test]
fn a_gas_at_rest_stays_at_rest_on_the_gpu() {
    let twin = GasTwin::new(&GasLayout::new(&GasSetup3d {
        nx: 20,
        ny: 16,
        nz: 12,
        viscosity: 0.05,
        smagorinsky: 0.02,
        ends: Ends3d::Walls,
        banks: Banks::Periodic,
        lids: Banks::Walls,
        shape: Some(Shape3d::Sphere {
            centre: [9.4, 7.7, 5.9],
            radius: 3.8,
        }),
        jets: Vec::new(),
    }));
    let mut gpu = GpuGas::new(device(), &twin, 16);
    let forces = gpu.advance(16);
    assert!(gpu.read_populations().iter().all(|&v| v == 0.0));
    for force in forces {
        assert!(force.iter().all(|v| v.abs() < 1e-6), "{force:?}");
    }
}

/// How fast this machine's GPU steps a box the size experiment 13 runs, in million node updates a
/// second (MLUPS), for the notes. Runs 400 steps of a `256 × 96 × 96` box round a sphere after a
/// warm-up. Asserts only that it ran and stayed finite.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "a timing run; runs with the heavy-tests feature"
)]
fn the_gpu_s_speed_is_measured() {
    for (nx, ny, nz) in [(256, 96, 96), (512, 256, 1 + 2)] {
        let speed = 0.05;
        let layout = GasLayout::new(&GasSetup3d {
            nx,
            ny,
            nz,
            viscosity: 0.001,
            smagorinsky: 0.02,
            ends: Ends3d::Open {
                inflow: vec![[speed, 0.0, 0.0]; ny * nz],
                outflow_density: 1.0,
                sponge: 32,
            },
            banks: Banks::Periodic,
            lids: Banks::Periodic,
            shape: Some(Shape3d::Sphere {
                centre: [64.0, ny as f64 / 2.0, nz as f64 / 2.0],
                radius: 12.0_f64.min(nz as f64 / 2.0 - 0.6).max(0.9),
            }),
            jets: Vec::new(),
        });
        let mut twin = GasTwin::new(&layout);
        twin.fill(|_, _, _| (1.0, [speed, 0.0, 0.0]));
        let mut gpu = GpuGas::new(device(), &twin, 100);
        gpu.advance(50);
        let started = std::time::Instant::now();
        let mut last = [0.0f32; 4];
        for _ in 0..4 {
            last = *gpu.advance(100).last().unwrap();
        }
        let seconds = started.elapsed().as_secs_f64();
        let mlups = 400.0 * (nx * ny * nz) as f64 / seconds / 1e6;
        eprintln!(
            "GPU gas {nx}×{ny}×{nz} on {}: {mlups:.0} MLUPS ({:.2} ms a step), drag {}",
            gpu.describe(),
            seconds / 400.0 * 1e3,
            last[0]
        );
        assert!(last.iter().all(|v| v.is_finite()));
    }
}

/// The GPU's whole force on a shape with no symmetry (a cambered wing, tilted, short of the sides)
/// is its twin's, step for step: the side force and the lift too, which the cylinder's channel
/// leaves at nothing along its axis. The box is periodic along `x` and `z` with the wing in rows
/// that wrap, so a wrong wrap shows (see `wrap` in `lattice_boltzmann.wgsl`).
#[test]
fn the_gpu_s_force_on_a_tilted_wing_is_its_twin_s() {
    let mut twin = GasTwin::new(&GasLayout::new(&GasSetup3d {
        nx: 48,
        ny: 20,
        nz: 24,
        viscosity: 0.02,
        smagorinsky: 0.02,
        ends: Ends3d::Periodic,
        banks: Banks::Walls,
        lids: Banks::Periodic,
        shape: Some(Shape3d::Wing {
            leading: [10.3, 9.6, 11.8],
            chord: 14.0,
            span: 13.0,
            camber: 0.04,
            camber_at: 0.4,
            thickness: 0.12,
            angle: 8f64.to_radians(),
        }),
        jets: Vec::new(),
    }));
    twin.fill(|_, _, _| (1.0, [0.05, 0.0, 0.0]));
    let mut gpu = GpuGas::new(device(), &twin, 64);
    let mut forces = Vec::new();
    for _ in 0..4 {
        forces.extend(gpu.advance(50));
    }
    let size = |f: [f32; 3]| f.iter().map(|v| v * v).sum::<f32>().sqrt();
    for force in &forces {
        twin.step();
        let gap = [0, 1, 2].map(|a| force[a] - twin.force[a]);
        assert!(
            size(gap) < 1e-4 * size([0, 1, 2].map(|a| twin.force[a])),
            "{force:?} against {:?}",
            twin.force
        );
    }
    assert!(
        twin.force[2] > 0.0,
        "a wing tilted nose up lifts: {:?}",
        twin.force
    );
}
