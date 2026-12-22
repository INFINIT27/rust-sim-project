//! Two black holes drawn on the GPU: every pixel's light followed through their superposed
//! metric.
//!
//! As [`crate::render::black_hole_view`] is for one hole: a sphere round the pair's centre of mass
//! carries [`BinaryMaterial`], whose fragment shader (`assets/shaders/binary_black_hole.wgsl`)
//! follows the light reaching the camera through each pixel backwards until it falls into either
//! hole or comes from the sky. The shader is a transcription of [`crate::render::binary_ray`], its
//! Rust twin, where the physics is tested. Only the sphere's back faces are drawn, and it grows to
//! hold the camera ([`sphere_radius_m`]), so every pixel looks through it and the whole sky is
//! lensed.
//!
//! The holes move every frame, so the uniform is rewritten every frame from
//! [`Scene::binary`](crate::core::scene::Scene::binary). At the merger the scene has no binary any
//! more and the sphere is removed; the single hole's view
//! ([`crate::render::black_hole_view`]) takes over.
//!
//! It shares the single hole's switches: the ray-marcher on or off and its quality, and the stars
//! ([`PerformanceSettings`]), and `V` ([`BlackHoleView`]), which here puts a test pattern of
//! latitude and longitude lines on the sky ([`crate::render::binary_ray::sky_pattern`]) to show the
//! lens's distortion. The holes' own bodies are hidden while the pair is ray-marched
//! ([`hide_hole_body_system`](crate::render::black_hole_view::hide_hole_body_system)).
//!
//! # Limits
//!
//! The holes frozen at the frame and not boosted (see [`crate::render::binary_ray`]), and the rest of
//! the scene is not lensed.
//!
//! # The disc
//!
//! The circumbinary disc ([`crate::render::binary_disc`]) is splatted every frame into the gas
//! texture ([`update_binary_gas_texture_system`]), which the shader reads wherever light crosses the
//! orbit's plane: how much of it the gas covers and how fast it moves there.

use bevy::app::{App, Plugin, Update};
use bevy::asset::{Asset, Assets, Handle};
use bevy::core_pipeline::core_3d::Camera3d;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::With;
use bevy::ecs::schedule::IntoSystemConfigs;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::math::{primitives::Sphere, UVec4, Vec3, Vec4};
use bevy::pbr::{
    Material, MaterialMeshBundle, MaterialPipeline, MaterialPipelineKey, MaterialPlugin,
    NotShadowCaster,
};
use bevy::reflect::TypePath;
use bevy::render::alpha::AlphaMode;
use bevy::render::mesh::{Mesh, MeshVertexBufferLayoutRef, Meshable};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, Face, RenderPipelineDescriptor, ShaderRef, SpecializedMeshPipelineError,
    TextureDimension, TextureFormat,
};
use bevy::render::texture::{
    Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor,
};
use bevy::render::view::Visibility;
use bevy::transform::components::{GlobalTransform, Transform};

use crate::core::binary::BinaryHoles;
use crate::core::scene::Scene;
use crate::performance::PerformanceSettings;
use crate::physics_utils::relativity::binary::mass_fractions;
use crate::render::binary_disc::{splat_binary_gas, temperature_scale_k, BinaryDisc, PlaneHoles};
use crate::render::binary_ray::RayBinary;
use crate::render::black_hole_view::{ray_marched, BlackHoleView};
use crate::render::constants::{
    BINARY_DISC_OUTER_M, BINARY_DISC_STREAM_FLUX, BINARY_RAY_SKY_M, BINARY_SHADER_PATH,
    BLACK_HOLE_EXPOSURE, BLACK_HOLE_VIEW_CAMERA_MARGIN, CAMERA_FAR_UNITS, DISC_GAS_TEXTURE_HEIGHT,
    DISC_GAS_TEXTURE_WIDTH,
};
use crate::render::sky::{SkyAssets, SkyBinding, SkyUniform};

pub use uniform::BinaryUniform;

/// Wrapper module for [`BinaryUniform`], for the same `dead_code` reason as
/// [`BlackHoleUniform`](crate::render::black_hole_view::BlackHoleUniform)'s.
mod uniform {
    #![allow(dead_code)]

    use bevy::math::{UVec4, Vec4};
    use bevy::render::render_resource::ShaderType;

