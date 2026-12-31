//! Tests for [`crate::fluid::lattice_boltzmann_3d`], `#[path]`-included into it.
//!
//! The lattice's own sums first, then exact solutions (rest, uniform flow, shear waves along each
//! axis, Poiseuille's parabola), a cross-check against the two-dimensional solver, and the
//! published flows: the DFG three-dimensional cylinder (Schäfer & Turek 1996, case 3D-1Z) and a
//! sphere against Clift, Grace & Weber's correlation. Every setting is given in the test; nothing
//! depends on a default.

use super::*;
use crate::fluid::lattice_boltzmann::{Ends, GasFlow2d, GasSetup, Shape};
use std::f64::consts::PI;

/// A gas with every setting given.
fn gas(n: [usize; 3], viscosity: f64, ends: Ends3d, banks: Banks, lids: Banks) -> GasSetup3d {
    GasSetup3d {
        nx: n[0],
        ny: n[1],
        nz: n[2],
        viscosity,
        smagorinsky: 0.0,
        ends,
        banks,
        lids,
        shape: None,
        jets: Vec::new(),
    }
}

/// A jet gives the gas `ρ u` a step for each node of its exit's face, blows the way it points, and puts
/// no force on the shape: a closed box of still gas gains exactly that each step.
#[test]
fn a_jet_blows_in_the_gas_its_exit_passes() {
    let mut setup = gas(
        [24, 13, 13],
        0.05,
        Ends3d::Walls,
        Banks::Walls,
        Banks::Walls,
    );
    let jet = Jet {
        exit: [6.5, 6.0, 6.0],
        along: [1.0, 0.0, 0.0],
        radius: 2.1,
        speed: 0.04,
    };
    setup.jets = vec![jet];
    let layout = GasLayout::new(&setup);
    let solid = layout.solid.iter().filter(|&&s| s).count();
    // The 13 nodes within 2.1 of the axis, two deep.
    assert_eq!(solid, 26);
    let mut flow = GasFlow3d::new(setup);
    let mass = |flow: &GasFlow3d| {
        (0..24 * 13 * 13)
            .filter(|&k| !layout.solid[k])
            .map(|k| flow.populations(k).iter().sum::<f64>())
            .sum::<f64>()
    };
    let mut before = mass(&flow);
    for step in 0..60 {
        flow.advance(1);
        let after = mass(&flow);
        assert!((after - before - 13.0 * 0.04).abs() < 1e-9, "step {step}");
        before = after;
    }
    // Out of the exit at its speed; a gas node beside the disc is not blown.
    let out = flow.velocity(7, 6, 6);
    assert!((out[0] - 0.04).abs() < 0.2 * 0.04, "{out:?}");
    assert!(out[1].abs() < 1e-9 && out[2].abs() < 1e-9, "{out:?}");
    // Five links into each of the face's nodes blow, and none of them counts as the shape's force.
    let blown: Vec<_> = layout.links.iter().filter(|l| l.blow != 0.0).collect();
    assert_eq!(blown.len(), 5 * 13);
    assert!(blown.iter().all(|l| l.blow > 0.0 && !l.felt));
}

/// Gas shut in behind a jet's disc is made solid, and none is without a jet.
#[test]
fn the_gas_shut_in_a_nozzle_is_solid() {
    let block = Shape3d::Block {
        centre: [12.0, 9.0, 9.0],
        half: [5.0, 5.0, 5.0],
        rounding: 0.0,
    };
    let mut setup = gas(
        [30, 19, 19],
        0.05,
        Ends3d::Walls,
        Banks::Walls,
        Banks::Walls,
    );
    setup.shape = Some(block);
    let bare = GasLayout::new(&setup);
    // The jet opens a node before the block's face at x = 17 and its mouth is gas; the
    // block round and behind it stays solid.
    setup.jets = vec![Jet {
        exit: [16.4, 9.0, 9.0],
        along: [1.0, 0.0, 0.0],
        radius: 2.6,
        speed: 0.05,
    }];
    let blown = GasLayout::new(&setup);
    let node = |x: usize, y: usize, z: usize| (z * 19 + y) * 30 + x;
    assert!(bare.solid[node(17, 9, 9)] && !blown.solid[node(17, 9, 9)]);
    assert!(blown.solid[node(16, 9, 9)] && blown.solid[node(17, 13, 9)]);
    // No gas is cut off from the inlet's side.
    let grid = Grid {
        size: [30, 19, 19],
        periodic: [false; 3],
    };
    assert_eq!(grid.sealed(blown.solid.clone()), blown.solid);
    // A hollow in the block is.
    let mut hollow = bare.solid.clone();
    hollow[node(12, 9, 9)] = false;
    assert_eq!(grid.sealed(hollow), bare.solid);
}

