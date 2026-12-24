//! Tests for [`crate::fluid::gas_twin`], `#[path]`-included into it: the `f32` twin held to the
//! `f64` solver it transcribes, [`GasFlow3d`]. Every setting is given in the test.

use super::*;
use crate::fluid::lattice_boltzmann_3d::{equilibrium, GasSetup3d, Jet, Shape3d};

/// Populations a little off equilibrium, different at every direction, shifted.
fn ruffled(seed: f32) -> [f32; DIRECTIONS] {
    let eq = shifted_equilibrium(0.03, [0.04, -0.02, 0.015]);
    std::array::from_fn(|i| {
        let w = WEIGHT[i] as f32;
        eq[i] + 0.05 * w * (seed + 1.7 * i as f32).sin()
    })
}

#[test]
fn the_shifted_equilibrium_is_the_equilibrium_less_its_weights() {
    let (rho, u) = (1.03, [0.05, -0.02, 0.031]);
    let shifted = shifted_equilibrium((rho - 1.0) as f32, u.map(|v| v as f32));
    let exact = equilibrium(rho, u);
    for i in 0..DIRECTIONS {
        assert!(
            (f64::from(shifted[i]) + WEIGHT[i] - exact[i]).abs() < 1e-8,
            "{i}"
        );
    }
    let (excess, momentum) = shifted_moments(&shifted);
    assert!((f64::from(excess) - (rho - 1.0)).abs() < 1e-7);
    for a in 0..3 {
        assert!((f64::from(momentum[a]) - rho * u[a]).abs() < 1e-7);
    }
}

#[test]
fn an_open_end_gives_the_node_the_velocity_or_density_asked_of_it() {
    for (k, inward) in [1, -1].into_iter().enumerate() {
        let u = [0.05 * inward as f32, 0.012, -0.007];
        let mut f = ruffled(k as f32);
        open_end(&mut f, inward, Some(u), 0.0);
        let (excess, momentum) = shifted_moments(&f);
        let rho = 1.0 + excess;
        for a in 0..3 {
            assert!((momentum[a] / rho - u[a]).abs() < 1e-7, "{a}");
        }
        let mut f = ruffled(2.0 + k as f32);
        open_end(&mut f, inward, None, 0.97);
        let (excess, momentum) = shifted_moments(&f);
        assert!((1.0 + excess - 0.97).abs() < 1e-7);
        assert!(momentum[1].abs() < 1e-7 && momentum[2].abs() < 1e-7);
    }
}

#[test]
fn a_collision_keeps_mass_and_momentum_and_leaves_an_equilibrium_alone() {
    for smagorinsky in [0.0, 0.03] {
        let f = ruffled(0.4);
        let (out, fields) = collide(&f, 0.56, smagorinsky);
        let ((before, p), (after, q)) = (shifted_moments(&f), shifted_moments(&out));
        assert!((before - after).abs() < 1e-7);
        assert!((0..3).all(|a| (p[a] - q[a]).abs() < 1e-7));
        assert!((fields[3] - (1.0 + before)).abs() < 1e-7);
        let eq = shifted_equilibrium(0.02, [0.03, 0.01, -0.02]);
        let (out, _) = collide(&eq, 0.56, smagorinsky);
        assert!((0..DIRECTIONS).all(|i| (out[i] - eq[i]).abs() < 1e-8));
    }
}

/// A channel round a cylinder along `z` with every boundary the experiment uses: an open inlet and
/// outlet with the viscous layer, walls on the sides and the lids, Smagorinsky's model on.
fn channel() -> GasFlow3d {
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
    flow
}

/// Kernel for kernel the twin is the `f64` solver: over 400 steps of the channel (the wake forming,
/// the inflow's start-up wave crossing and reflecting) its velocities stay within `f32` round-off
/// of the solver's, its density too, and its force on the cylinder.
#[test]
fn the_twin_steps_as_the_f64_solver_does() {
    let mut flow = channel();
    let mut twin = GasTwin::of(&flow);
    flow.advance(400);
    twin.advance(400);
    let (nx, ny, nz) = (flow.nx(), flow.ny(), flow.nz());
    let (mut speed, mut density): (f64, f64) = (0.0, 0.0);
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let (u, v) = (flow.velocity(x, y, z), twin.velocity(x, y, z));
                for a in 0..3 {
                    speed = speed.max((u[a] - f64::from(v[a])).abs());
                }
                density =
                    density.max((flow.density(x, y, z) - f64::from(twin.density(x, y, z))).abs());
            }
        }
    }
    let (f, g) = (flow.force(), twin.force);
    let force = (0..3)
        .map(|a| (f[a] - f64::from(g[a])).abs())
        .fold(0.0, f64::max);
    eprintln!("twin against f64 after 400 steps: speed {speed:e}, density {density:e}, force {force:e} of {:e}", f[0]);
    assert!(speed < 2e-6, "speed {speed}");
    assert!(density < 2e-6, "density {density}");
    assert!(force < 1e-4 * f[0].abs(), "force {force} of {}", f[0]);
}

