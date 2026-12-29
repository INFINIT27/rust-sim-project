//! Tests for [`crate::render::reactor`] that open a GPU, `#[path]`-included into it: the whole run in a
//! headless app, its controls turned as the menu turns them. Nothing is drawn.
//!
//! These fail without a GPU, as the other GPU tests do. They are compiled only with the `gpu-tests`
//! feature (the default); see `tst/README.md`.

use super::*;
use crate::projects::fluids::pulse::Stage;
use crate::projects::fluids::reactor::{
    BurstChoice, CutPage, EdgeChoice, ReactorMachine, Scenario, SectionQuantity,
};
use bevy::asset::AssetApp;
use std::time::Duration;

fn settings() -> ReactorSettings {
    ReactorSettings {
        machine: ReactorMachine::Iter,
        scenario: Scenario::Power,
        field_t: 5.3,
        current_ma: 15.0,
        density_e20: 0.8,
        heating_mw: 50.0,
        pellet_mm3: 92.0,
        pellets_per_s: 16.0,
        tritium_share: 0.5,
        gas_pa_m3_s: 100.0,
        pumping: 1.0,
        confinement: 1.0,
        drives_current: false,
        wave_drive: 1.0,
        cooling: 1.0,
        edge: EdgeChoice::High,
        bursts: BurstChoice::None,
        sawteeth: false,
        pulse: false,
        start_kev: 6.0,
        start_fill: 1.0,
        // Frames here are short: this makes seconds of them.
        discharge_pace: 10.0,
        fuel_ions: 2000,
        reactions: 200,
        steps_per_frame: 32,
        show_fuel: true,
        show_alphas: true,
        show_neutrons: false,
        show_exhaust: true,
        show_field_lines: true,
        show_magnetic_field: false,
        show_glow: true,
        show_machine: true,
        show_cutaway: true,
        cut_page: CutPage::Temperature,
        show_water: true,
        disruptions: false,
        protection: false,
        cut_open: true,
        show_section: true,
        section: SectionQuantity::Temperature,
        camera_speed_m_s: 5.0,
    }
}

fn app(settings: ReactorSettings, gpu: bool) -> App {
    let mut app = App::new();
    let device = gpu.then(|| GpuDevice::request().expect("no GPU found: these tests need one"));
    app.add_plugins((bevy::MinimalPlugins, bevy::asset::AssetPlugin::default()))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<ReactorSegmentsMaterial>()
        .init_asset::<ReactorGlowMaterial>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ClearColor>()
        .insert_resource(StreamDevice(device))
        .insert_resource(settings)
        .add_plugins(bevy::state::app::StatesPlugin)
        .add_plugins(crate::render::showing::ShowingPlugin {
            start: Showing::Fluid(FluidExperimentId::Reactor),
        })
        .add_plugins(ReactorViewPlugin);
    app.update();
    app
}

