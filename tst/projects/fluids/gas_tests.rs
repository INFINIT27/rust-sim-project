//! Tests for [`crate::projects::fluids::gas`], `#[path]`-included into it. Every run here is
//! written out in [`settings`], not taken from the shipped defaults.

use super::*;
use crate::fluid::gas_mesh::ModelMaterial;

/// Air at `20 °C` and sea-level pressure, `0.3 m/s` past a `1 cm` cylinder, `10` nodes across it,
/// in a box `12 × 6 × 2` diameters, open sides.
fn settings(shape: GasShapeKind) -> GasSettings {
    GasSettings {
        temperature_c: 20.0,
        pressure_pa: 101_325.0,
        wind_m_s: 0.3,
        shape,
        size_m: 0.01,
        cells_across: 10.0,
        box_sizes: [12.0, 6.0, 2.0],
        upstream_sizes: 3.0,
        tunnel_walls: false,
        wing_naca: "2412".to_string(),
        wing_angle_deg: 5.0,
        wing_span_sizes: 3.0,
        car_slant_deg: 30.0,
        pitch_deg: 4.0,
        exhaust_winds: 2.5,
        model_file: String::new(),
        model_nose: "-x".to_string(),
        model_up: "z".to_string(),
        model_on_ground: false,
        lattice_speed: 0.04,
        smagorinsky: 0.01,
        sponge_sizes: 1.5,
        steps_per_frame: 8,
        smoke: 1000,
        flow_lines: 12,
        show_smoke: true,
        show_flow_lines: true,
        average_flow_lines: true,
        show_slice: true,
        slice: SliceQuantity::Speed,
        slice_height: 0.5,
        camera_speed_m_s: 0.05,
    }
}

#[test]
fn naca_digits_are_camber_its_place_and_thickness() {
    assert_eq!(naca_digits("2412"), Some([0.02, 0.4, 0.12]));
    assert_eq!(naca_digits("0012"), Some([0.0, 0.0, 0.12]));
    assert_eq!(naca_digits("241"), None);
    assert_eq!(naca_digits("24a2"), None);
    // Camber with nowhere to be highest, and no thickness, are no sections.
    assert_eq!(naca_digits("2012"), None);
    assert_eq!(naca_digits("2400"), None);
}

#[test]
fn the_lattice_has_the_air_s_reynolds_number_and_its_forces_are_newtons() {
    let s = settings(GasShapeKind::Cylinder);
    let run = build_gas(&s);
    // The Reynolds number by the air's viscosity, and the lattice's viscosity that gives it.
    let nu = run.air.kinematic_viscosity_m2_s;
    assert!((run.reynolds - 0.3 * 0.01 / nu).abs() < 1e-9);
    assert!((run.setup.viscosity - 0.04 * 10.0 / run.reynolds).abs() < 1e-15);
    // A node is a tenth of the cylinder, a step makes 0.04 nodes the wind's 0.3 m/s.
    assert!((run.units.cell_m - 1e-3).abs() < 1e-15);
    assert!((run.units.speed_m_s(0.04) - 0.3).abs() < 1e-12);
    // A force's coefficient is the same in either unit.
    let lattice_force = 0.7;
    let area_m2 = run.reference_area_nodes * run.units.cell_m.powi(2);
    let newtons = run.units.force_n(lattice_force);
    let physical = newtons / (0.5 * run.air.density_kg_m3 * 0.3 * 0.3 * area_m2);
    assert!((run.coefficient(lattice_force) - physical).abs() < 1e-12);
    // The pressure of a lattice density: `c_s² Δρ` in the lattice's units.
    let dp = run.units.pressure_pa(1.01);
    let lattice_dp = 0.01 / 3.0;
    let scale = run.air.density_kg_m3 * (run.units.speed_m_s(1.0)).powi(2);
    assert!((dp - lattice_dp * scale).abs() < 1e-12 * scale);
    // Air's own Mach number at 0.3 m/s is tiny.
    assert!((run.mach - 0.3 / run.air.sound_speed_m_s).abs() < 1e-15);
}

