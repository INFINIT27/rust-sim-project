//! Tests for [`crate::render::showing`], `#[path]`-included into it: switching the in-place app
//! between the picker and the fluid experiments, and restarting one, in a headless app with no
//! renderer (the water steps on the CPU).

use super::*;
use crate::input::camera::FreeFlyController;
use crate::projects::fluids::creek::CreekSettings;
use crate::projects::fluids::stream::StreamSettings;
use crate::projects::interstellar::selection::Selection;
use crate::render::stream::{Stream, StreamViewPlugin};
use bevy::asset::AssetApp;
use bevy::pbr::StandardMaterial;
use bevy::prelude::{ButtonInput, KeyCode, Mesh, NextState, State};

/// A small stream, every setting given: `20 × 4 m` in `0.5 m` cells.
fn stream() -> StreamSettings {
    StreamSettings {
        length_m: 20.0,
        width_m: 4.0,
        cell_m: 0.5,
        slope: 0.002,
        discharge_m3_s: 2.0,
        manning: 0.033,
        sill_x_m: 12.0,
        sill_height_m: 0.0,
        sill_length_m: 3.0,
        rocks: Vec::new(),
        time_scale: 1.0,
        tracers: 10,
        camera_speed_m_s: 6.0,
    }
}

/// A small creek, every setting given: `40 × 20 m` in `0.5 m` cells, with no step or waterfall.
fn creek() -> CreekSettings {
    CreekSettings {
        length_m: 40.0,
        width_m: 20.0,
        cell_m: 0.5,
        discharge_m3_s: 2.0,
        manning: 0.033,
        slope: 0.01,
        channel_width_m: 5.0,
        bank_height_m: 0.8,
        meander_amplitude_m: 3.0,
        meander_wavelength_m: 40.0,
        riffle_height_m: 0.05,
        bar_height_m: 0.2,
        pebble_relief_m: 0.01,
        pebble_size_m: 1.0,
        waterfall_x_m: 10.0,
        waterfall_drop_m: 0.0,
        steps: Vec::new(),
        narrows_from_m: 28.0,
        narrows_to_m: 34.0,
        narrows_width_m: 3.0,
        narrows_bank_height_m: 1.2,
        boulders: 2,
        boulder_seed: 7,
        start_dry: false,
        time_scale: 1.0,
        tracers: 5,
        camera_speed_m_s: 8.0,
    }
}

/// A headless in-place app opening on `start`, with no renderer.
fn app(start: Showing) -> App {
    let mut app = App::new();
    app.add_plugins((bevy::MinimalPlugins, bevy::asset::AssetPlugin::default()))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<bevy::render::render_resource::Shader>()
        .add_plugins(bevy::gizmos::GizmoPlugin)
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(stream())
        .insert_resource(creek())
        .add_plugins(bevy::state::app::StatesPlugin)
        .add_plugins(ShowingPlugin { start })
        .add_plugins(StreamViewPlugin);
    app
}

/// Ask for `showing` and run two frames: one to transition, one for the commands to land.
fn switch(app: &mut App, showing: Showing) {
    app.world_mut()
        .resource_mut::<NextState<Showing>>()
        .set(showing);
    app.update();
    app.update();
}

/// How many entities are scoped to `showing`.
fn scoped(app: &mut App, showing: Showing) -> usize {
    app.world_mut()
        .query::<&StateScoped<Showing>>()
        .iter(app.world())
        .filter(|scope| scope.0 == showing)
        .count()
}

/// How many cameras the app flies.
fn cameras(app: &mut App) -> usize {
    app.world_mut()
        .query::<&FreeFlyController>()
        .iter(app.world())
        .count()
}

const STREAM: Showing = Showing::Fluid(FluidExperimentId::Stream);
const CREEK: Showing = Showing::Fluid(FluidExperimentId::Creek);

