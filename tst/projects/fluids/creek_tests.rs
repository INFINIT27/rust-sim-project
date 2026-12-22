//! Tests for [`crate::projects::fluids::creek`], `#[path]`-included into it.
//!
//! Every creek here is written out in [`creek`], not taken from the shipped defaults: a creek a
//! third the size on coarser cells, carrying the shipped flow per metre of width (so the same
//! normal depth), so its flow can be run to steady in a test.

use super::*;

const G: f64 = 9.80665;

/// A creek with every setting given: `30 m` of valley, one bend each way and a half, one step, a
/// short narrows, on `0.15 m` cells.
fn creek() -> CreekSettings {
    CreekSettings {
        length_m: 30.0,
        width_m: 9.0,
        cell_m: 0.15,
        discharge_m3_s: 0.4,
        manning: 0.033,
        slope: 0.01,
        channel_width_m: 3.0,
        bank_height_m: 0.5,
        meander_amplitude_m: 1.2,
        meander_wavelength_m: 15.0,
        riffle_height_m: 0.04,
        bar_height_m: 0.3,
        pebble_relief_m: 0.01,
        pebble_size_m: 0.4,
        waterfall_x_m: 4.0,
        waterfall_drop_m: 0.5,
        steps: vec![Step {
            x_m: 18.0,
            drop_m: 0.2,
        }],
        narrows_from_m: 22.0,
        narrows_to_m: 25.0,
        narrows_width_m: 1.8,
        narrows_bank_height_m: 0.8,
        boulders: 10,
        boulder_seed: 3,
        start_dry: false,
        time_scale: 1.0,
        tracers: 10,
        camera_speed_m_s: 4.0,
    }
}

/// The same creek with a smooth bed: no pebbles, so the bed's shape can be checked exactly.
fn smooth() -> CreekSettings {
    CreekSettings {
        pebble_relief_m: 0.0,
        ..creek()
    }
}

#[test]
fn the_centre_line_winds_about_the_valleys_middle_and_meets_its_ends_square() {
    let creek = creek();
    // Square to the valley at its ends.
    assert_eq!(creek.centre_line(0.0), 4.5);
    assert_eq!(creek.centre_line(30.0), 4.5);
    assert_eq!(creek.centre_line_slope(0.0), 0.0);
    assert_eq!(creek.centre_line_slope(30.0), 0.0);
    // Swinging fully once a quarter of a meander in: a crest at `3.75 m`, a trough at `11.25 m`.
    assert!((creek.centre_line(3.75) - 5.7).abs() < 1e-12);
    assert!((creek.centre_line(11.25) - 3.3).abs() < 1e-12);
    // Its slope is its derivative.
    for x in [1.0, 5.0, 9.0, 14.0, 21.0, 28.0] {
        let h = 1e-5;
        let numeric = (creek.centre_line(x + h) - creek.centre_line(x - h)) / (2.0 * h);
        assert!(
            (creek.centre_line_slope(x) - numeric).abs() < 1e-8,
            "at {x}"
        );
    }
    // Square to the centre line: zero on it, and at the trough just the distance across.
    assert!(creek.offset(13.0, creek.centre_line(13.0)).abs() < 1e-12);
    assert!((creek.offset(11.25, 3.8) - 0.5).abs() < 1e-9);
    assert!(
        creek.offset(7.5, creek.centre_line(7.5) + 0.5) < 0.5,
        "slanting"
    );
    // The trough turns left (to `+y`), the crest right, as the curvature says.
    assert!((creek.bend(11.25) - 1.0).abs() < 1e-12);
    assert!((creek.bend(18.75) + 1.0).abs() < 1e-12);
    let h = 1e-3;
    let curvature = |x: f64| {
        (creek.centre_line(x + h) - 2.0 * creek.centre_line(x) + creek.centre_line(x - h)) / (h * h)
    };
    assert!(curvature(11.25) > 0.0 && curvature(18.75) < 0.0);
}

