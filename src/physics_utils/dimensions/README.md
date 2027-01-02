# `src/physics_utils/dimensions/` — how many dimensions there could be

> **Purpose:** Formulas of worlds with another number of dimensions than ours: what holds together in
> them, what a hidden one would do to gravity, and how string theory comes to its `26` and `10`.
> **Edit here to:** add or fix such a formula.
> **Not here:** the proofs, in [`proofs/`](../../../proofs/README.md). Relativity as we know it, in
> [`relativity/`](../relativity/README.md).

## What lives here

| File | Job | How sure it is |
| --- | --- | --- |
| `mod.rs` | Declares the rest. | |
| `orbits.rs` | The pull in `n` dimensions of space, whether a circle holds under it, how it wobbles, whether it has the energy to leave. | Follows from Gauss's law |
| `holes.rs` | Circles round a black hole that does not turn, how fast they turn, and that of light; how large the hole looks, and what of it is left in a space beside it; and the pull that both bodies and light follow (`experiment_15`). | Follows from general relativity |
| `hidden.rs` | A dimension rolled up small: its ladder of particles, gravity close by, and gravity's own scale. | Follows if there is one; none is known |
| `strings.rs` | The sum that leaves `-1/12`, the two ways to `26`, the `10`, small circles and large. | Follows if things are strings; nothing measured says so |
| `walks.rs` | How many dimensions a place has, by wandering in it. | Mathematics |
| `times.rs` | Waves with a second dimension of time. | Follows from the wave equation |
| `constants.rs` | Planck's constant, `ħc`, and what the strings' ghosts bring. | Exact; the ghosts' are taken from Tong |

## Rules

- **`None` where a question has no answer**, as in `relativity/`.
- **`space` counts dimensions of space, and `spacetime` those of space and time.** Mixing them up is the easiest mistake here: orbits fail at four of space, which is five of both.
- **Say what a formula needs to be true.** The table above does, and so does each file.
- **Change a formula, and change its proof**: the tests against `proofs/values.csv` fail if only one is.
- Two published strengths for a hidden dimension's pull differ by `4/3`, and both are right: `newtonian_strength` is for gravity as Newton has it, `graviton_strength` as Einstein has it. Compare measurements with the second.

There is nothing to tune.

## Where the tests are

[`tst/physics_utils/dimensions/`](../../../tst/physics_utils/dimensions/README.md), by `#[path]`. A new file here needs one there, and a proof if anything is said to follow for every number.
