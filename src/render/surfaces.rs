//! The Sun, the planets, their moons and Saturn's rings, drawn as they are: the models and maps
//! made in Blender (`tools/blender/planets.py`, `assets/planets/`) in place of plain balls.
//!
//! # What is drawn
//!
//! A body whose name is in [`SURFACES`] gets its model (its true flattening, and for the Moon and
//! Mars their relief), its map, and its turn: its pole, and its spin at the scene's own time counted
//! from J2000, by [`attitude_of`]. A moon that keeps one face to its planet is turned to where the
//! planet is in the scene, since its orbit here is the simulation's and not the almanac's. Bodies
//! without a name there, and piles of particles, are drawn as before.
//!
//! The physics sees none of this. A body's transform still carries its true mean radius; the model
//! is in units of it.
//!
//! # When it is loaded
//!
//! Not until the body looks larger than [`SURFACE_LOAD_ANGLE_RAD`]: a map is up to `45 MB` on the GPU
//! with its smaller copies, and most planets are less than a pixel most of the time. Until it is in,
//! and if its files are missing, the plain ball stays. Maps are read and shrunk away from the main
//! thread.
//!
//! # How fast it may be seen to spin
//!
//! At `experiment_3`'s million times life the Earth turns twelve times a second, which on a screen is
//! a flicker that says nothing of its speed or even its direction. So no body is drawn turning
//! faster than [`SURFACE_MOST_TURNS_PER_S`]; below that its turn is the true one. Moons that face
//! their planet are never held back.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::asset::{AssetServer, Assets, Handle};
use bevy::color::{Color, LinearRgba};
use bevy::math::{DVec3, UVec4, Vec3, Vec4};
use bevy::pbr::{MaterialMeshBundle, NotShadowCaster, StandardMaterial};
use bevy::prelude::{
    default, AlphaMode, App, BuildChildren, Camera3d, Commands, Component, Entity, Image,
    IntoSystemConfigs, Mesh, Plugin, Query, Res, ResMut, Resource, Transform, Update, With,
    Without,
};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::TextureFormat;
use bevy::render::texture::{
    CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler,
    ImageSamplerDescriptor, ImageType,
};
use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task};

use crate::collision::collision::contact_is_simulated;
use crate::core::scene::{Body, Prop, Scene};
use crate::fluid::clouds::Picture;
use crate::projects::interstellar::attitude::{attitude_of, Attitude};
use crate::projects::interstellar::catalog::BodyNames;
use crate::render::bridge::sync_scene_to_ecs_system;
use crate::render::constants::{
    RING_SAMPLES, SATURN_RINGS_KM, SURFACE_LOAD_ANGLE_RAD, SURFACE_MOST_TURNS_PER_S,
    SURFACE_STAR_EMISSIVE,
};
use crate::render::eclipse::{BodyMaterial, EclipseExtension};
use crate::render::origin::DrawOrigin;
use crate::render::plugin::{update_eclipse_occluders_system, MirroredBody};
use crate::render::weather::{Weather, WeatherSeed};
use crate::time::observer::ObserverClock;
use crate::time::simulation::SimulationClock;

/// What one body is drawn from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surface {
    /// The body's name in its scene.
    pub name: &'static str,
    /// The name of its files in `assets/planets/`.
    pub file: &'static str,
    /// Whether it has a map of its slopes (`<file>_relief.jpg`).
    pub relief: bool,
    /// Whether it has a map of how rough it is (`<file>_rough.jpg`).
    pub rough: bool,
    /// Whether it has a picture of its clouds (`<file>_clouds.jpg`), which its winds carry.
    pub clouds: bool,
}

/// A surface with colours only.
const fn plain(name: &'static str, file: &'static str) -> Surface {
    Surface {
        name,
        file,
        relief: false,
        rough: false,
        clouds: false,
    }
}