#[test]
fn the_floor_falls_down_the_valley_and_drops_at_the_step() {
    let creek = creek();
    assert!(creek.floor(30.0).abs() < 1e-12, "the bottom is at 0");
    assert!((creek.floor(25.0) - 0.05).abs() < 1e-12, "the slope's");
    // Across the step: its drop, and the slope over its lip (`0.4` of its drop either side).
    let lip = STEP_LIP * 0.2;
    let above = creek.floor(18.0 - lip);
    let below = creek.floor(18.0 + lip);
    assert!((above - below - (0.2 + 0.01 * 2.0 * lip)).abs() < 1e-12);
    // The top: the slope's rise, the step's drop and the waterfall's.
    assert!((creek.floor(0.0) - (0.01 * 30.0 + 0.2 + 0.5)).abs() < 1e-12);
    // A pool scoured below it, half its drop deep at the middle, none upstream of the lip.
    assert!((creek.step_pools(18.0 + 0.6) - 0.1).abs() < 1e-12);
    assert_eq!(creek.step_pools(17.5), 0.0);
}

#[test]
fn the_valley_falls_over_a_waterfall_into_a_pool_scoured_at_its_foot() {
    let creek = creek();
    // The face: `0.5` of the drop long, from `4 m` to `4.25 m`, the floor falling all of it.
    assert_eq!(creek.waterfall_foot(), 4.25);
    assert_eq!(
        (creek.fallen(3.9), creek.fallen(4.125), creek.fallen(4.3)),
        (0.0, 0.5, 1.0)
    );
    let (brink, foot) = (creek.floor(4.0), creek.floor(4.25));
    assert!(
        (brink - foot - (0.5 + 0.01 * 0.25)).abs() < 1e-12,
        "{brink} {foot}"
    );
    // At its middle, the smoothstep's steepest, `1.5` times its mean slope of `2`, and the valley's:
    // to the central difference's error, `h²·|f‴|/6 = 0.01²·(12·0.5/0.25³)/6 ≈ 0.0064` on a face
    // this short.
    assert!((creek.floor_steepness(4.125) - (1.5 * 0.5 / 0.25 + 0.01)).abs() < 0.01);
    assert!((creek.floor_steepness(10.0) - 0.01).abs() < 1e-6);
    // The pool: `0.4` of the drop deep, centred `0.375 m` below the foot, `0.75 m` either way.
    assert!((creek.plunge_pool(4.25 + 0.375) - 0.2).abs() < 1e-12);
    assert_eq!(creek.plunge_pool(4.25 - 0.4), 0.0);
    assert_eq!(creek.plunge_pool(4.25 + 0.375 + 0.75), 0.0);
    // Scoured in the channel, all of it on the centre line, none out on the meadow: against the
    // same creek without the fall, whose valley is otherwise the same shape.
    let level = CreekSettings {
        waterfall_drop_m: 0.0,
        ..creek.clone()
    };
    let shape = |c: &CreekSettings, x: f64, y: f64| c.terrain(x, y) - c.floor(x);
    let (x, y) = (4.625, creek.centre_line(4.625));
    assert!((shape(&creek, x, y) - shape(&level, x, y) + 0.2).abs() < 1e-12);
    assert!((shape(&creek, x, 0.0) - shape(&level, x, 0.0)).abs() < 1e-12);
    // Bare, dark rock down its face; gravel on the level above it.
    let face = bed_colour(&creek, 4.125, creek.centre_line(4.125), 0.0);
    let above = bed_colour(&creek, 2.0, creek.centre_line(2.0), 0.0);
    assert!(face[0] < 0.2 && above[0] > 0.3, "{face:?} {above:?}");
    // The water leaves the bed at its top and lands beyond its foot.
    assert_eq!(
        creek.brink(),
        Some(Brink {
            x_m: 4.0,
            foot_m: 4.25,
            drop_m: 0.5
        })
    );
    assert_eq!(creek_setup(&creek).brink, creek.brink());
    assert_eq!(level.brink(), None);
    // No drop, no waterfall.
    assert_eq!((level.fallen(10.0), level.plunge_pool(4.6)), (0.0, 0.0));
    assert!((creek.floor(0.0) - level.floor(0.0) - 0.5).abs() < 1e-12);
}

