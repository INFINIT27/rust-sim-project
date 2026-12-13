//! Tests for [`crate::render::stream_gpu`], `#[path]`-included into it: what needs no GPU. The
//! GPU stepper itself is tested in `tst/compute/shallow_water_gpu_tests.rs`.

use super::*;

#[test]
fn the_budget_covers_the_time_owed_with_room_to_spare() {
    // 0.5 s at 0.01 s steps: 50 steps, a quarter more, and one.
    assert_eq!(gpu_step_budget(0.5, 0.01), 64);
    assert_eq!(gpu_step_budget(0.0, 0.01), 0, "nothing owed");
    assert_eq!(
        gpu_step_budget(1000.0, 0.01),
        STREAM_GPU_MAX_STEPS,
        "capped"
    );
    assert_eq!(
        gpu_step_budget(0.5, 0.0),
        STREAM_GPU_MAX_STEPS,
        "no step to go by"
    );
    assert!(f64::from(gpu_step_budget(0.5, 0.01)) * 0.01 >= 0.5 * STREAM_GPU_STEP_MARGIN);
}

#[test]
fn the_backend_says_where_the_stream_steps() {
    assert_eq!(
        StreamBackend::Gpu("A GPU (Vulkan)".into()).label(),
        "GPU: A GPU (Vulkan)"
    );
    assert_eq!(
        StreamBackend::Cpu("no GPU found").label(),
        "CPU (no GPU found)"
    );
}

#[test]
fn without_a_renderer_the_plugin_says_the_water_steps_on_the_cpu() {
    use bevy::prelude::{App, MinimalPlugins};
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StreamGpuPlugin));
    app.finish();
    app.cleanup();
    app.update();
    // No device to offer, and the panel told why: no renderer made one (or the variable said off).
    assert!(app.world().get_resource::<StreamDevice>().is_none());
    assert!(matches!(
        app.world().get_resource::<StreamBackend>(),
        Some(StreamBackend::Cpu(_))
    ));
}
