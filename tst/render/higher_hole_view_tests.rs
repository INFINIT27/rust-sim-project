//! Tests for [`crate::render::higher_hole_view`], `#[path]`-included into it. What the GPU draws is in `higher_hole_gpu_tests.rs`; these check the uniform, the shader's text against its twin, the key and the settings.

use super::*;
use crate::performance::{BlackHoleQuality, SkyMode};
use crate::projects::interstellar::higher_black_hole::tests::eight_bodies;
use crate::projects::interstellar::higher_black_hole::{higher_black_hole, horizon_units};
use crate::render::constants::{
    HIGHER_HOLE_BODY_EDGE, HIGHER_HOLE_BODY_GLOW, HIGHER_HOLE_HAZE_ACROSS, HIGHER_HOLE_HAZE_ALONG,
    HIGHER_HOLE_HAZE_CLOUD, HIGHER_HOLE_HAZE_GLOW, HIGHER_HOLE_MAX_BODIES, HIGHER_HOLE_RAY_REACH,
    HIGHER_HOLE_SLICE_FAR, HIGHER_HOLE_SLICE_MIDDLE, HIGHER_HOLE_SLICE_OVER,
    HIGHER_HOLE_SLICE_UNDER, HIGHER_HOLE_STAR_CELL, HIGHER_HOLE_STAR_SHELLS,
};
use bevy::math::UVec4;

/// The hole with our space still at `slide`.
fn settings(dimensions: u32, slide: f64) -> HigherHoleSettings {
    HigherHoleSettings {
        dimensions,
        sweep: false,
        slide,
    }
}

fn shader(name: &str) -> String {
    let path = format!("{}/assets/shaders/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path)
        .expect("the shader exists")
        .replace('\r', "")
}

/// The text of `fn name(...) {...}` in `source`.
fn function<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source
        .find(&format!("\nfn {name}("))
        .unwrap_or_else(|| panic!("no fn {name}"));
    let end = source[start..].find("\n}\n").expect("it ends") + start;
    &source[start..end]
}

fn constant<'a>(source: &'a str, name: &str) -> &'a str {
    source
        .lines()
        .find(|line| line.starts_with(&format!("const {name}:")))
        .unwrap_or_else(|| panic!("no const {name}"))
}

fn values(line: &str) -> Vec<f32> {
    let value = line.split('=').nth(1).unwrap().replace("vec3<f32>", "");
    value
        .split(|c: char| !(c.is_ascii_digit() || ".e-".contains(c)))
        .filter_map(|number| number.parse().ok())
        .collect()
}

#[test]
fn the_shader_mirrors_its_twin() {
    let source = shader("higher_hole.wgsl");
    assert!(HIGHER_HOLE_SHADER_PATH.ends_with("higher_hole.wgsl"));
    for name in [
        "depth",
        "bend",
        "sent",
        "spin_of",
        "meets_ball",
        "body_glow",
        "march",
        "star_spot",
        "star_side",
        "star_way",
        "star_near",
        "star_shine",
        "star_light",
        "star_blur",
        "slice_colour",
        "haze_noise",
        "haze",
    ] {
        function(&source, name);
    }
    for (name, value) in [
        ("REACH", HIGHER_HOLE_RAY_REACH),
        ("MAX_BODIES", HIGHER_HOLE_MAX_BODIES as f32),
        ("SLICE_FAR", HIGHER_HOLE_SLICE_FAR),
        ("HAZE_ACROSS", HIGHER_HOLE_HAZE_ACROSS),
        ("HAZE_ALONG", HIGHER_HOLE_HAZE_ALONG),
        ("HAZE_CLOUD", HIGHER_HOLE_HAZE_CLOUD),
        ("HAZE_GLOW", HIGHER_HOLE_HAZE_GLOW),
        ("BODY_GLOW", HIGHER_HOLE_BODY_GLOW),
        ("BODY_EDGE", HIGHER_HOLE_BODY_EDGE),
        ("STAR_CELL", HIGHER_HOLE_STAR_CELL),
    ] {
        assert_eq!(values(constant(&source, name)), [value], "{name}");
    }
    for (name, colour) in [
        ("SLICE_MIDDLE", HIGHER_HOLE_SLICE_MIDDLE),
        ("SLICE_OVER", HIGHER_HOLE_SLICE_OVER),
        ("SLICE_UNDER", HIGHER_HOLE_SLICE_UNDER),
        ("STARS_NEAR", HIGHER_HOLE_STAR_SHELLS[0]),
        ("STARS_MIDDLE", HIGHER_HOLE_STAR_SHELLS[1]),
        ("STARS_FAR", HIGHER_HOLE_STAR_SHELLS[2]),
    ] {
        assert_eq!(values(constant(&source, name)), colour.to_array(), "{name}");
    }
    // Nothing that is the same in every slice of space, or that marks off a part of it.
    for gone in ["sky.wgsl", "star_field", "fn pattern", "fn grid"] {
        assert!(!source.contains(gone), "{gone}");
    }
    let array = format!("array<vec4<f32>, {HIGHER_HOLE_MAX_BODIES}>");
    assert_eq!(source.matches(&array).count(), 2);
}