fn speed(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Populations a little off equilibrium, different at every direction, for the rules that must
/// hold for any state.
fn ruffled(seed: f64) -> [f64; DIRECTIONS] {
    let eq = equilibrium(1.03, [0.04, -0.02, 0.015]);
    std::array::from_fn(|i| eq[i] * (1.0 + 0.05 * (seed + 1.7 * i as f64).sin()))
}

#[test]
fn the_lattice_s_weights_and_velocities_have_the_moments_of_a_gas() {
    // Σ w = 1, Σ w c = 0, Σ w c_a c_b = c_s² δ_ab: what the equilibrium's moments rest on.
    assert!((WEIGHT.iter().sum::<f64>() - 1.0).abs() < 1e-15);
    let moment = |c: &dyn Fn([i32; 3]) -> i32| -> f64 {
        WEIGHT
            .iter()
            .zip(VELOCITY)
            .map(|(w, v)| w * c(v) as f64)
            .sum()
    };
    for a in 0..3 {
        assert_eq!(moment(&|v| v[a]), 0.0);
        for b in 0..3 {
            let expected = if a == b { SOUND_SPEED_SQ } else { 0.0 };
            let second = moment(&|v| v[a] * v[b]);
            assert!((second - expected).abs() < 1e-15, "({a}, {b})");
        }
    }
    for i in 0..DIRECTIONS {
        let o = OPPOSITE[i];
        assert_eq!(VELOCITY[o], VELOCITY[i].map(|c| -c));
    }
    // Hecht & Harting's Eq. 7 by number: 2/36 on 1–6, 1/36 on 7–18.
    assert!(WEIGHT[1..7].iter().all(|&w| w == 1.0 / 18.0));
    assert!(WEIGHT[7..].iter().all(|&w| w == 1.0 / 36.0));
}

#[test]
fn the_equilibrium_carries_the_density_velocity_and_stress_it_was_given() {
    let (density, u) = (1.07, [0.06, -0.035, 0.02]);
    let eq = equilibrium(density, u);
    let (rho, v) = moments(&eq);
    assert!((rho - density).abs() < 1e-15);
    for a in 0..3 {
        assert!((v[a] - u[a]).abs() < 1e-15);
        for b in 0..3 {
            let stress: f64 = (0..DIRECTIONS)
                .map(|i| eq[i] * (VELOCITY[i][a] * VELOCITY[i][b]) as f64)
                .sum();
            let delta = if a == b { SOUND_SPEED_SQ } else { 0.0 };
            assert!((stress - density * (delta + u[a] * u[b])).abs() < 1e-15);
        }
    }
}

/// The collision keeps mass and momentum (the written-out moments are the loops' sums), leaves an
/// equilibrium alone, and at `τ = 1` gives the equilibrium.
#[test]
fn a_collision_keeps_mass_and_momentum_and_relaxes_to_equilibrium() {
    for smagorinsky in [0.0, 0.03] {
        let f = ruffled(0.3);
        let mut out = [0.0; DIRECTIONS];
        collide_node(&f, &mut out, 0.56, smagorinsky);
        let ((rho, u), (after, v)) = (moments(&f), moments(&out));
        assert!((rho - after).abs() < 1e-15);
        assert!((0..3).all(|a| (u[a] - v[a]).abs() < 1e-15));
        let eq = equilibrium(rho, u);
        collide_node(&eq, &mut out, 0.56, smagorinsky);
        assert!((0..DIRECTIONS).all(|i| (out[i] - eq[i]).abs() < 1e-16));
    }
    let f = ruffled(1.1);
    let mut out = [0.0; DIRECTIONS];
    collide_node(&f, &mut out, 1.0, 0.0);
    let (rho, u) = moments(&f);
    let eq = equilibrium(rho, u);
    assert!((0..DIRECTIONS).all(|i| (out[i] - eq[i]).abs() < 1e-16));
}

/// At either end, whatever the populations that arrived, the node leaves with exactly the velocity
/// (inlet) or the density and no sideways flow (outlet) asked of it.
#[test]
fn an_open_end_gives_the_node_the_velocity_or_density_asked_of_it() {
    for (k, inward) in [1, -1].into_iter().enumerate() {
        let u = [0.05 * inward as f64, 0.012, -0.007];
        let mut f = ruffled(k as f64);
        open_end(&mut f, inward, Held::Velocity(u));
        let (_, v) = moments(&f);
        assert!((0..3).all(|a| (v[a] - u[a]).abs() < 1e-15), "{v:?}");
        let mut f = ruffled(2.0 + k as f64);
        open_end(&mut f, inward, Held::Density(0.97));
        let (rho, v) = moments(&f);
        assert!((rho - 0.97).abs() < 1e-15);
        assert!(v[1].abs() < 1e-15 && v[2].abs() < 1e-15, "{v:?}");
    }
}

#[test]
fn a_gas_at_rest_round_a_sphere_in_a_closed_box_stays_at_rest() {
    let mut setup = gas(
        [20, 18, 16],
        0.05,
        Ends3d::Walls,
        Banks::Walls,
        Banks::Walls,
    );
    setup.smagorinsky = 0.02;
    setup.shape = Some(Shape3d::Sphere {
        centre: [9.3, 8.6, 7.8],
        radius: 4.2,
    });
    let mut flow = GasFlow3d::new(setup);
    flow.advance(200);
    for z in 0..16 {
        for y in 0..18 {
            for x in 0..20 {
                if !flow.is_solid(x, y, z) {
                    assert!(speed(flow.velocity(x, y, z)) < 1e-13, "({x}, {y}, {z})");
                    assert!((flow.density(x, y, z) - 1.0).abs() < 1e-13);
                }
            }
        }
    }
    assert!(speed(flow.force()) < 1e-13);
}

/// Without a shape: Bouzidi's interpolation does not keep mass exactly (measured with a sphere
/// here, `4·10⁻⁴` of it in 1000 steps), half-way bounce-back does.
#[test]
fn a_closed_box_keeps_its_gas() {
    for smagorinsky in [0.0, 0.03] {
        let mut setup = gas(
            [16, 14, 12],
            0.02,
            Ends3d::Walls,
            Banks::Walls,
            Banks::Walls,
        );
        setup.smagorinsky = smagorinsky;
        let mut flow = GasFlow3d::new(setup);
        flow.fill(|x, y, z| {
            let (sx, sy, sz) = (
                2.0 * PI * x as f64 / 16.0,
                2.0 * PI * y as f64 / 14.0,
                2.0 * PI * z as f64 / 12.0,
            );
            (
                1.0 + 0.01 * sx.cos(),
                [
                    0.05 * sx.sin() * sy.cos(),
                    -0.05 * sx.cos() * sy.sin(),
                    0.03 * sz.sin(),
                ],
            )
        });
        let before = flow.mass();
        flow.advance(1000);
        assert!(
            (flow.mass() - before).abs() < 1e-11 * before,
            "C = {smagorinsky}: {before} → {}",
            flow.mass()
        );
    }
}

#[test]
fn uniform_flow_round_a_periodic_box_stays_uniform() {
    let mut setup = gas(
        [8, 7, 6],
        0.01,
        Ends3d::Periodic,
        Banks::Periodic,
        Banks::Periodic,
    );
    setup.smagorinsky = 0.02;
    let mut flow = GasFlow3d::new(setup);
    let u = [0.07, -0.03, 0.02];
    flow.fill(|_, _, _| (1.0, u));
    flow.advance(300);
    for z in 0..6 {
        for y in 0..7 {
            for x in 0..8 {
                let v = flow.velocity(x, y, z);
                assert!((0..3).all(|a| (v[a] - u[a]).abs() < 1e-14), "{v:?}");
            }
        }
    }
}

/// A shear wave along axis `along`, varying along axis `across` (`n` nodes, the other sides 3), in
/// a periodic box: it decays as `A e^{−νk²t}`, the heat equation's, as in two dimensions. Returns
/// the relative error of the amplitude at `νk²t = 0.116`.
fn shear_wave_error(along: usize, across: usize, n: usize) -> f64 {
    let (viscosity, amplitude) = (0.1, 0.01);
    let k = 2.0 * PI / n as f64;
    let mut size = [3; 3];
    size[across] = n;
    let mut flow = GasFlow3d::new(gas(
        size,
        viscosity,
        Ends3d::Periodic,
        Banks::Periodic,
        Banks::Periodic,
    ));
    let wave = |p: [usize; 3]| amplitude * (k * p[across] as f64).sin();
    flow.fill(|x, y, z| {
        let mut u = [0.0; 3];
        u[along] = wave([x, y, z]);
        (1.0, u)
    });
    let steps = 300 * (n as u64 / 32).pow(2);
    flow.advance(steps);
    let measured: f64 = (0..n)
        .map(|j| {
            let mut p = [0; 3];
            p[across] = j;
            flow.velocity(p[0], p[1], p[2])[along] * (k * j as f64).sin()
        })
        .sum::<f64>()
        * 2.0
        / n as f64;
    let exact = amplitude * (-viscosity * k * k * steps as f64).exp();
    measured / exact - 1.0
}

/// Along every axis the decay is the viscosity's, and second order (the error falls about
/// fourfold when the wave has twice the nodes); and the lattice is the same every way round.
#[test]
fn shear_waves_decay_at_the_rate_the_viscosity_sets_along_every_axis() {
    let mut first = None;
    for (along, across) in [(0, 1), (1, 2), (2, 0)] {
        let (coarse, fine) = (
            shear_wave_error(along, across, 32),
            shear_wave_error(along, across, 64),
        );
        eprintln!("shear wave {along} across {across}: {coarse} at 32 nodes, {fine} at 64");
        assert!(coarse.abs() < 3e-3, "{coarse}");
        assert!(fine.abs() < coarse.abs() / 3.0, "{fine} against {coarse}");
        let first = *first.get_or_insert(coarse);
        assert!((coarse - first).abs() < 1e-12, "{coarse} against {first}");
    }
}

/// Poiseuille flow between walls along `y`, periodic along `z`, as the two-dimensional test does
/// it (see there for the exact solution and why the flow is so slow): the largest error of the
/// shape `u/ū` and the relative error of the pressure gradient, midway along the channel.
fn poiseuille_errors(ny: usize) -> (f64, f64) {
    let (nx, nz, viscosity, u_max) = (16 * ny / 5, 3, 0.1, 0.01);
    let h = ny as f64;
    let shape = |j: usize| {
        let y = j as f64 + 0.5;
        6.0 * y * (h - y) / (h * h)
    };
    let inflow: Vec<[f64; 3]> = (0..ny * nz)
        .map(|r| [u_max * 2.0 / 3.0 * shape(r % ny), 0.0, 0.0])
        .collect();
    let mut flow = GasFlow3d::new(gas(
        [nx, ny, nz],
        viscosity,
        Ends3d::Open {
            inflow: inflow.clone(),
            outflow_density: 1.0,
            sponge: 0,
        },
        Banks::Walls,
        Banks::Periodic,
    ));
    flow.fill(|_, y, _| (1.0, inflow[y]));
    flow.advance((3.0 * h * h / viscosity) as u64);
    let (x, z) = (nx / 2, 1);
    let mean = (0..ny).map(|j| flow.velocity(x, j, z)[0]).sum::<f64>() / h;
    let mut worst: f64 = 0.0;
    for j in 0..ny {
        let v = flow.velocity(x, j, z);
        worst = worst.max((v[0] / mean - shape(j)).abs());
        assert!(
            v[1].abs() < 1e-4 * u_max && v[2].abs() < 1e-12,
            "row {j}: {v:?}"
        );
    }
    let (x1, x2) = (x - ny / 2, x + ny / 2);
    let gradient =
        (flow.density(x2, ny / 2, z) - flow.density(x1, ny / 2, z)) / 3.0 / (x2 - x1) as f64;
    let exact = -12.0 * flow.density(x, ny / 2, z) * viscosity * mean / (h * h);
    (worst, gradient / exact - 1.0)
}

/// The parabola and the pressure gradient are the viscosity's, the walls half a node out, with the same bounds as in two dimensions.
#[test]
fn poiseuille_flow_on_twenty_rows_is_near_its_parabola_and_its_pressure_gradient() {
    let coarse = poiseuille_errors(20);
    assert!(coarse.0 < 2e-3 && coarse.1.abs() < 1e-3, "{coarse:?}");
}

/// And that to second order: on twice as many rows both are off by a third or less.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn poiseuille_flow_holds_its_parabola_and_its_pressure_gradient() {
    let (coarse, fine) = (poiseuille_errors(20), poiseuille_errors(40));
    eprintln!("Poiseuille 3D: {coarse:?} at 20 rows, {fine:?} at 40");
    assert!(coarse.0 < 2e-3 && coarse.1.abs() < 1e-3, "{coarse:?}");
    assert!(fine.0 < coarse.0 / 3.0, "{fine:?} against {coarse:?}");
    assert!(
        fine.1.abs() < coarse.1.abs() / 3.0,
        "{fine:?} against {coarse:?}"
    );
}

