use super::*;

const ALL: [Body; 5] = [
    Body::Rocket,
    Body::Airliner,
    Body::Sedan,
    Body::OpenWheeler,
    Body::Turbine,
];

/// Points on a grid over `body`'s bounds, grown by `grow` of their size each way.
fn grid(body: Body, grow: f64, per_side: usize) -> Vec<[f64; 3]> {
    let (low, high) = body.bounds();
    let extra: [f64; 3] = std::array::from_fn(|a| grow * (high[a] - low[a]));
    let at = |a: usize, k: usize| {
        low[a] - extra[a] + (high[a] - low[a] + 2.0 * extra[a]) * k as f64 / (per_side - 1) as f64
    };
    let mut points = Vec::new();
    for i in 0..per_side {
        for j in 0..per_side {
            for k in 0..per_side {
                points.push([at(0, i), at(1, j), at(2, k)]);
            }
        }
    }
    points
}

#[test]
fn every_body_lies_inside_its_bounds_and_fills_them() {
    for body in ALL {
        let (low, high) = body.bounds();
        let points = grid(body, 0.05, 41);
        let inside: Vec<_> = points
            .iter()
            .filter(|&&p| body.distance(p, 0.0) <= 0.0)
            .collect();
        assert!(!inside.is_empty(), "{body:?} has no inside");
        for p in &inside {
            for a in 0..3 {
                assert!(
                    p[a] >= low[a] && p[a] <= high[a],
                    "{body:?}: {p:?} is inside it but outside its bounds"
                );
            }
        }
        // It reaches near each face of its bounds: they are not loose.
        for a in 0..3 {
            let size = high[a] - low[a];
            let least = inside.iter().map(|p| p[a]).fold(f64::INFINITY, f64::min);
            let most = inside
                .iter()
                .map(|p| p[a])
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(
                least - low[a] < 0.08 * size && high[a] - most < 0.08 * size,
                "{body:?} along axis {a}: inside from {least} to {most}, bounds {} to {}",
                low[a],
                high[a]
            );
        }
    }
}

#[test]
fn every_body_is_mirror_symmetric_across_the_wind_but_the_turbine() {
    for body in [Body::Rocket, Body::Airliner, Body::Sedan, Body::OpenWheeler] {
        for p in grid(body, 0.02, 13) {
            let mirrored = [p[0], -p[1], p[2]];
            assert!(
                (body.distance(p, 0.0) - body.distance(mirrored, 0.0)).abs() < 1e-9,
                "{body:?} at {p:?}"
            );
        }
    }
}

#[test]
fn far_from_a_body_its_distance_is_at_least_its_box_s() {
    for body in ALL {
        let (low, high) = body.bounds();
        let size = body.per_size();
        for p in [
            [
                low[0] - 0.5 * size,
                0.5 * (low[1] + high[1]),
                0.5 * (low[2] + high[2]),
            ],
            [
                high[0] + 0.3 * size,
                high[1] + 0.2 * size,
                high[2] + 0.1 * size,
            ],
        ] {
            let d = body.distance(p, 0.0);
            assert!(
                d > 0.0 && d >= box_distance(p, low, high) - 1e-12,
                "{body:?}"
            );
        }
    }
}

#[test]
fn the_airliner_s_wing_is_the_crm_s_at_its_stations() {
    // Vassberg et al., Table 2: at each station the wing holds its leading edge's and its
    // trailing edge's neighbourhood, at the mean line, on both sides.
    for s in CRM_WING.iter().skip(2).take(18) {
        let (sin, cos) = s.twist_deg.to_radians().sin_cos();
        for side in [1.0, -1.0] {
            let at = |f: f64| {
                [
                    s.lead + f * s.chord * cos,
                    side * s.span,
                    s.rise - f * s.chord * sin,
                ]
            };
            for f in [0.02, 0.3, 0.6, 0.95] {
                assert!(
                    airliner(at(f), 0.0) < 0.0,
                    "{f} of the chord at yle {} is not inside",
                    s.span
                );
            }
            for f in [-0.02, 1.02] {
                let p = at(f);
                assert!(
                    panel(p[0], p[1].abs(), p[2], &CRM_WING, 0.0) > 0.0,
                    "{f} of the chord at yle {} is inside the wing",
                    s.span
                );
            }
        }
    }
    // Its reference area is the CRM's over its span squared: an aspect ratio of 9.0 (Table 1).
    let aspect = 1.0 / Body::Airliner.reference_area();
    assert!((aspect - 9.0).abs() < 0.01, "aspect ratio {aspect}");
}

