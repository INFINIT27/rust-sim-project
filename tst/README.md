# `tst/` — all test code

> **Purpose:** All test code. It mirrors `src/` directory for directory, and this file covers
> how Cargo finds it: `#[path]` stubs, `[[test]]` targets, and proptest seed files.
> **Edit here to:** change how tests are wired in, the headless integration test
> (`headless_app.rs`), or the key-binding tests. A layer's tests are in `tst/<layer>/`.
> **Not here:** the code under test, in [`src/`](../src/README.md).

Mirrors `src/` directory for directory. It is named `tst/`, not Cargo's
conventional `tests/`, so Cargo is pointed at it explicitly in `Cargo.toml`.

## What lives here

| Path | Job |
| --- | --- |
| `bindings_tests.rs` | Unit tests for `src/bindings.rs` and its tables (`ACTIONS`, `FIXED_BINDINGS`, `BINDABLE_KEYS`): one key per action, rebinds that swap rather than double up, key names that round-trip, a file override that clashes is an error, and `--help` and the menu drawing the same rows. A root-level `*_tests.rs`, mirroring a root-level module. |
| `icon_tests.rs` | Unit tests for `src/icon.rs`: the drawing holds the SVG's numbers, each shape lies where the SVG puts it, the pixels are the logo with smoothed edges, and an app without windows is left alone. |
| `headless_app.rs` | The app as a whole: builds `MinimalPlugins` + `ScenePlugin`, ticks 5 frames, asserts the Scene↔ECS mirror invariants. Declared as a `[[test]]` target in `Cargo.toml`. |
| `ACCURACY.md`, `accuracy_tests.rs` | The ledger of what each experiment shows, what reckons it and which test holds the two together; and the `[[test]]` target that fails when something shown is not in it, or a test it names is gone. The rule is [`accuracy.md`](../.claude/steering/accuracy.md). |
| `conventions_tests.rs` | The `[[test]]` target that fails when a directory has no `README.md`, one leaves out a file or says how many tests there are, or a constant is neither in a `constants.rs` nor marked. |
| `core/` | Unit + property tests for `src/core/`. |
| `collision/` | Unit + property tests for `src/collision/`, including the end-to-end "the spheres bounce instead of phasing through" check. |
| `compute/` | Unit tests for `src/compute/`: the GPU particle stepper, including the whole giant impact on the GPU. The `*_gpu_tests.rs` need a GPU and fail without one; see [GPU tests](#gpu-tests). |
| `render/` | Unit + property tests for `src/render/`, including the floor grid's geometry, the trails' length and fade, and both features' render-only-ness. |
| `input/` | Unit + property tests for `src/input/`. |
| `ui/` | Unit tests for `src/ui/`. |
| `physics_utils/` | Unit + property tests for `src/physics_utils/`. |
| `time/` | Unit + property tests for `src/time/` — the `TimeStep` guarantee and both clocks. |
| `sky/` | Unit tests for `src/sky/`: the frames against the printed galactic matrix, the catalogue readers on real rows, the cube maps and `RGB9_E5`, the files, and the calibration on a painted map. Nothing downloaded. |
| `demo/` | Unit tests for `src/demo/` — reading a script and playing it. |
| `performance/` | Unit tests for `src/performance/` — switch parsing, the benchmark summary, and the ignored floor-eclipse measurement. |
| `config/` | Unit tests for `src/config/`: the shipped files equal the defaults, optional files and keys, and errors naming the file and key. |
| `projects/` | Unit + property tests for `src/projects/`, one subdirectory per project. `interstellar/` tests catalog hygiene, the three-body premise, argument parsing, and the generator. |
| `spacecraft/` | Unit tests for `src/spacecraft/`: the built-in craft and fleet, the Lambert solver, the steering laws, the flight report, the staged rocket and its rocket equation, the return trip round a body and back, and whole flights flown live, from the crewed transfer to the Moon to full-thrust Mercury to Jupiter. Two opt-in sweeps. |

## The two kinds of test file here, and why it matters

**Unit tests** (`<layer>/<module>_tests.rs`) are *not* integration tests. Each is
pulled into its module by a stub at the end of the corresponding source file:

```rust
#[cfg(test)]
#[path = "../../tst/<layer>/<module>_tests.rs"]
mod tests;
```

They therefore compile *inside* the module and keep access to its private items
and to `super::*`, while the source file stays focused on implementation. They
use `crate::…` paths, not `physics_sandbox::…`.

**Integration tests** (`headless_app.rs`) are separate binaries that see only the
crate's public API and use `physics_sandbox::…` paths. Cargo does not auto-discover
tests outside `tests/`, so each one needs its own `[[test]]` block in
`Cargo.toml`. Adding a file here will *not* run it unless you either add that
block or wire it in via a `#[path]` stub.

## GPU tests

A unit test that opens a GPU goes in `tst/<layer>/<module>_gpu_tests.rs`, wired in beside `tests`:

```rust
#[cfg(all(test, feature = "gpu-tests"))]
#[path = "../../tst/<layer>/<module>_gpu_tests.rs"]
mod gpu_tests;
```

- **`cargo test`** includes them (the `gpu-tests` feature is on by default), and they fail without
  a GPU. They never skip themselves.
- **`cargo test --no-default-features`** leaves them out. CI builds the tests so, and runs those of `physics_utils`.
- **Forgetting to mark one is a compile error, not a gap.** Without the feature,
  `GpuDevice::request` and `GpuParticles::request` do not exist in a unit-test build. Two things
  get round this, so do neither: opening a raw `wgpu::Instance` in a test, or opening a GPU from an
  integration or doc test, which sees the library as the app does.
- **CI runs none of them.** They run only on your machine, so run them before a push (`tools/check.ps1`),
  four at a time: all at once some find no GPU left. Name the module `gpu_tests`: the script finds them by that name.

## Heavy tests

A test that takes over 30 seconds in the full check, or 15 alone, such as a whole impact or every experiment
run for hundreds of frames, carries the tag below from the day it is written. The rule, and how to tell, are in
[`.claude/steering/tests.md`](../.claude/steering/tests.md):

```rust
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
```

- **`cargo test` leaves them out**, listed as ignored: the `heavy-tests` feature is off by default, as they take
  some twenty minutes between them. `cargo test --features heavy-tests` or `tools/check.ps1 -Heavy` runs them. Do
  so when you change what they cover.
- **CI does not run them.** It runs only the tests of `physics_utils`; the rest are compiled and linted there.
- **Keep a quick version.** A heavy test should have a lighter sibling that covers the same kernel or
  law on a small scene, so the everyday run still catches a break in it.
- `git grep -A9 heavy-tests -- tst` lists them. Among them: `the_giant_impact_on_the_gpu_comes_out_as_on_the_cpu_with_every_algorithm`
  (about 170 s on an RTX 4070 SUPER), `the_moon_forming_impact_on_the_gpu_keeps_its_angular_momentum_with_either_solver`
  (20 s), `gravity_every_few_ticks_follows_gravity_every_tick` (11 s) and
  `every_experiment_runs_without_going_invalid` (over a minute, no GPU).

## Rules and invariants

- **Mirror the `src/` path exactly.** A test file's location is derived from its
  subject's location, so `src/a/b.rs` ⇒ `tst/a/b_tests.rs`. No exceptions, so
  that "where are this file's tests?" never needs a search.
- **All tests run headlessly** — no window. The GPU tests need a GPU and fail without one (see
  [GPU tests](#gpu-tests)). Bevy tests use
  `MinimalPlugins` and `init_resource` the asset collections by hand, because
  `MinimalPlugins` omits `AssetPlugin`.
- **`cargo test --release` must pass too.** Tests asserting `debug_assert!`
  panics are gated `#[cfg(debug_assertions)]`, with the release contract asserted
  under `#[cfg(not(debug_assertions))]`.
- **proptest regression seeds are pinned explicitly.** Because `file!()` contains
  `../..` for `#[path]`-included modules, proptest's default seed location
  resolves to a bogus directory under `src/`. Every `proptest!` block in this tree
  therefore sets `failure_persistence` to
  `tst/<layer>/proptest-regressions/<module>_tests.txt` via a local
  `REGRESSION_SEEDS` const. New blocks must do the same, and the seed files must
  be committed — they are counterexamples the suite has already paid for.

## Adding a test file here

1. Put it at the mirrored path and end its subject with a `#[path]` stub.
2. Give the new directory a `README.md`
   (see `.claude/steering/source-directory-docs.md`).
3. Start the file with a `//!` header naming its subject module and stating that
   it is a `#[path]`-included unit-test module, not an integration test.
4. If it is a genuine integration test instead, add a `[[test]]` block to
   `Cargo.toml` and keep it at the `tst/` root — it has no `src/` counterpart to
   mirror.
