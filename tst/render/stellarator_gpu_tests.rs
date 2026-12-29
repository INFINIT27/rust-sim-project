//! Tests for [`crate::render::stellarator`] that open a GPU, `#[path]`-included into it: the whole run in a headless app. Nothing is drawn.
//!
//! These fail without a GPU, as the other GPU tests do.

use super::*;
use crate::projects::fluids::catalog::FluidExperimentId;
use crate::projects::fluids::reactor::ReactorMachine;
use crate::projects::fluids::stellarator_run::Stage;
use crate::render::reactor::{ReactorView, ReactorViewPlugin};
use crate::render::showing::ShowingPlugin;
use crate::render::stream_gpu::StreamDevice;
use std::time::Duration;

fn app(settings: ReactorSettings) -> App {
    let mut app = App::new();
    let device = GpuDevice::request().expect("no GPU found: these tests need one");
    app.add_plugins((bevy::MinimalPlugins, bevy::asset::AssetPlugin::default()))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<ReactorSegmentsMaterial>()
        .init_asset::<ReactorGlowMaterial>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ClearColor>()
        .insert_resource(StreamDevice(Some(device)))
        .insert_resource(settings)
        .add_plugins(bevy::state::app::StatesPlugin)
        .add_plugins(ShowingPlugin {
            start: Showing::Fluid(FluidExperimentId::Reactor),
        })
        .add_plugins(ReactorViewPlugin);
    app.update();
    app
}

/// How long to wait before it is taken to be stuck. Working out its shape takes some twenty seconds on four cores in a debug build, and CI's have the graphics to do as well.
const STUCK: Duration = Duration::from_secs(300);

/// Frames until `done`, or a failure once it is stuck.
fn until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    let start = Instant::now();
    while !done(app) {
        assert!(start.elapsed() < STUCK, "{what}");
        if let Some(problem) = app.world().get_resource::<ReactorProblem>() {
            panic!("{}", problem.0);
        }
        app.update();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn view(app: &App) -> Option<&StellaratorView> {
    app.world().get_resource::<StellaratorView>()
}

#[test]
fn the_app_works_it_out_lights_it_and_follows_its_menu() {
    let settings = ReactorSettings {
        fuel_ions: 2000,
        reactions: 200,
        steps_per_frame: 32,
        discharge_pace: 50.0,
        ..ReactorSettings::default().with_machine(ReactorMachine::Stellarator)
    };
    let mut app = app(settings);
    assert!(app.world().get_resource::<StellaratorStarting>().is_some());
    until(&mut app, "it is not built", |app| view(app).is_some());
    // It is alone: no tokamak runs with it.
    assert!(app.world().get_resource::<ReactorView>().is_none());
    until(&mut app, "it is not lit", |app| {
        view(app).is_some_and(|v| v.run.stage == Stage::Burning && v.ions.time_s() > 0.0)
    });
    assert!(view(&app).unwrap().run.burn.flow.fusion_w > 5.0e8);

    // Its pellets are seen to fly, and boil in the plasma.
    until(&mut app, "no pellet flies", |app| {
        view(app).is_some_and(|v| !v.flights.is_empty() && v.pellet_depth_m > Some(0.1))
    });

    // Another field is the ions' too, and its steel is strained by its square.
    let mut asked = app.world_mut().resource_mut::<ReactorSettings>();
    asked.field_t *= 1.05;
    asked.show_cutaway = true;
    asked.cut_page = CutPage::Stress;
    asked.show_magnetic_field = true;
    asked.show_water = true;
    app.update();
    let now = view(&app).unwrap();
    assert!((now.field_times - 1.05).abs() < 1.0e-9);
    assert!((now.strained.unwrap() - 1.05 * 1.05).abs() < 1.0e-9);

    // Shut down from its panel, and lit again.
    app.world_mut().resource_mut::<StellaratorView>().stop = true;
    until(&mut app, "it is not shut down", |app| {
        view(app).is_some_and(|v| v.run.burn.disruption.is_some_and(|d| d.is_over()))
    });
    app.world_mut()
        .resource_mut::<StellaratorView>()
        .start_again = true;
    app.update();
    assert!(view(&app).unwrap().run.burn.disruption.is_none());
}

#[test]
fn leaving_before_it_is_worked_out_leaves_nothing_behind() {
    let settings = ReactorSettings {
        fuel_ions: 2000,
        reactions: 200,
        ..ReactorSettings::default().with_machine(ReactorMachine::Stellarator)
    };
    let mut app = app(settings);
    app.world_mut()
        .resource_mut::<NextState<Showing>>()
        .set(Showing::Fluid(FluidExperimentId::Gas));
    for _ in 0..3 {
        app.update();
    }
    assert!(app.world().get_resource::<StellaratorStarting>().is_none());
    assert!(view(&app).is_none());
}