/// Every body that has a model.
pub const SURFACES: [Surface; 14] = [
    plain("Sun", "sun"),
    plain("Mercury", "mercury"),
    plain("Venus", "venus"),
    Surface {
        rough: true,
        clouds: true,
        ..plain("Earth", "earth")
    },
    Surface {
        relief: true,
        ..plain("Moon", "moon")
    },
    Surface {
        relief: true,
        ..plain("Mars", "mars")
    },
    plain("Jupiter", "jupiter"),
    plain("Io", "io"),
    plain("Europa", "europa"),
    plain("Ganymede", "ganymede"),
    plain("Callisto", "callisto"),
    plain("Saturn", "saturn"),
    plain("Uranus", "uranus"),
    plain("Neptune", "neptune"),
];

/// The body with rings.
const RINGED: &str = "Saturn";
/// Its rings' files.
const RINGS_FILE: &str = "saturn_rings";

/// The folder the models and maps are in: `assets/planets`, by Bevy's rule for its root
/// (`BEVY_ASSET_ROOT`, else the crate's own folder).
pub fn planets_dir() -> PathBuf {
    let root = std::env::var_os("BEVY_ASSET_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    root.join("assets").join("planets")
}

/// `image` with ever smaller copies of itself after it, each pixel the mean of four, in linear
/// light if it is stored as sRGB: without them a distant map glitters. `image` must be 8-bit RGBA.
pub fn with_smaller_copies(mut image: Image) -> Image {
    let srgb = image.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb;
    let table: Vec<f32> = (0..256)
        .map(|v| {
            let c = v as f32 / 255.0;
            match srgb {
                true => Color::srgb(c, c, c).to_linear().red,
                false => c,
            }
        })
        .collect();
    let store = |c: f32| -> u8 {
        let c = match srgb {
            true => bevy::color::Srgba::from(LinearRgba::rgb(c, c, c)).red,
            false => c,
        };
        (c * 255.0 + 0.5) as u8
    };
    // The way back from linear light, looked up: exact to a level at this many steps.
    let back: Vec<u8> = (0..=16_384).map(|i| store(i as f32 / 16_384.0)).collect();
    let (mut w, mut h) = (image.width() as usize, image.height() as usize);
    let mut from = 0;
    let mut levels = 1;
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let next = image.data.len();
        image.data.reserve(nw * nh * 4);
        for y in 0..nh {
            for x in 0..nw {
                let at = |dx: usize, dy: usize| {
                    from + 4 * (((2 * y + dy).min(h - 1)) * w + (2 * x + dx).min(w - 1))
                };
                let four = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                for c in 0..4 {
                    let value = if c < 3 {
                        let sum: f32 = four.iter().map(|i| table[image.data[i + c] as usize]).sum();
                        back[(sum * 4_096.0 + 0.5) as usize]
                    } else {
                        let sum: u32 = four.iter().map(|i| u32::from(image.data[i + 3])).sum();
                        ((sum + 2) / 4) as u8
                    };
                    image.data.push(value);
                }
            }
        }
        from = next;
        (w, h) = (nw, nh);
        levels += 1;
    }
    image.texture_descriptor.mip_level_count = levels;
    image
}

/// A map from `assets/planets/`, ready to draw; `None`, with a warning, if it cannot be read.
pub(crate) fn read_map(file: &str, srgb: bool) -> Option<Image> {
    // Round the body without a seam; no further than the poles.
    let round = !file.starts_with(RINGS_FILE);
    read_picture(&planets_dir().join(file), srgb, round)
}

