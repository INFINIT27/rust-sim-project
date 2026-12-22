# `tst/fluid/` — tests for fluids on a grid

> **Purpose:** Tests for [`src/fluid/`](../../src/fluid/README.md): the shallow-water solver held
> to SWASHES's exact solutions, and those solutions checked first.
> **Edit here to:** add or fix a fluid test. Each `*_tests.rs` is `#[path]`-included into its
> subject.
> **Not here:** the solver and the invariants under test, in `src/fluid/`.

Mirrors `src/fluid/`, one file per source file. Every case is one of SWASHES's (Delestre et al.
2013, arXiv:1110.0288 v7), with its numbers and its `g = 9.81 m/s²`, set in each test.

## What lives here

| File | Subject | Shape of the tests |
| --- | --- | --- |
| `analytic_tests.rs` | `analytic.rs` | 5 unit tests. The critical depth has `Fr = 1`. Both Bernoulli depths keep the head and fall on their side of critical. Ritter's parabola joins the reservoir and the dry bed, at `4/9` of the depth at the dam. Stoker's shock conserves mass and momentum and its pieces join. Bélanger's conjugate depth zeroes the jump's residual. |
| `jet_tests.rs` | `jet.rs` | 4 unit tests. A brink lies on a face of the grid, its parcels' round `1.5` times the fall; one off the grid is refused. Critical flow leaves at `3/2` of its speed by the solver's own flux into a dry cell, its sheet `2/3` of the critical depth, gaining no energy. A parcel goes to the GPU and back whole. The sheet's flight is tested on the GPU, in `tst/compute/`. |
| `twin_tests.rs` | `twin.rs` | 14 unit tests. An inflow span reaches the twin and steps as the `f64` solver's to `1e-5`. A tracer rides uniform flow exactly and ages; velocity interpolates between cells and is `None` on dry bed or off the grid; a tracer that runs aground or off the grid stops, and a stopped one stays. The figures are the water's sums and maxima, a film under a centimetre left out of the maxima, and combine in any order. The parameters carry every kind of side. A face's flux matches the `f64` one to `1e-6`. Two hundred equal steps of a basin and of a channel with every kind of side follow the `f64` solver to `2e-5`. The planned step is the `f64` solver's stable step, or what is left. An advance keeps to its budget. Walls keep the water to `1e-5`; a lake at rest stays at rest to `1e-6`. Ritter's and Stoker's dam breaks within `2%`. Written back, the water is the twin's. |
| `shallow_water_tests.rs` | `shallow_water.rs` | 10 unit tests. An inflow with a span is a wall beyond it, and water comes in only across the span, all of it. Lakes at rest over an immersed and an emerged bump stay at rest to `1e-13`. A closed basin keeps its water to `1e-12` and never goes negative. Ritter's and Stoker's dam breaks, within `2%` and `1%`, the error falling with the grid. Subcritical flow over a bump, its error halving with the cells. Transcritical flow, its hydraulic jump within three cells of Rankine–Hugoniot's. Uniform flow down a slope at Manning's normal depth, its error halving with the cells. |

## Conventions specific to this directory

- **One-dimensional cases run on one row**, with walls at its sides.
- **First order is tested as first order.** Where the scheme's own error is the limit, a test
  checks that it halves when the cells halve (a rate between `1.7` and `2.3`), with a bound at one
  grid, rather than a tight bound that a finer grid would happen to meet.
