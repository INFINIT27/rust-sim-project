//! Unit tests for the [`crate::render::origin`] module.

use super::*;
use crate::core::scene::Body;
use crate::input::camera::{orbit_camera_system, CameraLock, FreeFlyController, Orbit};
use crate::projects::interstellar::catalog::ExperimentId;
use crate::render::bridge::sync_scene_to_ecs_system;
use bevy::hierarchy::BuildWorldChildren;
use bevy::input::mouse::MouseWheel;
use bevy::math::Vec3;
use bevy::prelude::{IntoSystemConfigs, TransformBundle, Update};
use bevy::transform::TransformPlugin;

/// A camera locked `4` radii from the body called `name`, and the scene it is in.
fn locked_on(id: ExperimentId, name: &str) -> (App, Entity, Entity, Entity, f32) {
    let experiment = id.build(42);
    let body = experiment
        .names
        .0
        .iter()
        .find(|(_, n)| *n == name)
        .unwrap()
        .0;
    let Body::Sphere { radius, .. } = experiment.scene.get(body).unwrap().body else {
        panic!("not a ball")
    };
    let mut app = App::new();
    app.add_plugins((TransformPlugin, DrawOriginPlugin))
        .add_event::<MouseWheel>()
        .insert_resource(experiment.scene)
        .insert_resource(experiment.spec)
        .add_systems(Update, sync_scene_to_ecs_system)
        .add_systems(
            PostUpdate,
            orbit_camera_system.before(TransformSystem::TransformPropagate),
        );
    let target = app
        .world_mut()
        .spawn((
            TransformBundle::default(),
            MirroredBody(body),
            crate::input::camera::CameraTarget,
        ))
        .id();
    let ring = app
        .world_mut()
        .spawn(TransformBundle::from_transform(Transform::from_xyz(
            0.0, 2.0, 0.0,
        )))
        .set_parent(target)
        .id();
    let camera = app
        .world_mut()
        .spawn((
            TransformBundle::default(),
            Camera3d::default(),
            FreeFlyController::default(),
            CameraLock(Some(Orbit {
                target,
                distance: 4.0 * radius,
            })),
        ))
        .id();
    app.update();
    app.update();
    (app, camera, target, ring, radius)
}

/// Where `what` is drawn as the camera sees it.
fn seen(app: &App, camera: Entity, what: Entity) -> Vec3 {
    let at = |e| app.world().get::<GlobalTransform>(e).unwrap().translation();
    at(what) - at(camera)
}

/// The planets go round far slower than an `f32` step a frame when the clock is slow. A camera that
/// keeps to one must see it stand still.
#[test]
fn a_planet_the_camera_keeps_to_does_not_shake() {
    for name in ["Earth", "Moon", "Io", "Saturn", "Neptune"] {
        let (mut app, camera, target, ring, radius) = locked_on(ExperimentId::SolarSystem, name);
        let body = app.world().get::<MirroredBody>(target).unwrap().0;
        let (first, first_ring) = (seen(&app, camera, target), seen(&app, camera, ring));
        assert!((first.length() / radius - 4.0).abs() < 1e-3, "{name}");
        for _ in 0..50 {
            let mut scene = app.world_mut().resource_mut::<Scene>();
            let pose = scene.get_mut(body).unwrap();
            let by = DVec3::new(0.013, 0.007, -0.011) * f64::from(radius);
            pose.body.translate(by);
            app.update();
            let off = (seen(&app, camera, target) - first).length();
            assert!(off < 2e-5 * radius, "{name}: {} radii", off / radius);
            let off = (seen(&app, camera, ring) - first_ring).length();
            assert!(
                off < 1e-4 * radius,
                "{name}'s child: {} radii",
                off / radius
            );
        }
    }
}

/// The scenes whose shaders count from the scene's middle keep it.
#[test]
fn only_a_scene_lit_by_its_star_is_drawn_from_the_camera() {
    let from_camera: Vec<_> = ExperimentId::ALL
        .into_iter()
        .filter(|id| {
            let built = id.build(1);
            drawn_from_the_camera(&built.scene, &built.spec)
        })
        .collect();
    assert_eq!(from_camera, [ExperimentId::SolarSystem]);
}

/// Bevy's own transforms are left as they were where the origin stays put.
#[test]
fn elsewhere_nothing_changes() {
    let (app, camera, target, ..) = locked_on(ExperimentId::Jovian, "Io");
    assert_eq!(app.world().resource::<DrawOrigin>().0, DVec3::ZERO);
    for entity in [camera, target] {
        let world = app.world();
        assert_eq!(
            world.get::<GlobalTransform>(entity).unwrap().translation(),
            world.get::<Transform>(entity).unwrap().translation
        );
    }
}

/// What moves only a `Transform` is believed over the place written before it.
#[test]
fn a_transform_moved_by_something_else_is_where_it_was_put() {
    let mut place = Place::new(DVec3::new(1_433.000_01, 0.0, 0.0));
    let mut transform = Transform::default();
    Place::put(
        Some(&mut place),
        &mut transform,
        DVec3::new(1_433.000_01, 2.0, 0.0),
    );
    assert_eq!(Place::of(Some(&place), &transform).x, 1_433.000_01);
    transform.translation = Vec3::X;
    assert_eq!(Place::of(Some(&place), &transform), DVec3::X);
}
