# `tst/compute/` — tests for the GPU physics

> **Purpose:** Tests for [`src/compute/`](../../src/compute/README.md): the GPU switch, finding a
> device, the particle stepper held to the CPU path it mirrors, with every algorithm, and the
> shallow-water kernels held to their `f32` twin.
> **Edit here to:** add or fix a GPU physics test. Each `*_tests.rs` is `#[path]`-included into its
> subject.
> **Not here:** the code under test, in `src/compute/`.

| File | Subject | Shape of the tests |
| --- | --- | --- |
| `device_tests.rs` | `device.rs` | The `RGA_GPU_PHYSICS` switch is on unless it says off. |
| `device_gpu_tests.rs` | `device.rs` | A device found describes itself. |
| `particles_tests.rs` | `particles.rs` | No GPU needed: the shader's workgroup is the constant, and only scenes made entirely of particles go to the GPU. |
| `shallow_water_tests.rs` | `shallow_water.rs` | 7 tests, no GPU needed: the shader mirrors its twin (`fluid/twin.rs`: every function, tracers' and figures' included, every constant, and the pieces of `update` and `y_face` most easily mistranscribed); the uniform (with its spans) and the control block laid out as the shader declares them; the cells uploaded as four floats each; tracers as eight, back whole, one bound where there are none; the figures as four; an advance takes an even number of steps. |
| `shallow_water_gpu_tests.rs` | `shallow_water.rs` | 12 tests on a GPU: twenty steps of a basin agree with the twin to `1e-6`; an advance stops at the time asked for, leaving its budget unused; a basin keeps its water to `1e-5`; every kind of side at once agrees with the twin, and so does an inflow over part of a side; the tracers (alive or stopped, where, how old) and the figures reduced on the GPU are the twin's; the shipped stream after `90 s` is the `f64` solver's water within `1 cm`, and lets out what comes in within `1%`. A waterfall's falling sheet: a closed flume emptying over a brink keeps its water, grid and air, to `1e-5`; a steady overfall leaves at `3/2` of the critical speed within `3%`, every parcel on its parabola, with the flow times the fall in the air; one parcel gives a still pool its volume and momentum within `1%`; a fall drowned to its brink is the twin's; and a tracer rides it down. Why the stream is not compared step for step is in the first test's comment. |
| `particles_gpu_tests.rs` | `particles.rs` | 12 unit tests and 8 measurements, among them: a scene the GPU cannot step is left alone; the exact solver agrees with the CPU to the rounding over an hour of settling, heat and spin included; a contact on the GPU rebounds at its restitution; `experiment_1` with each of the four algorithm combinations meets on time, merges with nothing escaping, and holds energy within `1%` of the binding energy; and `experiment_8` keeps its angular momentum with the exact solver (`0.1%`) and with Barnes–Hut (`1%`, its forces not being equal and opposite). The ignored `measure_gpu_speed` and `measure_moon_forming_detail` print the tables in `src/compute/README.md` (`RGA_MEASURE_SIZES=2000,20000` sets the detail). |

## Machines without a GPU

Not supported (since 2026-11-22: particle simulations are GPU-only; see `src/compute/README.md`).
A test that needs a GPU fails without one, and is compiled only with the `gpu-tests` feature (on by
default): see "GPU tests" in [`tst/README.md`](../README.md).
