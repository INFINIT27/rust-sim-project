use super::*;
use crate::sky::constants::*;

fn directions() -> Vec<DVec3> {
    let mut out = Vec::new();
    for i in 0..400 {
        // A Fibonacci spiral: points spread evenly over the sphere.
        let z = 1.0 - (i as f64 + 0.5) / 200.0;
        let r = (1.0 - z * z).sqrt();
        let phi = i as f64 * 2.399_963_229_728_653;
        out.push(DVec3::new(r * phi.cos(), r * phi.sin(), z));
    }
    out
}

#[test]
fn face_uv_and_direction_invert_each_other() {
    for d in directions() {
        let (face, u, v) = face_uv(d);
        assert!((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v));
        let back = direction(face, u, v);
        assert!(
            (back - d).length() < 1.0e-12,
            "{d} -> {face} {u} {v} -> {back}"
        );
    }
}

#[test]
fn each_axis_lands_in_the_middle_of_its_face() {
    let axes = [
        DVec3::X,
        DVec3::NEG_X,
        DVec3::Y,
        DVec3::NEG_Y,
        DVec3::Z,
        DVec3::NEG_Z,
    ];
    for (face, axis) in axes.into_iter().enumerate() {
        assert_eq!(face_uv(axis), (face, 0.5, 0.5));
    }
}

#[test]
fn the_texels_solid_angles_add_up_to_the_sphere() {
    let size = 64;
    let mut total = 0.0;
    for y in 0..size {
        for x in 0..size {
            let (u, v) = (
                (x as f64 + 0.5) / size as f64,
                (y as f64 + 0.5) / size as f64,
            );
            total += texel_solid_angle(size, u, v);
        }
    }
    total *= FACES as f64;
    let sphere = 4.0 * std::f64::consts::PI;
    assert!((total - sphere).abs() / sphere < 1.0e-3, "{total}");
}

#[test]
fn cells_cover_every_index_and_stay_on_their_face() {
    let cells = 8;
    let mut seen = vec![false; FACES * cells * cells];
    for face in 0..FACES {
        for y in 0..64 {
            for x in 0..64 {
                let d = direction(face, (x as f64 + 0.5) / 64.0, (y as f64 + 0.5) / 64.0);
                let cell = cell_of(d, cells);
                assert_eq!(cell / (cells * cells), face);
                seen[cell] = true;
            }
        }
    }
    assert!(seen.iter().all(|&s| s), "every cell holds some direction");
}

#[test]
fn cells_are_even_in_angle() {
    // Along a face's middle row the cells are the same width in angle.
    let cells = 16;
    let width = cell_width_rad(cells);
    let mut previous = cell_of(DVec3::new(1.0, 0.0, 1.0).normalize(), cells);
    let mut start = std::f64::consts::FRAC_PI_4;
    let steps = 4000;
    for k in 1..steps {
        // From azimuth 45° to −45° round +x: across face 0.
        let angle =
            std::f64::consts::FRAC_PI_4 - k as f64 * std::f64::consts::FRAC_PI_2 / steps as f64;
        let d = DVec3::new(angle.cos(), 0.0, angle.sin());
        let cell = cell_of(d, cells);
        if cell != previous {
            let crossed = start - angle;
            if start != std::f64::consts::FRAC_PI_4 {
                assert!(
                    (crossed - width).abs() < 2.0e-3,
                    "{crossed} against {width}"
                );
            }
            start = angle;
            previous = cell;
        }
    }
}

#[test]
fn rgb9e5_round_trips_within_its_precision() {
    for rgb in [
        [1.0, 0.5, 0.25],
        [1.0e-4, 3.0e-5, 0.0],
        [6000.0, 1.0, 0.01],
        [0.0, 0.0, 0.0],
        [65000.0, 0.0, 1.0],
    ] {
        let back = decode_rgb9e5(encode_rgb9e5(rgb));
        let largest = rgb[0].max(rgb[1]).max(rgb[2]);
        for c in 0..3 {
            // Nine bits of mantissa on the shared exponent: within 1/512 of the largest channel.
            assert!(
                (back[c] - rgb[c]).abs() <= largest / 511.0 + 1.0e-30,
                "{rgb:?} -> {back:?}"
            );
        }
    }
}

#[test]
fn rgb9e5_clamps_and_rounds_up_into_the_next_exponent() {
    let huge = decode_rgb9e5(encode_rgb9e5([1.0e9, f32::NAN, -3.0]));
    assert_eq!(huge, [rgb9e5_max(), 0.0, 0.0]);
    // 0.9995 rounds to a mantissa of 512 at exponent −1: the extension's correction moves it up.
    let back = decode_rgb9e5(encode_rgb9e5([0.9995, 0.0, 0.0]));
    assert!((back[0] - 1.0).abs() < 1.0e-6, "{back:?}");
}

#[test]
fn rgb9e5_has_the_extensions_layout() {
    // 1.0 is mantissa 256 at shared exponent 16 (256 · 2^(16 − 15 − 9) = 1).
    assert_eq!(encode_rgb9e5([1.0, 0.0, 0.0]), 256 | (16 << 27));
    assert_eq!(encode_rgb9e5([0.0, 1.0, 0.0]), (256 << 9) | (16 << 27));
    assert_eq!(encode_rgb9e5([0.0, 0.0, 1.0]), (256 << 18) | (16 << 27));
}

#[test]
fn a_face_carries_every_mip_level() {
    assert_eq!(mip_count(1), 1);
    assert_eq!(mip_count(2048), 12);
    let size = 8;
    let level = vec![[2.0f32, 1.0, 0.5]; size * size];
    let texels = face_with_mips(level, size);
    assert_eq!(texels.len(), 64 + 16 + 4 + 1);
    assert_eq!(decode_rgb9e5(*texels.last().unwrap()), [2.0, 1.0, 0.5]);
}

#[test]
fn downsampling_keeps_the_mean() {
    let size = 4;
    let face: Vec<[f32; 3]> = (0..16).map(|i| [i as f32, 0.0, 1.0]).collect();
    let half = downsample(&face, size);
    let mean = |f: &[[f32; 3]]| f.iter().map(|t| t[0]).sum::<f32>() / f.len() as f32;
    assert_eq!(half.len(), 4);
    assert!((mean(&half) - mean(&face)).abs() < 1.0e-6);
}

#[test]
fn a_rendered_face_samples_its_own_directions() {
    // The sky's colour is the direction itself: each texel holds its centre's direction, to the
    // supersampling's averaging.
    let face = render_face(4, 4, 1, |d| [d.x as f32, d.y as f32, d.z as f32]);
    for y in 0..4 {
        for x in 0..4 {
            let d = direction(4, (x as f64 + 0.5) / 4.0, (y as f64 + 0.5) / 4.0);
            let t = face[y * 4 + x];
            assert!((t[0] as f64 - d.x).abs() < 1.0e-6 && (t[2] as f64 - d.z).abs() < 1.0e-6);
        }
    }
}
