//! Tests for [`crate::fluid::lattice_boltzmann`], `#[path]`-included into it.
//!
//! Exact solutions first (rest, uniform flow, a decaying shear wave, Poiseuille's parabola), then
//! the DFG cylinder benchmark of Schäfer & Turek (1996), its reference values as FeatFlow gives
//! them (wwwold.mathematik.tu-dortmund.de/~featflow, "DFG benchmark 2D-1" and "2D-2"). Every
//! setting is given in the test; nothing depends on a default.

use super::*;
use std::f64::consts::PI;

/// A gas with every setting given.
fn gas(nx: usize, ny: usize, viscosity: f64, ends: Ends, banks: Banks) -> GasSetup {
    GasSetup {
        nx,
        ny,
        viscosity,
        smagorinsky: 0.0,
        ends,
        banks,
        shape: None,
    }
}

fn speed(v: [f64; 2]) -> f64 {
    v[0].hypot(v[1])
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
            [nodes, 1.0]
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

#[test]
fn the_equilibrium_carries_the_density_velocity_and_stress_it_was_given() {
    let (density, u) = (1.07, [0.06, -0.035]);
    let eq = equilibrium(density, u);
    let (rho, v) = moments(&eq);
    assert!((rho - density).abs() < 1e-15);
    assert!((v[0] - u[0]).abs() < 1e-15 && (v[1] - u[1]).abs() < 1e-15);
    // Π^eq = ρ c_s² I + ρ u u, which the collision's Π^neq takes for granted.
    let mut stress = [0.0; 3];
    for i in 0..DIRECTIONS {
        let (cx, cy) = (VELOCITY[i][0] as f64, VELOCITY[i][1] as f64);
        stress[0] += eq[i] * cx * cx;
        stress[1] += eq[i] * cx * cy;
        stress[2] += eq[i] * cy * cy;
    }
    assert!((stress[0] - density * (1.0 / 3.0 + u[0] * u[0])).abs() < 1e-15);
    assert!((stress[1] - density * u[0] * u[1]).abs() < 1e-15);
    assert!((stress[2] - density * (1.0 / 3.0 + u[1] * u[1])).abs() < 1e-15);
}

#[test]
fn smagorinsky_s_relaxation_time_solves_hou_s_equation_and_vanishes_without_it() {
    let (tau0, q, density) = (0.53, 2.5e-5, 1.02);
    assert_eq!(relaxation_time(tau0, 0.0, q, density), tau0);
    assert_eq!(relaxation_time(tau0, 0.02, 0.0, density), tau0);
    for c in [0.0025, 0.01, 0.04] {
        let tau = relaxation_time(tau0, c, q, density);
        // Hou et al. Eq. 26: Q^½ = τ (2ρ/3) |S|, τ = τ₀ + 3C|S| (Δ = 1).
        let strain = q.sqrt() / (tau * 2.0 * density / 3.0);
        assert!((tau - (tau0 + 3.0 * c * strain)).abs() < 1e-14, "C = {c}");
        assert!(tau > tau0);
    }
    assert_eq!(relaxation_time_of(0.1), 0.8);
}

#[test]
fn a_gas_at_rest_round_a_cylinder_in_a_closed_box_stays_at_rest() {
    let mut setup = gas(40, 30, 0.05, Ends::Walls, Banks::Walls);
    setup.smagorinsky = 0.02;
    setup.shape = Some(Shape::Circle {
        centre: [17.3, 14.6],
        radius: 6.2,
    });
    let mut flow = GasFlow2d::new(setup);
    flow.advance(300);
    for y in 0..30 {
        for x in 0..40 {
            if !flow.is_solid(x, y) {
                assert!(speed(flow.velocity(x, y)) < 1e-13, "({x}, {y})");
                assert!((flow.density(x, y) - 1.0).abs() < 1e-13, "({x}, {y})");
            }
        }
    }
    assert!(speed(flow.force()) < 1e-13);
}

#[test]
fn a_closed_box_keeps_its_gas() {
    for smagorinsky in [0.0, 0.03] {
        let mut setup = gas(32, 24, 0.02, Ends::Walls, Banks::Walls);
        setup.smagorinsky = smagorinsky;
        let mut flow = GasFlow2d::new(setup);
        // A swirl and a bump of density, to give the walls something to do.
        flow.fill(|x, y| {
            let (sx, sy) = (2.0 * PI * x as f64 / 32.0, 2.0 * PI * y as f64 / 24.0);
            (
                1.0 + 0.01 * sx.cos(),
                [0.05 * sx.sin() * sy.cos(), -0.05 * sx.cos() * sy.sin()],
            )
        });
        let before = flow.mass();
        flow.advance(2000);
        assert!(
            (flow.mass() - before).abs() < 1e-11 * before,
            "C = {smagorinsky}: {} → {}",
            before,
            flow.mass()
        );
    }
}

#[test]
fn uniform_flow_round_a_periodic_box_stays_uniform() {
    let mut setup = gas(16, 12, 0.01, Ends::Periodic, Banks::Periodic);
    setup.smagorinsky = 0.02;
    let mut flow = GasFlow2d::new(setup);
    let u = [0.07, -0.03];
    flow.fill(|_, _| (1.0, u));
    flow.advance(500);
    for y in 0..12 {
        for x in 0..16 {
            let v = flow.velocity(x, y);
            assert!((v[0] - u[0]).abs() < 1e-14 && (v[1] - u[1]).abs() < 1e-14);
        }
    }
}

/// A shear wave `u_x = A sin(ky)` in a periodic box decays as `A e^{−νk²t}`: the Navier–Stokes
/// equations reduce to the heat equation for it, as its advection term `u·∇u` is zero. Returns the
/// relative error of the amplitude at `νk²t = 0.116` on a box `n` nodes high.
fn shear_wave_error(n: usize) -> f64 {
    let (viscosity, amplitude) = (0.1, 0.01);
    let k = 2.0 * PI / n as f64;
    let mut flow = GasFlow2d::new(gas(4, n, viscosity, Ends::Periodic, Banks::Periodic));
    flow.fill(|_, y| (1.0, [amplitude * (k * y as f64).sin(), 0.0]));
    let steps = 300 * (n as u64 / 32).pow(2);
    flow.advance(steps);
    let measured: f64 = (0..n)
        .map(|y| flow.velocity(0, y)[0] * (k * y as f64).sin())
        .sum::<f64>()
        * 2.0
        / n as f64;
    let exact = amplitude * (-viscosity * k * k * steps as f64).exp();
    measured / exact - 1.0
}

/// The decay is the viscosity's, and second order: the error falls about fourfold when the wave
/// has twice the nodes.
#[test]
fn a_shear_wave_decays_at_the_rate_its_viscosity_sets() {
    let (coarse, fine) = (shear_wave_error(32), shear_wave_error(64));
    eprintln!("shear wave: {coarse} at 32 nodes, {fine} at 64");
    assert!(coarse.abs() < 3e-3, "{coarse}");
    assert!(fine.abs() < coarse.abs() / 3.0, "{fine} against {coarse}");
}

/// Poiseuille flow between walls `H` apart: `u = 6ū y(H − y)/H²` for the mean velocity `ū`, and a
/// pressure falling as `dp/dx = −12ρνū/H²` (from `μ u'' = dp/dx`). Half-way bounce-back puts the
/// walls half a node outside the first and last rows, so `H = ny` and row `j` is at `y = j + 1/2`.
/// The gas is slightly compressible, denser at the inlet, so a column's own mean is what the
/// parabola is held to. Returns the largest error of the shape `u/ū` and the relative error of the
/// gradient, midway along a channel `ny` high and `3.2 ny` long, at `τ = 0.8`. The flow is slow,
/// `u_max = 0.01`: as the density falls along the channel the gas speeds up, and that acceleration,
/// `ρū ∂ū/∂x`, adds a part in `3ū²` to the gradient (half a per cent at `u_max = 0.05`, measured).
fn poiseuille_errors(ny: usize) -> (f64, f64) {
    let (nx, viscosity, u_max) = (16 * ny / 5, 0.1, 0.01);
    let h = ny as f64;
    let shape = |j: usize| {
        let y = j as f64 + 0.5;
        6.0 * y * (h - y) / (h * h)
    };
    let inflow: Vec<[f64; 2]> = (0..ny)
        .map(|j| [u_max * 2.0 / 3.0 * shape(j), 0.0])
        .collect();
    let mut flow = GasFlow2d::new(gas(
        nx,
        ny,
        viscosity,
        Ends::Open {
            inflow: inflow.clone(),
            outflow_density: 1.0,
            sponge: 0,
        },
        Banks::Walls,
    ));
    flow.fill(|_, y| (1.0, inflow[y]));
    // Three diffusion times across the channel, H²/ν: the slowest mode is down by e^{−3π²}.
    flow.advance((3.0 * h * h / viscosity) as u64);
    let x = nx / 2;
    let mean = (0..ny).map(|j| flow.velocity(x, j)[0]).sum::<f64>() / h;
    let mut worst: f64 = 0.0;
    for j in 0..ny {
        let v = flow.velocity(x, j);
        worst = worst.max((v[0] / mean - shape(j)).abs());
        assert!(v[1].abs() < 1e-4 * u_max, "row {j}: u_y = {}", v[1]);
    }
    let (x1, x2) = (x - ny / 2, x + ny / 2);
    let gradient = (flow.density(x2, ny / 2) - flow.density(x1, ny / 2)) / 3.0 / (x2 - x1) as f64;
    let exact = -12.0 * flow.density(x, ny / 2) * viscosity * mean / (h * h);
    (worst, gradient / exact - 1.0)
}

/// The parabola and the pressure gradient are the gas's viscosity's, and the walls are where
/// half-way bounce-back puts them, to second order: the errors fall about fourfold when the channel
/// has twice the nodes.
#[test]
fn poiseuille_flow_holds_its_parabola_and_its_pressure_gradient() {
    let (coarse, fine) = (poiseuille_errors(20), poiseuille_errors(40));
    eprintln!("Poiseuille: {coarse:?} at 20 rows, {fine:?} at 40");
    assert!(coarse.0 < 2e-3 && coarse.1.abs() < 1e-3, "{coarse:?}");
    assert!(fine.0 < coarse.0 / 3.0, "{fine:?} against {coarse:?}");
    assert!(
        fine.1.abs() < coarse.1.abs() / 3.0,
        "{fine:?} against {coarse:?}"
    );
}

#[test]
fn the_inlet_and_outlet_get_the_velocity_and_density_asked_of_them() {
    let ny = 10;
    let inflow: Vec<[f64; 2]> = (0..ny).map(|j| [0.04 + 0.002 * j as f64, 0.01]).collect();
    let mut flow = GasFlow2d::new(gas(
        20,
        ny,
        0.05,
        Ends::Open {
            inflow: inflow.clone(),
            outflow_density: 0.98,
            sponge: 0,
        },
        Banks::Periodic,
    ));
    flow.advance(7);
    for (j, u) in inflow.iter().enumerate() {
        let v = flow.velocity(0, j);
        assert!((v[0] - u[0]).abs() < 1e-14 && (v[1] - u[1]).abs() < 1e-14);
        assert!((flow.density(19, j) - 0.98).abs() < 1e-14);
        assert!(flow.velocity(19, j)[1].abs() < 1e-14);
    }
}

#[test]
fn a_circle_s_links_meet_it_on_its_surface() {
    let (centre, radius) = ([20.3, 15.7], 7.4);
    let mut setup = gas(40, 32, 0.05, Ends::Walls, Banks::Walls);
    setup.shape = Some(Shape::Circle { centre, radius });
    let flow = GasFlow2d::new(setup);
    assert!(!flow.links.is_empty());
    for link in &flow.links {
        let (x, y) = ((link.node % 40) as f64, (link.node / 40) as f64);
        let [cx, cy] = VELOCITY[link.toward];
        assert!(link.q > 0.0 && link.q <= 1.0);
        let hit = [x + link.q * cx as f64, y + link.q * cy as f64];
        let r = (hit[0] - centre[0]).hypot(hit[1] - centre[1]);
        assert!((r - radius).abs() < 1e-12, "{r}");
        assert!(!flow.is_solid(x as usize, y as usize));
        let wall = (y as i32 + cy) as usize * 40 + (x as i32 + cx) as usize;
        assert!(flow.solid[wall]);
    }
    // Every gas node next to the circle has its links: the circle is closed.
    for node in 0..40 * 32 {
        if flow.solid[node] {
            continue;
        }
        for (toward, &[cx, cy]) in VELOCITY.iter().enumerate().skip(1) {
            if flow.neighbour(node, cx, cy).is_some_and(|k| flow.solid[k]) {
                assert!(flow
                    .links
                    .iter()
                    .any(|l| l.node == node && l.toward == toward));
            }
        }
    }
}

/// The DFG benchmark's channel, `[0, 2.2] × [0, 0.41]` m, with the cylinder of `D = 0.1` m at
/// `(0.2, 0.2)`, at `diameter` nodes across the cylinder, a mean inflow of `mean` nodes per step and
/// Reynolds number `reynolds = ŪD/ν`. Node `(i, j)` is at `((i + 1/2)Δx, (j + 1/2)Δx)`, the walls
/// half a node beyond the first and last rows.
fn dfg_channel(diameter: usize, mean: f64, reynolds: f64) -> GasFlow2d {
    let per_metre = diameter as f64 / 0.1;
    let (nx, ny) = (
        (2.2 * per_metre).round() as usize,
        (0.41 * per_metre).round() as usize,
    );
    let h = ny as f64;
    let u_max = 1.5 * mean; // Ū = 2U/3 for the parabola.
    let parabola = |j: usize| {
        let y = j as f64 + 0.5;
        4.0 * u_max * y * (h - y) / (h * h)
    };
    let centre = 0.2 * per_metre - 0.5;
    let mut flow = GasFlow2d::new(GasSetup {
        nx,
        ny,
        viscosity: mean * diameter as f64 / reynolds,
        smagorinsky: 0.0,
        ends: Ends::Open {
            inflow: (0..ny).map(|j| [parabola(j), 0.0]).collect(),
            outflow_density: 1.0,
            // Two diameters of viscous layer before the outlet, 1.8 m downstream of the cylinder.
            sponge: 2 * diameter,
        },
        banks: Banks::Walls,
        shape: Some(Shape::Circle {
            centre: [centre, centre],
            radius: diameter as f64 / 2.0,
        }),
    });
    flow.fill(|_, y| (1.0, [parabola(y), 0.0]));
    flow
}

/// `C_D` and `C_L`: `2F/(ρŪ²D)`, the density at rest `1`.
fn coefficients(flow: &GasFlow2d, diameter: usize, mean: f64) -> [f64; 2] {
    let scale = 2.0 / (mean * mean * diameter as f64);
    [flow.force()[0] * scale, flow.force()[1] * scale]
}

/// The density at a point on the cylinder's surface on its axis, `(x, y)` in nodes: rows on either
/// side of `y` interpolated, and along `x` a parabola through the three gas nodes outward of the
/// point (`outward` is `−1` at the front, `+1` at the back) taken to it.
fn density_on_the_surface(flow: &GasFlow2d, x: f64, y: f64, outward: i64) -> f64 {
    let (below, share) = (y.floor() as usize, y - y.floor());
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
        let at = |row: usize| flow.density(xa as usize, row);
        density += weight * ((1.0 - share) * at(below) + share * at(below + 1));
    }
    density
}