#[test]
fn the_bed_rises_in_riffles_between_the_bends_and_dips_in_pools_at_them() {
    let creek = creek();
    assert!(
        (creek.riffles(11.25) + 0.04).abs() < 1e-12,
        "a pool at the apex"
    );
    assert!(
        (creek.riffles(7.5) - 0.04).abs() < 1e-12,
        "a riffle at the crossing"
    );
    assert!((creek.riffles(15.0) - 0.04).abs() < 1e-12, "and the next");
    assert_eq!(creek.riffles(23.5), 0.0, "none in the narrows");
    assert_eq!(creek.riffles(0.0), 0.0, "none where the bends ease out");
}

#[test]
fn a_bend_tilts_the_bed_up_into_a_bar_on_its_inside() {
    let creek = smooth();
    // At the trough's apex the creek bends left, so the inside is `+y`.
    let x = 11.25;
    let y = creek.centre_line(x);
    let base = creek.floor(x) + creek.riffles(x);
    let half = 1.5;
    let dish = CHANNEL_DISH * 0.5;
    assert!(
        (creek.terrain(x, y) - base).abs() < 1e-12,
        "the middle is the even bed"
    );
    // The inner edge: the dish's rim and the whole bar. The outer: the rim less half the bar.
    assert!((creek.terrain(x, y + half) - (base + dish + 0.3)).abs() < 1e-9);
    assert!((creek.terrain(x, y - half) - (base + dish - 0.15)).abs() < 1e-9);
    // Past the banks' rise, their full height, the bar's lift carried on, and the meadow climbs.
    let top = creek.terrain(x, y + half * (1.0 + BANK_RISE));
    assert!((top - (base + 0.5 + 0.3)).abs() < 1e-9, "{top}");
    assert!(creek.terrain(x, y + half * 2.5) > top);
    // Both sides of a crossing, where the creek runs straight on, alike.
    let x = 7.5;
    let y = creek.centre_line(x);
    let (left, right) = (creek.terrain(x, y + 2.5), creek.terrain(x, y - 2.5));
    assert!((left - right).abs() < 1e-9, "{left} {right}");
}

#[test]
fn the_narrows_narrow_the_channel_and_raise_its_walls() {
    let creek = creek();
    assert_eq!(creek.narrows(10.0), 0.0);
    assert_eq!(creek.narrows(23.5), 1.0);
    assert_eq!(creek.narrows(29.5), 0.0);
    assert!((0.0..1.0).contains(&creek.narrows(21.0)), "eased in");
    assert_eq!(creek.channel_width(23.5), 1.8);
    assert_eq!(creek.bank_height(23.5), 0.8);
    assert_eq!(creek.channel_width(10.0), 3.0);
    // Deeper and quicker in the narrower channel.
    assert!(creek.normal_depth(23.5) > creek.normal_depth(10.0));
    let speed = |x: f64| 0.4 / creek.channel_width(x) / creek.normal_depth(x);
    assert!(speed(23.5) > speed(10.0));
}

#[test]
fn the_creek_is_shallow_subcritical_and_choked_by_its_riffles() {
    let creek = creek();
    // Manning's normal depth, `(n q / √S)^{3/5}` at `q = 0.4 / 3`: about `0.15 m`.
    let q: f64 = 0.4 / 3.0;
    let h = creek.normal_depth(10.0);
    assert!((h - (0.033 * q / 0.1).powf(0.6)).abs() < 1e-12);
    assert!((h - 0.1535).abs() < 1e-3, "{h}");
    // Subcritical: `Fr ≈ 0.71`.
    let froude = q / h / (G * h).sqrt();
    assert!((froude - 0.71).abs() < 0.01, "{froude}");
    // Its spare energy over critical, `E − 1.5 h_c`, is under a centimetre: the riffles (`4 cm`)
    // are more than it can lift over, so each chokes the flow.
    let critical = (q * q / G).cbrt();
    let spare = h + (q / h).powi(2) / (2.0 * G) - 1.5 * critical;
    assert!(spare > 0.0 && spare < 0.01, "{spare}");
    assert!(creek.riffle_height_m > spare);
}