    /// The two holes and the march's settings, as the shader reads them. All `vec4`s, so the
    /// layout is the same on every driver.
    #[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
    pub struct BinaryUniform {
        /// `xyz`: the centre of mass in world units. `w`: world units per total mass `M`.
        pub centre: Vec4,
        /// The heavier hole: `xyz` where it is, in `M`, Kerr–Schild axes, from the centre of mass;
        /// `w` its mass, a fraction of `M`.
        pub heavy: Vec4,
        /// The lighter hole, as `heavy`.
        pub light: Vec4,
        /// `x`: the step fraction. `y`: the sphere's radius, in `M`. `z`: the exposure.
        pub march: Vec4,
        /// `x`: the most steps per ray. `y`: what to draw, `0` the sky and `1` the test pattern.
        /// `w`: `1` for stars on the sky.
        pub limits: UVec4,
        /// The disc: inner and outer edge (in `M`), temperature scale `T_s` (kelvin), and the
        /// streams' flux, as [`RayBinary::disc`](crate::render::binary_ray::RayBinary::disc).
        pub disc: Vec4,
    }
}

/// World axes to the Kerr–Schild axes the shader works in, `(x, y, z) → (z, x, y)`: the orbit's
/// axis, world `+Y`, becomes `+z`.
pub fn to_kerr_schild(v: Vec3) -> Vec3 {
    Vec3::new(v.z, v.x, v.y)
}

impl BinaryUniform {
    /// The uniform for `binary`, drawn as `view` with `settings`' quality and stars, on a sphere
    /// `sphere_m` total masses across.
    pub fn new(
        binary: &BinaryHoles,
        view: BlackHoleView,
        settings: &PerformanceSettings,
        sphere_m: f32,
    ) -> Self {
        let (heavy_at, light_at) = binary.orbit.positions();
        let (heavy, light) = mass_fractions(binary.orbit.nu);
        BinaryUniform {
            centre: binary
                .centre_units
                .as_vec3()
                .extend(binary.units_per_mass() as f32),
            heavy: to_kerr_schild(heavy_at.as_vec3()).extend(heavy as f32),
            light: to_kerr_schild(light_at.as_vec3()).extend(light as f32),
            march: Vec4::new(
                settings.black_hole_quality.step_fraction(),
                sphere_m,
                BLACK_HOLE_EXPOSURE,
                0.0,
            ),
            limits: UVec4::new(
                settings.black_hole_quality.max_steps(),
                u32::from(view == BlackHoleView::Pattern),
                0,
                u32::from(settings.sky.shows_sky()),
            ),
            disc: binary_disc_settings(binary),
        }
    }

    /// World units per `M`.
    pub fn units_per_mass(&self) -> f32 {
        self.centre.w
    }

    /// The pair as the twin sees it, rebuilt from the uniform's numbers.
    pub fn ray_binary(&self) -> RayBinary {
        RayBinary {
            holes: [self.heavy, self.light],
            step_fraction: self.march.x,
            max_steps: self.limits.x,
            disc: self.disc,
        }
    }
}

/// The disc's numbers for the uniform: its inner edge where the binary has it now
/// ([`PlaneHoles::inner_edge`]), its outer edge ([`BINARY_DISC_OUTER_M`]), its temperature scale
/// ([`temperature_scale_k`]), and the streams' flux ([`BINARY_DISC_STREAM_FLUX`]).
pub fn binary_disc_settings(binary: &BinaryHoles) -> Vec4 {
    let inner = PlaneHoles::of(binary).inner_edge();
    let scale = temperature_scale_k(binary.total_mass_kg, inner).unwrap_or(0.0);
    Vec4::new(
        inner as f32,
        BINARY_DISC_OUTER_M as f32,
        scale as f32,
        BINARY_DISC_STREAM_FLUX,
    )
}

/// How big the ray-marched sphere must be, in `M`, for a camera `camera_m` total masses from the
/// centre of mass: at least [`BINARY_RAY_SKY_M`], and big enough to hold the camera with room to
/// spare ([`BLACK_HOLE_VIEW_CAMERA_MARGIN`]); but inside the camera's far plane, `far_m`.
pub fn sphere_radius_m(camera_m: f32, far_m: f32) -> f32 {
    (BINARY_RAY_SKY_M.max(BLACK_HOLE_VIEW_CAMERA_MARGIN * camera_m)).min(0.9 * far_m)
}