/// DFG 2D-1: `U = 0.3` m/s, `Ū = 0.2` m/s, `ν = 10⁻³` m²/s, `Re = 20`, steady. Runs to steady at
/// `diameter` nodes across the cylinder and a mean inflow of `mean` nodes per step, and returns
/// `[C_D, C_L, Δp]`, `Δp = p(0.15, 0.2) − p(0.25, 0.2)` in m²/s² (`ρ = 1`).
fn dfg_steady(diameter: usize, mean: f64) -> [f64; 3] {
    let mut flow = dfg_channel(diameter, mean, 20.0);
    let mut last = 0.0;
    loop {
        flow.advance(1000);
        let drag = coefficients(&flow, diameter, mean)[0];
        if (drag - last).abs() < 1e-6 * drag {
            break;
        }
        assert!(flow.steps() < 1_000_000, "no steady state");
        last = drag;
    }
    let [drag, lift] = coefficients(&flow, diameter, mean);
    // Δp: c_s² Δρ in lattice units, times (Δx/Δt)² = (Ū/Ū_lattice)².
    let per_metre = diameter as f64 / 0.1;
    let (front, back, axis) = (
        0.15 * per_metre - 0.5,
        0.25 * per_metre - 0.5,
        0.2 * per_metre - 0.5,
    );
    let drop = (density_on_the_surface(&flow, front, axis, -1)
        - density_on_the_surface(&flow, back, axis, 1))
        / 3.0
        * (0.2 / mean).powi(2);
    eprintln!(
        "DFG 2D-1 at D = {diameter}, Ū = {mean}, after {} steps: C_D {drag}, C_L {lift}, Δp {drop}",
        flow.steps()
    );
    [drag, lift, drop]
}