#[test]
fn each_shape_stands_where_the_settings_put_it() {
    let cylinder = build_gas(&settings(GasShapeKind::Cylinder));
    assert_eq!(
        [cylinder.setup.nx, cylinder.setup.ny, cylinder.setup.nz],
        [120, 60, 20]
    );
    assert_eq!(cylinder.setup.banks, Banks::Periodic);
    assert_eq!(cylinder.setup.lids, Banks::Periodic);
    assert_eq!(cylinder.lift_axis, 1);
    assert_eq!(
        cylinder.setup.shape,
        Some(Shape3d::Cylinder {
            axis: [30.0, 29.5],
            radius: 5.0
        })
    );
    // Its frontal area is its diameter by the box's height.
    assert_eq!(cylinder.reference_area_nodes, 200.0);

    // The car stands on the floor, half a node below the first row, at its clearance.
    let mut car_settings = settings(GasShapeKind::Car);
    car_settings.cells_across = 40.0;
    car_settings.box_sizes = [12.0, 6.0, 2.0];
    let car = build_gas(&car_settings);
    assert_eq!(car.setup.lids, Banks::Walls);
    assert_eq!(car.lift_axis, 2);
    let shape = car.setup.shape.unwrap();
    let (low, high) = car.drawn.bounds();
    let under = -0.5 + AHMED_CLEARANCE * 40.0;
    assert!(
        (low[2] + 0.5).abs() < 1e-4,
        "its stilts' feet at {}",
        low[2]
    );
    assert!((high[0] - low[0] - 40.0).abs() < 1e-4);
    let middle = [120.0, 119.5];
    assert!(shape.contains([middle[0], middle[1], under + 1.0]));
    assert!(!shape.contains([middle[0], middle[1], under - 0.3]));

    // A wing three chords wide is finite; as wide as the open box, endless.
    let wing = build_gas(&settings(GasShapeKind::Wing));
    let Some(Shape3d::Wing { span, chord, .. }) = wing.setup.shape else {
        panic!("not a wing");
    };
    assert_eq!((span, chord), (30.0, 10.0));
    assert_eq!(wing.reference_area_nodes, 300.0);
    let mut endless = settings(GasShapeKind::Wing);
    endless.wing_span_sizes = 6.0;
    let Some(Shape3d::Wing { span, .. }) = build_gas(&endless).setup.shape else {
        panic!("not a wing");
    };
    assert!(span.is_infinite());
}

#[test]
fn settings_that_cannot_run_are_refused() {
    assert_eq!(settings(GasShapeKind::Cylinder).check(), Ok(()));
    let refused = |edit: fn(&mut GasSettings)| {
        let mut s = settings(GasShapeKind::Sphere);
        s.box_sizes[2] = 3.0;
        assert_eq!(s.check(), Ok(()));
        edit(&mut s);
        s.check().unwrap_err()
    };
    assert!(refused(|s| s.wing_naca = "12".into()).contains("wing_naca"));
    assert!(refused(|s| s.cells_across = 128.0).contains("nodes"));
    assert!(refused(|s| s.box_sizes[2] = 1.0).contains("height"));
    assert!(refused(|s| s.upstream_sizes = 11.5).contains("upstream_sizes"));
    assert!(refused(|s| s.lattice_speed = 0.3).contains("lattice_speed"));
    assert!(refused(|s| s.steps_per_frame = 0).contains("steps_per_frame"));
}

/// A record of `n` samples: a sine of `per_sample` cycles a sample and amplitude `swing` on a
/// mean, and uniform noise of half-width `noise` from a fixed linear congruential sequence.
fn noisy_sine(n: usize, per_sample: f64, swing: f64, noise: f64) -> Vec<f64> {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    (0..n)
        .map(|k| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let uniform = (state >> 11) as f64 / (1u64 << 53) as f64;
            0.4 + swing * (std::f64::consts::TAU * per_sample * k as f64 + 0.3).sin()
                + noise * (2.0 * uniform - 1.0)
        })
        .collect()
}

#[test]
fn a_sine_s_frequency_is_found_from_its_spectrum() {
    let per_sample = 1.0 / 37.3;
    let lift = noisy_sine(1000, per_sample, 1.0, 0.0);
    let found = shedding_frequency(&lift, 0.5).unwrap();
    assert!((found / per_sample - 1.0).abs() < 2e-3, "{found}");
    // Under two periods: none.
    assert_eq!(shedding_frequency(&lift[..60], 0.5), None);
    // Above the highest frequency searched: none.
    assert_eq!(shedding_frequency(&lift, 0.5 * per_sample), None);
}

/// Sound waves ripple a lattice's forces: a ripple a fifth of the swing, eleven times as fast,
/// is not taken for the shedding.
#[test]
fn a_ripple_on_the_lift_is_not_counted_as_shedding() {
    let per_sample = 1.0 / 400.0;
    let lift: Vec<f64> = (0..8000)
        .map(|k| {
            let phase = std::f64::consts::TAU * per_sample * k as f64;
            phase.sin() + 0.2 * (11.0 * phase + 0.7).sin()
        })
        .collect();
    let found = shedding_frequency(&lift, 0.5).unwrap();
    assert!((found / per_sample - 1.0).abs() < 5e-3, "{found}");
}

/// A turbulent wake's lift: a street's sine under noise three times its swing, which crosses the
/// mean many times a period, is still found, and blocks of a long record keep its frequency.
/// Noise alone has no frequency.
#[test]
fn shedding_is_found_under_noise_and_noise_alone_has_none() {
    let per_sample = 1.0 / 1650.0;
    let lift = noisy_sine(40_000, per_sample, 1.0, 3.0);
    let found = shedding_frequency(&lift, 1.0 / 444.0).unwrap();
    assert!((found / per_sample - 1.0).abs() < 2e-2, "{found}");
    assert_eq!(
        shedding_frequency(&noisy_sine(40_000, per_sample, 0.0, 3.0), 1.0 / 444.0),
        None
    );
}

#[test]
fn roshko_s_strouhal_numbers_are_his_fits() {
    assert!((roshko_strouhal(100.0).unwrap() - 0.212 * (1.0 - 0.212)).abs() < 1e-15);
    assert!((roshko_strouhal(1000.0).unwrap() - 0.212 * (1.0 - 0.0127)).abs() < 1e-15);
    assert_eq!(roshko_strouhal(200.0), None);
    assert_eq!(roshko_strouhal(30.0), None);
}

