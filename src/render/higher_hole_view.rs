//! The black hole of `experiment_15` drawn on the GPU: every pixel's light followed to the body or the star it came from.
//!
//! A sphere centred on the camera carries [`HigherHoleMaterial`], whose fragment shader (`assets/shaders/higher_hole.wgsl`) is a transcription of [`crate::render::higher_hole_ray`] and [`crate::render::higher_hole_sky`], its tested Rust twins.
//!
//! # One picture of it, and only one
//!
//! **The larger space is filled, and stays as it is; our space is one whole slice of it, and moves.** The hole, the stars and whatever is placed with `B` each have a place in all four directions of space. Only the eye goes along with our space. So all that is seen changes as our space moves, from one end of the sky to the other, and not only the hole.
//!
//! # What it shows
//!
//! - **The hole's shadow**, as large as light says, and the stars' light bent round it.
//! - **The stars** of the slice our space is, which are made up. Each comes out of nothing, grows, shrinks and is gone, as the hole does.
//! - **The haze**, over the whole sky. Its clouds are others in every slice, and its colour says which slice our space is, while it [moves past the hole](slide_space_system) along a hidden direction.
//!
//! No lines or boxes are drawn: whatever has an edge looks as if it were all that moves.
//!
//! Our space is moved by whoever looks: on with [`Action::LayerUp`] (`PageUp`) and back with [`Action::LayerDown`] (`PageDown`) while held, or with the slider of the panel. It stays where it is put. [`Action::SlideSpace`] (`I`) lets it go to and fro by itself, and stops it. [`Action::NextDimensions`] (`U`) gives the hole one dimension more. `N` turns the stars and the haze off and on. There is no real sky here, and no test pattern: both are the same in every slice.
//!
//! # What is not drawn as it would look
//!
//! **The stars and the haze are made up**: nothing says what would be there. The eye is taken to stand still wherever our space is, so nothing it sees is shifted by the move.
//!
//! That the light of what is placed is shifted and dimmed as it moves and sinks is left out, and so is how long it takes to arrive. The stars' light is shifted by the hole
//! for a camera standing still. A body near the hole is drawn round in these coordinates, though space there is not flat.

use std::collections::HashSet;

use bevy::app::{App, Plugin, PostUpdate, Update};
use bevy::asset::{Asset, Assets, Handle};
use bevy::core_pipeline::core_3d::Camera3d;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{With, Without};
use bevy::ecs::schedule::IntoSystemConfigs;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut, Resource};
use bevy::input::{keyboard::KeyCode, ButtonInput};
use bevy::math::{primitives::Sphere, Vec3, Vec4};
use bevy::pbr::{
    Material, MaterialMeshBundle, MaterialPipeline, MaterialPipelineKey, MaterialPlugin,
    NotShadowCaster, StandardMaterial,
};
use bevy::reflect::TypePath;
use bevy::render::mesh::{Mesh, MeshVertexBufferLayoutRef, Meshable};
use bevy::render::render_resource::{
    AsBindGroup, Face, RenderPipelineDescriptor, ShaderRef, SpecializedMeshPipelineError,
};
use bevy::render::view::Visibility;
use bevy::time::Time;
use bevy::transform::components::Transform;
use bevy::transform::TransformSystem;

use crate::bindings::{keymap_or_default, Action, KeyMap};
use crate::core::scene::{Body, BodyId, Scene};
use crate::input::camera::{orbit_camera_system, CameraTarget};
use crate::input::menu::MenuState;
use crate::performance::PerformanceSettings;
use crate::physics_utils::dimensions::holes::slice_radius;
use crate::projects::interstellar::constants::HIGHER_HOLE_SLIDE_RANGE;
use crate::projects::interstellar::higher_black_hole::{set_hole, HigherHoleSettings};
use crate::render::black_hole_view::{hide_hole_body_system, ray_marched};
use crate::render::bridge::sync_scene_to_ecs_system;
use crate::render::constants::{
    HIGHER_HOLE_EXPOSURE, HIGHER_HOLE_RAY_MAX_STEPS, HIGHER_HOLE_RAY_STEP_FRACTION,
    HIGHER_HOLE_SHADER_PATH, HIGHER_HOLE_SLIDE_RATE, KERR_RAY_MAX_STEPS, KERR_RAY_STEP_FRACTION,
    WORMHOLE_VIEW_SPHERE_UNITS,
};
use crate::render::higher_hole_ray::{RayBall, RayBand, RayHigherHole};
use crate::render::plugin::{step_scene_system, sync_mirror_entities_system, MirroredBody};