/// The picture at `path`, ready to draw, with its smaller copies; repeated from left to right if it
/// goes `round`. `None`, with a warning, if it cannot be read.
pub(crate) fn read_picture(path: &Path, srgb: bool, round: bool) -> Option<Image> {
    let kind = path.extension()?.to_str()?;
    let sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: match round {
            true => ImageAddressMode::Repeat,
            false => ImageAddressMode::ClampToEdge,
        },
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    let read = std::fs::read(path)
        .map_err(|e| e.to_string())
        .and_then(|bytes| {
            Image::from_buffer(
                &bytes,
                ImageType::Extension(kind),
                CompressedImageFormats::NONE,
                srgb,
                sampler,
                RenderAssetUsages::RENDER_WORLD,
            )
            .map_err(|e| e.to_string())
        });
    match read {
        Ok(image) => Some(with_smaller_copies(image)),
        Err(why) => {
            bevy::log::warn!("{}: {why}; drawn plain", path.display());
            None
        }
    }
}

/// A surface's maps, as they come off the disc.
struct Maps {
    colour: Option<Image>,
    relief: Option<Image>,
    rough: Option<Image>,
    clouds: Option<(Image, Arc<Picture>)>,
    rings: Option<Image>,
    /// How much of the light through the rings they stop, at [`RING_SAMPLES`] places outward.
    ring_hides: [f32; RING_SAMPLES],
}

fn read_maps(surface: Surface) -> Maps {
    let map = |ending: &str, srgb: bool| read_map(&format!("{}{ending}", surface.file), srgb);
    let rings = (surface.name == RINGED)
        .then(|| read_map(&format!("{RINGS_FILE}.png"), true))
        .flatten();
    Maps {
        colour: map(".jpg", true),
        relief: surface.relief.then(|| map("_relief.jpg", false)).flatten(),
        rough: surface.rough.then(|| map("_rough.jpg", false)).flatten(),
        clouds: surface
            .clouds
            .then(|| map("_clouds.jpg", false))
            .flatten()
            .map(|image| {
                let picture = Arc::new(picture_of(&image));
                (image, picture)
            }),
        ring_hides: rings.as_ref().map_or([0.0; RING_SAMPLES], ring_hides),
        rings,
    }
}

/// A picture of clouds from its map: how much each place's hide is its grey level.
pub fn picture_of(map: &Image) -> Picture {
    let (width, height) = (map.width() as usize, map.height() as usize);
    let cloud = map.data[..4 * width * height]
        .chunks(4)
        .map(|pixel| f32::from(pixel[0]) / 255.0)
        .collect();
    Picture::new(width, cloud)
}

/// How much of the light that falls straight through the rings they stop, at [`RING_SAMPLES`]
/// even steps from their inner edge to their outer, from their map's top row.
pub fn ring_hides(rings: &Image) -> [f32; RING_SAMPLES] {
    let width = rings.width() as usize;
    std::array::from_fn(|k| {
        let (from, to) = (k * width / RING_SAMPLES, (k + 1) * width / RING_SAMPLES);
        let sum: u32 = (from..to).map(|x| u32::from(rings.data[4 * x + 3])).sum();
        sum as f32 / (255 * (to - from)) as f32
    })
}

/// A surface on its way in, or in.
enum Loading {
    Reading(Handle<Mesh>, Option<Handle<Mesh>>, Task<Maps>),
    Ready(Box<Ready>),
    Missing,
}

/// A surface ready to draw.
#[derive(Clone)]
struct Ready {
    mesh: Handle<Mesh>,
    colour: Handle<Image>,
    relief: Option<Handle<Image>>,
    rough: Option<Handle<Image>>,
    clouds: Option<(Handle<Image>, Arc<Picture>)>,
    rings: Option<(Handle<Mesh>, Handle<Image>)>,
    ring_hides: [f32; RING_SAMPLES],
}