/// The cylinder on the GPU sheds at Roshko's Strouhal number. A slab three nodes thick and
/// periodic along the cylinder (a section in two dimensions), at `Re = 100`, `24` nodes across,
/// in a box `30 × 20` diameters with periodic sides, no Smagorinsky model, for `120 000` steps;
/// the frequency from the side force's crossings over the last `60 000`.
///
/// Measured: `St = 0.1710` against Roshko's `0.1671` (`+2.3 %`), `C_D = 1.410`. How it converges
/// (each over the second half of its run): `16` nodes in a box `8` wide, `0.1822`, `C_D 1.551`
/// (the periodic sides are a row of cylinders `8` apart, which crowd the street); `20` wide,
/// `0.1789`, `C_D 1.422`; `24` nodes, as here. Smagorinsky's `C = 0.02` raises it to `0.1952` at
/// `16` nodes: at this resolution the model adds viscosity in the shear layers that shed. The
/// start-up must be left out: over the last `24 000` of `40 000` steps it read `0.2186`.
///
/// The survey's figures were measured before the GPU's periodic wrap was mended (see `wrap` in
/// `lattice_boltzmann.wgsl`), which took the row past the edge from the wrong row in a box not a
/// power of two nodes wide: the `8`-wide boxes (`128` nodes) were untouched, the `20`-wide one
/// (`320`) not. This test's own figures are from after it (before, `0.1716` and `1.415`).
#[cfg(feature = "gpu-tests")]
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "a long GPU run; runs with the heavy-tests feature"
)]
fn the_cylinder_sheds_at_roshko_s_strouhal_number() {
    use crate::compute::device::GpuDevice;
    use crate::compute::lattice_boltzmann::GpuGas;
    use crate::fluid::gas_twin::GasTwin;
    use crate::fluid::lattice_boltzmann_3d::GasLayout;

    let mut s = settings(GasShapeKind::Cylinder);
    s.cells_across = 24.0;
    s.box_sizes = [30.0, 20.0, 3.0 / 24.0];
    s.upstream_sizes = 8.0;
    s.lattice_speed = 0.05;
    s.smagorinsky = 0.0;
    s.sponge_sizes = 2.0;
    // Re = 100 from the air's own viscosity.
    let nu = crate::fluid::air::kinematic_viscosity_m2_s(s.pressure_pa, s.temperature_k());
    s.wind_m_s = 100.0 * nu / s.size_m;
    s.check().unwrap();
    let run = build_gas(&s);
    assert!((run.reynolds - 100.0).abs() < 1e-9);
    let mut twin = GasTwin::new(&GasLayout::new(&run.setup));
    twin.fill(|x, y, z| (1.0, run.initial_velocity(x, y, z)));
    let gpu = GpuDevice::request().expect("no GPU found: this test needs one");
    let mut gas = GpuGas::new(gpu, &twin, 250);
    let mut side = Vec::new();
    let mut drag = Vec::new();
    for _ in 0..480 {
        for force in gas.advance(250) {
            side.push(f64::from(force[1]));
            drag.push(f64::from(force[0]));
        }
    }
    let settled = &side[40_000..];
    let per_step = shedding_frequency(settled, 0.01).expect("it does not shed");
    let strouhal = run.strouhal(per_step);
    let roshko = roshko_strouhal(100.0).unwrap();
    let mean_drag = drag[40_000..].iter().sum::<f64>() / settled.len() as f64;
    eprintln!(
        "cylinder at Re 100 on the GPU: St {strouhal:.4} against Roshko's {roshko:.4}, C_D {:.3}",
        run.coefficient(mean_drag)
    );
    assert!((strouhal / roshko - 1.0).abs() < 0.05, "St {strouhal}");
}

#[test]
fn every_shape_s_fit_holds_it_where_it_should_stand() {
    for kind in GasShapeKind::ALL {
        if kind == GasShapeKind::Model {
            continue;
        }
        let mut s = settings(kind);
        let fit = kind.fit();
        s.box_sizes = fit.box_sizes;
        s.upstream_sizes = fit.upstream_sizes;
        s.cells_across = fit.cells_across;
        s.pitch_deg = 0.0;
        assert_eq!(s.check(), Ok(()), "{kind:?}");
        let run = build_gas(&s);
        let (low, high) = run.drawn.bounds();
        let [nx, ny, nz] = s.nodes();
        assert!(
            low[0] > 0.0 && high[0] < nx as f64 - 1.0,
            "{kind:?} along the wind"
        );
        assert!(
            low[1] > -0.5 - 1e-3 && high[1] < ny as f64 - 0.5 + 1e-3,
            "{kind:?} across"
        );
        if s.on_ground() {
            assert_eq!(run.setup.lids, Banks::Walls, "{kind:?}");
            assert!((low[2] + 0.5).abs() < 1e-3, "{kind:?} on the floor");
        }
        assert!(high[2] < nz as f64 - 0.5 + 1e-3, "{kind:?} under the lid");
        assert!(run.reference_area_nodes > 0.0, "{kind:?}");
    }
    // The building's frontal area is its breadth by its height; the deck's its depth by the box.
    let mut s = settings(GasShapeKind::Building);
    s.box_sizes = [6.0, 2.0, 2.0];
    s.upstream_sizes = 2.0;
    let run = build_gas(&s);
    assert!((run.reference_area_nodes - 0.25 * 100.0).abs() < 1e-9);
    let mut s = settings(GasShapeKind::Bridge);
    s.box_sizes = [30.0, 10.0, 3.0];
    s.upstream_sizes = 8.0;
    assert_eq!(build_gas(&s).reference_area_nodes, 10.0 * 30.0);
}

