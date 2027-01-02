//! Tests for [`crate::ui::higher_hole_hud`], `#[path]`-included into it. The drawing needs a window; what it draws does not.

use super::*;
use crate::projects::interstellar::higher_black_hole::tests::eight_bodies;
use crate::projects::interstellar::higher_black_hole::{
    higher_black_hole, set_hole, HigherHoleSettings,
};

fn scene(dimensions: u32, slide: f64) -> Scene {
    let mut scene = higher_black_hole().scene;
    set_hole(
        &mut scene,
        &HigherHoleSettings {
            dimensions,
            sweep: false,
            slide,
        },
    );
    scene
}

fn rows(dimensions: u32, slide: f64) -> Vec<String> {
    higher_hole_rows(&scene(dimensions, slide))
        .into_iter()
        .map(|row| row.value)
        .collect()
}

#[test]
fn the_figures_are_those_of_the_hole() {
    // The shadow with four is 3 √3 / 2, and with five two; beside it, what is left of them and of one by Pythagoras.
    for (dimensions, slide, wanted) in [
        (
            4,
            0.0,
            [
                "4 (3 of space, and time)",
                "none",
                "0.00 horizons",
                "1.00 horizons",
                "2.60 horizons",
            ],
        ),
        (
            5,
            0.0,
            [
                "5 (4 of space, and time)",
                "1",
                "0.00 horizons",
                "1.00 horizons",
                "2.00 horizons",
            ],
        ),
        (
            5,
            -0.6,
            [
                "5 (4 of space, and time)",
                "1",
                "0.60 horizons",
                "0.80 horizons",
                "1.91 horizons",
            ],
        ),
        (
            5,
            1.2,
            [
                "5 (4 of space, and time)",
                "1",
                "1.20 horizons",
                "none",
                "1.60 horizons",
            ],
        ),
        (
            10,
            2.5,
            [
                "10 (9 of space, and time)",
                "6",
                "2.50 horizons",
                "none",
                "none",
            ],
        ),
    ] {
        assert_eq!(rows(dimensions, slide), wanted);
    }
    assert!(higher_hole_rows(&Scene::demo()).is_empty());
}

/// What is said under the picture is what the figures say.
#[test]
fn the_words_go_with_the_figures() {
    let says = |dimensions, slide| higher_hole_says(&scene(dimensions, slide));
    assert!(says(4, 0.0).contains("no hidden direction"));
    for slide in [0.0, 0.99, -0.99] {
        assert!(says(5, slide).contains("cuts through the hole"));
    }
    for slide in [1.01, -1.99] {
        assert!(says(5, slide).contains("still swallows"));
    }
    assert!(says(5, 2.01).contains("too far outside"));
    assert!(says(7, 1.9).contains("too far outside"));
    assert_eq!(higher_hole_says(&Scene::demo()), "");
}

/// From the side a body is as far from the hole as it is, and as far along the hidden direction; and our space never leaves the picture.
#[test]
fn from_the_side_bodies_are_as_far_off_as_they_are() {
    let mut scene = scene(5, 2.0);
    eight_bodies(&mut scene);
    let balls = side_view(&scene);
    assert_eq!(balls.len(), 8);
    let (width, tall) = HIGHER_HOLE_SIDE_SIZE_PX;
    let across = HIGHER_HOLE_SIDE_REACH * f64::from(width / tall);
    for (ball, prop) in balls.iter().zip(&scene.props) {
        let hole = scene.higher_hole.as_ref().unwrap();
        let far = prop.body.center() / hole.horizon_units;
        assert!((ball.0.abs() - far.length()).abs() < 1.0e-9);
        assert_eq!((ball.0 > 0.0, ball.1), (far.x > 0.0, 2.0));
        assert!(ball.0.abs() < across);
    }
    let (low, high) = HIGHER_HOLE_SLIDE_RANGE;
    assert!(high < HIGHER_HOLE_SIDE_REACH && -low < HIGHER_HOLE_SIDE_REACH);
    assert!(side_view(&Scene::demo()).is_empty());
}

/// Dragged to its end and back to before its middle, the slider puts our space there and stops it; left alone, it writes nothing.
#[test]
fn the_slider_puts_our_space_where_it_is_dragged() {
    use bevy::ecs::system::RunSystemOnce;
    use bevy::prelude::{DetectChanges, World};
    let mut world = World::new();
    world.insert_resource(HigherHoleSettings {
        dimensions: 5,
        sweep: true,
        slide: 0.5,
    });
    // So that a write can be told from the insertion.
    world.increment_change_tick();
    world.run_system_once(|mut settings: ResMut<HigherHoleSettings>| {
        let (context, before) = (egui::Context::default(), settings.last_changed());
        let frame = |settings: &mut ResMut<HigherHoleSettings>, events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 60.0),
                )),
                events,
                ..Default::default()
            };
            let _ = context.run(input, |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    let slide = settings.slide;
                    pass_slider(ui, settings, slide);
                });
            });
        };
        frame(&mut settings, vec![]);
        frame(&mut settings, vec![]);
        assert_eq!((settings.last_changed(), settings.sweep), (before, true));
        let to = |x: f32| egui::Event::PointerMoved(egui::pos2(x, 18.0));
        let button = |x: f32, pressed| egui::Event::PointerButton {
            pos: egui::pos2(x, 18.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&mut settings, vec![to(200.0)]);
        frame(&mut settings, vec![button(200.0, true)]);
        assert!(
            !settings.sweep && settings.slide.abs() < 0.3,
            "{settings:?}"
        );
        frame(&mut settings, vec![to(390.0)]);
        assert_eq!(settings.slide, HIGHER_HOLE_SLIDE_RANGE.1);
        frame(&mut settings, vec![to(120.0)]);
        frame(&mut settings, vec![button(120.0, false)]);
        let there = settings.slide;
        assert!(HIGHER_HOLE_SLIDE_RANGE.0 < there && there < -0.5, "{there}");
        frame(&mut settings, vec![to(300.0)]);
        frame(&mut settings, vec![]);
        assert_eq!(settings.slide, there);
        assert!(!context.wants_keyboard_input());
    });
}
