//! The black hole with more dimensions as the GPU draws it, by the shader the app uses, in an app without a window.

use bevy::color::Color;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::pbr::MaterialPlugin;
use bevy::prelude::*;
use bevy::render::camera::RenderTarget;

use super::*;
use crate::performance::{BlackHoleQuality, SkyMode};
use crate::projects::interstellar::higher_black_hole::higher_black_hole;
use crate::projects::interstellar::higher_black_hole::tests::eight_bodies;
use crate::render::constants::{CAMERA_FAR_UNITS, CAMERA_NEAR_UNITS, HIGHER_HOLE_STAR_SHELLS};
use crate::render::higher_hole_ray::{body_glow, march, LightEnd};
use crate::render::higher_hole_sky::{haze, star_blur, star_light, star_spot};
use crate::render::kerr_ray::tone_map;
use crate::render::windowless::{canvas, drawn, windowless, HEIGHT, WIDTH};

/// Every pixel is what its twin says: a body in its colour, a star, the haze, or the dark.
#[test]
fn the_shader_draws_what_its_twin_follows() {
    let mut app = windowless(|app| {
        app.add_plugins(MaterialPlugin::<HigherHoleMaterial>::default());
    });
    let performance = PerformanceSettings {
        black_hole_quality: BlackHoleQuality::Medium,
        sky: SkyMode::Real,
        ..PerformanceSettings::default()
    };
    let experiment = higher_black_hole();
    let eye = experiment.spec.camera_position_units;
    let view = Transform::from_translation(eye).looking_at(Vec3::ZERO, Vec3::Y);
    let picture = canvas(&mut app);
    let sphere = app
        .world_mut()
        .resource_mut::<Assets<Mesh>>()
        .add(Sphere::new(1.0).mesh().uv(64, 32));
    app.world_mut().spawn(Camera3dBundle {
        camera: Camera {
            target: RenderTarget::Image(picture.clone()),
            ..default()
        },
        projection: PerspectiveProjection {
            near: CAMERA_NEAR_UNITS,
            far: CAMERA_FAR_UNITS,
            ..default()
        }
        .into(),
        tonemapping: Tonemapping::None,
        transform: view,
        ..default()
    });
    let mut shown: Option<(Entity, Handle<HigherHoleMaterial>)> = None;
    for (dimensions, slide) in [(4, 0.0), (5, 0.0), (10, 0.0), (5, 1.0), (5, -1.9), (7, 2.6)] {
        let settings = HigherHoleSettings {
            dimensions,
            sweep: false,
            slide,
        };
        let mut scene = higher_black_hole().scene;
        set_hole(&mut scene, &settings);
        eight_bodies(&mut scene);
        // So that the bodies are out of our space by part of their size.
        if slide != 0.0 {
            scene.slide_to(slide + 0.15);
        }
        let uniform = HigherHoleUniform::new(&scene, eye, &performance).unwrap();
        let material = HigherHoleMaterial { uniform };
        let material = app
            .world_mut()
            .resource_mut::<Assets<HigherHoleMaterial>>()
            .add(material);
        if let Some((old, _)) = shown.take() {
            app.world_mut().despawn(old);
        }
        let entity = app
            .world_mut()
            .spawn(MaterialMeshBundle::<HigherHoleMaterial> {
                mesh: sphere.clone(),
                material: material.clone(),
                transform: Transform::from_translation(eye)
                    .with_scale(Vec3::splat(WORMHOLE_VIEW_SPHERE_UNITS)),
                ..default()
            })
            .id();
        shown = Some((entity, material));
        // The last picture may still be there on the first frames.
        for _ in 0..6 {
            app.update();
        }
        let seen = drawn(&mut app, &picture);

        let bodies: Vec<RayBall> = uniform.places[..uniform.limits.z as usize]
            .iter()
            .zip(&uniform.colours)
            .map(|(p, c)| RayBall {
                place: p.truncate().extend(c.w),
                radius: p.w,
            })
            .collect();
        let band = RayBand::round(&bodies);
        let ray = ray_higher_hole(dimensions, f64::from(uniform.march.z), &performance);
        let half = (0.5 * PerspectiveProjection::default().fov).tan();
        let (mut off, mut bodies_seen, mut hazy, mut stars) = (0usize, 0usize, 0usize, 0usize);
        let size = Vec2::new(WIDTH as f32, HEIGHT as f32);
        let middle = |k: usize| {
            let (i, j) = (k as u32 % WIDTH, k as u32 / WIDTH);
            Vec2::new(i as f32 + 0.5, j as f32 + 0.5)
        };
        let followed = |k: usize| {
            let at = middle(k) / size;
            let across = (2.0 * at.x - 1.0) * WIDTH as f32 / HEIGHT as f32;
            let up = 1.0 - 2.0 * at.y;
            let way = (view.rotation * Vec3::new(across * half, up * half, -1.0)).normalize();
            let (end, _) = march(&ray, &bodies, &band, uniform.camera.truncate(), way);
            let spots = match end {
                LightEnd::Sky(place, way) => {
                    HIGHER_HOLE_STAR_SHELLS.map(|shell| star_spot(place, way, shell.x))
                }
                _ => [Vec4::ZERO; 3],
            };
            let mist = match end {
                LightEnd::Sky(_, way) => way.truncate().normalize(),
                _ => Vec3::ZERO,
            };
            (end, spots, mist)
        };
        let all: Vec<_> = (0..seen.len() / 4).map(followed).collect();
        for (k, pixel) in seen.chunks(4).enumerate() {
            let (end, spots, mist) = all[k];
            let mut light = Vec3::ZERO;
            if let LightEnd::Body(which, facing) = end {
                bodies_seen += 1;
                light += uniform.colours[which].truncate() * body_glow(facing);
            }
            if let LightEnd::Sky(place, way) = end {
                // The GPU takes pixels two by two, and sets each against the one beside it and the one over or under it.
                let (w, left, top) = (
                    WIDTH as usize,
                    k & !1,
                    k - (k / WIDTH as usize % 2) * WIDTH as usize,
                );
                let blurs = std::array::from_fn(|shell| {
                    let spot = |k: usize| all[k].1[shell];
                    star_blur(spot(left + 1) - spot(left), spot(top + w) - spot(top))
                });
                let eye = uniform.camera.truncate().extend(uniform.march.z);
                let power = uniform.camera.w as i32;
                let lapse = (1.0 - eye.length().powi(-power)).sqrt();
                let star = star_light(place, way, &spots, &blurs, lapse);
                stars += usize::from(star.max_element() > 0.02);
                let spot = |k: usize| all[k].2;
                let mist = haze(
                    mist,
                    spot(left + 1) - spot(left),
                    spot(top + w) - spot(top),
                    uniform.march.z,
                );
                hazy += usize::from(mist.max_element() > 0.004);
                light += star + mist;
            }
            let wanted = tone_map(light, HIGHER_HOLE_EXPOSURE);
            let wanted = Color::linear_rgb(wanted.x, wanted.y, wanted.z).to_srgba();
            let far = [wanted.red, wanted.green, wanted.blue]
                .iter()
                .zip(pixel)
                .map(|(w, p)| (w * 255.0 - f32::from(*p)).abs())
                .fold(0.0, f32::max);
            off += usize::from(far > 4.0);
        }
        println!(
            "{dimensions} {slide}: {bodies_seen} of bodies, {hazy} of haze, {stars} of stars, {off} off"
        );
        assert!(
            bodies_seen > 200 && hazy > 50_000 && stars > 150,
            "{bodies_seen}, {hazy}, {stars}"
        );
        // Rounding decides which side of a body's edge a pixel is on.
        assert!(off * 1_000 < seen.len() / 4, "{dimensions}: {off}");
    }
}