#[test]
fn the_inlet_and_outlet_get_the_velocity_and_density_asked_of_them() {
    let (ny, nz) = (6, 5);
    let inflow: Vec<[f64; 3]> = (0..ny * nz)
        .map(|r| [0.04 + 0.002 * r as f64 / 3.0, 0.01, -0.006])
        .collect();
    let mut flow = GasFlow3d::new(gas(
        [12, ny, nz],
        0.05,
        Ends3d::Open {
            inflow: inflow.clone(),
            outflow_density: 0.98,
            sponge: 0,
        },
        Banks::Periodic,
        Banks::Periodic,
    ));
    flow.advance(7);
    for z in 0..nz {
        for y in 0..ny {
            let (u, v) = (inflow[z * ny + y], flow.velocity(0, y, z));
            assert!((0..3).all(|a| (v[a] - u[a]).abs() < 1e-14), "{v:?}");
            assert!((flow.density(11, y, z) - 0.98).abs() < 1e-14);
            let out = flow.velocity(11, y, z);
            assert!(out[1].abs() < 1e-14 && out[2].abs() < 1e-14);
        }
    }
}

/// Every link of a gas node into the shape meets the surface where it is, and every gas node next
/// to the shape has its links: the surface is closed.
fn links_meet_the_surface(flow: &GasFlow3d, shape: Shape3d) {
    assert!(!flow.links.is_empty());
    let (nx, ny) = (flow.nx, flow.ny);
    let point = |k: usize| {
        [
            (k % nx) as f64,
            ((k / nx) % ny) as f64,
            (k / (nx * ny)) as f64,
        ]
    };
    for link in &flow.links {
        let at = point(link.node);
        let c = VELOCITY[link.toward];
        assert!(link.q > 0.0 && link.q <= 1.0);
        let hit: [f64; 3] = std::array::from_fn(|a| at[a] + link.q * c[a] as f64);
        // Exact for a sphere or a cylinder; to the bisection's `2⁻⁴⁰` of a sample, about `1e-13`
        // nodes, for any other shape.
        let gap = shape.distance(hit);
        assert!(gap.abs() < 1e-9, "{gap}");
        assert!(!flow.solid[link.node]);
        assert!(flow.solid[flow.neighbour(link.node, c).unwrap()]);
    }
    for node in 0..nx * ny * flow.nz {
        if flow.solid[node] {
            continue;
        }
        for (toward, &c) in VELOCITY.iter().enumerate().skip(1) {
            if flow.neighbour(node, c).is_some_and(|k| flow.solid[k]) {
                assert!(flow
                    .links
                    .iter()
                    .any(|l| l.node == node && l.toward == toward));
            }
        }
    }
}

