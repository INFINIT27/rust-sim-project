# `tst/projects/fluids/` — tests for the fluid experiments

> **Purpose:** Tests for [`src/projects/fluids/`](../../../src/projects/fluids/README.md): the
> stream's and the creek's beds, and their flows run to steady and held to open-channel
> hydraulics.
> **Edit here to:** add or fix a test of a fluid experiment.
> **Not here:** the solver's own tests, against exact solutions, are in
> [`tst/fluid/`](../../fluid/README.md).

## What lives here

| File | Subject | Shape of the tests |
| --- | --- | --- |
| `stream_tests.rs` | `stream.rs` | 7 unit tests. A rock is a dome of its height and radius. The bed is the sloping channel with the sill and rocks on it. The grid has the channel in whole cells. The flow is subcritical and the sill chokes it (Manning's normal depth balances friction and slope exactly). The stream settles to carry what pours in, within `0.5%`. The water pools behind the sill to the predicted level, runs supercritical down it (`Fr > 1.5`) and jumps back to within `1%` of the normal depth. The water parts round rocks that stand out of the pool. |
| `creek_tests.rs` | `creek.rs` | 13 unit tests. The centre line winds about the valley's middle, square at its ends, its slope its derivative, its offset square to it, its bend the sign of its curvature. The floor falls with the slope and drops at the step, a pool scoured below it. The valley falls over the waterfall, steepest at the middle of its face, into a plunge pool scoured in the channel and not on the meadow; its face is bare dark rock; with no drop there is none. The riffles rise between the bends and the pools dip at them, none in the narrows. A bend tilts the bed up into a bar on its inside; a crossing is level across. The narrows narrow the channel, raise its walls and deepen and quicken the water. The creek is shallow and subcritical, with less spare energy than a riffle's height, so each riffle chokes it. The pebbles are a smooth relief, the same for the same seed. The boulders are the same for the same seed, in the channel, clear of the step and of the waterfall and its pool. The water comes in across the channel's mouth, widened to whole cells and all of it, and leaves at the bottom. The creek starts in its channel, deeper in the pools than over the riffles, or dry. It settles to carry what pours in within `1%`, stays in its banks, leaves bars and stone tops dry in its channel, and runs supercritical somewhere. It is set up to draw: brown gravel in the channel, green grass on the meadow, the camera below the waterfall, looking back up at it. |

## Conventions specific to this directory

- **Every stream is written out** in the test file's `stream` helper, never taken from
  `StreamSettings::default()`. Its values are the shipped ones, on a coarser cell where a test runs
  the flow to steady (`0.4 m` against `0.2 m`), so the test takes a second.
- **Steady means after the slosh.** The pool and the outlet slosh against each other for about a
  minute of simulated time. A test that needs steady flow runs `100 s` first; the creek, whose
  riffles back the water up into its pools before it all comes out, runs `120 s`.
- **Every creek is written out** too (the `creek` helper): a valley `30 m` long on `0.15 m` cells,
  carrying the shipped flow per metre of width (so the same `0.15 m` depth), its bar twice that as
  shipped, with a bend and a half each way, one step and a short narrows, so its two minutes to
  steady take about three seconds to run.