/// FeatFlow's reference values for 2D-1 (Nabh 1998, spectral): `C_D`, `C_L`, `Δp`.
const DFG_2D1: [f64; 3] = [5.57953523384, 0.010618948146, 0.11752016697];

/// 2D-1 at 10 nodes across the cylinder, a mean inflow of `0.025` (`Ma ≈ 0.04`). The errors are
/// mostly the grid's. Measured at this inflow, `C_D` is `+2.8%` here, `+1.0%` at 20 nodes and
/// `+0.7%` at 40; halving the inflow at 20 nodes takes another `0.4%` off, the Mach number's part,
/// which goes as `Ū²`. `C_L` is `+6%` and `Δp` `+5.5%` here (`Δp` is read off the surface, which a
/// coarse grid places least well).
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn the_dfg_cylinder_at_reynolds_20_on_a_coarse_grid_is_near_the_published_values() {
    let [drag, lift, drop] = dfg_steady(10, 0.025);
    assert!((drag / DFG_2D1[0] - 1.0).abs() < 0.035, "C_D {drag}");
    assert!((lift / DFG_2D1[1] - 1.0).abs() < 0.1, "C_L {lift}");
    assert!((drop / DFG_2D1[2] - 1.0).abs() < 0.07, "Δp {drop}");
}