#[test]
fn a_sphere_s_and_a_cylinder_s_links_meet_them_on_their_surfaces() {
    let sphere = Shape3d::Sphere {
        centre: [10.3, 9.7, 8.4],
        radius: 5.6,
    };
    let cylinder = Shape3d::Cylinder {
        axis: [10.6, 9.2],
        radius: 4.7,
    };
    for shape in [sphere, cylinder] {
        let mut setup = gas(
            [22, 20, 18],
            0.05,
            Ends3d::Walls,
            Banks::Walls,
            Banks::Periodic,
        );
        setup.shape = Some(shape.clone());
        links_meet_the_surface(&GasFlow3d::new(setup), shape);
    }
}

#[test]
fn a_block_s_a_wing_s_and_a_car_s_links_meet_them_on_their_surfaces() {
    let block = Shape3d::Block {
        centre: [11.2, 9.6, 8.7],
        half: [5.3, 4.1, 3.6],
        rounding: 1.7,
    };
    let wing = Shape3d::Wing {
        leading: [4.3, 10.1, 9.4],
        chord: 14.0,
        span: 12.5,
        camber: 0.04,
        camber_at: 0.4,
        thickness: 0.15,
        angle: 0.15,
    };
    for shape in [block, wing] {
        let mut setup = gas(
            [24, 21, 16],
            0.05,
            Ends3d::Walls,
            Banks::Walls,
            Banks::Walls,
        );
        setup.shape = Some(shape.clone());
        links_meet_the_surface(&GasFlow3d::new(setup), shape);
    }
}

