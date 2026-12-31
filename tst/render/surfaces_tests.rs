//! Unit tests for the [`crate::render::surfaces`] module.
//!
//! Compiled as a private `#[cfg(test)] mod tests` inside `src/render/surfaces.rs` via `#[path]`.
//!
//! The models are read as the app reads them, by Bevy's own loader in an app without a window, so
//! what is measured is what is drawn. How it looks is for a person to judge.

use bevy::asset::{AssetApp, AssetPlugin};
use bevy::ecs::system::RunSystemOnce;
use bevy::gltf::GltfPlugin;
use bevy::math::DQuat;
use bevy::prelude::{HierarchyPlugin, TransformPlugin};
use bevy::render::mesh::VertexAttributeValues;
use bevy::MinimalPlugins;

use super::*;
use crate::projects::interstellar::catalog::ExperimentId;
use crate::projects::interstellar::constants::{
    ATTITUDES, SOLAR_SYSTEM_PLANETS, SOLAR_SYSTEM_SUN_RADIUS_M,
};
use crate::render::eclipse::ring_light;

/// An app without a window that can load a model.
fn loader() -> App {
    let mut app = unfinished();
    app.finish();
    app.cleanup();
    app
}

/// The same, still taking plugins.
fn unfinished() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        // Found however the tests are started, as `main.rs` sees to for the app.
        AssetPlugin {
            file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
            ..default()
        },
        HierarchyPlugin,
        TransformPlugin,
    ))
    .init_asset::<Mesh>()
    .init_asset::<Image>()
    .init_asset::<StandardMaterial>()
    .init_asset::<BodyMaterial>()
    .init_asset::<bevy::scene::Scene>()
    .add_plugins(GltfPlugin::default());
    app
}

