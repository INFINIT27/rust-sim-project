# `tst/render/` — tests for `src/render/`

> **Purpose:** Tests for [`src/render/`](../../src/render/README.md): the ECS mirror and
> sizing, the plugin's pipeline, missions driven through a headless `App`, eclipses, the grid,
> and trails.
> **Edit here to:** add or fix a test of drawing, mirroring, or mission handling.
> **Not here:** the render layer and its sizing contract, in `src/render/`.

Unit and property tests for the model → ECS boundary. See
`src/render/README.md` for the invariants under test, especially the three-file
sizing contract.

## What lives here

| File | Job |
| --- | --- |
| `bridge_tests.rs` | Tests for `transform_from` and `sync_scene_to_ecs_system`. |
| `plugin_tests.rs` | Tests for `ScenePlugin`, `SceneConfig`, `MirroredBody`, and `clamp_dt`, including the lighting: a star lights its own scene, a starless one gets the directional light, and the black hole gets no directional light and no ambient fill. |
| `grid_tests.rs` | The floor's grid spans the plane, no two lines lie on each other, and the number of entities stays small. |
| `placement_tests.rs` | An object is put in front of the camera, further out the larger it is, never at a place that is not a number; a request adds one prop and is used up. |
| `trail_tests.rs` | A trail's head is the body, its length is held exactly, a curve keeps its shape, and it fades to nothing at the far end. |
| `gpu_particles_tests.rs`, `gpu_particles_gpu_tests.rs` | Which scenes are drawn from the GPU's own particles, that the shader reads the record as the physics lays it out, and a lock target for each planet. |
| `accretion_disc_tests.rs` | Blackbody colours; the profile cold at the ISCO, hot just outside, cooler further out, and interpolating its own samples; the disc starting full; clumps orbiting at the Kerr rate, drifting in, plunging at the ISCO, swallowed and replaced; a paused clock moving nothing; every run building the same disc; the straight-line and along-a-path redshifts, blue on the side coming towards the camera and red from gravity face-on; an orbiting clump's streak trailing it along its orbit; the ergosphere's shape; the disc forming only round a spinning hole; the plugin headless. |
| `black_hole_view_tests.rs` | Tests (and an ignored timing of the splat): the material opaque with the sky and blended without; the shader writing its own depth; the uniform carrying Sgr A*'s horizon, photon orbit, ISCO, `r_g` scale, the disc's profile, the exposure, the plunge's `E` and `L`, and the view; the settings choosing the step, the step budget, and the stars; the ray-marcher switching off for the plain body; the sphere always holding the camera and inside the far plane; the hole's body found only in a scene with a disc; `V` switching shaded and pattern; the uniform rebuilding the twin's hole; the splat (nothing from an empty disc, a clump along its streak where the shader reads it, as much of the plane as the streaks cover, the simulated disc mostly covered with gaps); the gas texture wrapping and filtering; the shader's text mirroring its twin, its stars included; the outline off at the start, reaching the shader as a flag and changing nothing else, `O` flipping it except while the menu is open, and the shader's outline mirroring `horizon_measure` and its constants, with nothing thrown away before its `fwidth`. |
| `wormhole_ray_tests.rs` | Tests of the shader twin against the `f64` paths: the sky or body each ray reaches, the frames, the Einstein ring. |
| `wormhole_camera_tests.rs` | The camera goes where its light comes from, through and back, and its picture never jumps. |
| `exposure_tests.rs` | White paper is as bright at every planet, and a night side as dark; the Earth gets full sunlight; the camera is set for the body it is near, and left alone without a star. |
| `origin_tests.rs` | A planet, a moon and its child stand still to a camera that keeps to them; only the solar system is drawn from the camera; what moves only a `Transform` is believed. |
| `surfaces_tests.rs` | The planets' models as Bevy loads them: the IAU's radii all over, their maps the right way round with landmarks in place, slopes along east and north, the rings' edges and what they hide; smaller copies that keep the light; and whole scenes in which the Moon puts on its model and faces the Earth, and Saturn and its rings shade each other. |
| `weather_tests.rs` | The weather goes by the time its body is seen to turn, waits for an hour that is not worked out, and hands each hour on; halves are the nearest there are; the shader mirrors the clouds' rule and reads the right copy of their picture. |
| `weather_gpu_tests.rs` | The app's own shader, in an app without a window, draws the clouds that were worked out, place for place. |
| `sky_tests.rs` | The real sky's twin: an unlensed star summed over the pixels round it holds its light wherever it falls, a magnified one four times its light, magnification capped; a star past the reach or behind the pixel gives nothing, a blueshift makes one bluer; the footprint's basis and largest stretch; the glow taking over smoothly between `SKY_HANDOVER`'s bounds; a star on a cell edge counted once; the sky level with the galactic centre along `+x`, turned and tilted; the tables (far stars after the near ones, offsets shifted); cube images and cube arrays; the uniform falling back to the generated stars, and using what was loaded; stand-ins without the files; and the shader's text mirroring the twin. |
| `wormhole_view_tests.rs` | The shader text against its twin, the uniform and its bodies, the quality, and which bodies are shown or lockable. |
| `showing_tests.rs` | Headless apps of the in-place app with no renderer: which runs it shows in place; it opens on the picker with a camera and no water; picking a fluid experiment builds it and takes the picker down; switching tears the last experiment down and builds the next, one camera at a time; setting the state already shown starts it again, rebuilt, not doubled; an edit to the settings applies when it next starts; back to the picker removes the water. |
| `stream_tests.rs` | The world is metres with the channel centred and right-handed; grid triangles face up; the water's mesh is a vertex per cell in the cells' order, white; the stream's and the creek's pictures lie on their beds the way they were taken, down the stream and across it from the right bank, and are of those grounds: grass on the banks and none under the water; the readout sums the outflow and finds the fastest water and highest Froude number, in `f32` as the GPU does; tracers start on the water and ride it on the CPU, renewed when spent; a spent tracer starts again across the inlet, a live one is left alone; a fluid on the CPU is coarsened to the cells it can step, no more than it needs; yaw and pitch look where asked; and headless apps build and run the stream and the creek; a tracer's trail follows its curved path at the surface, the length it covers in the trail's time, fading behind it; a renewed or stranded tracer starts a new trail; the running app keeps a trail a tracer. |
| `stream_gpu_tests.rs` | The step budget covers the time owed with a quarter to spare and is capped; the backend's label; without a renderer the plugin offers no device and says the water steps on the CPU. The GPU stepper itself is tested in `tst/compute/`. |
| `gas_tests.rs` | The lattice stands on the floor, centred across, up as world `Y`, a cell a node, and the slice's row is at its height; the cylinder is drawn from its model through the box's whole height, its side smooth and its rims sharp; a ribbon a segment is two triangles over its own four vertices; the forces' figures are the settled half's mean, swing and shedding (Strouhal number within `1%`, a step-to-step swing larger than the shedding's left out); a lift swinging at the period of sound round the box, or under twice it, is not shown as shedding, and one at `2.5` times it is; the rake spans the shape in one layer at the slice's height and stays in the box; a layer key moves a row a press, sweeps when held, and stops at the floor and the top; more smoke is drawn fainter. More exhaust is drawn fainter too. |
| `reactor_tests.rs` | Round a slimmer plasma the machine closes in without touching it; the exhaust goes from the plates to the pumps through no wall of the model, with a short leg and with a long one; the plates, dome, guide tube, gas valves and pumps are modelled where the flows are drawn; a pellet in flight is not yet in the plasma; streaks in proportion; a curve swept open; a surface swept round is closed with its normals outward; the model's up and its opening; the model clear of the plasma and of the opening; the heat colours; how many reactions show; when the field is asked for again; each part's switch; the glow's surfaces exist. |
| `reactor_water_tests.rs` | A channel is a flat band, and a pipe round, as wide as asked all the way. |
| `reactor_magnets_tests.rs` | The plasma's surfaces, its field lines and the coils' field are drawn on the flux they are reckoned for; the coils' field is open where the machine is; each corner of its surfaces has a colour and a way off it; the colours' ends. |
| `stellarator_tests.rs` | The glowing edge is the plasma's; what is cut out is what is put back; its plates are where the heat was reckoned to land; steel is coloured by its own strain, and red past what it may bear; a stronger field is stronger everywhere; the cut is hottest in its middle. |
| `hybrid_tests.rs` | Its cases are drawn round the coils whose field is reckoned, its shell where the steel was reckoned to have it, its rings where their field comes from; what is cut out is the coils in the opening; steel is coloured by its own strain. |
| `stellarator_gpu_tests.rs` | On a GPU, in a headless app: it is worked out, lit, shoots pellets, follows its menu, is shut down and lit again; leaving before it is ready leaves nothing behind. |
| `reactor_gpu_tests.rs` | On a GPU, in a headless app that draws nothing: a coil that quenches ends the plasma, and is mended for the next; a pulse from beginning to end, its field following its current, and another after it; a pellet flies, and its ions come in where it boils; as many ions fly as the plasma holds, as it fills, makes helium and empties; more heating warms the plasma, its field and its ions alike, a weaker field is worked out, a hopeless current refused; parts hide and pause stops both clocks; another machine waits for the next start; SPARC runs, and without a GPU it says why not; both shaders compile, with Bevy's imports stood in for. |
| `water_jet_tests.rs` | The sheet's mesh is a quad between each two rows and launches, round to the first; and its shader reads the parcels as the solver lays them out, with the uniform and bindings the material gives. |
| `water_surface_tests.rs` | The shader mirrors its twin (every function, constant and colour, the uniform and its bindings, and the lines most easily mistranscribed); the surface is at the water's level, a dry cell or a film sinks, the north row moved to the edge; the edge reaches the grid's edge; the normal is up on still water and leans by the slope; the colour is by Froude number, still where dry; clear water hides its bed the more the deeper it is, unless it is white; foam past critical; steep water (past `53°`) white and nearly opaque whatever its Froude number, gently tilted water unchanged; and a dry bank beside deep water takes the water's level, while dry ground below the water stays under its bed. |
| `binary_disc_tests.rs` | The gas round two holes: where it is built, falls and shines; another eccentricity starting the pair and its disc again. |
| `binary_ray_tests.rs`, `binary_view_tests.rs` | The two-hole ray-marcher's twin against the `f64` reference and its shadows; the shader against its twin, and its uniform. |
| `higher_hole_ray_tests.rs`, `higher_hole_view_tests.rs` | The twin against the exact integral for light, which is held to published bends, also from beside the hole; the shadow's size, and that it shrinks and is gone; bodies that leave our space. The shader's text against its twin, the uniform, the keys and the settings. |
| `higher_hole_sky_tests.rs` | Its stars: that each is a ball which a slice of space cuts as Pythagoras says, and that all over the sky there are others once our space has moved. Its haze: that it has no edge, changes all over the sky and has its slice's colour. |
| `higher_hole_gpu_tests.rs` | The shader as the GPU draws it, in an app without a window, against its twin, pixel for pixel. |
| `windowless.rs` | No tests: the app without a window that `*_gpu_tests.rs` draw with. |
| `kerr_ray_tests.rs` | Tests of the `f32` ray-marcher twin: its metric pieces against the `f64` Kerr–Schild metric and their own finite differences; the starting momentum null and aimed at the camera; the null condition and `p_φ` holding to `10⁻⁴` in `f32` round the photon orbit; the same plane crossings as an `f64` coordinate-time tracer over the whole view; the far side arched over the hole and the underside below it; the shadow's edge-on edges and pole-on circle matching Bardeen's analytic shadow to `1%`; the face-on redshift equal to the orbit's time dilation, and the bent-path redshift matching the disc's own; the disc's light `g⁴` times its flux at `g T`; tone mapping; the shading table and blackbody; plunging gas unit, infalling, prograde, joining the orbit at the ISCO, and matching a clump dropped as the simulation drops them; the gas texture's coordinates; compositing through full and thin gas; the sky direction at escape already the final one; stars over the whole sky in equal shares, small, coloured, and steady; the sky behind the hole lensed into the picture; a few hundred steps per ray; unusable holes and cameras; the horizon's outline a `2 r_g` sphere without spin, squashed to `r₊` at the poles and `√(2 r₊)` round the equator with it, well inside the marched shadow, its measure changing evenly across the edge, and never met looking away. |
| `light_streams_tests.rs` | Tests (including one at spin `0.9`): each burst starts on the source sphere heading in, within the impact disc; the light comes from every octant; impact parameters fill the disc evenly (42% inside the critical 2.6 r_s); every run fires the same pattern; bursts fire at once and then on schedule; a paused clock moves nothing; rays keep light's speed in three dimensions; a ray at `2.5 r_s` is captured, one at `6 r_s` escapes bent towards the hole, one at `2.62 r_s` comes back the way it came; captured rays are removed and the count stays bounded; a streak is the ray's recent path, the same span of simulated time at any frame rate; the plugin runs headless. |
| `mission_tests.rs` | The origin/destination/cancel picks; the status line naming the craft and trip chosen in the menu; a return trip flown through the app round the Moon and back to Earth, and a headless `App` where `R` on Earth then on the Moon pauses the clock, plans, slows the clock for the short hop, and flies a rocket; nothing at the crosshair picks nothing; no craft, no launch. |

## What is covered

- **`transform_from`:** a property asserting finite translation/scale and
  unit-length rotation for any valid body; per-variant properties pinning the
  pose pass-through and each scale formula; a unit test for the degenerate
  `from == to` line.
- **`sync_scene_to_ecs_system`:** overwrites the `Transform` of a resolvable id,
  leaves an unresolvable id's `Transform` untouched, and does not mutate `Scene`
  — each in a `MinimalPlugins` app with the asset collections inserted by hand.
- **`ScenePlugin`:** inserts both resources; one tick yields one `MirroredBody`
  entity per body; `Scene` unchanged across 5 ticks.
- **`clamp_dt`:** spot checks for all three branches plus a property asserting
  the output is finite, in `[0, max_dt]`, and bit-exactly equal to a
  re-derivation of the spec branches.

## Known gaps, so you do not assume coverage you do not have

- **The `step` → `sync` ordering edge is asserted by nothing.** The plugin test
  concedes this in a comment; deleting `.after(step_scene_system)` leaves the
  suite green.
- **`render_bridge_does_not_mutate_scene` no longer asserts what its name says.**
  It used to compare `props` before and after five ticks, which only worked because
  `Scene::step` was a no-op. Now the integrator moves every movable prop every
  tick, so the test asserts the structural invariants a rogue write would break —
  prop count, id set and order, bounds, the immovable floor, and every prop's
  validity. Sync's actual mutation-freedom is compile-enforced by `Res<Scene>` and
  no runtime test can add to it.
- **The line's rotation clause is never checked.** Only unit magnitude is
  asserted, which the identity quaternion satisfies, so an implementation that
  dropped `from_rotation_arc` entirely would still pass.
- `sync_overwrites_transform_for_resolvable_ids` asserts translation and scale
  but never rotation, and uses a single entity with an identity quaternion. No
  test mixes resolvable and unresolvable entities in one world.
- The line proptest recomputes its expected midpoint and length with the *same*
  float expressions as the implementation, so its `1e-5` tolerances never bind.
- The old "Scene unchanged across a tick" assertions have been rewritten now that
  `Scene::step` really integrates; see the note above. They were vacuous before and
  would be simply false today.
- The camera and directional-light spawns are untested — only `MirroredBody`
  cardinality is checked.

## `eclipse_tests.rs` tests what it can, and says what it cannot

The eclipse **geometry** is pure Rust and is tested exhaustively, including against three answers known
independently of this code: Io's shadow on Jupiter is total and 2.6% of the disc wide, Jupiter's shadow
on Io is total, and Mercury transiting the Sun dims it by 0.003% — a figure from the transit literature.

The **shader** cannot be executed: no GPU in a test run and no WGSL interpreter. So
`the_shader_mirrors_the_reference_thresholds` reads `assets/shaders/eclipse.wgsl` as *text* and asserts
its four case boundaries and its two shared constants are the ones Rust uses. That catches a threshold
edited on one side only, which is the divergence that would actually happen, and it catches nothing
else. Verifying pixels is a human job, and [`assets/README.md`](../../assets/README.md) says where to
look.

## Adding a test here

The headless-app recipe (`MinimalPlugins`, `init_resource::<Assets<Mesh>>`,
`init_resource::<Assets<StandardMaterial>>`, then `ScenePlugin`) is currently
copy-pasted in three places in `plugin_tests.rs` and once in
`tst/headless_app.rs`. Prefer factoring it out over adding a fifth copy.