#[test]
fn a_model_s_links_meet_it_on_its_surface() {
    // A sphere as a model: a UV mesh of it, its field on a grid of half a node.
    let (centre, radius) = ([16.4, 10.3, 9.1], 5.2);
    let corner = |ring: usize, segment: usize| {
        let theta = PI * ring as f64 / 32.0;
        let phi = 2.0 * PI * segment as f64 / 64.0;
        [
            centre[0] + radius * theta.sin() * phi.cos(),
            centre[1] + radius * theta.sin() * phi.sin(),
            centre[2] + radius * theta.cos(),
        ]
    };
    let mut triangles = Vec::new();
    for ring in 0..32 {
        for segment in 0..64 {
            let (a, b) = (corner(ring, segment), corner(ring, segment + 1));
            let (c, d) = (corner(ring + 1, segment), corner(ring + 1, segment + 1));
            triangles.push([a, c, b]);
            triangles.push([b, c, d]);
        }
    }
    let model = Shape3d::Mesh(std::sync::Arc::new(crate::fluid::gas_mesh::MeshField::new(
        &triangles, 0.5, 0.0,
    )));
    let mut setup = gas(
        [34, 21, 19],
        0.05,
        Ends3d::Walls,
        Banks::Walls,
        Banks::Walls,
    );
    setup.shape = Some(model.clone());
    links_meet_the_surface(&GasFlow3d::new(setup), model);
}

#[test]
fn still_air_puts_no_force_on_a_block_standing_on_the_floor() {
    let mut setup = gas(
        [16, 14, 12],
        0.05,
        Ends3d::Walls,
        Banks::Walls,
        Banks::Walls,
    );
    setup.shape = Some(Shape3d::Block {
        centre: [7.5, 6.5, 2.0],
        half: [3.0, 2.0, 2.5],
        rounding: 0.0,
    });
    let mut flow = GasFlow3d::new(setup);
    flow.step();
    for f in flow.force() {
        assert!(f.abs() < 1e-12, "{:?}", flow.force());
    }
}

/// The lift on a NACA wing of `section` (`[m, p, t]`) at `angle` degrees, spanning a slab
/// periodic along `y` (an endless wing, a section in two dimensions): `20` nodes of chord, at
/// `Re = 100` on the chord, after `steps` steps. Returns `[drag, lift]` per node of span.
fn wing_forces(section: [f64; 3], angle: f64, steps: u64) -> [f64; 2] {
    let (chord, speed) = (20.0, 0.05);
    let (nx, ny, nz) = (120, 3, 64);
    let mut flow = GasFlow3d::new(GasSetup3d {
        nx,
        ny,
        nz,
        viscosity: speed * chord / 100.0,
        smagorinsky: 0.0,
        ends: Ends3d::Open {
            inflow: vec![[speed, 0.0, 0.0]; ny * nz],
            outflow_density: 1.0,
            sponge: 16,
        },
        banks: Banks::Periodic,
        lids: Banks::Periodic,
        shape: Some(Shape3d::Wing {
            leading: [30.3, 1.0, 31.5],
            chord,
            span: 1e9,
            camber: section[0],
            camber_at: section[1],
            thickness: section[2],
            angle: angle.to_radians(),
        }),
        jets: Vec::new(),
    });
    flow.fill(|_, _, _| (1.0, [speed, 0.0, 0.0]));
    flow.advance(steps);
    let force = flow.force();
    [force[0] / ny as f64, force[2] / ny as f64]
}

/// A symmetric section at no angle has no lift, by symmetry; tilted nose up it lifts, more the
/// more it is tilted; and a cambered section lifts at no angle. The chord line lies midway
/// between two rows of nodes, so the grid is symmetric about it too. After 4000 steps (the wind
/// has crossed ten chords), measured per node of span: drag `1.208e-2`; lift `−2.8e-15` at `0°`
/// (round-off), `4.88e-3` at `4°` (`C_L = 0.20`), `8.98e-3` at `8°` (`0.36`), and `3.8e-4` for a
/// 4412 at `0°`.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn a_symmetric_wing_lifts_only_when_tilted_and_a_cambered_one_at_no_angle() {
    let steps = 4000;
    let [drag, flat] = wing_forces([0.0, 0.0, 0.12], 0.0, steps);
    let [_, four] = wing_forces([0.0, 0.0, 0.12], 4.0, steps);
    let [_, eight] = wing_forces([0.0, 0.0, 0.12], 8.0, steps);
    let [_, cambered] = wing_forces([0.04, 0.4, 0.12], 0.0, steps);
    eprintln!(
        "wing per node of span: drag {drag:e}; lift 0° {flat:e}, 4° {four:e}, 8° {eight:e}, \
         4412 at 0° {cambered:e}"
    );
    assert!(drag > 0.0);
    assert!(flat.abs() < 1e-3 * drag, "{flat}");
    assert!(four > 0.05 * drag, "{four}");
    assert!(eight > 1.5 * four, "{eight}");
    assert!(cambered > 0.015 * drag, "{cambered}");
}

