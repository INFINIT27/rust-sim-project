//! Unit tests for `hud.rs`: the HUD's visibility, its run condition, and its key.

use bevy::app::App;
use bevy::ecs::system::RunSystemOnce;
use bevy::input::ButtonInput;
use bevy::MinimalPlugins;

use super::*;

#[test]
fn the_hud_starts_shown() {
    assert!(HudVisibility::default().visible);
}

#[test]
fn the_run_condition_follows_the_visibility_and_defaults_to_shown() {
    let mut app = App::new();
    assert!(
        app.world_mut().run_system_once(hud_shown),
        "no resource: shown"
    );
    app.insert_resource(HudVisibility { visible: false });
    assert!(!app.world_mut().run_system_once(hud_shown));
    app.insert_resource(HudVisibility { visible: true });
    assert!(app.world_mut().run_system_once(hud_shown));
}

#[test]
fn the_debug_panel_starts_hidden() {
    assert!(!DebugPanel::default().visible);
}

#[test]
fn the_debug_panel_condition_follows_its_switch_and_defaults_to_hidden() {
    let mut app = App::new();
    assert!(
        !app.world_mut().run_system_once(debug_panel_shown),
        "no resource: hidden"
    );
    app.insert_resource(DebugPanel { visible: true });
    assert!(app.world_mut().run_system_once(debug_panel_shown));
    app.insert_resource(DebugPanel { visible: false });
    assert!(!app.world_mut().run_system_once(debug_panel_shown));
}

#[test]
fn h_toggles_the_hud() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(HudPlugin);
    app.init_resource::<ButtonInput<KeyCode>>();

    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyH);
    app.update();
    assert!(!app.world().resource::<HudVisibility>().visible, "hidden");

    // Held down, it does not flicker: the input system clears `just_pressed` after a frame.
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
    app.update();
    assert!(!app.world().resource::<HudVisibility>().visible);

    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.release(KeyCode::KeyH);
    keys.clear();
    keys.press(KeyCode::KeyH);
    app.update();
    assert!(
        app.world().resource::<HudVisibility>().visible,
        "shown again"
    );
}

/// Every panel drawn over the view goes with the rest; a reactor's warnings stay.
#[test]
fn every_experiment_s_panels_are_hidden_with_the_hud() {
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
    for (file, systems) in [
        ("gas_hud.rs", &["gas_hud_system"][..]),
        ("stream_hud.rs", &["stream_hud_system"]),
        (
            "reactor_hud.rs",
            &[
                "reactor_hud_system",
                "reactor_cutaway_system",
                "stellarator_hud_system",
                "stellarator_cuts_system",
                "reactor_charts_system",
            ],
        ),
    ] {
        let source = std::fs::read_to_string(ui.join(file)).unwrap();
        for system in systems {
            let hidden = format!("{system}.run_if(crate::ui::hud::hud_shown)");
            assert!(source.contains(&hidden), "{file}: {system}");
        }
    }
    // And `H` is heard in both apps: the fluids' and the bodies'.
    let main = std::fs::read_to_string(ui.join("../main.rs")).unwrap();
    assert_eq!(main.matches(".add_plugins(HudPlugin)").count(), 2);
}