/// The material that ray-marches the pair: [`BinaryUniform`] at `@group(2) @binding(0)`, the gas
/// texture at bindings `1` (texture) and `2` (sampler), and the sky at `10` to `15`
/// ([`SkyBinding`]).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct BinaryMaterial {
    /// Rewritten every frame ([`sync_binary_view_system`]).
    #[uniform(0)]
    pub uniform: BinaryUniform,
    /// The disc's gas over the plane round the centre of mass ([`splat_binary_gas`]), rewritten
    /// every frame by [`update_binary_gas_texture_system`].
    #[texture(1)]
    #[sampler(2)]
    pub gas: Handle<Image>,
    /// The sky's uniform ([`SkyBinding`]), at `10`.
    #[uniform(10)]
    pub sky: SkyUniform,
    /// The Milky Way, at `11`, read with its sampler at `12`.
    #[texture(11, dimension = "cube")]
    #[sampler(12)]
    pub milkyway: Handle<Image>,
    /// The stars' glow, near and far, at `13`.
    #[texture(13, dimension = "cube_array")]
    pub starglow: Handle<Image>,
    /// The stars, at `14`.
    #[texture(14, sample_type = "u_int")]
    pub stars: Handle<Image>,
    /// The star cells' offsets, at `15`.
    #[texture(15, sample_type = "u_int")]
    pub star_cells: Handle<Image>,
}

impl BinaryMaterial {
    /// The sky it binds.
    pub fn sky_binding(&self) -> SkyBinding {
        SkyBinding {
            uniform: self.sky,
            milkyway: self.milkyway.clone(),
            starglow: self.starglow.clone(),
            stars: self.stars.clone(),
            cells: self.star_cells.clone(),
        }
    }

    /// Bind `sky`.
    pub fn set_sky(&mut self, sky: &SkyBinding) {
        self.sky = sky.uniform;
        self.milkyway = sky.milkyway.clone();
        self.starglow = sky.starglow.clone();
        self.stars = sky.stars.clone();
        self.star_cells = sky.cells.clone();
    }
}

/// A gas texture holding `data` ([`splat_binary_gas`]): four bytes a texel, filtered linearly,
/// wrapping round the centre of mass and clamped at the centre and the edge.
pub fn binary_gas_image(data: Vec<u8>) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: DISC_GAS_TEXTURE_WIDTH as u32,
            height: DISC_GAS_TEXTURE_HEIGHT as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..Default::default()
    });
    image
}

/// The texels of a disc with no gas: nothing covered, no velocity.
pub fn empty_binary_gas() -> Vec<u8> {
    [0u8, 128, 128, 255].repeat(DISC_GAS_TEXTURE_WIDTH * DISC_GAS_TEXTURE_HEIGHT)
}

impl Material for BinaryMaterial {
    fn fragment_shader() -> ShaderRef {
        BINARY_SHADER_PATH.into()
    }