/// The DFG two-dimensional channel (`[0, 2.2] × [0, 0.41]` m, the cylinder of `D = 0.1` m at
/// `(0.2, 0.2)`, `Re = 20`), at `diameter` nodes across and a mean inflow of `mean`, in the
/// two-dimensional solver and in this one with the box `nz` nodes deep and periodic along `z`.
fn dfg_channels(diameter: usize, mean: f64, nz: usize) -> (GasFlow2d, GasFlow3d) {
    let per_metre = diameter as f64 / 0.1;
    let (nx, ny) = (
        (2.2 * per_metre).round() as usize,
        (0.41 * per_metre).round() as usize,
    );
    let h = ny as f64;
    let parabola = |j: usize| {
        let y = j as f64 + 0.5;
        6.0 * mean * y * (h - y) / (h * h)
    };
    let (centre, radius) = (0.2 * per_metre - 0.5, diameter as f64 / 2.0);
    let viscosity = mean * diameter as f64 / 20.0;
    let mut flat = GasFlow2d::new(GasSetup {
        nx,
        ny,
        viscosity,
        smagorinsky: 0.0,
        ends: Ends::Open {
            inflow: (0..ny).map(|j| [parabola(j), 0.0]).collect(),
            outflow_density: 1.0,
            sponge: 2 * diameter,
        },
        banks: Banks::Walls,
        shape: Some(Shape::Circle {
            centre: [centre, centre],
            radius,
        }),
    });
    flat.fill(|_, y| (1.0, [parabola(y), 0.0]));
    let mut deep = GasFlow3d::new(GasSetup3d {
        nx,
        ny,
        nz,
        viscosity,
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
            radius,
        }),
        jets: Vec::new(),
    });
    deep.fill(|_, y, _| (1.0, [parabola(y), 0.0, 0.0]));
    (flat, deep)
}

/// A flow that does not vary along `z` is the two-dimensional solver's flow: D3Q19's weights summed
/// over `c_z` are D2Q9's, so the equilibrium, the streaming in the plane, the walls, Bouzidi's rule
/// and the open ends are the same. They are not identical: the stress along `z`, `Π_zz`, which two
/// dimensions do not have, relaxes in the regularized collision and feeds back through the density
/// (a compressibility effect, of order `Ma²`). So the two solvers agree to well within the grid's
/// error, not to round-off. Measured over 3000 steps of the DFG channel at 10 nodes across: the
/// drag `+0.02%`, the lift `+0.08%`.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn a_flow_the_same_all_along_z_is_the_two_dimensional_flow() {
    let (diameter, mean) = (10, 0.025);
    let (mut flat, mut deep) = dfg_channels(diameter, mean, 3);
    flat.advance(3000);
    deep.advance(3000);
    let scale = 2.0 / (mean * mean * diameter as f64);
    let (f2, f3) = (flat.force(), deep.force());
    let (drag2, drag3) = (f2[0] * scale, f3[0] * scale / 3.0);
    let (lift2, lift3) = (f2[1] * scale, f3[1] * scale / 3.0);
    eprintln!("2D against 3D: C_D {drag2} / {drag3}, C_L {lift2} / {lift3}");
    assert!(f3[2].abs() < 1e-12, "a force along z: {}", f3[2]);
    assert!(
        (drag3 / drag2 - 1.0).abs() < 1e-3,
        "{drag3} against {drag2}"
    );
    assert!(
        (lift3 - lift2).abs() < 1e-3 * drag2,
        "{lift3} against {lift2}"
    );
    for (x, y) in [(5, 10), (40, 20), (100, 30)] {
        let (u2, u3) = (flat.velocity(x, y), deep.velocity(x, y, 1));
        assert!((u3[0] - u2[0]).abs() < 1e-3 * mean, "({x}, {y})");
        assert!((u3[1] - u2[1]).abs() < 1e-3 * mean, "({x}, {y})");
        assert!(u3[2].abs() < 1e-14);
    }
}