#[test]
fn the_pebbles_are_a_smooth_relief_the_same_every_run() {
    let creek = creek();
    let samples: Vec<f64> = (0..400)
        .map(|k| creek.pebbles(0.037 * k as f64, 4.0 + 0.011 * k as f64))
        .collect();
    assert!(samples.iter().all(|p| p.abs() <= 0.01 + 1e-12));
    let (low, high) = samples
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), &p| (l.min(p), h.max(p)));
    assert!(high - low > 0.01, "they vary: {low} to {high}");
    assert_eq!(creek.pebbles(3.21, 4.56), creek.pebbles(3.21, 4.56));
    // Smooth: a millimetre's move changes them by far less than their relief.
    let step = (creek.pebbles(3.21, 4.56) - creek.pebbles(3.211, 4.56)).abs();
    assert!(step < 1e-4, "{step}");
    // Another seed, another bed; none at all with no relief.
    let other = CreekSettings {
        boulder_seed: 4,
        ..creek.clone()
    };
    assert_ne!(other.pebbles(3.21, 4.56), creek.pebbles(3.21, 4.56));
    assert_eq!(smooth().pebbles(3.21, 4.56), 0.0);
}

#[test]
fn the_boulders_are_the_same_every_run_and_lie_in_the_channel_clear_of_the_step() {
    let creek = creek();
    let rocks = creek.boulders();
    assert_eq!(rocks.len(), 10);
    assert_eq!(rocks, creek.boulders(), "the same seed, the same creek");
    let other = CreekSettings {
        boulder_seed: 4,
        ..creek.clone()
    };
    assert_ne!(rocks, other.boulders());
    for rock in &rocks {
        assert!((2.4..=28.2).contains(&rock.x_m), "{rock:?}");
        assert!((rock.x_m - 18.0).abs() >= 1.05, "on the step: {rock:?}");
        assert!(
            !(3.0..5.375).contains(&rock.x_m),
            "on the waterfall or in its pool: {rock:?}"
        );
        let half = 0.5 * creek.channel_width(rock.x_m);
        assert!(
            (rock.y_m - creek.centre_line(rock.x_m)).abs() <= BOULDER_REACH * half + 1e-9,
            "{rock:?}"
        );
        assert!((0.15..=0.5).contains(&rock.radius_m) && (0.08..=0.45).contains(&rock.height_m));
        let lift = creek.bed(rock.x_m, rock.y_m, &rocks) - creek.terrain(rock.x_m, rock.y_m);
        assert!(lift >= rock.height_m - 1e-9, "{rock:?}: {lift}");
    }
}

#[test]
fn the_water_comes_in_across_the_channels_mouth_and_leaves_at_the_bottom() {
    let creek = creek();
    let water = build_creek(&creek);
    assert_eq!(water.size(), (200, 60));
    let inlet = creek.inlet();
    assert!(
        (inlet.0 + inlet.1 - 9.0).abs() < 1e-12,
        "centred on the mouth"
    );
    assert!((inlet.1 - inlet.0 - INLET_REACH * 3.0).abs() < 1e-12);
    let boundaries = water.boundaries();
    let Boundary::Inflow {
        discharge,
        depth,
        span,
    } = boundaries.west
    else {
        panic!("{:?}", boundaries.west);
    };
    // Widened to whole cells, by less than one either side.
    let (from, to) = span.expect("a span");
    assert!(from <= inlet.0 + 1e-12 && inlet.0 - from < 0.15, "{from}");
    assert!(to >= inlet.1 - 1e-12 && to - inlet.1 < 0.15, "{to}");
    assert_eq!(depth, None);
    assert!((discharge * (to - from) - 0.4).abs() < 1e-12, "all of it");
    assert_eq!(boundaries.east, Boundary::Outflow);
    assert_eq!(
        (boundaries.south, boundaries.north),
        (Boundary::Wall, Boundary::Wall)
    );
}

