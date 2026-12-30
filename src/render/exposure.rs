//! The camera's exposure where a star lights the scene: it adapts to the light it is in, as an eye
//! does.
//!
//! A star's light falls off with the square of the distance, so Neptune gets a nine-hundredth of the
//! Earth's. With one exposure for all, the inner planets burn out white or the outer ones are black.
//! So the camera is set, as a photographer's would be, for the light on what it is looking at: the
//! body that looks largest. Far from them all it is set for the light at the camera, but opens
//! no further than [`EXPOSURE_FAR_EV100`]. It goes from one to the other as a body grows from
//! [`EXPOSURE_SUBJECT_RAD`]'s first size to its second.

use bevy::core_pipeline::core_3d::Camera3d;
use bevy::math::DVec3;
use bevy::pbr::AmbientLight;
use bevy::prelude::{
    App, Commands, Entity, IntoSystemConfigs, Plugin, PostUpdate, Query, Res, ResMut, Transform,
    With,
};
use bevy::render::camera::Exposure;
use bevy::transform::TransformSystem;

use crate::core::scene::{Body, Scene};
use crate::input::camera::Place;
use crate::render::constants::{
    EXPOSURE_FAR_EV100, EXPOSURE_FILL, EXPOSURE_SUBJECT_RAD, EXPOSURE_WHITE,
    STAR_LUMENS_PER_SOLAR_LUMINOSITY,
};

/// The exposure value, at ISO 100, that draws white paper square on to light of `lux` at
/// [`EXPOSURE_WHITE`]; `None` in no light.
///
/// Paper sends `lux / π` back, and Bevy draws a luminance `L` as `L / (1.2 · 2^EV)`
/// (`Exposure::exposure`, bevy_render 0.14). At the Earth it comes to EV `14`, a stop more open than
/// a photographer's `15` for full sun.
///
/// # Examples
///
/// ```
/// use physics_sandbox::exposure_ev100;
///
/// let earth = exposure_ev100(120_000.0).unwrap();
/// assert!((earth - 13.96).abs() < 0.01);
/// // A quarter of the light takes two stops more.
/// assert!((earth - exposure_ev100(30_000.0).unwrap() - 2.0).abs() < 1e-5);
/// ```
pub fn exposure_ev100(lux: f32) -> Option<f32> {
    (lux > 0.0 && lux.is_finite())
        .then(|| (lux / (std::f32::consts::PI * 1.2 * EXPOSURE_WHITE)).log2())
}

/// The light every star of `scene` together throws on something at `place` that faces them, in lux.
pub fn starlight_lux(scene: &Scene, place: DVec3) -> f32 {
    scene
        .iter()
        .filter(|(_, prop)| prop.is_luminous())
        .map(|(_, prop)| {
            let away = prop.body.center().distance_squared(place) as f32;
            prop.luminosity_solar * STAR_LUMENS_PER_SOLAR_LUMINOSITY
                / (4.0 * std::f32::consts::PI * away.max(f32::MIN_POSITIVE))
        })
        .sum()
}

/// The exposure for a camera at `eye`; `None` in a scene no star lights.
pub fn exposure_at(scene: &Scene, eye: DVec3) -> Option<f32> {
    let (size, lux) = scene
        .iter()
        .filter_map(|(_, prop)| match &prop.body {
            Body::Sphere { radius, .. } => {
                let place = prop.body.center();
                let size = radius / (eye.distance(place) as f32).max(f32::MIN_POSITIVE);
                // A star shines by itself: what is near it is lit as the camera is.
                let lit = if prop.is_luminous() { eye } else { place };
                Some((size, lit))
            }
            _ => None,
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(size, lit)| (size, starlight_lux(scene, lit)))?;
    let near = exposure_ev100(lux)?;
    let [from, to] = EXPOSURE_SUBJECT_RAD;
    let share = ((size - from) / (to - from)).clamp(0.0, 1.0);
    let far = exposure_ev100(starlight_lux(scene, eye))?.max(EXPOSURE_FAR_EV100);
    Some(far + (near - far) * share)
}

/// The ambient light that keeps what no star lights just visible at `ev100`, Bevy's
/// `AmbientLight::brightness`: [`EXPOSURE_FILL`] of what paper in the star's light is drawn at.
///
/// It is no real light. Left at one strength it would grow with the exposure, and Saturn's night side
/// would be nearly as bright as its day.
pub fn fill_light(ev100: f32) -> f32 {
    EXPOSURE_FILL * EXPOSURE_WHITE / Exposure { ev100 }.exposure()
}

/// Bevy system: set the camera's exposure for what it is looking at. A scene without a star is left
/// as it is.
#[allow(clippy::type_complexity)]
pub fn adapt_exposure_system(
    mut commands: Commands,
    scene: Res<Scene>,
    cameras: Query<(Entity, &Transform, Option<&Place>, Option<&Exposure>), With<Camera3d>>,
    mut ambient: Option<ResMut<AmbientLight>>,
) {
    for (camera, transform, place, now) in &cameras {
        let Some(ev100) = exposure_at(&scene, Place::of(place, transform)) else {
            continue;
        };
        if now.is_none_or(|now| (now.ev100 - ev100).abs() > 1e-3) {
            commands.entity(camera).insert(Exposure { ev100 });
        }
        // None is left off, where an experiment is lit by nothing but what is in it.
        if let Some(ambient) = ambient.as_mut().filter(|light| light.brightness > 0.0) {
            let brightness = fill_light(ev100);
            if ambient.brightness != brightness {
                ambient.brightness = brightness;
            }
        }
    }
}

/// Adapts the camera's exposure to starlight.
pub struct ExposurePlugin;

impl Plugin for ExposurePlugin {
    fn build(&self, app: &mut App) {
        // Once the camera is where this frame is drawn from.
        app.add_systems(
            PostUpdate,
            adapt_exposure_system.after(TransformSystem::TransformPropagate),
        );
    }
}

#[cfg(test)]
#[path = "../../tst/render/exposure_tests.rs"]
mod tests;
