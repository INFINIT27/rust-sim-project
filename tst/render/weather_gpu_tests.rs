//! The clouds as the GPU draws them, by the shader the app uses, in an app without a window.

use bevy::color::Color;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::pbr::MaterialPlugin;
use bevy::pbr::{DirectionalLight, DirectionalLightBundle, MaterialMeshBundle, StandardMaterial};
use bevy::prelude::*;
use bevy::render::camera::{RenderTarget, ScalingMode};

use super::*;
use crate::fluid::clouds::cover;
use crate::render::eclipse::EclipseExtension;
use crate::render::surfaces::{read_map, with_smaller_copies};
use crate::render::windowless::{canvas, drawn, windowless, HEIGHT, WIDTH};

/// A picture of clouds that changes slowly from place to place, as values and as a map.
fn slow_clouds() -> (Picture, Image) {
    let (width, height) = (2048usize, 1024usize);
    let cloud: Vec<f32> = (0..width * height)
        .map(|k| {
            let across = (k % width) as f32 / width as f32 * std::f32::consts::TAU;
            let down = (k / width) as f32 / height as f32 * std::f32::consts::PI;
            let value = 0.4 + 0.35 * (3.0 * across).sin() * down.sin().powi(2);
            // As the map holds it.
            (value * 255.0).round() / 255.0
        })
        .collect();
    let bytes = cloud
        .iter()
        .flat_map(|c| {
            let level = (c * 255.0).round() as u8;
            [level, level, level, 255]
        })
        .collect();
    let mut map = Image::new(
        Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    // Read as the app reads its maps: round the edge at 180°.
    map.sampler = read_map("earth_clouds.jpg", false).unwrap().sampler;
    (Picture::new(width, cloud), with_smaller_copies(map))
}

#[test]
fn the_shader_draws_the_clouds_that_were_worked_out() {
    let mut app = windowless(|app| {
        app.add_plugins(MaterialPlugin::<BodyMaterial>::default());
    });
    let (picture, map) = slow_clouds();
    let mut clouds = Clouds::new(&picture);
    let mut rng = Rng::new(1);
    let mut air = Atmosphere::new(
        AirSetup {
            heating_shear_m_s: 40.0,
            ..AirSetup::earthlike(EARTH_RADIUS_M, 7.292e-5)
        },
        crate::fluid::sphere::Sphere::new(21, 64),
        || f64::from(rng.next_f32_in(0.0, 1.0)),
    );
    // Half way from one laying to the next, so that both are seen.
    for _ in 0..12 {
        air.step(3_600.0);
        clouds.step(&air, 3_600.0, || 0.3);
    }
    let before = clouds.frame();
    clouds.step(&air, 3_600.0, || 0.3);
    let after = clouds.frame();
    let between = 0.4;

    let mut images = app.world_mut().resource_mut::<Assets<Image>>();
    let drawn_map = images.add(map);
    let mut weather = Weather::still(&picture, drawn_map, &mut images);
    weather.show_next(&before, &mut images);
    weather.show_next(&after, &mut images);
    weather.between = between;
    let canvas = canvas(&mut app);

    // The whole map on a flat sheet, black but for its clouds, lit and seen from straight above.
    let mut material = BodyMaterial {
        base: StandardMaterial {
            base_color: Color::BLACK,
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        },
        extension: EclipseExtension::default(),
    };
    weather.tell(&mut material.extension);
    let material = app
        .world_mut()
        .resource_mut::<Assets<BodyMaterial>>()
        .add(material);
    let sheet = app
        .world_mut()
        .resource_mut::<Assets<Mesh>>()
        .add(Rectangle::new(2.0, 1.0));
    app.world_mut().spawn(MaterialMeshBundle::<BodyMaterial> {
        mesh: sheet,
        material,
        ..default()
    });
    app.world_mut().spawn(DirectionalLightBundle {
        directional_light: DirectionalLight {
            illuminance: 3_000.0,
            ..default()
        },
        ..default()
    });
    app.world_mut().spawn(Camera3dBundle {
        camera: Camera {
            target: RenderTarget::Image(canvas.clone()),
            ..default()
        },
        projection: OrthographicProjection {
            scaling_mode: ScalingMode::Fixed {
                width: 2.0,
                height: 1.0,
            },
            ..default()
        }
        .into(),
        tonemapping: Tonemapping::None,
        transform: Transform::from_xyz(0.0, 0.0, 5.0),
        ..default()
    });
    let seen = drawn(&mut app, &canvas);

    // The same by the Rust: the cloud grid is as large as the drawing, so each pixel is one place.
    assert_eq!(cloud_grid(), (WIDTH as usize, HEIGHT as usize));
    let blend = |laying: usize, k: usize| -> [f32; 4] {
        let (a, b) = (before.layings[laying][k], after.layings[laying][k]);
        [0, 1, 2, 3].map(|c| a[c] + (b[c] - a[c]) * between)
    };
    let share = before.first_share + (after.first_share - before.first_share) * between;
    let expected: Vec<f32> = (0..before.layings[0].len())
        .map(|k| {
            let layings = [blend(0, k), blend(1, k)];
            let there = layings.map(|[x, y, z, _]| picture.at([x, y, z]));
            cover(layings[0][3], there, share)
        })
        .collect();
    let lit: Vec<f32> = seen
        .chunks(4)
        .map(|p| Color::srgb_u8(p[0], p[1], p[2]).to_linear().red)
        .collect();
    // One number, how brightly the lamp lights white, is taken from the drawing itself.
    let lamp = lit.iter().sum::<f32>() / expected.iter().sum::<f32>();
    let (mut worst, mut sum) = (0.0f32, 0.0);
    for (l, e) in lit.iter().zip(&expected) {
        worst = worst.max((l / lamp - e).abs());
        sum += (l / lamp - e).abs();
    }
    let spread = expected.iter().fold(0.0f32, |m, e| m.max(*e))
        - expected.iter().fold(1.0f32, |m, e| m.min(*e));
    let mean = sum / lit.len() as f32;
    println!("lamp {lamp}, worst {worst}, mean {mean}, spread {spread}");
    assert!(spread > 0.5, "nothing to compare: {spread}");
    // The drawing has 256 levels, and takes a smaller copy of the picture where it is squeezed.
    assert!(mean < 0.005, "{mean}");
    assert!(worst < 0.03, "{worst}");
}