/// 2D-1 at 20 nodes across the cylinder and a mean inflow of `0.0125` (`Ma ≈ 0.02`). Minutes of work.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "minutes of work; runs with the heavy-tests feature"
)]
fn the_dfg_cylinder_at_reynolds_20_has_the_published_drag_lift_and_pressure_drop() {
    let [drag, lift, drop] = dfg_steady(20, 0.0125);
    assert!((drag / DFG_2D1[0] - 1.0).abs() < 0.01, "C_D {drag}");
    assert!((lift / DFG_2D1[1] - 1.0).abs() < 0.03, "C_L {lift}");
    assert!((drop / DFG_2D1[2] - 1.0).abs() < 0.02, "Δp {drop}");
}

/// DFG 2D-2: `U = 1.5` m/s, `Ū = 1` m/s, `Re = 100`: the wake sheds vortices. FeatFlow gives no single
/// reference; its finest run (level 6, time step 1/200) has `C_D max 3.2200`, `C_L max 0.9859`,
/// `St = Df/Ū = 0.30188`. At 20 nodes across and a mean inflow of `0.025` (`τ = 0.515`, which the
/// layer before the outlet keeps stable); measured `+1.3%`, `−2.3%` and `+0.2%`. Minutes of work, so
/// it runs with `heavy-tests` only.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "minutes of work; runs with the heavy-tests feature"
)]
fn the_dfg_cylinder_at_reynolds_100_sheds_at_the_published_frequency() {
    let (diameter, mean) = (20, 0.025);
    let mut flow = dfg_channel(diameter, mean, 100.0);
    // Let the shedding start and settle: about 9 passes of the gas through the channel.
    flow.advance(160_000);
    let (mut drag_max, mut lift_max) = (f64::MIN, f64::MIN);
    let mut crossings = Vec::new();
    let mut previous = coefficients(&flow, diameter, mean)[1];
    for _ in 0..20_000 {
        flow.step();
        let [drag, lift] = coefficients(&flow, diameter, mean);
        drag_max = drag_max.max(drag);
        lift_max = lift_max.max(lift);
        if previous < 0.0 && lift >= 0.0 {
            // Where the lift rises through zero, between steps.
            crossings.push(flow.steps() as f64 - lift / (lift - previous));
        }
        previous = lift;
    }
    let periods = crossings.len() - 1;
    let period = (crossings[periods] - crossings[0]) / periods as f64;
    let strouhal = diameter as f64 / period / mean;
    eprintln!("DFG 2D-2: C_D max {drag_max}, C_L max {lift_max}, St {strouhal}");
    assert!((drag_max / 3.2200 - 1.0).abs() < 0.02, "C_D max {drag_max}");
    assert!((lift_max / 0.9859 - 1.0).abs() < 0.04, "C_L max {lift_max}");
    assert!((strouhal / 0.30188 - 1.0).abs() < 0.01, "St {strouhal}");
}