#[test]
fn the_creek_starts_flowing_in_its_channel_or_dry() {
    let creek = creek();
    let water = build_creek(&creek);
    let (nx, ny) = water.size();
    for j in 0..ny {
        for i in 0..nx {
            let (x, y) = water.centre(i, j);
            if creek.offset(x, y).abs() >= 0.5 * creek.channel_width(x) {
                assert_eq!(water.depth(i, j), 0.0, "water on the bank at {x}, {y}");
            }
        }
    }
    // Level at the normal depth over the even bed: deeper in the pool at the apex than over the
    // riffle at the crossing.
    let depth_at = |x: f64| {
        let i = (x / 0.15) as usize;
        let j = (creek.centre_line(x) / 0.15) as usize;
        water.depth(i, j)
    };
    assert!(
        depth_at(11.25) > depth_at(7.5) + 0.05,
        "{} {}",
        depth_at(11.25),
        depth_at(7.5)
    );
    assert!(water.volume() > 0.0);
    let dry = build_creek(&CreekSettings {
        start_dry: true,
        ..creek
    });
    assert_eq!(dry.volume(), 0.0);
}

#[test]
fn the_creek_settles_to_carry_what_pours_in_and_shows_its_shallows() {
    let creek = creek();
    let mut water = build_creek(&creek);
    let (nx, ny) = water.size();
    let (_, dy) = water.cell();
    // The riffles back the water up into the pools before it all comes out: it settles within
    // about two minutes (measured: `0.399` of the `0.4 m³/s` out by `120 s`, `0.3999` by `180 s`).
    water.advance(120.0);
    let before = water.volume();
    water.advance(20.0);
    let outflow: f64 = (0..ny).map(|j| water.discharge(nx - 1, j).0 * dy).sum();
    assert!((outflow / 0.4 - 1.0).abs() < 0.01, "outflow {outflow}");
    assert!(
        (water.volume() / before - 1.0).abs() < 0.005,
        "still filling or draining: {before} then {}",
        water.volume()
    );
    let rocks = creek.boulders();
    let mut over_bank = 0;
    let mut dry_in_channel = 0;
    let mut dry_stone_tops = 0;
    let mut fastest: f64 = 0.0;
    for j in 0..ny {
        for i in 0..nx {
            let (x, y) = water.centre(i, j);
            let a = creek.offset(x, y).abs() / (0.5 * creek.channel_width(x));
            let h = water.depth(i, j);
            if a > 1.0 + BANK_RISE && h > 0.02 {
                over_bank += 1;
            }
            if a < 0.9 && h < 1e-3 {
                dry_in_channel += 1;
                if rocks.iter().any(|rock| rock.rise_at(x, y) > 0.2) {
                    dry_stone_tops += 1;
                }
            }
            if h > 0.02 {
                let (u, v) = water.velocity(i, j);
                fastest = fastest.max(u.hypot(v) / (G * h).sqrt());
            }
        }
    }
    // It stays in its banks; bars and stones stand dry in its channel; and it runs supercritical
    // somewhere, off a riffle or the step.
    assert_eq!(over_bank, 0, "over the bank");
    assert!(
        dry_in_channel > 20,
        "only {dry_in_channel} dry cells in the channel"
    );
    assert!(dry_stone_tops > 0, "no stone stands out of the water");
    assert!(fastest > 1.0, "highest Froude {fastest}");
}

#[test]
fn the_creek_is_set_up_to_draw() {
    let creek = creek();
    let setup = creek_setup(&creek);
    let (nx, ny) = setup.water.size();
    assert_eq!(setup.bed_colours.len(), nx * ny);
    assert!(!setup.banks, "its banks are its terrain");
    assert!(setup.inlet.0 <= creek.inlet().0 + 1e-12 && setup.inlet.1 >= creek.inlet().1 - 1e-12);
    assert_eq!(
        (setup.tracers, setup.time_scale, setup.camera_speed_m_s),
        (10, 1.0, 4.0)
    );
    // The camera below the waterfall and above it, looking back up at it.
    assert!(setup.eye[2] > setup.target[2]);
    assert!(setup.eye[0] > creek.waterfall_foot() && setup.target[0] < creek.waterfall_foot());
    assert!(setup.target[0] > creek.waterfall_x_m);
    // Brown gravel in the channel (redder than green), green grass on the meadow.
    let (i, j) = (50, (creek.centre_line(7.575) / 0.15) as usize);
    let gravel = setup.bed_colours[j * nx + i];
    let meadow = setup.bed_colours[(ny - 1) * nx + i];
    assert!(
        gravel[0] > gravel[1] && meadow[1] > meadow[0],
        "{gravel:?} {meadow:?}"
    );
}