#[test]
fn a_box_too_small_for_a_shape_is_refused_by_its_extent() {
    // The rocket is a size long: half a size of gas before it, and its box four sizes long.
    let mut s = settings(GasShapeKind::Rocket);
    s.box_sizes = [4.0, 0.6, 0.6];
    s.upstream_sizes = 1.0;
    s.pitch_deg = 0.0;
    assert_eq!(s.check(), Ok(()));
    s.upstream_sizes = 0.9;
    assert!(s.check().unwrap_err().contains("upstream_sizes"));
    // Pitched up, it needs more height than its fit gives.
    s.upstream_sizes = 1.2;
    s.pitch_deg = 20.0;
    assert!(s.check().unwrap_err().contains("height"));
    // The building is a size tall: its box twice that.
    let mut s = settings(GasShapeKind::Building);
    s.box_sizes = [6.0, 2.0, 1.5];
    s.upstream_sizes = 2.0;
    assert!(s.check().unwrap_err().contains("height"));
}

#[test]
fn a_pitched_body_turns_its_nose_up() {
    let mut s = settings(GasShapeKind::Rocket);
    s.box_sizes = [4.0, 0.6, 1.0];
    s.upstream_sizes = 1.2;
    s.cells_across = 40.0;
    s.pitch_deg = 15.0;
    assert_eq!(s.check(), Ok(()));
    let shape = build_gas(&s).setup.shape.unwrap();
    let (low, high) = shape.bounds();
    // The inside points highest up lie ahead of those lowest down.
    let mut inside = Vec::new();
    for i in 0..80 {
        for k in 0..40 {
            let p = [
                low[0] + (high[0] - low[0]) * i as f64 / 79.0,
                0.5 * (low[1] + high[1]),
                low[2] + (high[2] - low[2]) * k as f64 / 39.0,
            ];
            if shape.contains(p) {
                inside.push(p);
            }
        }
    }
    let top = inside
        .iter()
        .map(|p| p[2])
        .fold(f64::NEG_INFINITY, f64::max);
    let bottom = inside.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    let mean_x = |near: f64| {
        let near: Vec<f64> = inside
            .iter()
            .filter(|p| (p[2] - near).abs() < 1.0)
            .map(|p| p[0])
            .collect();
        near.iter().sum::<f64>() / near.len() as f64
    };
    assert!(mean_x(top) < mean_x(bottom));
}

/// An ASCII STL of the box from `low` to `high`.
fn box_stl(low: [f64; 3], high: [f64; 3]) -> String {
    let corner = |i: usize| {
        [
            if i & 1 == 0 { low[0] } else { high[0] },
            if i & 2 == 0 { low[1] } else { high[1] },
            if i & 4 == 0 { low[2] } else { high[2] },
        ]
    };
    let faces = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let mut text = String::from("solid box\n");
    for f in faces {
        for t in [[f[0], f[1], f[2]], [f[0], f[2], f[3]]] {
            text.push_str("facet normal 0 0 0\nouter loop\n");
            for i in t {
                let c = corner(i);
                text.push_str(&format!("vertex {} {} {}\n", c[0], c[1], c[2]));
            }
            text.push_str("endloop\nendfacet\n");
        }
    }
    text + "endsolid box\n"
}