pub use uniform::HigherHoleUniform;

/// How many dimensions there are is an ECS resource, so the menu and `config/higher_hole.toml` can set it.
impl Resource for HigherHoleSettings {}

/// Wrapper module for [`HigherHoleUniform`], for the same `dead_code` reason as [`EclipseUniform`](crate::render::eclipse::EclipseUniform)'s.
mod uniform {
    #![allow(dead_code)]

    use bevy::math::{UVec4, Vec4};
    use bevy::render::render_resource::ShaderType;

    use crate::render::constants::HIGHER_HOLE_MAX_BODIES;

    /// The hole, the camera's place, the bodies, and the march's settings, as the shader reads them. Lengths are in horizons.
    #[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
    pub struct HigherHoleUniform {
        /// `xyz`: the camera's place. `w`: how gravity falls off, `d - 3`.
        pub camera: Vec4,
        /// Step fraction, exposure, and how far beside the hole's middle our space is.
        pub march: Vec4,
        /// `x`: the most steps per ray. `y`: `1` for the stars and the haze. `z`: how many bodies there are.
        pub limits: UVec4,
        /// What the bodies are within: the least and most distance out, and the least and most height.
        pub band: Vec4,
        /// Each body: `xyz` its place, `w` its radius.
        pub places: [Vec4; HIGHER_HOLE_MAX_BODIES],
        /// `rgb`: its colour. `w`: its place along the hidden direction.
        pub colours: [Vec4; HIGHER_HOLE_MAX_BODIES],
    }

    impl Default for HigherHoleUniform {
        fn default() -> Self {
            Self {
                camera: Vec4::ZERO,
                march: Vec4::ZERO,
                limits: UVec4::ZERO,
                band: Vec4::ZERO,
                places: [Vec4::ZERO; HIGHER_HOLE_MAX_BODIES],
                colours: [Vec4::ZERO; HIGHER_HOLE_MAX_BODIES],
            }
        }
    }
}

/// The hole as the ray-marcher sees it from `slide` horizons beside its middle, at `settings`' quality (the same halving and doubling as the other holes').
pub fn ray_higher_hole(
    dimensions: u32,
    slide: f64,
    settings: &PerformanceSettings,
) -> RayHigherHole {
    let quality = settings.black_hole_quality;
    let coarser = quality.step_fraction() / KERR_RAY_STEP_FRACTION;
    let longer = f64::from(quality.max_steps()) / f64::from(KERR_RAY_MAX_STEPS);
    RayHigherHole {
        power: dimensions as i32 - 3,
        step_fraction: HIGHER_HOLE_RAY_STEP_FRACTION * coarser,
        max_steps: (f64::from(HIGHER_HOLE_RAY_MAX_STEPS) * longer) as u32,
        slide: slide as f32,
    }
}