#[test]
fn a_gas_at_rest_stays_exactly_at_rest_in_f32() {
    let mut twin = GasTwin::new(&GasLayout::new(&GasSetup3d {
        nx: 12,
        ny: 10,
        nz: 9,
        viscosity: 0.05,
        smagorinsky: 0.02,
        ends: Ends3d::Walls,
        banks: Banks::Walls,
        lids: Banks::Periodic,
        shape: Some(Shape3d::Sphere {
            centre: [5.6, 4.7, 4.1],
            radius: 2.9,
        }),
        jets: Vec::new(),
    }));
    twin.advance(50);
    // At rest every shifted population is 0, and stays 0: no round-off at all.
    assert!(twin.f.iter().all(|&v| v == 0.0));
    assert!(twin.force.iter().all(|&v| v.abs() < 1e-7));
}

/// The twin's drag at steady state, in a channel periodic along `z` (the DFG 2D-1 set-up at 10
/// nodes across, a mean inflow of `0.025`), against the `f64` solver's: storing `f − w` keeps
/// `f32` within a small part of the grid's own error (`+2.8%` here). Measured over 20 000 steps.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "a minute of work; runs with the heavy-tests feature"
)]
fn the_twin_s_drag_is_the_f64_solver_s() {
    let (diameter, mean) = (10usize, 0.025);
    let per_metre = diameter as f64 / 0.1;
    let (nx, ny, nz) = (
        (2.2 * per_metre).round() as usize,
        (0.41 * per_metre).round() as usize,
        3,
    );
    let h = ny as f64;
    let parabola = |j: usize| 6.0 * mean * (j as f64 + 0.5) * (h - j as f64 - 0.5) / (h * h);
    let centre = 0.2 * per_metre - 0.5;
    let mut flow = GasFlow3d::new(GasSetup3d {
        nx,
        ny,
        nz,
        viscosity: mean * diameter as f64 / 20.0,
        smagorinsky: 0.0,
        ends: Ends3d::Open {
            inflow: (0..ny * nz).map(|r| [parabola(r % ny), 0.0, 0.0]).collect(),
            outflow_density: 1.0,
            sponge: 2 * diameter,
        },
        banks: Banks::Walls,
        lids: Banks::Periodic,
        shape: Some(Shape3d::Cylinder {
            axis: [centre, centre],
            radius: diameter as f64 / 2.0,
        }),
        jets: Vec::new(),
    });
    flow.fill(|_, y, _| (1.0, [parabola(y), 0.0, 0.0]));
    let mut twin = GasTwin::of(&flow);
    flow.advance(20_000);
    twin.advance(20_000);
    let scale = 2.0 / (mean * mean * diameter as f64 * nz as f64);
    let (drag, twin_drag) = (flow.force()[0] * scale, f64::from(twin.force[0]) * scale);
    eprintln!("drag after 20000 steps: f64 {drag}, f32 twin {twin_drag}");
    assert!(
        (twin_drag / drag - 1.0).abs() < 1e-3,
        "{twin_drag} against {drag}"
    );
}

/// The twin's whole force on a shape with no symmetry (a cambered wing, tilted, ending short of
/// the box's sides) is the `f64` solver's: the drag, the side force and the lift, each with its
/// rest part (`Σ 2 w c` over the links), which a symmetric shape's links cancel.
#[test]
fn the_twin_s_force_on_a_tilted_wing_is_the_f64_solver_s() {
    let mut flow = GasFlow3d::new(GasSetup3d {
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
    });
    flow.fill(|_, _, _| (1.0, [0.05, 0.0, 0.0]));
    let mut twin = GasTwin::of(&flow);
    flow.advance(300);
    twin.advance(300);
    let force = flow.force();
    let size = force.iter().map(|f| f * f).sum::<f64>().sqrt();
    for axis in 0..3 {
        let gap = (f64::from(twin.force[axis]) - force[axis]).abs();
        assert!(
            gap < 1e-3 * size,
            "axis {axis}: {:?} against {force:?}",
            twin.force
        );
    }
    // And it lifts: up, for a wing tilted nose up.
    assert!(force[2] > 0.0, "{force:?}");
}