#[test]
fn what_it_shares_with_the_other_shaders_is_theirs_to_the_letter() {
    let (ours, black_hole) = (shader("higher_hole.wgsl"), shader("black_hole.wgsl"));
    for name in ["hash", "unit", "blackbody", "tone_map"] {
        assert_eq!(function(&ours, name), function(&black_hole, name), "{name}");
    }
    assert_eq!(
        constant(&ours, "SKY_DEPTH"),
        constant(&black_hole, "SKY_DEPTH")
    );
}

#[test]
fn the_uniform_is_the_scene_in_horizons() {
    let mut scene = higher_black_hole().scene;
    set_hole(&mut scene, &settings(7, 1.5));
    // Round the middle, and so out of our space.
    scene.slide_to(0.0);
    eight_bodies(&mut scene);
    scene.slide_to(1.5);
    let horizon = horizon_units();
    let performance = PerformanceSettings {
        black_hole_quality: BlackHoleQuality::Medium,
        sky: SkyMode::Generated,
        ..PerformanceSettings::default()
    };
    let camera = Vec3::new(0.0, 0.0, 10.0 * horizon as f32);
    let uniform = HigherHoleUniform::new(&scene, camera, &performance).unwrap();
    assert!(uniform.camera.distance(Vec4::new(0.0, 0.0, 10.0, 4.0)) < 1.0e-5);
    let march = (HIGHER_HOLE_RAY_STEP_FRACTION, HIGHER_HOLE_EXPOSURE);
    assert_eq!(uniform.march, Vec4::new(march.0, march.1, 1.5, 0.0));
    let count = scene.props.len();
    assert_eq!(
        uniform.limits,
        UVec4::new(HIGHER_HOLE_RAY_MAX_STEPS, 1, count as u32, 0)
    );
    let band = uniform.band;
    for (i, prop) in scene.props.iter().enumerate() {
        let place = uniform.places[i].truncate().as_dvec3() * horizon;
        assert!(place.distance(prop.body.center()) < 1.0e-4);
        let r = uniform.places[i].truncate().length();
        assert_eq!(uniform.colours[i].w, 0.0);
        assert!(band.x < r && r < band.y);
        assert!(band.z < 0.0 && 0.0 < band.w);
    }
    // More than there is room for: the first ones, and no more.
    let another = scene.props[0].clone();
    for _ in 0..HIGHER_HOLE_MAX_BODIES {
        scene.add(another.clone());
    }
    let full = HigherHoleUniform::new(&scene, camera, &performance).unwrap();
    assert_eq!(full.limits.z as usize, HIGHER_HOLE_MAX_BODIES);
    let dark = PerformanceSettings {
        sky: SkyMode::Off,
        ..performance
    };
    let dark = HigherHoleUniform::new(&scene, camera, &dark).unwrap();
    assert_eq!(dark.limits.y, 0, "the key turns the stars off");
    assert_eq!(
        HigherHoleUniform::new(&Scene::demo(), camera, &performance),
        None
    );
}

#[test]
fn the_key_adds_a_dimension_and_takes_nothing_away() {
    let mut app = App::new();
    app.insert_resource(higher_black_hole().scene)
        .insert_resource(settings(9, 0.0))
        .add_plugins(HigherHoleViewPlugin);
    eight_bodies(&mut app.world_mut().resource_mut::<Scene>());
    let dimensions = |app: &App| {
        let scene = app.world().resource::<Scene>();
        scene.higher_hole.as_ref().unwrap().dimensions
    };
    app.update();
    assert_eq!(
        dimensions(&app),
        9,
        "the settings are the scene's from the start"
    );
    for wanted in [10, 4] {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyU);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
        assert_eq!(dimensions(&app), wanted);
    }
    // What was placed is still there.
    assert_eq!(app.world().resource::<Scene>().props.len(), 8);
    // Not in another experiment.
    app.insert_resource(Scene::demo());
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyU);
    app.update();
    assert_eq!(app.world().resource::<HigherHoleSettings>().dimensions, 4);
}

