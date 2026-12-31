//! Unit tests for the [`crate::demo::player`] module.
//!
//! A window is an entity like any other, so a demo is played here in an app that has none on a
//! screen; only the frames themselves need a real one.

use bevy::input::{ButtonInput, InputPlugin};
use bevy::window::Window;
use bevy::MinimalPlugins;

use super::*;

/// An app with a window and hands, playing `script`.
fn playing(script: &str) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, InputPlugin))
        .add_event::<CursorMoved>()
        .add_plugins(DemoPlugin {
            demo: Some(Demo::new(parse(script).unwrap(), None)),
        });
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app
}

/// Run to `at` seconds of the demo.
fn run_to(app: &mut App, at: f32) {
    while app.world().resource::<Demo>().now_s() < at {
        app.update();
    }
}

#[test]
fn every_demo_s_script_can_be_read_and_names_keys_there_are() {
    let demos = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("demos");
    let inside = |dir: std::path::PathBuf| std::fs::read_dir(dir).into_iter().flatten().flatten();
    // A demo of more than one run has the others in directories of its own.
    let mut read = 0;
    for entry in inside(demos).flat_map(|e| inside(e.path()).chain([e])) {
        let file = entry.path().join("script.txt");
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let script = parse(&text).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        assert!(text.contains("# run: "), "{}", file.display());
        read += 1;
        for step in &script.steps {
            if let Action::Hold { key, .. } = &step.action {
                assert!(key_named(key).is_some(), "{}: {key}", file.display());
            }
        }
    }
    // Six films, and two more runs of the reactors.
    assert!(read >= 8, "{read}");
}

#[test]
fn a_key_is_pressed_once_and_let_go() {
    let mut app = playing("0.1 key KeyH\n1 hold KeyW 0.5\n3 end");
    let mut presses = 0;
    let mut held_s = 0.0;
    while app.world().resource::<Demo>().now_s() < 2.5 {
        app.update();
        let keys = app.world().resource::<ButtonInput<KeyCode>>();
        presses += usize::from(keys.just_pressed(KeyCode::KeyH));
        held_s += f64::from(u8::from(keys.pressed(KeyCode::KeyW))) * DEMO_FRAME_S;
    }
    assert_eq!(presses, 1);
    assert!((held_s - 0.5).abs() < 0.05, "{held_s}");
    let keys = app.world().resource::<ButtonInput<KeyCode>>();
    assert!(!keys.pressed(KeyCode::KeyH) && !keys.pressed(KeyCode::KeyW));
}

#[test]
fn a_person_s_own_input_is_ignored() {
    let mut app = playing("5 end");
    app.update();
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world());
    app.world_mut()
        .send_event(key_event(window, KeyCode::KeyQ, ButtonState::Pressed));
    app.update();
    let keys = app.world().resource::<ButtonInput<KeyCode>>();
    assert!(!keys.pressed(KeyCode::KeyQ));
}

#[test]
fn a_drag_holds_the_button_from_one_end_to_the_other() {
    let mut app = playing("0 move 100 100 0\n1 drag 300 100 1\n4 end");
    run_to(&mut app, 0.5);
    assert_eq!(app.world().resource::<Demo>().pointer(), Vec2::splat(100.0));
    run_to(&mut app, 1.5);
    let down = |app: &App| {
        app.world()
            .resource::<ButtonInput<MouseButton>>()
            .pressed(MouseButton::Left)
    };
    assert!(down(&app));
    let half = app.world().resource::<Demo>().pointer().x;
    assert!((half - 200.0).abs() < 10.0, "{half}");
    run_to(&mut app, 2.2);
    assert!(!down(&app));
    assert_eq!(
        app.world().resource::<Demo>().pointer(),
        Vec2::new(300.0, 100.0)
    );
}

#[test]
fn the_camera_looks_at_what_it_is_told_to_from_where_it_is_told_to() {
    let mut app = playing("0 view 1,2,3 90 -30 10 0\n1 drift 10\n4 end");
    let camera = app
        .world_mut()
        .spawn((Camera3d::default(), Transform::default()))
        .id();
    run_to(&mut app, 0.5);
    let at = Vec3::new(1.0, 2.0, 3.0);
    let place = *app.world().get::<Transform>(camera).unwrap();
    assert!((place.translation.distance(at) - 10.0).abs() < 1e-4);
    let ahead = place.rotation * Vec3::NEG_Z;
    assert!(ahead.dot((at - place.translation).normalize()) > 0.999_99);
    // From above, on the side a turn of 90° about the vertical puts behind.
    assert!((place.translation - at - Vec3::new(8.660_254, 5.0, 0.0)).length() < 1e-3);
    // Turned ten degrees in a second.
    run_to(&mut app, 2.0);
    let later = *app.world().get::<Transform>(camera).unwrap();
    let turned = (place.translation - at)
        .with_y(0.0)
        .angle_between((later.translation - at).with_y(0.0))
        .to_degrees();
    assert!((turned - 10.0).abs() < 0.3, "{turned}");
}

#[test]
fn a_move_of_the_camera_goes_the_shorter_way_and_ends_where_it_should() {
    let from = Pose {
        at: DVec3::ZERO,
        yaw_deg: 350.0,
        pitch_deg: 0.0,
        distance: 1.0,
    };
    let to = Pose {
        at: DVec3::X,
        yaw_deg: 10.0,
        pitch_deg: -20.0,
        distance: 100.0,
    };
    let half = from.towards(to, 0.5);
    assert!((half.yaw_deg - 360.0).abs() < 1e-3);
    assert!((half.distance - 10.0).abs() < 1e-3);
    assert!((from.towards(to, 1.0).distance - 100.0).abs() < 1e-3);
    assert_eq!((eased(-1.0), eased(0.5), eased(2.0)), (0.0, 0.5, 1.0));
}
