# `proofs/`: what the reactor's design rests on, proved

> **Purpose.** Lean 4 proofs about the formulas the fusion reactor is designed with: what follows from each, for any numbers at all.
> **Look here for.** Why a burn whose current is all driven never ends for want of flux, why a cooled basin never fills, what a coil's margin means.
> **Not here.** The code that is run: that is Rust, in [`src/physics_utils/plasma/`](../src/physics_utils/plasma/README.md) and [`src/projects/fluids/`](../src/projects/fluids/README.md).

## What a proof here does and does not say

A theorem says what follows **from a formula**. It does not say that the formula describes a real coil or plasma: that rests on the published source each one
cites, and on the Rust tests that hold it to published machines. Nor does it cover the rounding of `f64`.

What ties the two languages together is `values.csv`. Lean works out the formulas it proves things of exactly, at given numbers, and Rust tests hold the Rust to them within
`1e-12` (`physics_utils::plasma::proved`). The volts of a pulse and the gain a plant needs are held by tests of their own (`current_tests.rs`, `plant_tests.rs`). The
theorems about steps in time (`never_fills`, `burns_without_end`) are of the same update written in Lean, matched to the Rust by eye.

## Files

| File | What is proved |
| --- | --- |
| `Reactor/Basic.lean` | Three facts about quotients the rest needs. |
| `Reactor/Coils.lean` | The field at the coils is stronger than in the plasma, and the thicker the blanket the stronger. Steel as thick as `CoilDesign::inner_leg` makes it is under exactly the stress allowed, and thicker steel under no more. The force goes as the field squared, so a margin `m` in stress is `√m` in field. A solenoid's flux lies between that of its bore and of its outside. |
| `Reactor/Burn.lean` | If the plasma and the waves drive all the current, the solenoid gives no volts, and only then; **so no flux is ever used, however long it burns**. Any other burn lasts what is left over the volts. |
| `Reactor/Cooling.lean` | The towers keep up just while fusion is under `Cooling::steady_w`; **the basin then never gets warmer**, for any steps. Otherwise it is full when `lasts_s` says. Turning the plasma down as `Protection::ease` does is enough. |
| `Reactor/Energy.lean` | An even mix of fuels fuses most. A peaked plasma holds no less heat than its averages say. Sharing heat makes none, and closes the gap in temperature by just the share it should. A gain of `2.5` is helium heating half as much as we do. The gain past which a plant gives power to the grid. Of two ways to take the heat out, the better is the one with more left between turbine and pumps. All of the heat goes somewhere. |
| `Reactor/Leg.lean` | A divertor leg that ends further out ends in a weaker field, over a longer ring that bears less on each metre. A longer leg has more way to cool in. The weaker field takes some of that back, but less than it helps. |
| `Reactor/MoreCoils.lean` | More coils that share the same room are strained no more in their own plane, as many times more sideways as there are of them, and have more skin to keep cold. Wider by the root of their number, none is worse off. |
| `Reactor/Needs.lean` | A larger plant takes more electricity itself, but a smaller share of what it makes, if its needs grow as `own_needs_w` has them. That they do is chosen. |
| `Reactor/Ripple.lean` | One coil more and the field ripples less everywhere, but never not at all; as many more again take the same part of it away. That it falls by a power of their number is taken, and tested on real coils. |
| `Reactor/Sideways.lean` | What turns any part of a coil round the axis depends only on the flux at its two ends; round the whole closed coil it comes to nothing. A pull and a shear together are no less than either. |
| `Reactor/Structure.lean` | A bar pulled and bent is strained most at a face, and by no more than the two together; thicker steel is strained less. The pressure of a plasma's current in the wall. |
| `Reactor/Twist.lean` | A stretch of coil led aside along the ring is pushed by the ring's field no harder, so main coils can be bent that way. Added coils that are made weaker lose their twist before their load. How much twist from coils there is room for above a least safety factor. What is left of it without the plasma's current. |
| `Reactor/Wear.lean` | A wall lasts just until its damage is what it bears, and gives the same energy however gently it is burned. A stock of tritium never falls while more is bred than decays. Waves drive more in a cleaner plasma. |
| `Values.lean` | Writes `values.csv`. |

There are no tunable constants here.

## Rules

- **No `sorry`, no axioms of our own.** `lake build --wfail` fails on either a gap or a warning.
- **No Mathlib.** Every theorem is of any linearly ordered field, so of the real numbers too, and Lean's own `grind` is enough. The logarithm and `π` stand as plain
  numbers. A proof about them, or about powers such as the confinement fit's, would need Mathlib.
- **Change a formula in Rust, and change it here.** The tests against `values.csv` fail if only one is.

## Running it

[`elan`](https://github.com/leanprover/elan) fetches the version in `lean-toolchain`. In this directory:

```bash
lake build --wfail               # check every proof
lake exe values > values.csv     # after changing a definition or its numbers
```

If `lake` is not found, it is in `.elan/bin` in your home directory.

## Neighbours

Used by the tests of [`tst/physics_utils/plasma/`](../tst/physics_utils/plasma/README.md) and [`tst/projects/fluids/`](../tst/projects/fluids/README.md). Depends on nothing but Lean.