impl HigherHoleUniform {
    /// The uniform for a camera at `camera` (world units) in `scene`, or `None` if it is not round a hole of this kind.
    ///
    /// Of more bodies than there is room for, those that came first are drawn.
    pub fn new(scene: &Scene, camera: Vec3, settings: &PerformanceSettings) -> Option<Self> {
        let hole = scene.higher_hole.as_ref()?;
        let mut uniform = Self::default();
        let ray = ray_higher_hole(hole.dimensions, hole.slide(), settings);
        let mut bodies = Vec::new();
        for (body, prop) in hole.shown(scene).iter().zip(&scene.props) {
            let Body::Sphere { radius, color, .. } = prop.body else {
                continue;
            };
            let at = bodies.len();
            let Some(place) = uniform.places.get_mut(at) else {
                break;
            };
            let ball = RayBall {
                place: body.place.as_vec4(),
                radius: (f64::from(radius) / hole.horizon_units) as f32,
            };
            *place = ball.place.truncate().extend(ball.radius);
            uniform.colours[at] = Vec4::new(color.r, color.g, color.b, ball.place.w);
            bodies.push(ball);
        }
        let band = RayBand::round(&bodies);
        uniform.band = Vec4::new(band.out.0, band.out.1, band.up.0, band.up.1);
        uniform.camera = (camera.as_dvec3() / hole.horizon_units)
            .as_vec3()
            .extend(ray.power as f32);
        uniform.march = Vec4::new(ray.step_fraction, HIGHER_HOLE_EXPOSURE, ray.slide, 0.0);
        uniform.limits.x = ray.max_steps;
        uniform.limits.y = u32::from(settings.sky.shows_sky());
        uniform.limits.z = bodies.len() as u32;
        Some(uniform)
    }
}

/// The material that ray-marches the hole: [`HigherHoleUniform`] at `@group(2) @binding(0)`.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct HigherHoleMaterial {
    /// Rewritten when the camera moves or a setting changes ([`sync_higher_hole_view_system`]).
    #[uniform(0)]
    pub uniform: HigherHoleUniform,
}

impl Material for HigherHoleMaterial {
    fn fragment_shader() -> ShaderRef {
        HIGHER_HOLE_SHADER_PATH.into()
    }

    /// Back faces only: one fragment per pixel.
    fn specialize(
        _pipeline: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = Some(Face::Front);
        Ok(())
    }
}

/// Marks the sphere the hole is ray-marched on, with the uniform its material holds.
#[derive(Component, Clone, Copy, Debug)]
pub struct HigherHoleSphere {
    /// What its material holds.
    pub uniform: HigherHoleUniform,
}

