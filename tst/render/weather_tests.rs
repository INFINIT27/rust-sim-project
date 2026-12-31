//! Tests of the weather: its time, its two hours, and what it writes for the shader.

use super::*;
use crate::fluid::clouds::{on_map, ROUND_COLUMNS};
use crate::render::surfaces::read_map;

const SHADER: &str = include_str!("../../assets/shaders/eclipse.wgsl");

/// What a 16-bit float's bits stand for.
fn half_value(bits: u16) -> f32 {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = i32::from((bits >> 10) & 31);
    match exponent {
        0 => 0.0,
        _ => sign * (1.0 + f32::from(bits & 1023) / 1024.0) * 2.0f32.powi(exponent - 15),
    }
}

fn plain_picture() -> Picture {
    Picture::new(128, vec![0.5; 128 * 64])
}

/// An hour whose every place holds `value`.
fn hour(value: f32, first_share: f32) -> CloudFrame {
    let (width, height) = cloud_grid();
    let laying = vec![[value; 4]; width * height];
    CloudFrame {
        layings: [laying.clone(), laying],
        first_share,
    }
}

#[test]
fn halves_are_the_nearest_there_are() {
    for value in [1.0, -1.0, 0.5, 0.333_333, -0.7171, 0.001, 0.999_9, 1.999_9] {
        let back = half_value(half_bits(value));
        assert!(
            (back - value).abs() <= value.abs() / 2048.0,
            "{value}: {back}"
        );
    }
    assert_eq!(half_bits(0.0), 0);
    assert_eq!(half_bits(1.0), 0x3C00);
    assert_eq!(half_value(half_bits(1e-6)), 0.0);
}

#[test]
fn the_weather_keeps_the_time_its_body_is_seen_to_turn_by() {
    let mut images = Assets::<Image>::default();
    let mut weather = Weather::still(&plain_picture(), Handle::default(), &mut images);
    // Nothing to go on to yet: it stands still, and the time is not owed.
    weather.advance(5.0 * WEATHER_FRAME_S, &mut images);
    assert!(!weather.started());
    assert_eq!(weather.between, 0.0);

    weather
        .ahead
        .extend([hour(0.1, 0.8), hour(0.2, 0.6), hour(0.3, 0.4)]);
    weather.advance(0.0, &mut images);
    assert!(weather.started());
    assert_eq!(weather.between, 0.0);
    assert_eq!(weather.shares, [1.0, 0.8]);

    weather.advance(0.25 * WEATHER_FRAME_S, &mut images);
    assert!((weather.between - 0.25).abs() < 1e-6);
    // A clock that stands still, stands still.
    weather.advance(0.0, &mut images);
    assert!((weather.between - 0.25).abs() < 1e-6);

    // Into the next hour: what was after is now before.
    let after = weather.hours[1].clone();
    weather.advance(1.25 * WEATHER_FRAME_S, &mut images);
    assert!((weather.between - 0.5).abs() < 1e-6);
    assert_eq!(weather.hours[0], after);
    assert_eq!(weather.shares, [0.8, 0.6]);
    let first = |handle: &Handle<Image>| {
        let data = &images.get(handle).unwrap().data;
        half_value(u16::from_le_bytes([data[0], data[1]]))
    };
    assert!((first(&weather.hours[0][0]) - 0.1).abs() < 1e-4);
    assert!((first(&weather.hours[1][1]) - 0.2).abs() < 1e-4);

    // Past the last hour there is, it waits at its end.
    weather.advance(20.0 * WEATHER_FRAME_S, &mut images);
    assert_eq!(weather.between, 1.0);
    assert_eq!(weather.shares, [0.6, 0.4]);
}

#[test]
fn the_clouds_flow_at_a_slow_clock_and_stop_with_a_stopped_one() {
    let frame = 1.0 / 60.0;
    // A clock slowed to life's own pace: the weather goes at its least.
    assert_eq!(paced(frame, frame, true), WEATHER_LEAST_PACE * frame);
    // A fast one: as fast as the Earth is seen to turn.
    let turning = 2.0 * WEATHER_LEAST_PACE * frame;
    assert_eq!(paced(turning, frame, true), turning);
    assert_eq!(paced(0.0, frame, false), 0.0);
}

#[test]
fn the_shader_mirrors_the_clouds() {
    for fragment in [
        "const CLOUD_FLOOR: f32 = 0.05;",
        "return (cloud + CLOUD_FLOOR) / (round + CLOUD_FLOOR);",
        "clamp((first.w + CLOUD_FLOOR) * grains - CLOUD_FLOOR, 0.0, 1.0)",
        "const CLOUD_ROUND_LEVEL: f32 = 5.0;",
    ] {
        assert!(SHADER.contains(fragment), "the shader lacks `{fragment}`");
    }
    // The copy of the picture that the shader takes for the cloud round a place is the one with as
    // many columns as the clouds take it over.
    let picture = read_map("earth_clouds.jpg", false).unwrap();
    assert_eq!(picture.width() as usize >> 5, ROUND_COLUMNS);
}

#[test]
fn the_clouds_grid_lies_on_the_earth_s_map() {
    // A place of the grid is drawn at its own place on the map: the first at 180° W by the north
    // pole, and on eastward.
    let (width, height) = cloud_grid();
    let frame = Clouds::new(&plain_picture()).frame();
    for (row, column) in [(0, 0), (height / 3, width / 4), (height - 1, width - 1)] {
        let [x, y, z, _] = frame.layings[0][row * width + column];
        let (across, down) = on_map([x, y, z]);
        assert!((across - (column as f32 + 0.5) / width as f32).abs() < 1e-4);
        assert!((down - (row as f32 + 0.5) / height as f32).abs() < 1e-4);
    }
}