    /// Opaque while the sky has stars or the pattern, so every pixel is covered and writes its
    /// depth; blended otherwise, so the sky is discarded and the scene's background shows.
    fn alpha_mode(&self) -> AlphaMode {
        if self.uniform.limits.w == 1 || self.uniform.limits.y == 1 {
            AlphaMode::Opaque
        } else {
            AlphaMode::Blend
        }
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

/// Marks the sphere the pair is ray-marched on.
#[derive(Component, Clone, Copy, Debug)]
pub struct BinarySphere;

/// Where the unit sphere goes for `uniform`: on the centre of mass, scaled to the sphere's radius.
pub fn binary_sphere_transform(uniform: &BinaryUniform) -> Transform {
    Transform::from_translation(uniform.centre.truncate())
        .with_scale(Vec3::splat(uniform.march.y * uniform.units_per_mass()))
}

/// The uniform the scene's binary is drawn with, for a camera at `camera` (world units), or `None`
/// without one.
pub fn wanted_uniform(
    scene: &Scene,
    view: BlackHoleView,
    settings: &PerformanceSettings,
    camera: Option<Vec3>,
) -> Option<BinaryUniform> {
    let binary = scene.binary.as_ref()?;
    let units = binary.units_per_mass() as f32;
    let centre = binary.centre_units.as_vec3();
    let camera_m = camera.map_or(0.0, |camera| camera.distance(centre) / units);
    let sphere_m = sphere_radius_m(camera_m, CAMERA_FAR_UNITS / units);
    Some(BinaryUniform::new(binary, view, settings, sphere_m))
}

/// Bevy system that keeps one ray-marched sphere on the scene's binary black hole: spawned when
/// there is one, updated every frame as the holes move, hidden while the ray-marcher is off
/// ([`ray_marched`]), and removed when there is none (after the merger).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn sync_binary_view_system(
    mut commands: Commands,
    scene: Res<Scene>,
    view: Res<BlackHoleView>,
    settings: Option<Res<PerformanceSettings>>,
    sky: Option<Res<SkyAssets>>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<BinaryMaterial>>,
    mut spheres: Query<
        (
            Entity,
            &Handle<BinaryMaterial>,
            &mut Transform,
            &mut Visibility,
        ),
        With<BinarySphere>,
    >,
) {
    let settings = settings.map_or_else(PerformanceSettings::default, |s| *s);
    let camera = cameras.iter().next().map(|camera| camera.translation());
    let wanted = wanted_uniform(&scene, *view, &settings, camera);
    let sky = SkyBinding::new(sky.as_deref(), settings.sky);
    let visibility = if ray_marched(Some(&settings)) {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    let mut kept = false;
    for (entity, handle, mut transform, mut shown) in &mut spheres {
        match wanted {
            Some(uniform) if !kept => {
                kept = true;
                let placed = binary_sphere_transform(&uniform);
                if *transform != placed {
                    *transform = placed;
                }
                if materials.get(handle).map(|m| m.uniform) != Some(uniform) {
                    if let Some(material) = materials.get_mut(handle) {
                        material.uniform = uniform;
                    }
                }
                if materials
                    .get(handle)
                    .is_some_and(|m| m.sky_binding() != sky)
                {
                    if let Some(material) = materials.get_mut(handle) {
                        material.set_sky(&sky);
                    }
                }
                if *shown != visibility {
                    *shown = visibility;
                }
            }
            _ => commands.entity(entity).despawn(),
        }
    }

    if let (Some(uniform), false) = (wanted, kept) {
        commands.spawn((
            MaterialMeshBundle {
                mesh: meshes.add(Sphere::new(1.0).mesh().uv(64, 32)),
                material: materials.add({
                    let mut material = BinaryMaterial {
                        uniform,
                        gas: images.add(binary_gas_image(empty_binary_gas())),
                        ..Default::default()
                    };
                    material.set_sky(&sky);
                    material
                }),
                transform: binary_sphere_transform(&uniform),
                visibility,
                ..Default::default()
            },
            NotShadowCaster,
            BinarySphere,
        ));
    }
}

/// Bevy system that splats the circumbinary disc's clumps into the gas texture every frame
/// ([`splat_binary_gas`]) while the pair is ray-marched.
pub fn update_binary_gas_texture_system(
    scene: Res<Scene>,
    settings: Option<Res<PerformanceSettings>>,
    disc: Option<Res<BinaryDisc>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<BinaryMaterial>>,
    spheres: Query<&Handle<BinaryMaterial>, With<BinarySphere>>,
) {
    let (Some(binary), Some(disc)) = (scene.binary.as_ref(), disc) else {
        return;
    };
    if !ray_marched(settings.as_deref()) {
        return;
    }
    let data = splat_binary_gas(disc.clumps(), &PlaneHoles::of(binary), BINARY_DISC_OUTER_M);
    for handle in &spheres {
        // Touching the material too makes Bevy rebuild its bind group with the new texture.
        let Some(material) = materials.get_mut(handle) else {
            continue;
        };
        if let Some(image) = images.get_mut(&material.gas) {
            image.data = data.clone();
        }
    }
}

/// Draws the scene's binary black hole by ray-marching it on the GPU.
///
/// Add it after [`BlackHoleViewPlugin`](super::black_hole_view::BlackHoleViewPlugin), whose view
/// switch it reads. Needs the render app; without one (headless) it adds nothing.
pub struct BinaryViewPlugin;

impl Plugin for BinaryViewPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<bevy::render::RenderPlugin>() {
            return;
        }
        app.add_plugins(MaterialPlugin::<BinaryMaterial>::default());
        app.add_systems(
            Update,
            (sync_binary_view_system, update_binary_gas_texture_system)
                .chain()
                .after(crate::render::black_hole_view::toggle_black_hole_view_system)
                .after(crate::render::binary_disc::advance_binary_disc_system),
        );
    }
}

#[cfg(test)]
#[path = "../../tst/render/binary_view_tests.rs"]
mod tests;
