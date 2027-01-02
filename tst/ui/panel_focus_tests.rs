//! Tests for [`crate::ui::panel_focus`], `#[path]`-included into it: real clicks in an app without a window on the screen.

use super::*;
use crate::core::higher_hole::HigherHole;
use crate::input::camera::{free_fly_camera_system, FreeFlyController};
use crate::projects::interstellar::higher_black_hole::{higher_black_hole, HigherHoleSettings};
use crate::time::observer::ObserverClock;
use crate::ui::higher_hole_hud::HigherHoleHudPlugin;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::{MouseButton, MouseButtonInput, MouseMotion, MouseWheel};
use bevy::input::touch::TouchInput;
use bevy::input::{ButtonInput, ButtonState};
use bevy::math::Vec2;
use bevy::prelude::{
    AssetEvent, Assets, Camera3d, Entity, Image, KeyCode, Shader, Transform, With,
};
use bevy::window::{CursorMoved, PrimaryWindow, RequestRedraw, Window};

/// The black hole with more dimensions, its panel and the camera, in a window of 1280 by 720 that is not on the screen.
fn app() -> App {
    let mut app = App::new();
    app.add_plugins(bevy::MinimalPlugins)
        .init_resource::<Assets<Shader>>()
        .init_resource::<Assets<Image>>()
        .add_event::<CursorMoved>()
        .add_event::<MouseButtonInput>()
        .add_event::<MouseWheel>()
        .add_event::<MouseMotion>()
        .add_event::<KeyboardInput>()
        .add_event::<TouchInput>()
        .add_event::<RequestRedraw>()
        .add_event::<AssetEvent<Image>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ObserverClock>()
        .insert_resource(higher_black_hole().scene)
        .insert_resource(HigherHoleSettings {
            dimensions: 5,
            sweep: true,
            slide: 0.0,
        })
        .add_plugins(HigherHoleHudPlugin)
        .add_systems(Update, free_fly_camera_system);
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.world_mut().spawn((
        Camera3d::default(),
        Transform::default(),
        FreeFlyController::default(),
    ));
    for _ in 0..3 {
        app.update();
    }
    app
}

/// Bring the mouse to `at` and press it there, as the window tells both egui and the camera; whether the camera took it.
fn taken(app: &mut App, at: Vec2) -> bool {
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world());
    app.world_mut().send_event(CursorMoved {
        window,
        position: at,
        delta: None,
    });
    app.update();
    app.update();
    app.world_mut().send_event(MouseButtonInput {
        button: MouseButton::Left,
        state: ButtonState::Pressed,
        window,
    });
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    let world = app.world_mut();
    world.query::<&FreeFlyController>().single(world).captured
}

/// The panel is at the bottom right. Its slider is moved by a click on it, which is not the camera's too.
#[test]
fn a_click_on_the_holes_panel_moves_its_slider_and_not_the_camera() {
    let slide = |app: &App| *app.world().resource::<HigherHoleSettings>();
    let mut moved = 0;
    // Down the panel, past its slider.
    for up in (40..320).step_by(8) {
        let mut app = app();
        assert!(
            !taken(&mut app, Vec2::new(1120.0, 720.0 - up as f32)),
            "{up}"
        );
        moved += usize::from(!slide(&app).sweep);
    }
    assert!((1..=4).contains(&moved), "{moved}");
    // Anywhere else it is the camera's.
    let mut elsewhere = app();
    assert!(taken(&mut elsewhere, Vec2::new(400.0, 300.0)));
    assert!(slide(&elsewhere).sweep);
}

/// A panel that has gone with its experiment holds on to nothing.
#[test]
fn another_experiment_has_no_panel_to_click() {
    let mut app = app();
    let held = |app: &App| app.world().resource::<PanelFocus>().pointer;
    taken(&mut app, Vec2::new(1120.0, 620.0));
    assert!(held(&app));
    app.world_mut().resource_mut::<Scene>().higher_hole = None::<HigherHole>;
    app.update();
    assert!(!held(&app));
}