/// What is out of our space is given to the shader with how far out it is.
#[test]
fn bodies_are_drawn_where_they_are_along_the_hidden_direction() {
    let mut scene = higher_black_hole().scene;
    set_hole(&mut scene, &settings(5, 1.25));
    eight_bodies(&mut scene);
    scene.slide_to(-0.5);
    let performance = PerformanceSettings::default();
    let uniform = HigherHoleUniform::new(&scene, Vec3::Z * 300.0, &performance).unwrap();
    assert_eq!((uniform.march.z, uniform.limits.z), (-0.5, 8));
    assert!(uniform.colours[..8].iter().all(|c| c.w == 1.25));
    // And looked for that far from the middle.
    let far = uniform.places[0].truncate().extend(1.25).length();
    assert!(uniform.band.x < far && far < uniform.band.y);
}

fn press(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
}

/// Let `seconds` go by in one frame.
fn wait(app: &mut App, seconds: f64) {
    let after = |app: &mut App, seconds| {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f64(seconds));
    };
    after(app, seconds);
    app.update();
    after(app, 0.0);
}

/// Held, the keys move our space on and back; let go, it stays. Nothing comes or goes with it.
#[test]
fn our_space_goes_where_it_is_moved_and_stays_there() {
    let mut app = App::new();
    let playing = HigherHoleSettings {
        sweep: true,
        ..settings(5, 0.0)
    };
    app.insert_resource(higher_black_hole().scene)
        .insert_resource(playing)
        .init_resource::<Time>()
        .add_plugins(HigherHoleViewPlugin);
    app.update();
    let state = |app: &App| {
        let scene = app.world().resource::<Scene>();
        let slide = scene.higher_hole.as_ref().unwrap().slide();
        assert_eq!(app.world().resource::<HigherHoleSettings>().slide, slide);
        assert!(scene.props.is_empty());
        slide
    };
    let key = |app: &mut App, key, down| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        if down {
            keys.press(key);
        } else {
            keys.release(key);
        }
    };
    let (_, high) = HIGHER_HOLE_SLIDE_RANGE;
    for (held, way) in [(KeyCode::PageUp, 1.0), (KeyCode::PageDown, -1.0)] {
        key(&mut app, held, true);
        for _ in 0..8 {
            let before = state(&app);
            wait(&mut app, 0.25);
            let wanted = before + way * 0.25 * HIGHER_HOLE_SLIDE_RATE;
            assert!((state(&app) - wanted).abs() < 1.0e-9);
        }
        key(&mut app, held, false);
        // It no longer goes by itself either.
        let there = state(&app);
        wait(&mut app, 1.0);
        assert_eq!(state(&app), there);
    }
    // No further than its end.
    key(&mut app, KeyCode::PageUp, true);
    wait(&mut app, 100.0);
    assert_eq!(state(&app), high);
    key(&mut app, KeyCode::PageUp, false);
    // With four dimensions there is nowhere to go.
    *app.world_mut().resource_mut::<HigherHoleSettings>() = settings(4, 0.0);
    key(&mut app, KeyCode::PageDown, true);
    wait(&mut app, 1.0);
    assert_eq!(state(&app), 0.0);
}

#[test]
fn our_space_moves_to_and_fro_and_stops_at_the_key() {
    let mut app = App::new();
    app.insert_resource(higher_black_hole().scene)
        .insert_resource(settings(4, 0.0))
        .init_resource::<Time>()
        .add_plugins(HigherHoleViewPlugin);
    app.update();
    let hole = |app: &App| {
        let scene = app.world().resource::<Scene>();
        scene.higher_hole.clone().unwrap()
    };
    // With four dimensions it stands still.
    wait(&mut app, 1.0);
    assert_eq!(hole(&app).slide(), 0.0);
    press(&mut app, KeyCode::KeyI);
    assert_eq!(hole(&app).dimensions, 5);
    let (low, high) = HIGHER_HOLE_SLIDE_RANGE;
    let (mut last, mut way, mut turns) = (0.0, 1.0, 0);
    for _ in 0..200 {
        wait(&mut app, 0.1);
        let now = hole(&app).slide();
        if last == high || last == low {
            (way, turns) = (-way, turns + 1);
        }
        let wanted = (last + way * 0.1 * HIGHER_HOLE_SLIDE_RATE).clamp(low, high);
        assert!((now - wanted).abs() < 1.0e-9, "{last} {now}");
        // The menu's slider goes along.
        assert_eq!(app.world().resource::<HigherHoleSettings>().slide, now);
        last = now;
    }
    assert_eq!(turns, 2);
    // Stopped, it stays there.
    press(&mut app, KeyCode::KeyI);
    wait(&mut app, 1.0);
    assert_eq!(hole(&app).slide(), last);
    // The slider puts it elsewhere.
    app.world_mut().resource_mut::<HigherHoleSettings>().slide = 0.5;
    app.update();
    assert_eq!(hole(&app).slide(), 0.5);
}