#[test]
fn a_model_file_is_turned_scaled_and_stood_on_the_floor() {
    let dir = std::env::temp_dir().join(format!("gas_model_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // Two long, a half high along its y, one wide along its z: a y-up model, nose to -x.
    let path = dir.join("brick.stl");
    std::fs::write(&path, box_stl([0.0, 0.0, 0.0], [2.0, 0.5, 1.0])).unwrap();
    let mut s = settings(GasShapeKind::Model);
    s.model_file = path.to_string_lossy().into_owned();
    s.model_nose = "-x".to_string();
    s.model_up = "y".to_string();
    s.model_on_ground = true;
    s.cells_across = 16.0;
    s.box_sizes = [6.0, 2.0, 2.0];
    s.upstream_sizes = 2.0;
    assert_eq!(s.extent(), Ok([1.0, 0.5, 0.25]));
    assert_eq!(s.check(), Ok(()));
    let run = build_gas(&s);
    assert_eq!(run.setup.lids, Banks::Walls);
    let shape = run.setup.shape.clone().unwrap();
    let (low, high) = shape.bounds();
    let size: [f64; 3] = std::array::from_fn(|a| high[a] - low[a]);
    for (got, want) in size.iter().zip([16.0, 8.0, 4.0]) {
        assert!((got - want).abs() < 1e-9, "{size:?}");
    }
    assert!((low[2] + 0.5).abs() < 1e-9, "its foot at {}", low[2]);
    assert!(shape.contains(run.centre));
    // Its frontal area, 8 nodes wide and 4 high.
    assert!(
        (run.reference_area_nodes / 32.0 - 1.0).abs() < 0.01,
        "{}",
        run.reference_area_nodes
    );
    // Axes that are not square, or no file, are refused by name.
    s.model_up = "-x".to_string();
    assert!(s.check().unwrap_err().contains("square"));
    s.model_up = "y".to_string();
    s.model_file = dir.join("missing.stl").to_string_lossy().into_owned();
    assert!(s.check().unwrap_err().contains("cannot read"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Settings for `kind` with its own fit, unpitched, the car's slant as published.
fn fitted(kind: GasShapeKind) -> GasSettings {
    let mut s = settings(kind);
    let fit = kind.fit();
    s.box_sizes = fit.box_sizes;
    s.upstream_sizes = fit.upstream_sizes;
    s.cells_across = fit.cells_across;
    s.pitch_deg = 0.0;
    s.car_slant_deg = 25.0;
    s
}

#[test]
fn every_shipped_model_is_closed_and_wound_outwards() {
    for kind in GasShapeKind::ALL {
        if kind == GasShapeKind::Model {
            continue;
        }
        let model = settings(kind).model().unwrap();
        let triangles = model.placed_triangles();
        assert!(crate::fluid::gas_mesh::is_closed(&triangles), "{kind:?}");
        let volume: f64 = triangles
            .iter()
            .map(|[a, b, c]| {
                a[0] * (b[1] * c[2] - b[2] * c[1])
                    + a[1] * (b[2] * c[0] - b[0] * c[2])
                    + a[2] * (b[0] * c[1] - b[1] * c[0])
            })
            .sum();
        assert!(volume > 0.0, "{kind:?}");
        assert!(
            model
                .materials
                .iter()
                .all(|m| *m != ModelMaterial::plain(&m.name)),
            "{kind:?} has a material its library does not describe"
        );
    }
}

#[test]
fn a_model_drawn_for_a_formula_lies_on_its_surface() {
    // The wing cambered and tilted, its span finite; the rest as they come.
    for (kind, off) in [
        (GasShapeKind::Cylinder, 1e-3),
        (GasShapeKind::Sphere, 1e-3),
        (GasShapeKind::Block, 1e-3),
        (GasShapeKind::Wing, 2e-2),
        (GasShapeKind::Building, 1e-3),
        (GasShapeKind::Bridge, 1e-3),
    ] {
        let mut s = fitted(kind);
        s.cells_across = 20.0;
        s.wing_naca = "4412".to_string();
        s.wing_angle_deg = 8.0;
        s.wing_span_sizes = 1.0;
        let run = build_gas(&s);
        let shape = run.setup.shape.as_ref().unwrap();
        for &c in &run.drawn.corners {
            let d = shape.distance(c);
            // The cylinder's and the deck's ends are the box's, and their middles inside.
            let end = (c[2] + 0.5).min(run.setup.nz as f64 - 0.5 - c[2]).abs() < 1e-3;
            let through = matches!(kind, GasShapeKind::Cylinder | GasShapeKind::Bridge) && end;
            assert!(d < off && (through || d > -off), "{kind:?}: {d} at {c:?}");
        }
        // And its volume's extent is the formula's.
        let (low, high) = run.drawn.bounds();
        let (from, to) = shape.bounds();
        if kind != GasShapeKind::Wing {
            for a in 0..2 {
                assert!((low[a] - from[a]).abs() < 1e-3 && (high[a] - to[a]).abs() < 1e-3);
            }
        }
    }
}

#[test]
fn ahmed_s_body_has_its_published_proportions_at_any_slant() {
    let mm = 128.0 / 1044.0;
    for degrees in [0.0_f64, 12.5, 25.0, 35.0] {
        let mut s = fitted(GasShapeKind::Car);
        s.box_sizes = [4.0, 1.0, 1.0];
        s.upstream_sizes = 1.5;
        s.cells_across = 128.0;
        s.car_slant_deg = degrees;
        let run = build_gas(&s);
        let (low, high) = run.drawn.bounds();
        assert!((high[0] - low[0] - 1044.0 * mm).abs() < 1e-3);
        assert!((high[1] - low[1] - 389.0 * mm).abs() < 1e-3);
        assert!((high[2] - low[2] - 338.0 * mm).abs() < 1e-3);
        let shape = run.setup.shape.as_ref().unwrap();
        let (sin, cos) = degrees.to_radians().sin_cos();
        // `along` back from the nose and `up` from the floor, in millimetres, in the mid-plane.
        let inside = |along: f64, up: f64| {
            shape.contains([low[0] + along * mm, run.centre[1], low[2] + up * mm])
        };
        // The roof runs to the slant's edge, `222 mm` along it from the back's top.
        let (edge, top) = (1044.0 - 222.0 * cos, 338.0 - 222.0 * sin);
        assert!(inside(edge - 10.0, 330.0) && !inside(edge - 10.0, 346.0));
        assert!(inside(1036.0, top - 10.0) && !inside(1036.0, top + 12.0));
        // Half way down the slant, just under it and just over.
        let (x, z) = (1044.0 - 111.0 * cos, 338.0 - 111.0 * sin);
        assert!(inside(x - 8.0 * sin, z - 8.0 * cos) && !inside(x + 8.0 * sin, z + 8.0 * cos));
        // Clear of the ground, its nose rounded.
        assert!(!inside(500.0, 40.0) && inside(500.0, 60.0));
        assert!(!inside(8.0, 330.0) && inside(8.0, 194.0));
    }
}

#[test]
fn the_airliner_s_wing_is_the_crm_s_and_the_turbine_s_rotor_nrel_s() {
    let model = settings(GasShapeKind::Airliner).model().unwrap();
    // Vassberg et al., Table 2: `(yle, xle, zle, chord, twist)` in inches and degrees.
    for (y, lead, rise, chord, twist) in [
        (
            289.188_f64,
            1120.128_f64,
            177.912_f64,
            366.996_f64,
            2.2419_f64,
        ),
        (578.377, 1340.329, 188.389, 248.973, -0.6782),
        (867.565, 1560.544, 217.084, 178.186, -1.8158),
    ] {
        let section: Vec<[f64; 3]> = model
            .corners
            .iter()
            .copied()
            // The wing's own corners, below the cabin and clear of the tail.
            .filter(|c| (c[1] - y).abs() < 1e-2 && c[0] < 1950.0 && c[2] < 260.0)
            .collect();
        assert!(section.len() >= 60, "{} corners at {y}", section.len());
        let reach =
            |pick: fn(f64, f64) -> f64, from: f64| section.iter().map(|c| c[0]).fold(from, pick);
        let (front, back) = (
            reach(f64::min, f64::INFINITY),
            reach(f64::max, f64::NEG_INFINITY),
        );
        assert!((front - lead).abs() < 0.01 * chord, "{front} at {y}");
        let along = chord * twist.to_radians().cos();
        assert!((back - front - along).abs() < 0.01 * chord, "{back} at {y}");
        let middle = section.iter().map(|c| c[2]).sum::<f64>() / section.len() as f64;
        assert!((middle - rise).abs() < 0.05 * chord, "{middle} at {y}");
    }
    let (low, high) = model.bounds();
    assert!((high[1] - low[1] - CRM_SPAN_IN).abs() < 0.1);

    // One blade up: its tip `63 m` along a blade coned `2.5°` upwind of a rotor plane tilted `5°`,
    // from a hub `90 m` up (`87.6 + 1.96256 + 5.01910 sin 5°`; NREL's Table 1-1 has `90`).
    let (_, high) = settings(GasShapeKind::Turbine).model().unwrap().bounds();
    let hub = 87.6 + 1.96256 + 5.01910 * 5f64.to_radians().sin();
    let tip = hub + 63.0 * 2.5f64.to_radians().cos();
    assert!((high[2] - tip).abs() < 0.1, "{} against {tip}", high[2]);
}

/// The Saturn V is as long as NASA's table says (SP-4029, "Launch Vehicle/Spacecraft Key Facts",
/// total vehicle height: `363.013` ft), and its fins reach where MSFC's Air Load Manual puts their
/// tips (NASA TP-3615, Figure 42: `0.9500` calibres of `396` in from the axis).
#[test]
fn the_rocket_has_the_saturn_v_s_length_and_fins() {
    let (low, high) = settings(GasShapeKind::Rocket).model().unwrap().bounds();
    let length = high[0] - low[0];
    assert!((length - 363.013 * 12.0).abs() < 1.0, "{length} in");
    assert!((length / 396.0 - ROCKET_FINENESS).abs() < 1e-3);
    for axis in [1, 2] {
        assert!((high[axis] - 0.95 * 396.0).abs() < 0.1 && (low[axis] + 0.95 * 396.0).abs() < 0.1);
    }
}

/// The rocket's engines blow aft from the model's five nozzle exits, turn with its pitch, and are off
/// at `0`; no other shape has any; and a jet too fast for the lattice is refused by name.
#[test]
fn the_rocket_s_engines_blow_from_its_nozzles() {
    let mut s = settings(GasShapeKind::Rocket);
    s.cells_across = 100.0;
    s.box_sizes = [4.0, 0.6, 0.6];
    s.upstream_sizes = 1.0;
    s.pitch_deg = 0.0;
    s.lattice_speed = 0.04;
    s.exhaust_winds = 3.0;
    s.check().unwrap();
    let run = build_gas(&s);
    let jets = &run.setup.jets;
    assert_eq!(jets.len(), 5);
    let aft = run.drawn.bounds().1[0];
    for jet in jets {
        assert!((jet.speed - 0.12).abs() < 1e-12 && jet.along == [1.0, 0.0, 0.0]);
        assert!((jet.exit[0] - aft).abs() < 1e-9);
        // The model's bell ends in a rim round the exit, at its radius.
        let off = |c: &[f64; 3]| (c[1] - jet.exit[1]).hypot(c[2] - jet.exit[2]);
        let rim = run
            .drawn
            .corners
            .iter()
            .filter(|c| (c[0] - aft).abs() < 1e-6)
            .filter(|c| (off(c) - jet.radius).abs() < 1e-3 * jet.radius)
            .count();
        assert!(rim >= 60, "{rim} corners round {:?}", jet.exit);
    }
    // Every nozzle is open: the lattice has links that blow, from each.
    let layout = crate::fluid::lattice_boltzmann_3d::GasLayout::new(&run.setup);
    for jet in jets {
        let near = layout.links.iter().filter(|l| l.blow > 0.0).filter(|l| {
            let [nx, ny, _] = layout.size;
            let (y, z) = ((l.node / nx) % ny, l.node / (nx * ny));
            (y as f64 - jet.exit[1]).hypot(z as f64 - jet.exit[2]) <= jet.radius
        });
        assert!(near.count() > 20);
    }
    s.pitch_deg = 15.0;
    s.box_sizes = [4.0, 0.6, 1.0];
    let (sin, cos) = 15f64.to_radians().sin_cos();
    for jet in &build_gas(&s).setup.jets {
        assert!((jet.along[0] - cos).abs() < 1e-12 && (jet.along[2] + sin).abs() < 1e-12);
    }
    s.exhaust_winds = 0.0;
    assert!(build_gas(&s).setup.jets.is_empty());
    s.exhaust_winds = 4.0;
    assert!(s.check().unwrap_err().contains("exhaust_winds"));
    let mut wing = settings(GasShapeKind::Wing);
    wing.exhaust_winds = 3.0;
    assert!(build_gas(&wing).setup.jets.is_empty());
}

/// The saloon's frontal area over its wheelbase squared is the DrivAer notchback's: `2.17 m²` over
/// `(2.7862 m)²`, the reference values of AutoCFD5's Case 2.
#[test]
fn the_saloon_is_of_a_drivaer_s_frontal_area() {
    let area = settings(GasShapeKind::Sedan)
        .model()
        .unwrap()
        .frontal_area();
    assert!((area / 2.17 - 1.0).abs() < 0.10, "{area} m²");
}

#[test]
fn past_mach_0_3_the_menu_and_the_panel_warn() {
    // (1 + 0.2 × 0.09)^2.5 − 1, γ = 1.4.
    assert!((stagnation_density_rise(0.3) - 0.04556).abs() < 1e-4);
    // Slow, it is Bernoulli's: ½ M².
    assert!((stagnation_density_rise(0.01) / 5e-5 - 1.0).abs() < 1e-3);
    let mut s = settings(GasShapeKind::Cylinder);
    s.temperature_c = 15.0;
    s.pressure_pa = 101_325.0;
    let sound = Air::at(s.temperature_k(), s.pressure_pa).sound_speed_m_s;
    s.wind_m_s = 0.29 * sound;
    assert_eq!(s.mach_warning(), None);
    s.wind_m_s = 0.31 * sound;
    assert!(s.mach_warning().unwrap().contains("Mach 0.31"));
}

/// The BARC rectangle, `5:1` with sharp corners, at `Re 10 000` on its depth, `16` nodes deep, a
/// depth of span (periodic), Smagorinsky's `C` at `0.02`. Its drag on its depth lies within the
/// spread BARC gathered (Chiarini & Quadrio, arXiv:2105.00910, Table 1, after Bruno et al. 2014:
/// the wind tunnels' `C_D` `1.0` to `1.029`, the simulations' `0.96` to `1.39`); measured `1.022`.
///
/// It sheds, but faster than BARC's: measured `St 0.171`, against the tunnels' `0.105` to `0.132`
/// and the simulations' `0.073` to `0.16`. A slab three nodes thick (the flow in two dimensions)
/// read `0.162` at `16` nodes deep and `0.163` at `24` (`C_D` `1.067`, `1.256`), so it is not the
/// span nor, between those, the resolution; why is open (notes.md). The test holds the drag and
/// that it sheds, and prints the Strouhal number.
#[cfg(feature = "gpu-tests")]
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "a long GPU run; runs with the heavy-tests feature"
)]
fn the_bridge_deck_s_drag_is_within_barc_s_spread() {
    use crate::compute::device::GpuDevice;
    use crate::compute::lattice_boltzmann::GpuGas;
    use crate::fluid::gas_twin::GasTwin;
    use crate::fluid::lattice_boltzmann_3d::GasLayout;

    let mut s = settings(GasShapeKind::Bridge);
    s.cells_across = 16.0;
    s.box_sizes = [40.0, 16.0, 1.0];
    s.upstream_sizes = 10.0;
    s.lattice_speed = 0.05;
    s.smagorinsky = 0.02;
    s.sponge_sizes = 3.0;
    let nu = crate::fluid::air::kinematic_viscosity_m2_s(s.pressure_pa, s.temperature_k());
    s.wind_m_s = 1.0e4 * nu / s.size_m;
    s.check().unwrap();
    let run = build_gas(&s);
    let mut twin = GasTwin::new(&GasLayout::new(&run.setup));
    twin.fill(|x, y, z| (1.0, run.initial_velocity(x, y, z)));
    let gpu = GpuDevice::request().expect("no GPU found: this test needs one");
    let mut gas = GpuGas::new(gpu, &twin, 250);
    let mut side = Vec::new();
    let mut drag = Vec::new();
    for _ in 0..640 {
        for force in gas.advance(250) {
            side.push(f64::from(force[1]));
            drag.push(f64::from(force[0]));
        }
    }
    let settled = &side[60_000..];
    // Above twice the time sound takes round the box, as the panel reads it: shorter is the
    // box ringing.
    let sound = crate::render::gas::sound_round_steps(&run.setup);
    let per_step = shedding_frequency(settled, 1.0 / (2.0 * sound)).expect("it does not shed");
    let strouhal = run.strouhal(per_step);
    let mean_drag = drag[60_000..].iter().sum::<f64>() / settled.len() as f64;
    let drag_coefficient = run.coefficient(mean_drag);
    eprintln!("BARC deck at Re 10 000 on the GPU: St {strouhal:.4}, C_D {drag_coefficient:.3}");
    assert!(strouhal > 0.0);
    assert!(
        (0.96..=1.39).contains(&drag_coefficient),
        "C_D {drag_coefficient}"
    );
}

/// Every shipped shape that is a model, at its own fit, with its run.
fn modelled_runs() -> Vec<(GasShapeKind, GasRun)> {
    GasShapeKind::ALL
        .into_iter()
        .filter(|&kind| kind != GasShapeKind::Model)
        .map(|kind| (kind, build_gas(&fitted(kind))))
        .filter(|(_, run)| matches!(run.setup.shape, Some(Shape3d::Mesh(_))))
        .collect()
}

/// No quick test does this: it is of every shape, each on its own grid.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn the_solid_the_gas_meets_reaches_all_that_is_drawn() {
    let runs = modelled_runs();
    assert_eq!(runs.len(), 6);
    for (kind, run) in runs {
        let shape = run.setup.shape.as_ref().unwrap();
        let out = run.drawn.corners.iter().map(|&c| shape.distance(c));
        let out = out.fold(f64::NEG_INFINITY, f64::max);
        // Half the spacing the distance is kept at: a sharp corner is cut by that.
        assert!(out < 0.5 * MODEL_SPACING, "{kind:?}: {out} nodes outside");
    }
}

/// The solid may be fatter than the drawing, never by more than is said: these are the shapes whose
/// front is over a tenth larger for the gas than drawn, and the README gives by how much.
///
/// No quick test does this: it is of every shape, each on its own grid.
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn the_shapes_the_grid_fattens_are_those_the_readme_names() {
    let readme = include_str!("../../../src/projects/fluids/README.md");
    let mut fattened = Vec::new();
    for (kind, run) in modelled_runs() {
        assert!(run.front_grown > 0.99, "{kind:?}: {}", run.front_grown);
        if run.front_grown < 1.1 {
            continue;
        }
        fattened.push(kind);
        let row = format!("| {} | `", kind.label());
        let quoted = readme.lines().find_map(|l| l.trim().strip_prefix(&row));
        let quoted: f64 = quoted
            .and_then(|rest| rest.split('%').next()?.parse().ok())
            .unwrap_or_else(|| panic!("no row for {kind:?}, {}", run.front_grown));
        let is = (run.front_grown - 1.0) * 100.0;
        assert!((quoted - is).abs() < 1.0, "{kind:?}: {quoted}% is {is}");
    }
    use GasShapeKind::{Airliner, RaceCar, Rocket, Turbine};
    assert_eq!(fattened, [Rocket, Airliner, RaceCar, Turbine]);
}

/// The shipped cylinder's drag and shedding, as the panel works them out, on nodes half as far apart. A
/// slab of it three nodes thick: at `Re 137` its wake is the same all along it.
#[cfg(feature = "gpu-tests")]
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "a long GPU run; runs with the heavy-tests feature"
)]
fn nodes_half_as_far_apart_show_the_same_drag_and_shedding() {
    use crate::compute::{device::GpuDevice, lattice_boltzmann::GpuGas};
    use crate::fluid::{gas_twin::GasTwin, lattice_boltzmann_3d::GasLayout};
    let shown = |nodes: f64| {
        let mut s = GasSettings {
            cells_across: nodes,
            ..GasSettings::default()
        };
        s.box_sizes[2] = 3.0 / nodes;
        s.check().unwrap();
        let run = build_gas(&s);
        let mut twin = GasTwin::new(&GasLayout::new(&run.setup));
        twin.fill(|x, y, z| (1.0, run.initial_velocity(x, y, z)));
        let gpu = GpuDevice::request().expect("no GPU found: this test needs one");
        let mut gas = GpuGas::new(gpu, &twin, 250);
        // As many passes of the wind on both.
        let forces: Vec<_> = (0..15 * nodes as usize)
            .flat_map(|_| gas.advance(250))
            .collect();
        let settled = &forces[forces.len() / 2..];
        let side: Vec<f64> = settled.iter().map(|f| f64::from(f[1])).collect();
        let drag = settled.iter().map(|f| f64::from(f[0])).sum::<f64>() / settled.len() as f64;
        let per_step = shedding_frequency(&side, 0.01).expect("it does not shed");
        (run.coefficient(drag), run.strouhal(per_step))
    };
    let across = GasSettings::default().cells_across;
    let ((drag, shed), (finer_drag, finer_shed)) = (shown(across), shown(2.0 * across));
    eprintln!("C_D {drag:.4}, {finer_drag:.4}; St {shed:.4}, {finer_shed:.4}");
    assert!((drag / finer_drag - 1.0).abs() < 0.03);
    assert!((shed / finer_shed - 1.0).abs() < 0.03);
}