/// The DFG three-dimensional benchmark, case 3D-1Z (steady, `Re = 20`), as Teleaga & Lang state it
/// ("Higher-order linearly implicit one-step methods for three-dimensional incompressible
/// Navier–Stokes equations", TU Darmstadt preprint 2508 (2007), §3.3, from Schäfer & Turek 1996;
/// FeatFlow's pages give the inflow and `ν` the same, the sizes only in a figure): a channel
/// `L = 2.25` m long with a square section `H = 0.41` m, a cylinder of `D = 0.1` m across it along
/// `z`, its axis at `(0.5, 0.2)` (the pressure points `(0.45, 0.20, 0.205)` and
/// `(0.55, 0.20, 0.205)` are its front and back), `ν = 10⁻³` m²/s, `ρ = 1`, inflow
/// `u = 16U_m yz(H − y)(H − z)/H⁴`, `U_m = 0.45` m/s; `C_D = 2F_D/(ρū²DH)` with
/// `ū = 4u(0, H/2, H/2)/9 = 0.2` m/s; no slip on every wall. At `diameter` nodes across and a
/// mean inflow `mean` (`ū` in nodes per step), node `(i, j, k)` at `(i + 1/2, j + 1/2, k + 1/2)Δx`.
/// Runs to steady and returns `[C_D, C_L, Δp]`, `Δp` in m²/s².
fn dfg_3d_steady(diameter: usize, mean: f64) -> [f64; 3] {
    let per_metre = diameter as f64 / 0.1;
    let nx = (2.25 * per_metre).round() as usize;
    let n = (0.41 * per_metre).round() as usize;
    let h = n as f64;
    let peak = 9.0 / 4.0 * mean; // U_m
    let profile = |r: usize| {
        let (y, z) = ((r % n) as f64 + 0.5, (r / n) as f64 + 0.5);
        16.0 * peak * y * z * (h - y) * (h - z) / h.powi(4)
    };
    let mut flow = GasFlow3d::new(GasSetup3d {
        nx,
        ny: n,
        nz: n,
        viscosity: mean * diameter as f64 / 20.0,
        smagorinsky: 0.0,
        ends: Ends3d::Open {
            inflow: (0..n * n).map(|r| [profile(r), 0.0, 0.0]).collect(),
            outflow_density: 1.0,
            sponge: 2 * diameter,
        },
        banks: Banks::Walls,
        lids: Banks::Walls,
        shape: Some(Shape3d::Cylinder {
            axis: [0.5 * per_metre - 0.5, 0.2 * per_metre - 0.5],
            radius: diameter as f64 / 2.0,
        }),
        jets: Vec::new(),
    });
    flow.fill(|_, y, z| (1.0, [profile(z * n + y), 0.0, 0.0]));
    let scale = 2.0 / (mean * mean * diameter as f64 * h);
    let started = std::time::Instant::now();
    let mut last = 0.0;
    loop {
        flow.advance(500);
        let drag = flow.force()[0] * scale;
        if (drag - last).abs() < 1e-5 * drag {
            break;
        }
        assert!(flow.steps() < 400_000, "no steady state");
        last = drag;
    }
    let seconds = started.elapsed().as_secs_f64();
    let [drag, lift] = [flow.force()[0] * scale, flow.force()[1] * scale];
    // Δp at mid-depth, z = 0.205 m: the density on the surface, front and back, as in two
    // dimensions; c_s² Δρ times (ū/mean)².
    let (axis_y, mid) = (
        0.2 * per_metre - 0.5,
        (0.205 * per_metre - 0.5).round() as usize,
    );
    let surface = |x: f64, outward: i64| {
        let (below, share) = (axis_y.floor() as usize, axis_y - axis_y.floor());
        let first = if outward < 0 { x.floor() } else { x.ceil() } as i64;
        let nodes: Vec<i64> = (0..3).map(|k| first + outward * k).collect();
        let mut density = 0.0;
        for (a, &xa) in nodes.iter().enumerate() {
            let mut weight = 1.0;
            for (b, &xb) in nodes.iter().enumerate() {
                if a != b {
                    weight *= (x - xb as f64) / (xa - xb) as f64;
                }
            }
            let at = |row: usize| flow.density(xa as usize, row, mid);
            density += weight * ((1.0 - share) * at(below) + share * at(below + 1));
        }
        density
    };
    let drop = (surface(0.45 * per_metre - 0.5, -1) - surface(0.55 * per_metre - 0.5, 1)) / 3.0
        * (0.2 / mean).powi(2);
    eprintln!(
        "DFG 3D-1Z at D = {diameter}, ū = {mean}: {} steps of {nx}×{n}×{n} in {seconds:.0} s \
         ({:.1} Mnode/s): C_D {drag}, C_L {lift}, Δp {drop}",
        flow.steps(),
        flow.steps() as f64 * (nx * n * n) as f64 / seconds / 1e6
    );
    [drag, lift, drop]
}

/// Teleaga & Lang's Table 3, their Ref. [3]'s values for 3D-1Z (`C_D`, `C_L`, `Δp`); Schäfer &
/// Turek's intervals, in the same table, are `6.05–6.25`, `0.008–0.010`, `0.165–0.175`. FeatFlow's
/// results page gives `C_D = 6.18533`, `C_L = 0.009401` (Braack & Richter, Comput. Fluids 35, 372
/// (2006)).
const DFG_3D1Z: [f64; 3] = [6.1853, 0.009400, 0.1707];