#[test]
fn the_saloon_s_frontal_area_is_a_drivaer_s_for_its_wheelbase() {
    let area = frontal_area(Body::Sedan);
    let ratio = area / (SEDAN_WHEELBASE * SEDAN_WHEELBASE);
    assert!(
        (ratio / DRIVAER_AREA_OVER_WHEELBASE_SQ - 1.0).abs() < 0.10,
        "frontal area over wheelbase² {ratio}, the DrivAer's {DRIVAER_AREA_OVER_WHEELBASE_SQ}"
    );
    assert_eq!(Body::Sedan.reference_area(), area);
}

#[test]
fn the_turbine_s_hub_is_ninety_metres_up_and_its_blades_reach_sixty_three() {
    // Table 1-1: hub height 90 m, rotor 126 m across; Table 4-1 puts the hub there.
    let (hub, downwind) = turbine_hub();
    assert!((hub[2] - 90.0).abs() < 0.01, "hub at {}", hub[2]);
    assert!(hub[0] < 0.0, "the rotor is upwind of the tower");
    for k in 0..3 {
        let along = turbine_blade(k);
        let at = |r: f64| std::array::from_fn(|a| hub[a] + r * along[a]);
        assert!(turbine(at(40.0), 0.0) < 0.0, "blade {k} at 40 m");
        assert!(turbine(at(62.5), 0.0) < 0.0, "blade {k} near its tip");
        assert!(turbine(at(63.5), 0.0) > 0.0, "blade {k} past its tip");
        // Coned upwind by the precone.
        let cone = dot(along, downwind).asin().to_degrees();
        assert!((cone + 2.5).abs() < 1e-9, "blade {k} coned {cone}°");
    }
    // The tower stands under the nacelle; the gap between it and a blade straight down is open.
    assert!(turbine([0.0, 0.0, 40.0], 0.0) < 0.0);
    assert!(turbine([-5.0, 0.0, 40.0], 0.0) > 0.0);
}

#[test]
fn a_thin_part_is_thickened_to_what_it_is_told() {
    // The rocket's fin is 6 % of its chord thick; at its tip, a hair's breadth off its middle, it
    // is solid only once thickened.
    let p = [0.97, ROCKET_RADIUS + 0.055, 0.004];
    assert!(rocket(p, 0.0) > 0.0);
    assert!(rocket(p, 0.005) < 0.0);
}

#[test]
fn the_rocket_has_its_ogive_and_body() {
    // On the axis, from the tip to the tail.
    assert!(rocket([0.001, 0.0, 0.0], 0.0) < 0.0);
    assert!(rocket([-0.001, 0.0, 0.0], 0.0) > 0.0);
    assert!(rocket([0.999, 0.0, 0.0], 0.0) < 0.0);
    // The body's radius behind the nose, and the ogive meeting it.
    assert!(rocket([0.5, 0.0, 0.99 * ROCKET_RADIUS], 0.0) < 0.0);
    assert!(rocket([0.5, 0.0, 1.01 * ROCKET_RADIUS], 0.0) > 0.0);
    assert!(
        (rocket([ROCKET_NOSE, 0.0, 1.05 * ROCKET_RADIUS], 0.0) - 0.05 * ROCKET_RADIUS).abs()
            < 1e-3 * ROCKET_RADIUS
    );
    let area = Body::Rocket.reference_area();
    assert!((area - std::f64::consts::PI / 576.0).abs() < 1e-12);
}