#[test]
fn the_layer_before_the_outlet_rises_smoothly_from_the_gas_s_own_relaxation_time_to_one() {
    let tau0 = 0.515;
    assert_eq!(sponge_relaxation_time(tau0, 0.0), tau0);
    assert!((sponge_relaxation_time(tau0, 1.0) - 1.0).abs() < 1e-15);
    assert!((sponge_relaxation_time(tau0, 0.5) - (tau0 + 1.0) / 2.0).abs() < 1e-15);
    let mut last = tau0;
    for k in 1..=100 {
        let tau = sponge_relaxation_time(tau0, k as f64 / 100.0);
        assert!(tau >= last);
        last = tau;
    }
    // A gas more viscous than the layer is left alone.
    assert_eq!(sponge_relaxation_time(1.4, 0.7), 1.4);
    // The grid takes it column by column, ending at the outlet.
    let flow = GasFlow2d::new(gas(
        12,
        5,
        0.005,
        Ends::Open {
            inflow: vec![[0.02, 0.0]; 5],
            outflow_density: 1.0,
            sponge: 4,
        },
        Banks::Walls,
    ));
    assert!(flow.column_tau[..8].iter().all(|&tau| tau == tau0));
    assert!((flow.column_tau[11] - 1.0).abs() < 1e-15);
    assert!((flow.column_tau[9] - sponge_relaxation_time(tau0, 0.5)).abs() < 1e-15);
}

