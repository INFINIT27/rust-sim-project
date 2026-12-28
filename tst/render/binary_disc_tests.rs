//! Tests for [`crate::render::binary_disc`], `#[path]`-included into it.

use super::*;
use crate::physics_utils::relativity::binary::{BinaryOrbit, PostNewtonian};
use crate::render::binary_ray::PEAK_FLUX;
use bevy::math::DVec3;

/// Two holes of `q = 0.8`, `M = 1`, `separation` apart on the plane's `x` axis.
fn holes(separation: f64) -> PlaneHoles {
    let (heavy, light) = (1.0 / 1.8, 0.8 / 1.8);
    PlaneHoles {
        centres: [
            DVec2::new(light * separation, 0.0),
            DVec2::new(-heavy * separation, 0.0),
        ],
        masses: [heavy, light],
        shape: OrbitShape {
            semi_major: separation,
            eccentricity: 0.0,
        },
    }
}

#[test]
fn the_plane_holds_the_holes_where_the_orbit_has_them() {
    let nu = 0.8 / (1.8 * 1.8);
    let binary = BinaryHoles {
        heavy: crate::core::scene::BodyId(0),
        light: crate::core::scene::BodyId(1),
        total_mass_kg: 2.0e36,
        centre_units: DVec3::ZERO,
        start: OrbitShape {
            semi_major: 14.0,
            eccentricity: 0.0,
        },
        orbit: BinaryOrbit::circular(nu, 14.0, PostNewtonian::ALL),
    };
    let plane = PlaneHoles::of(&binary);
    let (heavy_at, light_at) = binary.orbit.positions();
    assert_eq!(plane.centres[0], DVec2::new(heavy_at.z, heavy_at.x));
    assert_eq!(plane.centres[1], DVec2::new(light_at.z, light_at.x));
    assert!((plane.shape.semi_major - 14.0).abs() < 1e-12);
    assert_eq!(plane.shape.eccentricity, 0.0);
    assert!((plane.masses[1] / plane.masses[0] - 0.8).abs() < 1e-9);
    // Holman & Wiegert's edge for μ = 0.444: 2.42 separations.
    assert!(
        (plane.inner_edge() / 14.0 - 2.42).abs() < 0.01,
        "{}",
        plane.inner_edge()
    );
}

#[test]
fn leapfrog_keeps_a_clumps_energy_round_one_hole() {
    // One hole of mass 1 (the other has almost none, far off): a circular orbit at r = 5, stepped at
    // the shipped fraction of an orbit for one whole orbit.
    let holes = PlaneHoles {
        centres: [DVec2::ZERO, DVec2::new(1.0e6, 0.0)],
        masses: [1.0, 1.0e-12],
        shape: OrbitShape {
            semi_major: 1.0e6,
            eccentricity: 0.0,
        },
    };
    let energy = |x: DVec2, v: DVec2| 0.5 * v.length_squared() - 1.0 / x.length();
    let (mut x, mut v) = (DVec2::new(5.0, 0.0), DVec2::new(0.0, 0.2_f64.sqrt()));
    let start = energy(x, v);
    let period = TAU * 5.0_f64.powf(1.5);
    let h = BINARY_DISC_STEP_FRACTION * 5.0_f64.powf(1.5);
    let mut t = 0.0;
    while t < period {
        (x, v) = leapfrog(&holes, x, v, h, false);
        t += h;
    }
    assert!((energy(x, v) / start - 1.0).abs() < 1e-3);
    assert!((x.length() - 5.0).abs() < 0.01);
}

#[test]
fn the_disc_is_built_between_its_edges_and_turns_with_the_orbit() {
    let holes = holes(14.0);
    let mut disc = BinaryDisc::default();
    disc.build(&holes);
    assert_eq!(disc.clumps().len(), BINARY_DISC_PARTICLES as usize);
    let inner = holes.inner_edge();
    for clump in disc.clumps() {
        let BinaryClump::Orbiting { radius, .. } = *clump else {
            panic!("all orbiting at first");
        };
        assert!(radius >= inner && radius <= BINARY_DISC_OUTER_M);
    }
    let before = disc.clumps()[0];
    disc.advance(&holes, 1.0);
    let (
        BinaryClump::Orbiting {
            radius: r0,
            azimuth: a0,
        },
        BinaryClump::Orbiting {
            radius: r1,
            azimuth: a1,
        },
    ) = (before, disc.clumps()[0])
    else {
        panic!("still orbiting");
    };
    // Counter-clockwise at Kepler's rate, and drifting in.
    let turned = (a1 - a0).rem_euclid(TAU);
    assert!((turned / r0.powf(-1.5) - 1.0).abs() < 1e-3, "{turned}");
    assert!(r1 < r0);
}