/// 3D-1Z at 10 nodes across the cylinder, a mean inflow of `0.025` (`225 × 41 × 41` nodes, about a
/// minute and a half). Measured: `C_D +2.8%`, the two-dimensional solver's error at this
/// resolution and inflow too; `Δp +4.9%`; `C_L +23%`: the lift is a thousandth of the drag, the
/// difference of the cylinder's two sides, and a coarse grid places it least well (the benchmark's
/// own interval for it is `±11%`). The bounds are what was measured, a little wider.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "minutes of work; runs with the heavy-tests feature"
)]
fn the_dfg_cylinder_in_three_dimensions_is_near_the_published_values() {
    let [drag, lift, drop] = dfg_3d_steady(10, 0.025);
    assert!((drag / DFG_3D1Z[0] - 1.0).abs() < 0.035, "C_D {drag}");
    assert!((lift / DFG_3D1Z[1] - 1.0).abs() < 0.3, "C_L {lift}");
    assert!((drop / DFG_3D1Z[2] - 1.0).abs() < 0.07, "Δp {drop}");
}

/// A sphere in a stream at `Re = 50`, steady and axisymmetric. Clift, Grace & Weber's
/// correlation (*Bubbles, Drops, and Particles*, Academic Press 1978), as Bhowmick, Wang, Iovieno,
/// Bagheri & Bodenschatz quote it ("Population distribution in the wake of a sphere",
/// arXiv:2008.03074, Eq. 5): `C_D = 24/Re (1 + 0.1935 Re^0.6305)` for `20 ≤ Re ≤ 260`, `1.574` at
/// `Re = 50`. Their own D3Q19 runs (a box `[−5, 20] × [−3.5, 3.5]²` diameters, 32 nodes across)
/// came within `3.5%` of it. Here a box 20 diameters long and 7 across, periodic sides, 10 nodes
/// across, a uniform inflow of `0.04`; `C_D = F/(½ρU²πD²/4)`. Measured `+5.8%` (`1.665`, three
/// and a half minutes): the coarse grid's part (`+2.8%` on the DFG cylinder at the same 10 nodes)
/// and the confinement's (the sphere's images across the periodic sides, 7 diameters away, crowd
/// the flow past it). The bound is `8%`; a finer grid and a wider box are the GPU's to run.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "minutes of work; runs with the heavy-tests feature"
)]
fn a_sphere_has_the_drag_of_clift_grace_and_weber_s_correlation() {
    let (diameter, speed, reynolds) = (10usize, 0.04, 50.0);
    let d = diameter as f64;
    let (nx, n) = (20 * diameter, 7 * diameter);
    let mut flow = GasFlow3d::new(GasSetup3d {
        nx,
        ny: n,
        nz: n,
        viscosity: speed * d / reynolds,
        smagorinsky: 0.0,
        ends: Ends3d::Open {
            inflow: vec![[speed, 0.0, 0.0]; n * n],
            outflow_density: 1.0,
            sponge: 2 * diameter,
        },
        banks: Banks::Periodic,
        lids: Banks::Periodic,
        shape: Some(Shape3d::Sphere {
            centre: [5.0 * d, n as f64 / 2.0 - 0.5, n as f64 / 2.0 - 0.5],
            radius: d / 2.0,
        }),
        jets: Vec::new(),
    });
    flow.fill(|_, _, _| (1.0, [speed, 0.0, 0.0]));
    let scale = 1.0 / (0.5 * speed * speed * PI * d * d / 4.0);
    let started = std::time::Instant::now();
    let mut last = 0.0;
    loop {
        flow.advance(500);
        let drag = flow.force()[0] * scale;
        if (drag - last).abs() < 1e-5 * drag {
            break;
        }
        assert!(flow.steps() < 200_000, "no steady state");
        last = drag;
    }
    let drag = flow.force()[0] * scale;
    let clift = 24.0 / reynolds * (1.0 + 0.1935 * reynolds.powf(0.6305));
    let side = flow.force()[1].hypot(flow.force()[2]) * scale;
    eprintln!(
        "sphere at Re {reynolds}: C_D {drag} (Clift {clift}), sideways {side}, {} steps in {:.0} s",
        flow.steps(),
        started.elapsed().as_secs_f64()
    );
    assert!(
        (drag / clift - 1.0).abs() < 0.08,
        "C_D {drag} against {clift}"
    );
    // Axisymmetric: no force across the stream.
    assert!(side < 1e-3 * drag, "sideways {side}");
}

/// The steps' tests run on one thread (`cores_to_share`), so that a step shared out is the same step
/// is held here: every node is visited once, as itself, and each band's sum is counted.
#[test]
fn a_step_shared_over_threads_visits_every_node_once_and_sums_every_band() {
    let (nx, rows) = (128, 5 * NODES_PER_THREAD / 128 + 3);
    let shared = |cores: usize| {
        let mut out = vec![0.0; nx * rows * DIRECTIONS];
        let sum = by_rows(cores, &mut out, nx, rows, |first, band| {
            for (at, value) in band.iter_mut().enumerate() {
                *value += (first * DIRECTIONS + at) as f64;
            }
            let nodes = (band.len() / DIRECTIONS) as f64;
            [nodes, 1.0, first as f64]
        });
        (out, sum)
    };
    let every: Vec<f64> = (0..nx * rows * DIRECTIONS).map(|i| i as f64).collect();
    for cores in [1, 2, 3, 5] {
        let (out, sum) = shared(cores);
        assert!(out == every, "{cores} threads missed or moved a node");
        assert_eq!(sum[0], (nx * rows) as f64, "{cores} threads");
        assert_eq!(sum[1], cores as f64, "it was not shared over {cores}");
    }
}