/// The DFG channel at `Re = 2000` (10 nodes across, a mean inflow of `0.05`, `τ ≈ 0.50075`), with
/// Smagorinsky's constant `c`: the largest speed anywhere after `steps` steps, or infinity once
/// the gas has blown up.
fn fastest_after(c: f64, steps: u64) -> f64 {
    let (diameter, mean) = (10, 0.05);
    let mut flow = dfg_channel(diameter, mean, 2000.0);
    flow.smagorinsky = c;
    for _ in 0..steps / 500 {
        flow.advance(500);
        let fastest = (0..flow.ny())
            .flat_map(|y| (0..flow.nx()).map(move |x| (x, y)))
            .map(|(x, y)| speed(flow.velocity(x, y)))
            .fold(0.0, f64::max);
        if !fastest.is_finite() || fastest > 1.0 {
            return f64::INFINITY;
        }
    }
    (0..flow.ny())
        .flat_map(|y| (0..flow.nx()).map(move |x| (x, y)))
        .map(|(x, y)| speed(flow.velocity(x, y)))
        .fold(0.0, f64::max)
}

/// Smagorinsky's model in a flow, where it is for: a wake under-resolved by far. Hou et al. ran
/// `C` from `0.0025` to `0.04` in their cavity and give no value for this flow, so the test
/// checks behaviour, not a number: without the model the gas blows up; with `C = 0.02` it stays
/// a wind (its fastest speed under four times the mean inflow; measured 2.7 times).
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "a minute of work; runs with the heavy-tests feature"
)]
fn smagorinsky_s_model_keeps_an_under_resolved_wake_from_blowing_up() {
    let steps = 20_000;
    let plain = fastest_after(0.0, steps);
    let modelled = fastest_after(0.02, steps);
    eprintln!("Re 2000: fastest {plain} without the model, {modelled} with C = 0.02");
    assert!(plain.is_infinite(), "without the model: {plain}");
    assert!(modelled < 4.0 * 0.05, "with it: {modelled}");
}

/// At a resolved Reynolds number the model must hardly matter: at `Re = 20` on 10 nodes across,
/// `C = 0.02` changes the drag by much less than the grid's own error there (`+2.8%`): measured
/// `+0.7%`.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "a minute of work; runs with the heavy-tests feature"
)]
fn smagorinsky_s_model_hardly_changes_a_resolved_flow() {
    let (diameter, mean) = (10, 0.025);
    let drag_with = |c: f64| {
        let mut flow = dfg_channel(diameter, mean, 20.0);
        flow.smagorinsky = c;
        let mut last = 0.0;
        loop {
            flow.advance(1000);
            let drag = coefficients(&flow, diameter, mean)[0];
            if (drag - last).abs() < 1e-6 * drag {
                return drag;
            }
            last = drag;
        }
    };
    let (plain, modelled) = (drag_with(0.0), drag_with(0.02));
    eprintln!("Re 20: C_D {plain} without the model, {modelled} with C = 0.02");
    assert!(modelled >= plain, "an eddy viscosity adds drag");
    assert!(
        (modelled / plain - 1.0) < 0.01,
        "{modelled} against {plain}"
    );
}
