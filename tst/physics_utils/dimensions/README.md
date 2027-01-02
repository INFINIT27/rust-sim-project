# `tst/physics_utils/dimensions/` — tests for `src/physics_utils/dimensions/`

> **Purpose:** Tests that hold the formulas to the ones proved in Lean, and to calculations made
> without them.
> **Edit here to:** add or fix a test of another number of dimensions.
> **Not here:** the formulas, in [`src/physics_utils/dimensions/`](../../../src/physics_utils/dimensions/README.md); the proofs, in [`proofs/`](../../../proofs/README.md).

## What lives here

Each also holds its formulas to `proofs/values.csv`.

| File | What it holds the code to |
| --- | --- |
| `orbits_tests.rs` | A planet followed step by step: nudged by a hundredth it stays in two and three dimensions and is lost in four and five; its wobble takes the time said. |
| `holes_tests.rs` | The slopes the proof takes, against the height itself; in four dimensions, the circles `relativity::gravity` has; in five to eleven, none that holds; the shadow's published size; the pull, against the slope of the height. |
| `hidden_tests.rs` | A row of bodies in one dimension more, added up one by one, pulls as the ladder says; published figures for sizes and energies. |
| `strings_tests.rs` | The faded sum added up term by term; both ways come to `26`. |
| `walks_tests.rs` | A narrow sheet has two dimensions near and one far; the chance to be back is that of stepping. |
| `times_tests.rs` | The growing wave obeys the wave equation. |
