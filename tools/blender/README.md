# `tools/blender/` — the gas experiment's shapes, the fusion reactor and the planets, modelled in Blender

> **Purpose:** makes every built-in shape of `experiment_13`, and `experiment_14`'s reactor, written to
> [`assets/models/`](../../assets/README.md), and the planets, to [`assets/planets/`](../../assets/planets/README.md).
> **Edit here to:** change a shape, its materials, or add one.
> **Not here:** reading the models (`src/fluid/gas_mesh.rs`) and placing them in the wind
> (`src/projects/fluids/gas.rs`).

`gas_shapes.py` holds one function a shape, its published numbers beside it with their sources, and
the helpers they share: lofts through sections, solids of revolution, rounded boxes, NACA wing
panels, and Blender's exact boolean (the saloon's wheel arches, the racing car's cockpit).

| Shape | Its size is | Published | Generic |
| --- | --- | --- | --- |
| cylinder, sphere, block, wing | diameter, side, chord | the solver's own formulas | |
| car | length | Ahmed's body (ERCOFTAC AC1-05) | where its stilts stand |
| rocket | length | the Saturn V's stations, diameters, cones, shrouds and fins (MSFC's Air Load Manual, in NASA TP-3615), engine positions and exits (NASA TN D-3612) | thrusters, engine contours; its paint, escape tower and side fairings are scaled off TP-3615's figures |
| airliner | wing span | the NASA CRM's wing planform, thickness and twist (AIAA 2008-6919, Table 2) | sections (symmetric NACA), fuselage, tails, engines |
| sedan | length | frontal area for its wheelbase, a DrivAer's, within 10 % | its form |
| racecar | length | | all of it; no team's car |
| building | height | CAARC's (arXiv:2202.02795) | its painted windows |
| turbine | rotor diameter | the NREL 5-MW's rotor, hub height, tilt, cone, blade chords and twists (NREL/TP-500-38060) | sections, tower, nacelle |
| bridge | depth | BARC's 5:1 deck (arXiv:2105.00910) | its painted road |

## Rebuilding them

In Blender (5.3 was used), in its Python console, with the project's folder as `root`:

```python
root = r"C:\path\to\rust-sim-project"
exec(open(root + r"\tools\blender\gas_shapes.py", encoding="utf-8").read())
build_all(root)            # or build_all(root, ["sedan"])
```

It works in a scene of its own, "Gas shapes", and leaves the open one alone. `build_all` with no
list also saves that scene as `assets/models/gas_shapes.blend`.

## The planets

`planets.py` makes the Sun, the planets, five moons and Saturn's rings from survey maps. It needs those
in `assets/planets/download/`, under the names in its `MAPS` (`sh tools/blender/planet_maps.sh` fetches them, `2.7 GB`); what each is and where it comes from is in
[`assets/planets/README.md`](../../assets/planets/README.md). Load it as above and run
`build_planets(root)`: half a minute. It averages each map down in linear light, turns it to start at
`180°` west, fills what was never mapped from round it, and brings its mean colour to the body's measured
one. Shapes are the IAU's ellipsoids, the Moon's and Mars's with their measured heights.

## The reactor

`reactor.py` makes ITER's vessel and coils with the helpers of `gas_shapes.py`, a `100°` wedge about `+x` left
open to see in. Load it as above (it loads the other itself); `build_reactor(root)` then writes `assets/models/reactor.obj`,
`.mtl` and `.blend`, and the wedge itself as `reactor_lid.obj`, which closes the machine. Published (<https://en.wikipedia.org/wiki/ITER>): the vessel's inner and outer diameters, its
height and its two shells, the `18` coils, the solenoid's height and width, and how many blanket blocks and
divertor cassettes there are. Every other size is generic. The divertor's plates and dome stand where the plasma's
legs come down; six ducts lead to pumps at its level; the pellets' guide tube runs from an injector there under the
plasma and up the inner wall; gas valves are at the top: ITER's arrangement (its 2001 design requirements, chapter 9), in
generic sizes. Their places are also in `src/projects/fluids/constants.rs`, and a test holds the two together. The opening's angle is also in
`src/render/reactor.rs` (`REACTOR_HALF_CUT_DEG`, in `src/projects/fluids/constants.rs`), and a test holds the model clear of the plasma and of the opening.
SPARC is drawn with this model scaled down: its own vessel is not modelled.

`build_reactor` also writes `reactor_long.*` and `reactor_long_lid.*`, for our second and third reactors, and `reactor_long_24.*` and `reactor_long_24_lid.*`, with twenty-four coils, for our fourth (`MORE_*`): the same machine with a long outer leg to its divertor
(`LONG_*`). Its vessel reaches `1.6 m` deeper there and `1.1 m` further out, in ITER's metres; where the leg ends is reckoned (`LONG_LEG`), and the walls round it are chosen.
Its coils are not ITER's stretched, which would break, but the shape their own pull does not bend (`long_coil`, for the machine `COIL_FOR`), and the ring coils stand further out for them.

Between each two coils stand keys, where they leave the inner leg, and four plates (`BRACES`, `LONG_BRACES`), clear of the ports, ducts and pipes. The same places are in `src/projects/fluids/constants.rs` (`REACTOR_BRACES_*`).

Nothing in the vessel floats: the short divertor's blocks are on mounts on the wall, the blanket's on stubs, and the long one's on struts on a carrier (`CARRIER`) that stands on two rails, one carrier to a cassette. `src/projects/fluids/reactor_frame.rs` has the same shapes and
reckons whether they bear their load; tests hold the two together, and that all of it touches. The pumps, the ring coils, the guide tube and the valves outside are drawn with nothing under them.

## Editing one by hand

Open `gas_shapes.blend`, edit, save, load the script as above, then `export_edited(root)` writes the
files from the objects as they stand. `build_all` would overwrite such edits with the script's.

## What a model must be

- **One frame:** `x` downwind from the nose, `y` across, `z` up; standing shapes at `z = 0`.
- **Closed shells, wound outwards.** They may overlap, so parts need no joining; an open edge is
  refused here and by a test.
- **The exact shapes keep their surfaces:** the gas flows past the formula, and a test holds the
  model to it. The car's slant edges and the wing's section are moved by the app, which knows
  where they are.