#[test]
fn a_fluid_experiment_is_shown_in_place_and_anything_else_needs_a_restart() {
    for id in FluidExperimentId::ALL {
        let showing = Showing::of(Launch::Fluids(id));
        assert_eq!(showing, Some(Showing::Fluid(id)));
        assert_eq!(
            showing.and_then(|showing| showing.entry()),
            Some(CatalogEntry::Fluids(id))
        );
    }
    assert_eq!(
        Showing::of(Launch::Interstellar(Selection::default())),
        None
    );
    assert_eq!(Showing::Picker.entry(), None);
}

#[test]
fn the_app_opens_on_the_picker_with_a_camera_and_no_water() {
    let mut app = app(Showing::Picker);
    app.update();
    app.update();
    assert!(app.world().get_resource::<Stream>().is_none());
    assert_eq!(scoped(&mut app, Showing::Picker), 1, "the picker's camera");
}

#[test]
fn picking_a_fluid_experiment_builds_it_and_takes_the_picker_down() {
    let mut app = app(Showing::Picker);
    app.update();
    switch(&mut app, CREEK);
    assert_eq!(scoped(&mut app, Showing::Picker), 0);
    assert!(scoped(&mut app, CREEK) > 0);
    let stream = app.world().resource::<Stream>();
    assert_eq!(stream.name, FluidExperimentId::Creek.name());
    assert_eq!(cameras(&mut app), 1);
}

#[test]
fn switching_experiments_tears_the_last_one_down_and_builds_the_next() {
    let mut app = app(STREAM);
    app.update();
    app.update();
    let built = scoped(&mut app, STREAM);
    assert!(built > 0);
    assert_eq!(app.world().resource::<Stream>().water.size(), (40, 8));

    switch(&mut app, CREEK);
    assert_eq!(
        scoped(&mut app, STREAM),
        0,
        "the stream's entities are gone"
    );
    assert!(scoped(&mut app, CREEK) > 0);
    assert_eq!(app.world().resource::<Stream>().water.size(), (80, 40));
    assert_eq!(cameras(&mut app), 1, "one camera, the creek's");

    switch(&mut app, STREAM);
    assert_eq!(scoped(&mut app, CREEK), 0);
    assert_eq!(
        scoped(&mut app, STREAM),
        built,
        "the stream again, as built the first time"
    );
}

#[test]
fn setting_the_state_already_shown_starts_the_experiment_again() {
    let mut app = app(STREAM);
    app.update();
    app.update();
    let built = scoped(&mut app, STREAM);
    app.world_mut().resource_mut::<Stream>().readout.time_s = 30.0;

    switch(&mut app, STREAM);
    // From its start: the frame after the rebuild steps it a frame's time, far from 30 s.
    let time_s = app.world().resource::<Stream>().readout.time_s;
    assert!(time_s < 1.0, "from its start, at {time_s} s");
    assert_eq!(scoped(&mut app, STREAM), built, "rebuilt, not doubled");
    assert_eq!(cameras(&mut app), 1);
}

#[test]
fn an_edit_to_the_settings_applies_when_the_experiment_next_starts() {
    let mut app = app(STREAM);
    app.update();
    app.update();
    app.world_mut().resource_mut::<StreamSettings>().length_m = 30.0;
    assert_eq!(
        app.world().resource::<Stream>().water.size(),
        (40, 8),
        "not yet"
    );

    switch(&mut app, STREAM);
    assert_eq!(app.world().resource::<Stream>().water.size(), (60, 8));
}

#[test]
fn going_back_to_the_picker_removes_the_water() {
    let mut app = app(STREAM);
    app.update();
    app.update();
    switch(&mut app, Showing::Picker);
    assert!(app.world().get_resource::<Stream>().is_none());
    assert_eq!(scoped(&mut app, STREAM), 0);
    assert_eq!(scoped(&mut app, Showing::Picker), 1);
    assert_eq!(cameras(&mut app), 0, "the picker's camera does not fly");
    assert_eq!(
        *app.world().resource::<State<Showing>>().get(),
        Showing::Picker
    );
}