/// The surfaces asked for so far, by file.
#[derive(Resource, Default)]
pub struct Surfaces(HashMap<&'static str, Loading>);

/// On a body that is drawn from its model.
#[derive(Component, Debug)]
pub struct Surfaced {
    attitude: &'static Attitude,
    /// How far its drawn meridian is from the true one, in radians: what has been held back.
    pub behind_rad: f64,
    /// How long it has been seen to turn for, by its own spin: the scene's time less what has been
    /// held back.
    pub shown_s: f64,
}

/// On Saturn's rings, a child of Saturn.
#[derive(Component, Debug)]
pub struct Rings {
    /// Saturn's own entity.
    pub planet: Entity,
}

/// On a body with rings: how much they hide, for their shadow on it.
#[derive(Component, Debug)]
pub struct Ringed([f32; RING_SAMPLES]);

/// The surface of the body of this name.
pub fn surface_of(name: &str) -> Option<&'static Surface> {
    SURFACES.iter().find(|s| s.name == name)
}

/// Does a body of `radius` at `distance` look large enough to be worth its model?
pub fn worth_loading(radius: f32, distance: f32) -> bool {
    radius > distance * SURFACE_LOAD_ANGLE_RAD
}

/// Bevy system: ask for the model of every body near enough to be seen as more than a dot, and put
/// it on once it is in.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn dress_bodies_system(
    mut commands: Commands,
    scene: Res<Scene>,
    names: Option<Res<BodyNames>>,
    server: Option<Res<AssetServer>>,
    mut surfaces: ResMut<Surfaces>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<BodyMaterial>>,
    seed: Option<Res<WeatherSeed>>,
    camera: Query<&Transform, With<Camera3d>>,
    mut plain: Query<
        (
            Entity,
            &MirroredBody,
            &Transform,
            &mut Handle<Mesh>,
            &Handle<BodyMaterial>,
        ),
        (Without<Surfaced>, Without<Camera3d>),
    >,
) {
    let (Some(names), Some(server)) = (names, server) else {
        return;
    };
    let Ok(eye) = camera.get_single() else {
        return;
    };
    for (entity, id, place, mut mesh, material) in &mut plain {
        let Some((_, name)) = names.0.iter().find(|(named, _)| *named == id.0) else {
            continue;
        };
        let (Some(surface), Some(attitude)) = (surface_of(name), attitude_of(name)) else {
            continue;
        };
        // A particle shares its material with others of its colour.
        let Some(prop) = scene
            .get(id.0)
            .filter(|p| p.is_luminous() || !contact_is_simulated(p, p))
        else {
            continue;
        };
        if !worth_loading(place.scale.x, eye.translation.distance(place.translation)) {
            continue;
        }
        let loading = surfaces.0.entry(surface.file).or_insert_with(|| {
            let shape = |file: &str| server.load(format!("planets/{file}.glb#Mesh0/Primitive0"));
            let wanted = *surface;
            Loading::Reading(
                shape(surface.file),
                (surface.name == RINGED).then(|| shape(RINGS_FILE)),
                AsyncComputeTaskPool::get().spawn(async move { read_maps(wanted) }),
            )
        });
        if let Loading::Reading(shape, ring_shape, task) = loading {
            use bevy::asset::LoadState;
            if matches!(server.load_state(shape.id()), LoadState::Failed(_)) {
                *loading = Loading::Missing;
                continue;
            }
            let ring_in = ring_shape.as_ref().is_none_or(|r| meshes.get(r).is_some());
            if meshes.get(&*shape).is_none() || !ring_in {
                continue;
            }
            let Some(maps) = block_on(future::poll_once(task)) else {
                continue;
            };
            let Some(colour) = maps.colour else {
                *loading = Loading::Missing;
                continue;
            };
            // Slopes are drawn along the map's own east and north, which the model does not carry.
            let sloped = maps.relief.is_some()
                && meshes
                    .get_mut(&*shape)
                    .is_some_and(|mesh| mesh.generate_tangents().is_ok());
            *loading = Loading::Ready(Box::new(Ready {
                mesh: shape.clone(),
                colour: images.add(colour),
                relief: maps.relief.filter(|_| sloped).map(|map| images.add(map)),
                rough: maps.rough.map(|map| images.add(map)),
                clouds: maps.clouds.map(|(map, picture)| (images.add(map), picture)),
                rings: ring_shape
                    .clone()
                    .zip(maps.rings.map(|map| images.add(map))),
                ring_hides: maps.ring_hides,
            }));
        }
        let Loading::Ready(ready) = loading else {
            continue;
        };
        let glows = prop.is_luminous();
        if let Some(material) = materials.get_mut(material) {
            wear(&mut material.base, ready, glows);
        }
        *mesh = ready.mesh.clone();
        commands.entity(entity).insert(Surfaced {
            attitude,
            behind_rad: 0.0,
            shown_s: 0.0,
        });
        if let Some((drawn, picture)) = &ready.clouds {
            commands.entity(entity).insert(Weather::new(
                picture.clone(),
                drawn.clone(),
                &mut images,
                attitude.turned_by(1.0),
                seed.as_deref().copied().unwrap_or_default(),
            ));
        }
        if let Some((ring_mesh, ring_map)) = &ready.rings {
            let material = materials.add(BodyMaterial {
                base: ring_material(ring_map.clone()),
                extension: EclipseExtension::default(),
            });
            commands
                .entity(entity)
                .insert(Ringed(ready.ring_hides))
                .with_children(|planet| {
                    planet.spawn((
                        MaterialMeshBundle::<BodyMaterial> {
                            mesh: ring_mesh.clone(),
                            material,
                            ..default()
                        },
                        Rings { planet: entity },
                        NotShadowCaster,
                    ));
                });
        }
    }
}