#[test]
fn gas_past_the_edge_falls_and_some_is_swallowed() {
    // The holes turn on their circular orbit, as the scene moves them: round a pair held still the
    // orbits would be stable. About fifteen of the binary's orbits.
    let start = holes(14.0);
    let omega = 14.0_f64.powf(-1.5);
    let mut disc = BinaryDisc::default();
    disc.build(&start);
    let mut holes = start;
    for step in 0..1000 {
        let angle = omega * 5.0 * f64::from(step);
        let turn = |p: DVec2| DVec2::from_angle(angle).rotate(p);
        holes.centres = start.centres.map(turn);
        disc.advance(&holes, 5.0);
    }
    let falling = disc
        .clumps()
        .iter()
        .filter(|clump| matches!(clump, BinaryClump::Falling { .. }))
        .count();
    assert!(falling > 0, "no streams");
    assert!(disc.swallowed() > 0, "nothing swallowed");
    assert!(disc.rejoined() > 0, "nothing flung back");
    // Every clump let go was replaced at the outer edge: the disc keeps its clumps, and the outer
    // edge stays filled.
    let n = BINARY_DISC_PARTICLES as usize;
    assert_eq!(disc.clumps().len() - falling, n);
    assert!(disc.clumps().len() <= 2 * n);
    let outer = disc
        .clumps()
        .iter()
        .filter(|clump| matches!(clump, BinaryClump::Orbiting { radius, .. } if *radius > 60.0))
        .count();
    let (low, high) = (start.inner_edge().powf(1.5), BINARY_DISC_OUTER_M.powf(1.5));
    let steady = n as f64 * (BINARY_DISC_OUTER_M.powf(1.5) - 60.0_f64.powf(1.5)) / (high - low);
    assert!(
        (outer as f64 / steady - 1.0).abs() < 0.3,
        "{outer} {steady}"
    );
    // Nothing is left inside a photon sphere.
    for clump in disc.clumps() {
        let (x, _) = clump.state();
        let (r, m) = holes.nearest(x);
        assert!(r > f64::from(BINARY_RAY_PHOTON_SPHERE) * m);
    }
}

#[test]
fn the_flux_peaks_where_the_thin_disc_says() {
    let inner = 34.0;
    assert_eq!(disc_flux(inner, inner), 0.0);
    assert_eq!(disc_flux(0.5 * inner, inner), 0.0);
    // Largest at r = (49/36) r_in, where r_in³ F is the twin's PEAK_FLUX.
    let peak = 49.0 / 36.0 * inner;
    for r in [1.2 * inner, 1.3 * inner, 1.45 * inner, 2.0 * inner] {
        assert!(disc_flux(r, inner) < disc_flux(peak, inner));
    }
    let scaled = disc_flux(peak, inner) * inner.powi(3);
    assert!(
        (scaled / f64::from(PEAK_FLUX) - 1.0).abs() < 1e-6,
        "{scaled}"
    );
}

#[test]
fn the_temperature_scale_gives_the_flux_back() {
    let mass = 1.5e37;
    let inner = 34.0;
    let scale = temperature_scale_k(mass, inner).unwrap();
    // σ T⁴ at the peak against 3GMṀ/(8πR³)(1 − √(R_in/R)), from the same accretion rate.
    let hole = KerrBlackHole::new(mass, 0.0).unwrap();
    let accretion = hole.accretion_rate_kg_s(DISC_EDDINGTON_FRACTION).unwrap();
    let length = GRAVITATIONAL_CONSTANT * mass / SPEED_OF_LIGHT_M_S.powi(2);
    let r = 49.0 / 36.0 * inner;
    let flux = 3.0 * GRAVITATIONAL_CONSTANT * mass * accretion
        / (8.0 * std::f64::consts::PI * (r * length).powi(3))
        * (1.0 - (inner / r).sqrt());
    let x = inner / r;
    let t = scale * (x * x * x * (1.0 - x.sqrt())).powf(0.25);
    assert!((STEFAN_BOLTZMANN * t.powi(4) / flux - 1.0).abs() < 1e-9);
    // A disc round a pair of millions of suns, tens of masses out: tens of thousands of kelvin.
    assert!(t > 5.0e3 && t < 1.0e5, "{t}");
    assert!(temperature_scale_k(-1.0, inner).is_none());
}