/// Frames until `done`, or a failure after twenty seconds.
fn run_until(app: &mut App, what: &str, done: impl Fn(&ReactorView) -> bool) {
    let start = Instant::now();
    loop {
        app.update();
        let view = app.world().get_resource::<ReactorView>().expect("it runs");
        if done(view) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "never: {what}; at {:.1} s {:.1} MW, {:?}, {:?}, refused {:?}",
            view.burn.time_s,
            view.burn.flow.fusion_w * 1.0e-6,
            view.pulse,
            view.burn.disruption,
            view.refused
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn view(app: &App) -> &ReactorView {
    app.world().resource::<ReactorView>()
}

/// The mean square speed of the deuterium that is as warm as the plasma: what is just off a pellet is not yet.
fn stir(app: &App) -> f64 {
    let mut ions = view(app).ions.read_ions(DEUTERIUM);
    ions.retain(|i| i.warmth > 0.999);
    assert!(ions.len() > 100, "{} are warm", ions.len());
    let sum: f64 = ions
        .iter()
        .flat_map(|i| i.velocity_m_s)
        .map(|v| f64::from(v).powi(2))
        .sum();
    sum / ions.len() as f64
}

#[test]
fn the_reactor_runs_and_answers_its_controls() {
    let mut app = app(settings(), true);
    run_until(&mut app, "ions in flight", |v| v.ions.time_s() > 0.0);
    let (kev, stirred) = (view(&app).burn.kev, stir(&app));
    // The heating up: it warms, its field follows, and its ions are as much faster.
    app.world_mut().resource_mut::<ReactorSettings>().heating_mw = 150.0;
    let first = view(&app).held.pressure_pa;
    run_until(&mut app, "a field for a hotter plasma", |v| {
        v.burn.kev > 1.4 * kev && v.held.pressure_pa > 1.2 * first
    });
    let v = view(&app);
    let (hotter, faster) = (v.burn.kev / kev, stir(&app) / stirred);
    assert!((faster / hotter - 1.0).abs() < 0.1, "{hotter} {faster}");
    assert!(v.refused.is_none() && !v.beyond);
    let shown = reactions_shown(200, v.burn.flow.fusion_w);
    let flying = v
        .ions
        .read_ions(ALPHAS)
        .iter()
        .filter(|i| i.velocity_m_s.iter().any(|&u| u != 0.0))
        .count();
    assert!(
        flying > 0 && flying <= shown as usize + 60,
        "{flying} of {shown}"
    );

    // Less field: worked out again.
    app.world_mut().resource_mut::<ReactorSettings>().field_t = 4.0;
    run_until(&mut app, "a weaker field", |v| {
        v.held.equilibrium.machine().field_t == 4.0
    });
    // Far too little current for the pressure: refused, and the old field kept. Paused, or the plasma would
    // have cooled by then to what so little can hold.
    app.world_mut().resource_mut::<ReactorView>().paused = true;
    app.world_mut().resource_mut::<ReactorSettings>().current_ma = 0.5;
    run_until(&mut app, "a refusal", |v| v.refused.is_some());
    assert!(!view(&app).ions.has_failed());
}

#[test]
fn a_plasma_pushed_past_its_limit_is_lost_and_another_can_be_started() {
    let mut app = app(
        ReactorSettings {
            disruptions: true,
            protection: false,
            ..settings()
        },
        true,
    );
    run_until(&mut app, "ions in flight", |v| v.ions.time_s() > 0.0);
    assert!(view(&app).burn.disruption.is_none());
    // Too much current for so little field: its edge winds round less than twice.
    let mut asked = app.world_mut().resource_mut::<ReactorSettings>();
    asked.field_t = 2.0;
    run_until(&mut app, "a disruption", |v| v.burn.disruption.is_some());
    run_until(&mut app, "its end", |v| {
        v.burn.disruption.is_some_and(|d| d.is_over())
    });
    app.update();
    let ions = view(&app).ions.read_ions(DEUTERIUM);
    let left = ions.iter().filter(|i| i.warmth > 0.0).count();
    assert!(left < 5, "{left} still fly");
    let settings = view(&app).settings.clone();
    let mut parts = app.world_mut().query::<(&ReactorPart, &Visibility)>();
    for (part, visibility) in parts.iter(app.world()) {
        let gone = matches!(
            part,
            ReactorPart::FieldLines | ReactorPart::Section | ReactorPart::Glow
        );
        let seen = *visibility != Visibility::Hidden;
        assert_eq!(seen, part.is_shown(&settings) && !gone, "{part:?}");
    }
    // Put right, and lit again.
    app.world_mut().resource_mut::<ReactorSettings>().field_t = 5.3;
    app.world_mut().resource_mut::<ReactorView>().start_again = true;
    run_until(&mut app, "a new discharge", |v| {
        v.burn.disruption.is_none() && v.held.equilibrium.machine().field_t == 5.3
    });
    run_until(&mut app, "it goes on", |v| v.burn.time_s > 1.5);
    assert!(view(&app).burn.disruption.is_none());
    assert!(!view(&app).ions.has_failed());
}

#[test]
fn a_coil_that_quenches_ends_the_plasma_and_is_mended_for_the_next() {
    let mut app = app(
        ReactorSettings {
            disruptions: true,
            protection: false,
            ..settings()
        },
        true,
    );
    run_until(&mut app, "ions in flight", |v| v.ions.time_s() > 0.0);
    assert!(view(&app).loads.coil_margin_k.unwrap() > 0.5);
    app.world_mut().resource_mut::<ReactorSettings>().field_t = 5.8;
    run_until(&mut app, "a quench", |v| v.harm.contains(&Harm::Quenched));
    let lost = view(&app).burn.disruption.unwrap();
    assert_eq!(lost.limit, Some(Limit::Quench));
    app.world_mut().resource_mut::<ReactorSettings>().field_t = 5.3;
    app.world_mut().resource_mut::<ReactorView>().start_again = true;
    run_until(&mut app, "a new discharge", |v| {
        v.burn.disruption.is_none() && v.burn.time_s > 0.2
    });
    assert!(view(&app).harm.is_empty());
}

#[test]
fn the_protection_brings_down_a_plasma_near_its_limit_and_ends_one_past_it() {
    let mut app = app(
        ReactorSettings {
            disruptions: true,
            protection: true,
            discharge_pace: 1.0,
            ..settings()
        },
        true,
    );
    run_until(&mut app, "ions in flight", |v| v.ions.time_s() > 0.0);
    // Held at full current for as long as wanted, until its field is so weak that it all but kinks.
    let v = view(&app);
    assert!(v.pulse.is_none());
    let q95 = v.held.q95_in(&v.burn.discharge);
    app.world_mut().resource_mut::<ReactorSettings>().field_t = 5.3 * 2.0 / q95 / 0.97;
    run_until(&mut app, "a shutdown", |v| {
        v.pulse
            .is_some_and(|p| p.ending == Some(Ending::Protected(Limit::Kink)))
    });
    assert!(view(&app).burn.disruption.is_none());
    let current = view(&app).settings.current_ma;
    run_until(&mut app, "less current", |v| {
        v.settings.current_ma < current - 0.1
    });
    // Weaker still: it cannot be saved.
    app.world_mut().resource_mut::<ReactorSettings>().field_t = 2.0;
    run_until(&mut app, "its end", |v| {
        v.burn.disruption.is_some_and(|d| d.is_over())
    });
    let end = view(&app).burn.disruption.unwrap();
    // So weak a field cannot hold its pressure either: which limit is told first is not the point.
    assert!(end.is_mitigated && end.limit.is_some(), "{end:?}");
    // Put right, another starts with a guard that has forgotten it.
    app.world_mut().resource_mut::<ReactorSettings>().field_t = 5.3;
    app.world_mut().resource_mut::<ReactorView>().start_again = true;
    run_until(&mut app, "a new discharge", |v| {
        v.burn.disruption.is_none() && v.burn.time_s > 0.2
    });
    assert!(view(&app).pulse.is_none() && view(&app).protection.shut_down.is_none());
    assert!(!view(&app).ions.has_failed());
}

#[test]
fn a_pulse_runs_from_beginning_to_end_with_its_field_and_another_follows() {
    let machine = ReactorMachine::Sparc;
    let mut app = app(
        ReactorSettings {
            edge: EdgeChoice::Auto,
            pulse: true,
            disruptions: true,
            protection: true,
            start_kev: 2.0,
            discharge_pace: 1.5,
            ..settings().with_machine(machine)
        },
        true,
    );
    let full = machine.operation().current_ma;
    let stage = |v: &ReactorView| v.pulse.expect("a pulse").stage;
    run_until(&mut app, "ions in flight", |v| v.ions.time_s() > 0.0);
    assert!(view(&app).settings.current_ma < 0.4 * full);
    run_until(&mut app, "full current", |v| stage(v) == Stage::Burning);
    run_until(&mut app, "a burn", |v| v.burn.flow.fusion_w > 8.0e7);
    // The field is worked out on a thread of its own, which may have to wait its turn: the discharge waits for it.
    let pace = |app: &mut App, pace: f64| {
        let mut asked = app.world_mut().resource_mut::<ReactorSettings>();
        asked.discharge_pace = pace;
    };
    pace(&mut app, 0.0);
    run_until(&mut app, "its field", |v| {
        let field = v.held.equilibrium.machine().current_a * 1.0e-6;
        (field / full - 1.0).abs() < 0.06
    });
    pace(&mut app, 1.5);
    // What is asked for is kept apart from what is run.
    assert_eq!(view(&app).asked.current_ma, full);
    app.world_mut().resource_mut::<ReactorView>().end_pulse = true;
    run_until(&mut app, "its end", |v| {
        stage(v) == Stage::Over && v.burn.disruption.is_some_and(|d| d.is_over())
    });
    let v = view(&app);
    assert_eq!(v.burn.disruption.unwrap().limit, None);
    // The protection had no part in it.
    assert_eq!(v.pulse.unwrap().ending, Some(Ending::Asked));
    assert!(v.refused.is_none() && !v.ions.has_failed());
    app.world_mut().resource_mut::<ReactorView>().start_again = true;
    run_until(&mut app, "another", |v| {
        stage(v) == Stage::Rising && v.burn.disruption.is_none() && v.burn.time_s > 1.0
    });
}

/// How many of group `index` are in flight.
fn flying(app: &App, index: usize) -> f64 {
    let ions = view(app).ions.read_ions(index);
    ions.iter().filter(|i| i.velocity_m_s != [0.0; 3]).count() as f64
}

#[test]
fn as_many_ions_fly_as_the_plasma_holds() {
    let mut app = app(
        ReactorSettings {
            fuel_ions: 8000,
            start_fill: 0.3,
            // Slow enough that it is still filling at the first look.
            pellets_per_s: 2.0,
            ..settings()
        },
        true,
    );
    let agrees = |app: &App| {
        let v = view(app);
        let there = landed(v.burn.contents(), &v.flights, 0.5);
        for (index, ions) in [
            (DEUTERIUM, there.deuterium),
            (TRITIUM, there.tritium),
            (ASH, there.helium),
        ] {
            // Which are let fly is drawn by lot; and a few have just been lost.
            let meant = ions / v.ions_each;
            let off = (flying(app, index) - meant).abs();
            assert!(off < 6.0 * meant.sqrt() + 5.0, "{index}: {off} of {meant}");
        }
    };
    run_until(&mut app, "ions in flight", |v| v.ions.time_s() > 0.0);
    agrees(&app);
    let first = flying(&app, DEUTERIUM);
    run_until(&mut app, "a full plasma with helium in it", |v| {
        v.burn.contents().helium > 0.02 * v.burn.contents().fuel()
    });
    agrees(&app);
    let full = flying(&app, DEUTERIUM);
    assert!(full > 1.2 * first && flying(&app, ASH) > 50.0);
    // Cut off, it empties.
    app.world_mut()
        .resource_mut::<ReactorSettings>()
        .pellets_per_s = 0.0;
    run_until(&mut app, "a plasma half gone", |v| {
        v.burn.contents().fuel() < 0.5 * full * v.ions_each
    });
    agrees(&app);
    assert!(view(&app).history.points().len() > 2);
}

#[test]
fn a_pellet_is_seen_to_fly_and_its_ions_come_in_where_it_boils() {
    // Thin, and one pellet in five seconds: what comes in is that one's.
    let mut app = app(
        ReactorSettings {
            fuel_ions: 8000,
            start_fill: 0.3,
            pellets_per_s: 0.2,
            discharge_pace: 1.0,
            steps_per_frame: 1,
            ..settings()
        },
        true,
    );
    run_until(&mut app, "a pellet boiling", |v| {
        v.flights.iter().any(|f| f.share_left() < 0.8)
    });
    let v = view(&app);
    let depth = v.pellet_depth_m.expect("how deep it got");
    assert!((0.05..2.0).contains(&depth), "{depth}");
    assert_eq!(v.pellets_seen, v.burn.pellets);
    // Crowded where it is: far more there than the ring's share.
    let near = |app: &App| {
        let v = view(app);
        let flight = &v.flights[0];
        let at = Vec3::from(flight.path.at(flight.gone_m).map(|c| c as f32));
        let ions = v.ions.read_ions(DEUTERIUM);
        ions.iter()
            .filter(|i| i.velocity_m_s != [0.0; 3])
            .filter(|i| (Vec3::from(i.position_m) - at).length() < 1.0)
            .count()
    };
    let crowd = near(&app);
    assert!(crowd > 20, "{crowd} by the pellet");
    // And it ends.
    run_until(&mut app, "the pellet gone", |v| v.flights.is_empty());
}

#[test]
fn a_part_switched_off_is_hidden_and_pause_stops_both_clocks() {
    let mut app = app(settings(), true);
    app.update();
    let hidden = |app: &mut App, which: ReactorPart| {
        let mut parts = app.world_mut().query::<(&ReactorPart, &Visibility)>();
        let all: Vec<bool> = parts
            .iter(app.world())
            .filter(|(part, _)| **part == which)
            .map(|(_, v)| *v == Visibility::Hidden)
            .collect();
        assert!(!all.is_empty(), "no {which:?}");
        all.iter().all(|&h| h)
    };
    assert!(hidden(&mut app, ReactorPart::Neutrons));
    for part in [
        ReactorPart::Machine,
        ReactorPart::Fuel,
        ReactorPart::Alphas,
        ReactorPart::Exhaust,
        ReactorPart::FieldLines,
        ReactorPart::Glow,
        ReactorPart::Section,
    ] {
        assert!(!hidden(&mut app, part), "{part:?}");
    }
    app.world_mut().resource_mut::<ReactorSettings>().show_glow = false;
    app.update();
    assert!(hidden(&mut app, ReactorPart::Glow));

    // Whole, the machine has its missing piece, and no coloured cut.
    assert!(hidden(&mut app, ReactorPart::Lid));
    app.world_mut().resource_mut::<ReactorSettings>().cut_open = false;
    app.update();
    assert!(!hidden(&mut app, ReactorPart::Lid) && !hidden(&mut app, ReactorPart::Machine));
    assert!(hidden(&mut app, ReactorPart::Section));

    app.world_mut().resource_mut::<ReactorView>().paused = true;
    app.update();
    let clocks = |app: &App| (view(app).burn.time_s, view(app).ions.time_s());
    let then = clocks(&app);
    app.update();
    assert_eq!(clocks(&app), then);
}

#[test]
fn another_machine_waits_for_the_next_start() {
    let mut app = app(settings(), true);
    app.update();
    let next = settings().with_machine(ReactorMachine::Sparc);
    *app.world_mut().resource_mut::<ReactorSettings>() = next;
    app.update();
    let v = view(&app);
    assert_eq!(v.settings.machine, ReactorMachine::Iter);
    assert_eq!((v.settings.field_t, v.settings.heating_mw), (5.3, 50.0));
    assert_eq!(v.burn.discharge.machine.major_radius_m, ITER.major_radius_m);
}

#[test]
fn sparc_runs_too_and_without_a_gpu_it_says_why_not() {
    let mut sparc = app(settings().with_machine(ReactorMachine::Sparc), true);
    run_until(&mut sparc, "ions in flight", |v| v.ions.time_s() > 0.0);
    assert!(!view(&sparc).ions.has_failed());

    let none = app(settings(), false);
    let problem = none.world().resource::<ReactorProblem>();
    assert!(problem.0.contains("GPU"), "{}", problem.0);
    assert!(none.world().get_resource::<ReactorView>().is_none());
}

#[test]
fn the_coils_field_is_followed_only_once_it_is_asked_for() {
    let mut app = app(settings(), true);
    let settle = |app: &mut App, done: fn(&ReactorView) -> bool| {
        for _ in 0..600 {
            app.update();
            if done(app.world().resource::<ReactorView>()) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    };
    // What the coils carry is known, and still nothing is followed.
    assert!(settle(&mut app, |v| v.strain.found.is_some()));
    app.update();
    let view = app.world().resource::<ReactorView>();
    assert!(!view.magnets.has_loops() && !view.magnets.is_working());
    app.world_mut()
        .resource_mut::<ReactorSettings>()
        .show_magnetic_field = true;
    assert!(settle(&mut app, |v| v.magnets.has_loops()
        && !v.magnets.is_working()));
    let mut parts = app.world_mut().query::<(&ReactorPart, &Visibility)>();
    let seen: Vec<bool> = parts
        .iter(app.world())
        .filter(|(part, _)| **part == ReactorPart::Magnets)
        .map(|(_, v)| *v != Visibility::Hidden)
        .collect();
    assert_eq!(seen, [true]);
}

/// The view and the vertex a Bevy 0.14 shader imports, as far as the reactor's two use them.
const BEVY_STAND_IN: &str = "
struct View {
    clip_from_world: mat4x4<f32>,
    clip_from_view: mat4x4<f32>,
    world_position: vec3<f32>,
    viewport: vec4<f32>,
}
@group(0) @binding(0) var<uniform> view: View;
fn position_world_to_clip(at: vec3<f32>) -> vec4<f32> {
    return view.clip_from_world * vec4<f32>(at, 1.0);
}
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(5) color: vec4<f32>,
}
";

#[test]
fn the_shaders_compile() {
    // With what they import from Bevy stood in for, whose own names only the app can check.
    let gpu = GpuDevice::request().expect("no GPU found: these tests need one");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    for path in [REACTOR_SEGMENTS_SHADER_PATH, REACTOR_GLOW_SHADER_PATH] {
        let text = std::fs::read_to_string(root.join(path)).unwrap();
        let (before, rest) = text.split_once("#import").expect("an import");
        let (_, body) = rest.split_once("\n}").expect("the import's end");
        let device = gpu.device.wgpu_device();
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        // With the lines that are only for a mesh with colours of its own.
        let body: Vec<&str> = body.lines().filter(|l| !l.starts_with('#')).collect();
        let source = format!("{BEVY_STAND_IN}{before}{}", body.join("\n"));
        let _ = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(path),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let error = block_on(device.pop_error_scope());
        assert!(error.is_none(), "{path}: {error:?}");
    }
}
