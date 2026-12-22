# `tst/projects/` — tests for the projects

> **Purpose:** Tests for [`src/projects/`](../../src/projects/README.md), one subdirectory per
> project.
> **Edit here to:** add a project's test directory. To change a test, go to its project's
> subdirectory.
> **Not here:** the simulations themselves, in [`src/projects/`](../../src/projects/README.md).

## What lives here

| Entry | Tests |
| --- | --- |
| [`interstellar/`](interstellar/README.md) | `src/projects/interstellar/`: catalog hygiene, scenes checked against published astronomy, argument parsing, and the random generator. |
| [`fluids/`](fluids/README.md) | `src/projects/fluids/`: the stream's bed, and its flow run to steady and held to open-channel hydraulics. |
| `catalog_tests.rs` | `src/projects/catalog.rs`: every experiment of every project listed once, numbered in order; each in its project, named and described as its own catalog says, launched fresh; `--list` following it; `flies_spacecraft` agreeing with each spec's `launches`; only the impacts built from particles. |
| `launch_tests.rs` | `src/projects/launch.rs`: an empty command line opens the picker (flags alone still run the first experiment, and `--help` says so), every name of a fluid experiment launches it, an interstellar command line parses as `parse_args` parses it, flags and two experiments behave as for any experiment, a launch reads back from its own arguments, no name is shared, and `--list` and `--help` name every experiment. |

`src/projects/mod.rs` declares modules only, so it has no test file.

## Adding a project's tests

Mirror the source path: `src/projects/<name>/<file>.rs` is tested by
`tst/projects/<name>/<file>_tests.rs`, `#[path]`-included at the end of the source file as
`#[path = "../../../tst/projects/<name>/<file>_tests.rs"]`. Give the new directory its own
`README.md`, and follow [`tst/README.md`](../README.md) for everything else.