/// Run `app` until `done`, for at most a minute.
fn run_until(app: &mut App, mut done: impl FnMut(&mut App) -> bool) {
    let start = std::time::Instant::now();
    while !done(app) {
        assert!(start.elapsed().as_secs() < 60, "not loaded in a minute");
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// The model in `file`, as the app gets it.
fn model(app: &mut App, file: &str) -> Mesh {
    let handle: Handle<Mesh> = app
        .world()
        .resource::<AssetServer>()
        .load(format!("planets/{file}.glb#Mesh0/Primitive0"));
    run_until(app, |app| {
        app.world()
            .resource::<Assets<Mesh>>()
            .get(&handle)
            .is_some()
    });
    app.world_mut()
        .resource_mut::<Assets<Mesh>>()
        .remove(&handle)
        .unwrap()
}

fn threes(mesh: &Mesh, what: bevy::render::mesh::MeshVertexAttribute) -> Vec<Vec3> {
    match mesh.attribute(what) {
        Some(VertexAttributeValues::Float32x3(all)) => all.iter().map(|v| Vec3::from(*v)).collect(),
        other => panic!("{other:?}"),
    }
}

fn places(mesh: &Mesh) -> Vec<[f32; 2]> {
    match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        Some(VertexAttributeValues::Float32x2(all)) => all.clone(),
        other => panic!("{other:?}"),
    }
}

/// The body's radius in its scenes, km.
fn scene_radius_km(name: &str) -> f64 {
    use crate::projects::interstellar::constants::{EARTH_MOONS, JOVIAN_MOONS};
    let m = match name {
        "Sun" => SOLAR_SYSTEM_SUN_RADIUS_M,
        "Moon" => EARTH_MOONS[0].radius_m,
        _ => SOLAR_SYSTEM_PLANETS
            .iter()
            .find(|p| p.name == name)
            .map(|p| p.radius_m)
            .or_else(|| {
                JOVIAN_MOONS
                    .iter()
                    .find(|m| m.name == name)
                    .map(|m| m.radius_m)
            })
            .unwrap(),
    };
    m / 1e3
}

/// The pixel of `map` at a latitude and a longitude, degrees.
fn at(map: &Image, latitude: f64, longitude: f64) -> [i32; 3] {
    let (w, h) = (f64::from(map.width()), f64::from(map.height()));
    let x = ((longitude + 180.0).rem_euclid(360.0) / 360.0 * w) as usize % w as usize;
    let y = ((90.0 - latitude) / 180.0 * h) as usize;
    let i = 4 * (y * w as usize + x);
    [0, 1, 2].map(|c| i32::from(map.data[i + c]))
}

#[test]
fn every_body_of_the_suns_family_has_a_surface_an_attitude_and_its_files() {
    for id in [
        ExperimentId::SolarSystem,
        ExperimentId::Jovian,
        ExperimentId::ScaleCheck,
        ExperimentId::EarthMoon,
    ] {
        let experiment = id.build(42);
        let mut named = 0;
        for (body, prop) in experiment.scene.iter() {
            if !matches!(prop.body, Body::Sphere { .. }) {
                continue;
            }
            let name = experiment.names.label(body);
            assert!(surface_of(&name).is_some(), "{id:?}: {name} has no surface");
            assert!(
                attitude_of(&name).is_some(),
                "{id:?}: {name} has no attitude"
            );
            named += 1;
        }
        assert!(named >= 2, "{id:?}");
    }
    for surface in SURFACES {
        let mut files = vec![
            format!("{}.glb", surface.file),
            format!("{}.jpg", surface.file),
        ];
        if surface.relief {
            files.push(format!("{}_relief.jpg", surface.file));
        }
        if surface.rough {
            files.push(format!("{}_rough.jpg", surface.file));
        }
        if surface.clouds {
            files.push(format!("{}_clouds.jpg", surface.file));
        }
        for file in files {
            assert!(planets_dir().join(&file).is_file(), "{file} is missing");
        }
    }
    assert_eq!(SURFACES.len(), ATTITUDES.len());
}

#[test]
fn every_model_has_the_iau_s_radii_and_wears_its_map_the_right_way() {
    // Archinal et al. (2018), as read in NAIF's `pck00011.tpc`, km: towards longitude 0, towards 90°
    // east, and to the north pole.
    let radii: [(&str, [f64; 3]); 14] = [
        ("Sun", [695_700.0, 695_700.0, 695_700.0]),
        ("Mercury", [2_440.53, 2_440.53, 2_438.26]),
        ("Venus", [6_051.8, 6_051.8, 6_051.8]),
        ("Earth", [6_378.136_6, 6_378.136_6, 6_356.751_9]),
        ("Moon", [1_737.4, 1_737.4, 1_737.4]),
        ("Mars", [3_396.19, 3_396.19, 3_376.20]),
        ("Jupiter", [71_492.0, 71_492.0, 66_854.0]),
        ("Io", [1_829.4, 1_819.4, 1_815.7]),
        ("Europa", [1_562.6, 1_560.3, 1_559.5]),
        ("Ganymede", [2_631.2, 2_631.2, 2_631.2]),
        ("Callisto", [2_410.3, 2_410.3, 2_410.3]),
        ("Saturn", [60_268.0, 60_268.0, 54_364.0]),
        ("Uranus", [25_559.0, 25_559.0, 24_973.0]),
        ("Neptune", [24_764.0, 24_764.0, 24_341.0]),
    ];
    let mut app = loader();
    for (name, [a, b, c]) in radii {
        let surface = surface_of(name).unwrap();
        let mesh = model(&mut app, surface.file);
        let km = scene_radius_km(name);
        // A body with relief is off its smooth figure by its mountains: under 22 km on Mars
        // (Olympus Mons), 11 km on the Moon. The rest are as round as `f32` stores them.
        let within = match name {
            "Mars" => 22.0,
            "Moon" => 11.0,
            _ => 2e-6 * a,
        };
        let points = threes(&mesh, Mesh::ATTRIBUTE_POSITION);
        for (p, [u, v]) in points.iter().zip(places(&mesh)) {
            let p = p.as_dvec3() * km;
            // Off the ellipsoid, along the line from the middle.
            let stretch = (p / DVec3::new(a, c, b)).length();
            let off = p.length() * (1.0 - 1.0 / stretch);
            assert!(off.abs() < within, "{name}: {off} km off at {p}");
            // The map runs from 180° west, north at the top.
            if p.y.abs() < 0.999 * c {
                let longitude = (-p.z).atan2(p.x).to_degrees();
                let drawn = f64::from(u) * 360.0 - 180.0;
                let apart = (longitude - drawn + 540.0).rem_euclid(360.0) - 180.0;
                assert!(apart.abs() < 0.2, "{name}: {longitude} wears {drawn}");
            }
            assert_eq!(p.y > 0.05 * c, v < 0.5 && p.y > 0.05 * c, "{name}");
        }
    }
}

#[test]
fn saturn_s_rings_are_where_they_are_published_to_be() {
    let mut app = loader();
    let mesh = model(&mut app, RINGS_FILE);
    let [inner, outer, mean] = SATURN_RINGS_KM;
    assert!((scene_radius_km("Saturn") - mean).abs() < 1e-6);
    let mut seen = [0, 0];
    for (p, [u, _]) in threes(&mesh, Mesh::ATTRIBUTE_POSITION)
        .iter()
        .zip(places(&mesh))
    {
        let km = f64::from(p.length()) * mean;
        assert!(p.y.abs() < 1e-6, "they lie in the equator's plane");
        if u < 0.5 {
            assert!((km - inner).abs() < 1.0, "{km}");
            seen[0] += 1;
        } else {
            // The corners stand out a little, so that the straight edges between them do not cut in.
            assert!(km >= outer && km < outer * 1.0002, "{km}");
            seen[1] += 1;
        }
    }
    assert!(seen[0] > 100 && seen[1] > 100);

    // The B ring hides most, the Cassini division little.
    let map = read_map("saturn_rings.png", true).unwrap();
    let hides = ring_hides(&map);
    let at = |km: f64| hides[((km - inner) / (outer - inner) * RING_SAMPLES as f64) as usize];
    assert!(at(105_000.0) > 0.7, "B: {}", at(105_000.0));
    assert!(at(120_000.0) < 0.15, "the division: {}", at(120_000.0));
    assert!(at(80_000.0) < 0.35, "C: {}", at(80_000.0));
    assert!(at(128_000.0) > 0.3 && at(128_000.0) < at(105_000.0), "A");
}

#[test]
fn the_maps_have_their_landmarks_where_they_are() {
    let earth = read_map("earth.jpg", true).unwrap();
    // The Sahara, and the middle of the Pacific.
    let [r, _, b] = at(&earth, 23.0, 10.0);
    assert!(r > 150 && r > b + 30, "the Sahara: {r} {b}");
    // The Mediterranean south of Greece.
    let [r, _, b] = at(&earth, 35.0, 20.0);
    assert!(b > r && r < 60, "the sea: {r} {b}");
    let [r, g, b] = at(&earth, -80.0, 60.0);
    assert!(r.min(g).min(b) > 180, "Antarctica");

    // Its clouds have a map of their own: the storms round 55 S, over a sea that the ground's shows
    // dark; none over the Sahara; and Antarctica's ice, white in NASA's, taken out.
    let clouds = read_map("earth_clouds.jpg", false).unwrap();
    let mean = |map: &Image, latitude: f64| {
        (-180..180)
            .map(|l| at(map, latitude, f64::from(l))[0])
            .sum::<i32>()
            / 360
    };
    let (storms, sea) = (mean(&clouds, -55.0), mean(&earth, -55.0));
    assert!(storms > 90 && sea < 60, "clouds: {storms}, sea: {sea}");
    assert!(at(&clouds, 23.0, 10.0)[0] < 20, "over the Sahara");
    assert!(mean(&clouds, -80.0) < 130, "over Antarctica");

    // The sea shines and the land does not: roughness is the green channel.
    let rough = read_map("earth_rough.jpg", false).unwrap();
    assert!(at(&rough, 35.0, 20.0)[1] + 60 < at(&rough, 23.0, 10.0)[1]);

    // The Sea of Rains is dark; the far side's highlands are not.
    let moon = read_map("moon.jpg", true).unwrap();
    let (sea, highland) = (at(&moon, 33.0, -16.0)[1], at(&moon, 15.0, 160.0)[1]);
    assert!(sea + 20 < highland, "{sea} {highland}");
}

#[test]
fn slopes_are_drawn_along_east_and_north() {
    // The model's own east and north, as the shader will find them.
    let mut app = loader();
    let mut mesh = model(&mut app, "mars");
    mesh.generate_tangents().unwrap();
    let Some(VertexAttributeValues::Float32x4(tangents)) = mesh.attribute(Mesh::ATTRIBUTE_TANGENT)
    else {
        panic!("no tangents")
    };
    let normals = threes(&mesh, Mesh::ATTRIBUTE_NORMAL);
    for (n, t) in normals.iter().zip(tangents) {
        if n.y.abs() > 0.95 {
            continue;
        }
        let east = Vec3::Y.cross(*n).normalize();
        let north = n.cross(east);
        let tangent = Vec3::new(t[0], t[1], t[2]);
        assert!(tangent.dot(east) > 0.99, "{tangent} at {n}");
        assert!((n.cross(tangent) * t[3]).dot(north) > 0.99);
    }

    // Olympus Mons, 18.65° N, 133.8° W, some 600 km across, slopes away from its top on every side.
    // One degree is 59 km; each flank is averaged over a patch, as its slope is a few degrees.
    let relief = read_map("mars_relief.jpg", false).unwrap();
    let flank = |north: f64, east: f64| {
        let mut sum = [0; 3];
        for i in -8..=8 {
            for j in -8..=8 {
                let place = at(
                    &relief,
                    18.65 + north + f64::from(i) * 0.15,
                    -133.8 + east + f64::from(j) * 0.15,
                );
                for c in 0..3 {
                    sum[c] += place[c] - 128;
                }
            }
        }
        sum.map(|s| f64::from(s) / 289.0)
    };
    assert!(flank(0.0, 3.0)[0] > 1.0, "{:?}", flank(0.0, 3.0));
    assert!(flank(0.0, -3.0)[0] < -1.0, "{:?}", flank(0.0, -3.0));
    assert!(flank(3.0, 0.0)[1] > 1.0, "{:?}", flank(3.0, 0.0));
    assert!(flank(-3.0, 0.0)[1] < -1.0, "{:?}", flank(-3.0, 0.0));
}

#[test]
fn the_smaller_copies_keep_the_light_of_the_whole() {
    let side = 64_usize;
    // Half black, half white, by turns.
    let data = (0..side * side)
        .flat_map(|i| {
            let v = if (i + i / side).is_multiple_of(2) {
                0
            } else {
                255
            };
            [v, v, v, 128]
        })
        .collect();
    let image = Image::new(
        bevy::render::render_resource::Extent3d {
            width: side as u32,
            height: side as u32,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    let image = with_smaller_copies(image);
    assert_eq!(image.texture_descriptor.mip_level_count, 7);
    let whole: usize = (0..7).map(|l| (side >> l) * (side >> l) * 4).sum();
    assert_eq!(image.data.len(), whole);
    // Half the light is 188 in sRGB, not 128.
    let last = &image.data[whole - 4..];
    assert!(last[..3].iter().all(|v| v.abs_diff(188) <= 1), "{last:?}");
    assert_eq!(last[3], 128);
}

#[test]
fn a_body_is_held_back_only_past_the_fastest_turn_that_is_shown() {
    let most = std::f64::consts::TAU * SURFACE_MOST_TURNS_PER_S / 60.0;
    assert_eq!(held_back(0.5 * most, 1.0 / 60.0), 0.0);
    assert_eq!(held_back(-0.5 * most, 1.0 / 60.0), 0.0);
    assert!((held_back(3.0 * most, 1.0 / 60.0) - 2.0 * most).abs() < 1e-12);
    assert!((held_back(-3.0 * most, 1.0 / 60.0) + 2.0 * most).abs() < 1e-12);
    // Watched for no time, nothing is seen to turn.
    assert_eq!(held_back(1.0, 0.0), 1.0);
}

#[test]
fn a_model_is_loaded_only_for_what_looks_larger_than_a_dot() {
    assert!(worth_loading(1.0, 1.0 / SURFACE_LOAD_ANGLE_RAD * 0.99));
    assert!(!worth_loading(1.0, 1.0 / SURFACE_LOAD_ANGLE_RAD * 1.01));
}

/// An app running a scene, with a camera one `radius` of the named body from its middle, times
/// `away`.
fn staged(id: ExperimentId, near: &str, away: f32) -> (App, crate::core::scene::BodyId) {
    let experiment = id.build(42);
    let (body, _) = *experiment
        .names
        .0
        .iter()
        .find(|(_, name)| *name == near)
        .unwrap();
    let mut app = unfinished();
    let Body::Sphere { radius, .. } = experiment.scene.get(body).unwrap().body else {
        panic!("not a ball")
    };
    let centre = experiment.scene.get(body).unwrap().body.center().as_vec3();
    app.world_mut().spawn((
        Transform::from_translation(centre + Vec3::X * radius * away),
        Camera3d::default(),
    ));
    let balls: Vec<_> = experiment
        .scene
        .iter()
        .map(|(id, prop)| (id, crate::render::bridge::transform_from(&prop.body)))
        .collect();
    for (id, place) in balls {
        let material = app
            .world_mut()
            .resource_mut::<Assets<BodyMaterial>>()
            .add(BodyMaterial {
                base: StandardMaterial::default(),
                extension: EclipseExtension::default(),
            });
        app.world_mut().spawn((
            MaterialMeshBundle::<BodyMaterial> {
                material,
                transform: place,
                ..default()
            },
            MirroredBody(id),
        ));
    }
    app.insert_resource(experiment.scene)
        .insert_resource(experiment.names)
        .insert_resource(SimulationClock::new(1.0))
        .insert_resource(ObserverClock::new())
        .add_systems(
            Update,
            (sync_scene_to_ecs_system, update_eclipse_occluders_system).chain(),
        )
        .add_plugins(SurfacesPlugin);
    app.finish();
    app.cleanup();
    (app, body)
}

fn turn_of(app: &mut App, id: crate::core::scene::BodyId) -> Option<DQuat> {
    app.world_mut()
        .query::<(&MirroredBody, &Transform, &Surfaced)>()
        .iter(app.world())
        .find(|(body, ..)| body.0 == id)
        .map(|(_, place, _)| place.rotation.as_dquat())
}

#[test]
fn the_moon_puts_on_its_model_and_faces_the_earth() {
    let (mut app, moon) = staged(ExperimentId::EarthMoon, "Moon", 5.0);
    run_until(&mut app, |app| turn_of(app, moon).is_some());
    app.update();
    let turn = turn_of(&mut app, moon).unwrap();
    let scene = app.world().resource::<Scene>();
    let names = app.world().resource::<BodyNames>();
    let earth = names.0.iter().find(|(_, n)| *n == "Earth").unwrap().0;
    let towards = (scene.get(earth).unwrap().body.center()
        - scene.get(moon).unwrap().body.center())
    .normalize();
    let own = turn.inverse() * towards;
    assert!((-own.z).atan2(own.x).abs() < 1e-5, "{own}");
    // It wears its map and its relief.
    let world = app.world_mut();
    let handle = world
        .query::<(&MirroredBody, &Handle<BodyMaterial>)>()
        .iter(world)
        .find(|(body, _)| body.0 == moon)
        .unwrap()
        .1
        .clone();
    let base = &world
        .resource::<Assets<BodyMaterial>>()
        .get(&handle)
        .unwrap()
        .base;
    assert!(base.base_color_texture.is_some() && base.normal_map_texture.is_some());
}

#[test]
fn saturn_and_its_rings_shade_each_other() {
    let (mut app, saturn) = staged(ExperimentId::SolarSystem, "Saturn", 6.0);
    run_until(&mut app, |app| turn_of(app, saturn).is_some());
    app.update();
    let turn = turn_of(&mut app, saturn).unwrap();
    let world = app.world_mut();
    let (place, handle) = world
        .query::<(&MirroredBody, &Transform, &Handle<BodyMaterial>)>()
        .iter(world)
        .find(|(body, ..)| body.0 == saturn)
        .map(|(_, place, handle)| (*place, handle.clone()))
        .unwrap();
    let ring_handle = world
        .query::<(&Rings, &Handle<BodyMaterial>)>()
        .iter(world)
        .next()
        .expect("Saturn has rings")
        .1
        .clone();
    let materials = world.resource::<Assets<BodyMaterial>>();
    let on_saturn = materials.get(&handle).unwrap().extension.uniform;
    let on_rings = materials.get(&ring_handle).unwrap().extension.uniform;

    // Saturn casts its shadow on them, and they none on themselves.
    let last = on_rings.count.x as usize - 1;
    assert_eq!(
        on_rings.spheres[last],
        place.translation.extend(place.scale.x)
    );
    assert_eq!(on_rings.count.y, 1);
    assert_eq!(on_rings.ring_pole, Vec4::ZERO);

    // Theirs falls on the half turned from the Sun by its lean, and only there.
    let pole = (turn * DVec3::Y).as_vec3();
    assert!((on_saturn.ring_pole.truncate() - pole).length() < 1e-5);
    let to_star = (on_saturn.star.truncate() - place.translation).normalize();
    let sunny = pole.dot(to_star).signum();
    let across = (to_star - pole * to_star.dot(pole)).normalize();
    let on_ball = |latitude: f32| {
        place.translation
            + place.scale.x * (across * latitude.cos() + pole * latitude.sin() * sunny)
    };
    let darkest = |sign: f32| {
        (1..80)
            .map(|k| ring_light(on_ball(sign * (k as f32).to_radians()), &on_saturn))
            .fold(1.0, f32::min)
    };
    assert_eq!(darkest(1.0), 1.0, "nothing on the sunny side");
    assert!(darkest(-1.0) < 0.2, "{}", darkest(-1.0));

    // At noon the light that comes down at latitude `φ` crossed the rings' plane `cos φ + sin φ cot B`
    // from the middle, with the star `B` from that plane.
    let lean = to_star.dot(pole).abs().asin();
    let [inner, outer, mean] = SATURN_RINGS_KM.map(|km| km as f32);
    let shaded: Vec<f32> = (1..600)
        .map(|k| k as f32 * 0.1)
        .filter(|l| ring_light(on_ball(-l.to_radians()), &on_saturn) < 0.999)
        .collect();
    for (seen, edge) in [(shaded[0], inner), (shaded[shaded.len() - 1], outer)] {
        let crossed = seen.to_radians().cos() + seen.to_radians().sin() / lean.tan();
        assert!((crossed - edge / mean).abs() < 0.02, "{seen}: {crossed}");
    }
}

#[test]
fn the_sun_s_colour_is_its_temperature_s() {
    use crate::projects::interstellar::constants::SOLAR_SYSTEM_SUN_COLOR as SUN;
    // 5,772 K, the Sun's effective temperature: IAU 2015 Resolution B3.
    let hot = crate::render::accretion_disc::blackbody_rgb(5_772.0);
    for (drawn, black_body) in [SUN.r, SUN.g, SUN.b].into_iter().zip(hot) {
        assert!((drawn - black_body).abs() < 1e-3, "{drawn} {black_body}");
    }
    // The quiet surface in its map is that colour, give or take its granules' few percent.
    let map = read_map("sun.jpg", true).unwrap();
    let [r, g, b] = at(&map, 60.0, 0.0);
    assert!(r >= g && g >= b && b > 215, "{r} {g} {b}");
}

#[test]
fn the_earth_puts_on_its_clouds_and_the_weather_goes_by_its_turning() {
    let (mut app, earth) = staged(ExperimentId::EarthMoon, "Earth", 5.0);
    app.add_systems(
        Update,
        crate::render::weather::weather_system.after(turn_bodies_system),
    )
    .insert_resource(WeatherSeed(Some(1)));
    run_until(&mut app, |app| turn_of(app, earth).is_some());
    app.update();
    let world = app.world_mut();
    let (surfaced, weather, material) = world
        .query::<(&Surfaced, &Weather, &Handle<BodyMaterial>)>()
        .single(world);
    // The clock stands still here, and so does the weather.
    assert_eq!(surfaced.shown_s, 0.0);
    assert_eq!(weather.between, 0.0);
    let extension = &world
        .resource::<Assets<BodyMaterial>>()
        .get(material)
        .unwrap()
        .extension;
    assert_eq!(extension.uniform.weather.x, 1.0);
    assert!(extension.clouds.is_some() && extension.after_second.is_some());

    // At an hour a second all of the turning is seen, and the weather goes by all of it. At a month a
    // second only a quarter of a turn a second is, and the weather goes by that alone.
    let mut shown = |scale: f32| {
        let mut clock = SimulationClock::new(scale);
        let turned = clock.advance(0.05).seconds();
        let mut watched = ObserverClock::new();
        watched.advance(0.05);
        let watched_s = f64::from(watched.motion_step_seconds());
        app.insert_resource(clock).insert_resource(watched);
        let world = app.world_mut();
        let before = world
            .query_filtered::<&Surfaced, With<Weather>>()
            .single(world)
            .shown_s;
        app.world_mut().run_system_once(turn_bodies_system);
        let world = app.world_mut();
        let after = world
            .query_filtered::<&Surfaced, With<Weather>>()
            .single(world)
            .shown_s;
        (after - before, turned, watched_s)
    };
    let (seen, turned, _) = shown(3_600.0);
    assert!(
        turned > 100.0 && (seen - turned).abs() < 1e-6,
        "{seen} {turned}"
    );
    let (seen, turned, watched_s) = shown(2.6e6);
    // The Earth turns once in 86,164 s.
    let most = 86_164.0 * SURFACE_MOST_TURNS_PER_S * watched_s;
    assert!(turned > 10.0 * most && (seen / most - 1.0).abs() < 1e-3);
}
