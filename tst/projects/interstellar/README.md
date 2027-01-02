# `tst/projects/interstellar/` — tests for the interstellar experiments

> **Purpose:** Tests for [`src/projects/interstellar/`](../../../src/projects/interstellar/README.md): catalog
> hygiene, scenes checked against published astronomy, argument parsing, and the random
> generator.
> **Edit here to:** add or fix a test of an experiment, its data, or the command line.
> **Not here:** the scenes and their data, in `src/projects/interstellar/`.

Mirrors `src/projects/interstellar/`, one file per source file. All six are `#[path]`-included
unit-test modules compiled *inside* their subject, so they use `crate::…` paths and can
reach private helpers.

## What lives here

| File | Subject | Shape of the tests |
| --- | --- | --- |
| `catalog_tests.rs` | `catalog.rs` | Catalog hygiene over `ExperimentId::ALL`, the three-body premise checked geometrically, and a 400-frame run of every experiment. |
| `solar_system_tests.rs` | `solar_system.rs` | The scene checked against published astronomy, true sizes asserted where two exaggerations used to be, one simulated Earth year through the real integrator, and the Earth-Moon-Sun geometry put through the shadow shader's own arithmetic. |
| `objects_tests.rs` | `objects.rs` | Masses and radii against published figures, a black hole's radius recomputed as `2GM/c²`, and its capture radius as the tidal disruption radius. |
| `jovian_tests.rs` | `jovian.rs` | Published moon data, the Laplace resonance derived from the distances, and two real integrations — one Io period, and ten. |
| `scale_check_tests.rs` | `scale_check.rs` | The size ratios against published figures, the layout, readability in pixels, and that the scene is provably static. |
| `wormhole_tests.rs` | `wormhole.rs` | The settings and the scene. |
| `black_hole_tests.rs` | `black_hole.rs` | The published mass and the spinning horizon (`√(r₊² + a²) r_g`, written out in the test); the hole and the six S-stars, capturing at its horizon; the S-stars' real orbits (S2's 121 AU pericentre at 7,650 km/s and 1,968 AU apocentre, each star's observed period from Kepler's law, each orbit tilted to the equator by its inclination, S14's 57 AU dive at 4% of light); a B dwarf's 41 r_g tidal radius and a giant's three times that; each star's close orbit just outside the disc and 1.1–1.35 times its tidal radius, no two at one radius; each keeping its real orbit's plane and direction on a circle at the circular speed; stars both north and south of the equator; each placed where `s_star_close_state` says; all holding their circles to 1% under the scene's gravity; the view framed tightly on the disc from above; and through the real integrator, an orbit at `1.2×` the prograde ISCO holding where a non-spinning hole swallows the same release, an orbit inside the ISCO plunging, and a dropped rock never reaching `c`. |
| `attitude_tests.rs` | `attitude.rs` | It is noon at Greenwich at J2000, every planet leans as NASA's fact sheet has it, each spins the right way at its rate, and a moon that faces its planet does. |
| `binary_black_hole_tests.rs` | `binary_black_hole.rs` | The scene is two holes on their orbit, which do not touch before they merge. |
| `higher_black_hole_tests.rs` | `higher_black_hole.rs` | That nothing is round it, the settings and what the keys make of them, and how long a turn takes to watch. |
| `giant_impact_tests.rs` | `giant_impact.rs` | One is heavy. Each planet a pile of particles with its true mass, the count set by the detail setting, the start at rest about the centre of mass, the quoted `14`-hour fall and `9.0 km/s` impact; a planet of particles holding together under its own gravity and coming to rest; and the whole impact, `30` simulated hours: the planets meet on time, nothing escapes and what is lofted falls back (a perfect merge), momentum is conserved, and energy, heat included, holds to `0.1%` of the binding energy while a tenth of it becomes heat. |
| `moon_forming_tests.rs` | `moon_forming.rs` | One is heavy. The start carries the orbit's angular momentum about Z; it is `experiment_8`; and a simulated day of the impact, which meets when Barker's equation says (within the lattice's `5%`), keeps angular momentum, orbit and particle spin together, to `1e-9`, holds energy to `0.2%`, and leaves one spinning body with most of the angular momentum and some material in the disk. |
| `earth_moon_tests.rs` | `earth_moon.rs` | The published masses, radii and distance; the true sizes and the `0.273` and `60.3` ratios on the built scene; the barycentre at the origin, at rest and inside the Earth; and three real integrations — half a period, one, and five. |
| `selection_tests.rs` | `selection.rs` | Every accepted argument form and every error variant. |
| `random_tests.rs` | `random.rs` | Determinism, range, coarse spread, the zero seed. |
| `proptest-regressions/` | — | Counterexample seeds proptest has already paid for. Committed. |

## Conventions specific to this directory

- **Hygiene tests iterate `ExperimentId::ALL`.** Reachability, spec validity, camera
  framing, nothing starting in contact, and the run-without-exploding check all loop over
  the catalog, so **a new experiment is covered the moment it is added** rather than when
  someone remembers to write tests for it. Prefer extending one of those loops to adding
  a parallel test for a single experiment.
- **A premise that is a geometric claim gets a geometric test.** "On a circle", "evenly
  spaced", "exactly tangential", "inside the speed window" are the whole content of
  `experiment_2`, and none of them are visible from reading the builder without redoing
  the trigonometry. `every_ring_velocity_is_exactly_tangential` is the one to look at
  first if the ring ever stops behaving.
- **Derivations are recomputed, not copied.**
  `the_circular_speed_matches_the_documented_derivation` evaluates `√(G·m/(√3·R))` from
  first principles in `f64` and also checks the `~138 m/s` figure the docs quote, so the
  implementation and the documentation cannot drift together.
- **No test asserts a trajectory.** A three-body system is chaotic; pinning where a body
  ends up after N frames would be pinning the integrator's error, and the test would break
  on any accuracy improvement. `every_experiment_runs_without_going_invalid` asserts only
  validity and finiteness.
- **A claim to be real is checked against a source, not against the code.**
  `solar_system_tests.rs` compares orbital speeds to published `km/s` figures and periods to
  published day counts, so a mistyped exponent in the constants table fails even though the
  scene it produces is self-consistent. A test that only compared the scene to the constants
  that built it would pass with the mass of the Sun wrong.
- **A departure that has been *removed* gets a test that names it.** There are no size
  exaggerations left, so the tests that used to guard them now assert the opposite and each says
  what it replaced — `the_sun_is_now_correctly_proportioned_against_jupiter`,
  `every_body_is_stored_at_its_true_size`,
  `a_black_hole_captures_at_its_tidal_radius_not_its_horizon`. "There is no longer a lie here" is
  only meaningful if the lie is on the record.
- **A limit that forced a design change gets a test that states the limit.** `jovian_tests` asserts
  that the crate-wide softening leaves under `20%` of Newton's force at Io's orbit, and that the old
  `157×` Jupiter was more than `25×` Io's orbital radius. Neither tests the Jovian system — they test
  the *reasons* `Scene::softening_units` and `Prop::contact_radius_units` exist, so a future
  simplification that removes either fails with the argument attached rather than with a mystery.
- **An instrument gets tested as an instrument.** `scale_check_tests` is grouped by the three things
  a ruler has to get right: that it measures the real quantity (radii identical to the experiment it
  checks), that it is readable (every body over `3` px), and that it cannot move (`120` worst-case
  frames through the real integrator, then whole-scene equality). "Is this scene correct" is the wrong
  question for `experiment_5`; "would you trust a measurement taken with it" is the right one.
- **Randomness is tested for what it promises.** Determinism, range, and a ten-bucket
  spread — not statistical quality, which a hand-rolled generator does not claim. See
  `src/projects/interstellar/random.rs` on when to reach for `rand` instead.

## Note on `random_tests.rs`'s imports

It deliberately does *not* `use super::*`: `proptest::prelude` re-exports a `Rng` **trait**
from `rand`, and two globs offering that name is an ambiguity error. The explicit
`use super::Rng;` names the one the file is about.

## Adding a test file here

Follow `tst/README.md`: mirror the `src/` path, end the subject with a `#[path]` stub, pin
`REGRESSION_SEEDS` for every `proptest!` block, and keep it runnable with no window and no
GPU.
