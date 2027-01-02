//! Where what is drawn is counted from: a point near the camera, not the middle of the scene.
//!
//! The graphics card and Bevy's transforms work in single precision, whose steps grow with the
//! distance from the origin: `120 km` at Saturn, half a pixel or more once the planet fills the view,
//! so that it and the camera jump from step to step against each other. Counted from the camera, what is
//! near it is in fine steps and only what is far, and looks still, is in coarse ones.
//!
//! The scene, the `Transform`s and everything that reads them stay in the scene's own coordinates. An
//! entity that moves carries its [`Place`] in double precision beside its `Transform`, and after
//! Bevy has worked out every [`GlobalTransform`], [`count_from_origin_system`] writes them again from
//! those places less the [`DrawOrigin`]. What reaches a shader by another way (the shadows' places,
//! lines) takes the origin off itself.
//!
//! Only a scene lit by a star at its own distance needs it. In every other the origin stays at zero
//! and nothing is written twice: they are small enough, and the black holes' and the particles'
//! shaders count from the scene's middle.

use bevy::core_pipeline::core_3d::Camera3d;
use bevy::ecs::prelude::*;
use bevy::hierarchy::{Children, Parent};
use bevy::math::DVec3;
use bevy::pbr::SimulationLightSystems;
use bevy::prelude::{App, First, Plugin, PostUpdate};
use bevy::render::view::VisibilitySystems;
use bevy::transform::components::{GlobalTransform, Transform};
use bevy::transform::TransformSystem;
use bevy::ui::Node;

use crate::core::scene::{Prop, Scene};
use crate::input::camera::Place;
use crate::projects::interstellar::catalog::ExperimentSpec;
use crate::render::plugin::MirroredBody;

/// Where what is drawn this frame is counted from, in the scene's coordinates.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawOrigin(pub DVec3);

impl DrawOrigin {
    /// The origin, or the scene's own when there is no such resource.
    pub fn or_zero(origin: Option<&Self>) -> DVec3 {
        origin.map_or(DVec3::ZERO, |origin| origin.0)
    }
}

/// Is `scene` drawn from near the camera?
pub fn drawn_from_the_camera(scene: &Scene, spec: &ExperimentSpec) -> bool {
    spec.general_lighting
        && scene.wormhole.is_none()
        && scene.higher_hole.is_none()
        && scene.props.iter().any(Prop::is_luminous)
}

/// Bevy system: give the camera and every body a [`Place`].
#[allow(clippy::type_complexity)]
pub fn give_places_system(
    mut commands: Commands,
    without: Query<
        (Entity, &Transform),
        (Or<(With<Camera3d>, With<MirroredBody>)>, Without<Place>),
    >,
) {
    for (entity, transform) in &without {
        commands
            .entity(entity)
            .insert(Place::new(transform.translation.as_dvec3()));
    }
}

/// Bevy system: count this frame from where the camera was at the last one's end. Runs before
/// anything draws, so that a whole frame has one origin.
pub fn move_origin_system(
    scene: Option<Res<Scene>>,
    spec: Option<Res<ExperimentSpec>>,
    camera: Query<(&Transform, Option<&Place>), With<Camera3d>>,
    mut origin: ResMut<DrawOrigin>,
) {
    let (Some(scene), Some(spec)) = (scene, spec) else {
        return;
    };
    let at = match camera.get_single() {
        Ok((transform, place)) if drawn_from_the_camera(&scene, &spec) => {
            Place::of(place, transform)
        }
        _ => DVec3::ZERO,
    };
    if origin.0 != at {
        origin.0 = at;
    }
}

/// Bevy system: write every `GlobalTransform` as counted from the [`DrawOrigin`]. Runs once Bevy has
/// propagated them, and before anything reads them.
#[allow(clippy::type_complexity)]
pub fn count_from_origin_system(
    origin: Res<DrawOrigin>,
    mut was_moved: Local<bool>,
    mut roots: Query<
        (
            &Transform,
            Option<&Place>,
            &mut GlobalTransform,
            Option<&Children>,
        ),
        (Without<Parent>, Without<Node>),
    >,
    mut below: Query<(&Transform, &mut GlobalTransform, Option<&Children>), With<Parent>>,
) {
    let moved = origin.0 != DVec3::ZERO;
    if !moved && !*was_moved {
        return;
    }
    *was_moved = moved;
    for (transform, place, mut global, children) in &mut roots {
        let at = (Place::of(place, transform) - origin.0).as_vec3();
        *global = GlobalTransform::from(transform.with_translation(at));
        let mut waiting: Vec<_> = children
            .into_iter()
            .flatten()
            .map(|child| (*child, *global))
            .collect();
        while let Some((child, parent)) = waiting.pop() {
            let Ok((transform, mut global, children)) = below.get_mut(child) else {
                continue;
            };
            *global = parent * *transform;
            waiting.extend(children.into_iter().flatten().map(|c| (*c, *global)));
        }
    }
}

/// Draws a scene lit by its own star from near the camera.
pub struct DrawOriginPlugin;

impl Plugin for DrawOriginPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DrawOrigin>()
            .add_systems(First, (give_places_system, move_origin_system).chain())
            .add_systems(
                PostUpdate,
                count_from_origin_system
                    .after(TransformSystem::TransformPropagate)
                    .before(VisibilitySystems::UpdateFrusta)
                    .before(VisibilitySystems::CheckVisibility)
                    .before(SimulationLightSystems::AddClusters)
                    .before(SimulationLightSystems::AssignLightsToClusters)
                    .before(SimulationLightSystems::UpdateDirectionalLightCascades)
                    .before(SimulationLightSystems::UpdateLightFrusta),
            );
    }
}

#[cfg(test)]
#[path = "../../tst/render/origin_tests.rs"]
mod tests;