/// Bevy system that keeps one ray-marched sphere round the camera while the scene is round a hole of this kind; hidden while the ray-marcher is off.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn sync_higher_hole_view_system(
    mut commands: Commands,
    scene: Res<Scene>,
    settings: Option<Res<PerformanceSettings>>,
    cameras: Query<&Transform, (With<Camera3d>, Without<HigherHoleSphere>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<HigherHoleMaterial>>,
    mut spheres: Query<(
        Entity,
        &mut HigherHoleSphere,
        &Handle<HigherHoleMaterial>,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let settings = settings.map_or_else(PerformanceSettings::default, |s| *s);
    let wanted = cameras.iter().next().and_then(|camera| {
        let uniform = HigherHoleUniform::new(&scene, camera.translation, &settings)?;
        Some((uniform, camera))
    });
    let Some((uniform, camera)) = wanted else {
        for (entity, ..) in &spheres {
            commands.entity(entity).despawn();
        }
        return;
    };
    let visibility = if ray_marched(Some(&settings)) {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let placed = Transform::from_translation(camera.translation)
        .with_scale(Vec3::splat(WORMHOLE_VIEW_SPHERE_UNITS));

    if spheres.is_empty() {
        let material = HigherHoleMaterial { uniform };
        commands.spawn((
            MaterialMeshBundle {
                mesh: meshes.add(Sphere::new(1.0).mesh().uv(64, 32)),
                material: materials.add(material),
                transform: placed,
                visibility,
                ..Default::default()
            },
            NotShadowCaster,
            HigherHoleSphere { uniform },
        ));
        return;
    }
    for (_, mut sphere, handle, mut transform, mut shown) in &mut spheres {
        if *transform != placed {
            *transform = placed;
        }
        if sphere.uniform != uniform {
            sphere.uniform = uniform;
            if let Some(material) = materials.get_mut(handle) {
                material.uniform = uniform;
            }
        }
        if *shown != visibility {
            *shown = visibility;
        }
    }
}

/// Bevy system for this experiment's keys: one dimension more on [`Action::NextDimensions`], our space moved on and back at [`HIGHER_HOLE_SLIDE_RATE`] while [`Action::LayerUp`] and [`Action::LayerDown`] are held, and set going by itself or stopped on [`Action::SlideSpace`]; except while the menu is open or in another experiment.
pub fn higher_hole_keys_system(
    keys: Res<ButtonInput<KeyCode>>,
    keymap: Option<Res<KeyMap>>,
    menu: Option<Res<MenuState>>,
    time: Option<Res<Time>>,
    scene: Option<Res<Scene>>,
    mut settings: ResMut<HigherHoleSettings>,
) {
    let here = scene
        .as_ref()
        .is_some_and(|scene| scene.higher_hole.is_some());
    if !here || menu.as_ref().is_some_and(|menu| menu.is_open()) {
        return;
    }
    let keymap = keymap_or_default(&keymap);
    if keymap.just_pressed(&keys, Action::NextDimensions) {
        *settings = settings.next();
    }
    let slide = scene.and_then(|scene| Some(scene.higher_hole.as_ref()?.slide()));
    let slide = slide.unwrap_or(0.0);
    if keymap.just_pressed(&keys, Action::SlideSpace) {
        *settings = settings.stopped_or_moving(slide);
    }
    let held = |action| f64::from(u8::from(keymap.pressed(&keys, action)));
    let way = held(Action::LayerUp) - held(Action::LayerDown);
    if way != 0.0 {
        let far = time.map_or(0.0, |time| time.delta_seconds_f64()) * HIGHER_HOLE_SLIDE_RATE;
        let moved = settings.moved_to(slide + way * far);
        if moved != *settings {
            *settings = moved;
        }
    }
}

/// Bevy system that puts our space where the settings say beside the hole, or moves it to and fro at [`HIGHER_HOLE_SLIDE_RATE`] from one end of [`HIGHER_HOLE_SLIDE_RANGE`] to the other.
///
/// It moves in real time: it is how the hole is looked at that changes, so it goes on while the clock is stopped.
pub fn slide_space_system(
    mut settings: ResMut<HigherHoleSettings>,
    time: Option<Res<Time>>,
    scene: Option<ResMut<Scene>>,
    mut back: Local<bool>,
) {
    let Some(mut scene) = scene else {
        return;
    };
    let Some(now) = scene.higher_hole.as_ref().map(|hole| hole.slide()) else {
        return;
    };
    let wanted = if !settings.can_slide() {
        0.0
    } else if settings.sweep {
        let (low, high) = HIGHER_HOLE_SLIDE_RANGE;
        let far = time.map_or(0.0, |time| time.delta_seconds_f64()) * HIGHER_HOLE_SLIDE_RATE;
        let next = if *back { now - far } else { now + far };
        if next >= high || next <= low {
            *back = next >= high;
        }
        // So that the menu's slider goes along.
        settings.slide = next.clamp(low, high);
        settings.slide
    } else {
        settings.slide
    };
    if wanted != now {
        scene.slide_to(wanted);
    }
}

/// Bevy system that gives the scene the hole the settings ask for when it has another.
pub fn restart_higher_hole_system(settings: Res<HigherHoleSettings>, scene: Option<ResMut<Scene>>) {
    let Some(mut scene) = scene else {
        return;
    };
    let differs = scene
        .higher_hole
        .as_ref()
        .is_some_and(|hole| hole.dimensions != settings.dimensions);
    if differs {
        set_hole(&mut scene, &settings);
    }
}

/// Marks the plain black ball drawn for the hole while the ray-marcher is off, and what the `F` key locks onto. Not a body of the scene.
#[derive(Component, Clone, Copy, Debug)]
pub struct HigherHoleBall;

/// Bevy system that keeps one [`HigherHoleBall`] in the middle of the scene of this experiment, as large as what our space has of the horizon, drawn only while the ray-marcher is off; and hides the bodies while it is on, as the shader draws them. While it is off, bodies out of our space are not drawn.
#[allow(clippy::type_complexity)]
pub fn sync_higher_hole_bodies_system(
    mut commands: Commands,
    scene: Res<Scene>,
    settings: Option<Res<PerformanceSettings>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut balls: Query<
        (Entity, &mut Visibility, &mut Transform),
        (With<HigherHoleBall>, Without<MirroredBody>),
    >,
    mut bodies: Query<(&MirroredBody, &mut Visibility)>,
) {
    let Some(hole) = &scene.higher_hole else {
        for (entity, ..) in &balls {
            commands.entity(entity).despawn();
        }
        return;
    };
    let marched = ray_marched(settings.as_deref());
    let size = slice_radius(1.0, hole.slide()).unwrap_or(0.0) * hole.horizon_units;
    let drawn = |shown: bool| {
        if shown && !marched {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    let (ball, ball_scale) = (drawn(size > 0.0), Vec3::splat(size as f32));
    if balls.is_empty() {
        commands.spawn((
            MaterialMeshBundle {
                mesh: meshes.add(Sphere::new(1.0).mesh().uv(64, 32)),
                material: materials.add(StandardMaterial {
                    base_color: bevy::color::Color::BLACK,
                    unlit: true,
                    ..Default::default()
                }),
                transform: Transform::from_scale(ball_scale),
                visibility: ball,
                ..Default::default()
            },
            NotShadowCaster,
            CameraTarget,
            HigherHoleBall,
        ));
    }
    for (_, mut shown, mut transform) in &mut balls {
        if *shown != ball {
            *shown = ball;
        }
        if transform.scale != ball_scale {
            transform.scale = ball_scale;
        }
    }
    let here: HashSet<BodyId> = hole
        .shown(&scene)
        .iter()
        .zip(&scene.props)
        .filter(|(shown, prop)| {
            let Body::Sphere { radius, .. } = prop.body else {
                return true;
            };
            let aside = (shown.place.w - hole.slide()).abs() * hole.horizon_units;
            aside < f64::from(radius)
        })
        .map(|(shown, _)| shown.id)
        .collect();
    for (MirroredBody(id), mut visibility) in &mut bodies {
        if scene.get(*id).is_none() {
            continue;
        }
        let wanted = drawn(here.contains(id));
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
}

/// Draws `experiment_15` by ray-marching it on the GPU, and lets its key and its settings change it.
///
/// Add it after [`BlackHoleViewPlugin`](super::black_hole_view::BlackHoleViewPlugin), whose star key it shares. Without the render app (headless) it only moves our space.
pub struct HigherHoleViewPlugin;

impl Plugin for HigherHoleViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HigherHoleSettings>()
            .init_resource::<ButtonInput<KeyCode>>();
        app.add_systems(
            Update,
            (
                higher_hole_keys_system,
                restart_higher_hole_system,
                slide_space_system,
            )
                .chain()
                .before(step_scene_system),
        );
        if !app.is_plugin_added::<bevy::render::RenderPlugin>() {
            return;
        }
        app.add_plugins(MaterialPlugin::<HigherHoleMaterial>::default());
        app.add_systems(
            Update,
            sync_higher_hole_bodies_system
                .after(hide_hole_body_system)
                .after(sync_scene_to_ecs_system)
                .after(sync_mirror_entities_system),
        );
        app.add_systems(
            PostUpdate,
            sync_higher_hole_view_system
                .after(orbit_camera_system)
                .before(TransformSystem::TransformPropagate),
        );
    }
}

#[cfg(test)]
#[path = "../../tst/render/higher_hole_view_tests.rs"]
mod tests;

/// The tests that open a GPU: see the `gpu-tests` feature in `Cargo.toml`.
#[cfg(all(test, feature = "gpu-tests"))]
#[path = "../../tst/render/higher_hole_gpu_tests.rs"]
mod gpu_tests;