/// Put a surface's maps on a body's material.
fn wear(base: &mut StandardMaterial, ready: &Ready, glows: bool) {
    base.perceptual_roughness = 1.0;
    // Ground and cloud have none of the shine Bevy gives a surface by default; the sea has.
    base.reflectance = if ready.rough.is_some() { 0.35 } else { 0.0 };
    base.metallic_roughness_texture.clone_from(&ready.rough);
    base.normal_map_texture.clone_from(&ready.relief);
    if glows {
        // A star shines by itself: its map says how brightly, and nothing else lights it.
        base.base_color = Color::BLACK;
        base.emissive = LinearRgba::rgb(
            SURFACE_STAR_EMISSIVE,
            SURFACE_STAR_EMISSIVE,
            SURFACE_STAR_EMISSIVE,
        );
        base.emissive_texture = Some(ready.colour.clone());
    } else {
        base.base_color = Color::WHITE;
        base.base_color_texture = Some(ready.colour.clone());
    }
}

/// Saturn's rings' material: a sheet of ice that is seen from both sides, and through.
fn ring_material(map: Handle<Image>) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(map),
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        // Some of the light comes through to the dark side.
        diffuse_transmission: 0.3,
        ..default()
    }
}

/// How much further behind the true meridian a body's drawn one falls in a frame in which it
/// turns by `turn_rad` in `real_s` seconds of watching: nothing, unless that is faster than
/// [`SURFACE_MOST_TURNS_PER_S`].
pub fn held_back(turn_rad: f64, real_s: f64) -> f64 {
    let most = std::f64::consts::TAU * SURFACE_MOST_TURNS_PER_S * real_s;
    turn_rad - turn_rad.clamp(-most, most)
}