#[test]
fn a_clump_is_splatted_where_it_is_with_its_velocity() {
    let holes = holes(14.0);
    let clump = BinaryClump::Orbiting {
        radius: 50.0,
        azimuth: 1.0,
    };
    // Many on the same spot, so the texel is well covered and the byte rounding small.
    let bytes = splat_binary_gas(&[clump; 200], &holes, BINARY_DISC_OUTER_M);
    assert_eq!(
        bytes.len(),
        DISC_GAS_TEXTURE_WIDTH * DISC_GAS_TEXTURE_HEIGHT * 4
    );
    let (position, velocity) = clump.state();
    let uv = gas_coordinates(position, BINARY_DISC_OUTER_M);
    let i = (uv.x * DISC_GAS_TEXTURE_WIDTH as f64) as usize;
    let j = (uv.y * DISC_GAS_TEXTURE_HEIGHT as f64) as usize;
    let texel = &bytes[(j * DISC_GAS_TEXTURE_WIDTH + i) * 4..][..4];
    let coverage = f64::from(texel[0]) / 255.0;
    assert!(coverage > 0.0, "{texel:?}");
    let flow = DVec2::new(f64::from(texel[1]), f64::from(texel[2])) / 255.0 * 2.0 - 1.0;
    let seen = flow / coverage;
    assert!((seen - velocity).length() < 0.03, "{seen} {velocity}");
    // Far from it, nothing.
    let far = &bytes[0..4];
    assert_eq!(far, [0, 128, 128, 255]);
}

#[test]
fn a_fast_clumps_streak_is_no_longer_than_its_arc() {
    let holes = holes(14.0);
    let position = DVec2::new(0.0, 20.0);
    let clump = BinaryClump::Falling {
        position,
        velocity: DVec2::new(0.6, 0.0),
    };
    let streak = clump.streak(&holes);
    assert_eq!(streak.len(), 2);
    assert_eq!(streak[1], position);
    let (r, _) = holes.nearest(position);
    let length = (streak[1] - streak[0]).length();
    assert!(length <= BINARY_DISC_STREAK_RAD * r + 1e-9, "{length}");
    // Behind it, along its velocity.
    assert!((streak[1] - streak[0]).normalize().dot(DVec2::X) > 0.999);
}

#[test]
fn another_eccentricity_starts_the_pair_again_and_widens_the_gap_round_it() {
    let mut app = App::new();
    app.insert_resource(
        crate::projects::interstellar::binary_black_hole::binary_black_hole().scene,
    )
    .insert_resource(BinarySettings { eccentricity: 0.0 })
    .init_resource::<BinaryDisc>()
    .add_systems(Update, restart_binary_system);
    let pair = |app: &App| app.world().resource::<Scene>().binary.clone().unwrap();
    let before = pair(&app);
    app.update();
    assert_eq!(pair(&app), before, "as it was asked for already");
    let edge = PlaneHoles::of(&before).inner_edge();
    app.world_mut()
        .resource_mut::<BinaryDisc>()
        .build(&PlaneHoles::of(&before));
    app.world_mut()
        .resource_mut::<BinarySettings>()
        .eccentricity = 0.3;
    app.update();
    let after = pair(&app);
    assert_eq!(after.start.eccentricity, 0.3);
    assert_eq!(after.start.semi_major, before.start.semi_major);
    assert!(PlaneHoles::of(&after).inner_edge() > 1.2 * edge);
    assert!(app.world().resource::<BinaryDisc>().clumps().is_empty());
    // The bodies went with it.
    let scene = app.world().resource::<Scene>();
    let at = scene.get(after.heavy).unwrap().body.center();
    assert!(at.distance(after.states()[0].0) < 1e-6);
}