/// Bevy system: turn every body drawn from its model as its attitude says. Runs after the scene's
/// places are copied, which leaves every body unturned.
pub fn turn_bodies_system(
    scene: Res<Scene>,
    names: Option<Res<BodyNames>>,
    clock: Res<SimulationClock>,
    watched: Res<ObserverClock>,
    mut bodies: Query<(&MirroredBody, &mut Surfaced, &mut Transform)>,
) {
    let place = |name: &str| -> Option<DVec3> {
        let id = names.as_ref()?.0.iter().find(|(_, n)| *n == name)?.0;
        Some(scene.get(id)?.body.center())
    };
    for (id, mut surfaced, mut transform) in &mut bodies {
        let attitude = surfaced.attitude;
        let to_planet = attitude
            .faces
            .and_then(place)
            .and_then(|planet| attitude.facing(planet - scene.get(id.0)?.body.center()));
        let turn = to_planet.unwrap_or_else(|| {
            let step = attitude.turned_by(clock.last_step().seconds());
            let held = held_back(step, f64::from(watched.motion_step_seconds()));
            surfaced.behind_rad = (surfaced.behind_rad + held).rem_euclid(std::f64::consts::TAU);
            surfaced.shown_s += (step - held) / attitude.turned_by(1.0);
            let true_meridian =
                attitude.meridian_deg.to_radians() + attitude.turned_by(clock.elapsed_seconds());
            attitude.at_meridian(
                (true_meridian - surfaced.behind_rad).rem_euclid(std::f64::consts::TAU),
            )
        });
        transform.rotation = turn.as_quat();
    }
}

/// Bevy system: what the rings and their planet do to each other's light, and a star's darker
/// edge. Runs after the eclipse's own system, which has just written where the star and the other
/// bodies are.
pub fn light_rings_system(
    scene: Res<Scene>,
    mut materials: ResMut<Assets<BodyMaterial>>,
    planets: Query<(&MirroredBody, &Transform, &Handle<BodyMaterial>, &Ringed), Without<Rings>>,
    rings: Query<(&Rings, &Handle<BodyMaterial>)>,
    stars: Query<(&MirroredBody, &Handle<BodyMaterial>), With<Surfaced>>,
    origin: Option<Res<DrawOrigin>>,
) {
    let origin = DrawOrigin::or_zero(origin.as_deref());
    for (id, handle) in &stars {
        if scene.get(id.0).is_some_and(Prop::is_luminous) {
            if let Some(material) = materials.get_mut(handle) {
                material.extension.uniform.count.z = 1;
            }
        }
    }
    for (rings, ring_handle) in &rings {
        let Ok((id, place, planet_handle, hides)) = planets.get(rings.planet) else {
            continue;
        };
        let Some(body @ Body::Sphere { radius, .. }) = scene.get(id.0).map(|p| &p.body) else {
            continue;
        };
        let centre = (body.center() - origin).as_vec3();
        let Some(planet) = materials.get_mut(planet_handle) else {
            continue;
        };
        let uniform = &mut planet.extension.uniform;
        uniform.ring_pole = (place.rotation * Vec3::Y).extend(1.0);
        uniform.ring_centre = centre.extend(0.0);
        let [inner, outer, mean] = SATURN_RINGS_KM.map(|km| km as f32);
        uniform.ring_edges = Vec4::new(inner / mean * radius, outer / mean * radius, 0.0, 0.0);
        for (k, four) in hides.0.chunks(4).enumerate() {
            uniform.ring_hides[k] = Vec4::from_slice(four);
        }
        // The rings see the same star past the same bodies, and past their planet too.
        let mut on_rings = *uniform;
        on_rings.ring_pole = Vec4::ZERO;
        let count = (on_rings.count.x as usize).min(on_rings.spheres.len() - 1);
        on_rings.spheres[count] = centre.extend(*radius);
        on_rings.count = UVec4::new(count as u32 + 1, 1, 0, 0);
        if let Some(material) = materials.get_mut(ring_handle) {
            material.extension.uniform = on_rings;
        }
    }
}

/// Draws the Sun, the planets and their moons from their models.
pub struct SurfacesPlugin;

impl Plugin for SurfacesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Surfaces>().add_systems(
            Update,
            (
                dress_bodies_system.after(sync_scene_to_ecs_system),
                turn_bodies_system
                    .after(dress_bodies_system)
                    .before(update_eclipse_occluders_system),
                light_rings_system.after(update_eclipse_occluders_system),
            ),
        );
    }
}

#[cfg(test)]
#[path = "../../tst/render/surfaces_tests.rs"]
mod tests;
