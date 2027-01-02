# `src/render/` — model → Bevy ECS boundary

> **Purpose:** Where the model meets Bevy. It mirrors `Scene` onto ECS entities every frame and
> owns the per-frame system order, lighting and eclipse shadows, the floor grid, trails, and
> carrying out rocket missions and `B` placements in the world.
> **Edit here to:** change how a body is drawn or sized, system ordering, trails, the grid,
> shadows, how a picked flight is run and drawn, or how a `B` object enters the scene.
> **Not here:** screen-space UI is in [`ui/`](../ui/README.md), the camera in
> [`input/`](../input/README.md), and the flight physics in
> [`spacecraft/`](../spacecraft/README.md). The shader source is in
> [`assets/`](../../assets/README.md).

Where the GUI-free model crosses into Bevy. Everything Bevy-specific about
*drawing the scene* lives here, so `core/` never learns that a renderer exists.

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the layer. |
| — | **Not here any more:** `SceneConfig`, and the clamp-and-scale that produced a `dt`. Both moved to `src/time/` (amendment A3); this layer adopts the clocks as ECS resources and calls them in order. |
| `constants.rs` | Every constant the layer reads: the light placement, the `Body::Line` mesh proxy's thickness, and the `GRID_*` values. The frame-step cap and clock scales moved to `time/constants.rs` (A3); the camera pose to `projects/interstellar/constants.rs` (A4). |
| `mission.rs` | `Mission`, `MissionPhase`, `pick_route_system`, `mission_system`, `draw_mission_system`, `MissionPlugin`. Picks an origin and destination at the crosshair with `R`. Runs **after** `step_scene_system`, so plans are made from the state the next frame steps from. Holds the `Fleet` the menu chooses from (which craft, and whether it lands or returns). Plans the flight on a background task with the clock paused (`spacecraft::plan_trip`, by the selected craft's propulsion and the trip), adds the craft to the scene, flies a powered one before every substep (`Mission::steer`), runs correction burns (`spacecraft::plan_correction_for`), plans a return trip's way back once it has swung round its destination (`spacecraft::plan_return`), lands it, and draws its flown and planned path. The landed flight's report feeds the arrival pop-up. |
| `placement.rs` | `PlacementPlugin`, `place_object_system`, and the pure `placement_position`. Turns a `B`-picker request into a prop in the `Scene` — the only layer allowed to write one. |
| `eclipse.rs` | `BodyMaterial`, `EclipseExtension`, and the pure `star_visible_fraction`: analytic eclipse shadows, because a shadow map cannot resolve these bodies. |
| `accretion_disc.rs` | The accretion disc round a spinning black hole, as simulated: `AccretionDisc` of `DiscParticle` clumps orbiting at the Kerr rate, drifting in, and plunging along real Kerr paths inside the ISCO (`Plunge`), replaced at the outer edge; `DiscProfile`, the Page–Thorne temperature and flux; `blackbody_rgb`; the `f64` redshift along any path (`redshift_factor_along`), which the GPU ray-marcher is tested against; `ergosphere_outline` (not drawn at present); `AccretionDiscPlugin`. Drawn by `black_hole_view.rs`. |
| `binary_disc.rs` | `restart_binary_system`, which starts the pair again when `BinarySettings` asks for another orbit, and the circumbinary disc: `BinaryDisc` (clumps on Keplerian orbits drifting in, let go at Holman & Wiegert's stability edge into the holes' pull as streams; swallowed, or flung back to rejoin), `PlaneHoles`, `fall`, `inflow_drag`, the thin disc's `disc_flux` and `temperature_scale_k`, `splat_binary_gas` (coverage and velocity over the plane), `BinaryDiscPlugin`. |
| `binary_ray.rs` | The `f32` twin of the two-hole ray-marcher (`binary_black_hole.wgsl`): `RayBinary`, `rates` (Hamilton's equations by the closed-form inverse of the superposed metric, analytic), `start_momentum`, `march` and `march_with` (`BinaryRayEnd`: a shadow of either hole, the sky, the disc, or out of steps), the disc's `disc_profile`, `redshift`, `disc_colour`, `disc_pattern`, `sky_pattern`, `composite`. Held to the `f64` `relativity::superposed`. |
| `binary_view.rs` | The binary black hole drawn on the GPU: `BinaryMaterial`, `BinaryUniform` (rewritten every frame as the holes move, with the disc's edges and temperature), the gas texture (`binary_gas_image`, `update_binary_gas_texture_system`), `sync_binary_view_system`, `BinaryViewPlugin`. Removed at the merger, when the single hole's view takes over. |
| `higher_hole_ray.rs` | The `f32` twin of `assets/shaders/higher_hole.wgsl`, in horizons: `march` follows a pixel's light back through four directions of space to the hole, a body (`RayBall`) or the sky (`LightEnd`). |
| `higher_hole_sky.rs` | Its stars and its haze, and the twin of the shader's part that draws them. The stars are made-up glowing balls, each at its own place in all four directions of space, so that every slice of it has another sky. `star_spot` (where light gets to), `star_near` (the star of a cell), `star_light`. The haze is over the whole sky, with no edge, and is another in every slice: `haze`, `slice_colour` (which slice our space is). |
| `higher_hole_view.rs` | The black hole with more dimensions drawn on the GPU: `HigherHoleMaterial`, `HigherHoleUniform` (rewritten every frame), its keys (`higher_hole_keys_system`), `restart_higher_hole_system` (new settings give another hole), `slide_space_system` (our space is where it was put, or moves past the hole by itself), `HigherHoleViewPlugin`. |
| `black_hole_view.rs` | The black hole drawn on the GPU: `BlackHoleMaterial` on a sphere round the hole that always holds the camera (`sphere_radius_rg`; back faces only, one fragment per pixel), running `assets/shaders/black_hole.wgsl`, the transcription of `kerr_ray.rs`. `sync_black_hole_view_system` keeps the sphere and its `BlackHoleUniform` on the scene's spinning hole and round the camera, with the quality and stars from `PerformanceSettings`; `hide_hole_body_system` hides the hole's own opaque ball while it is ray-marched (`ray_marched`), and shows it as the fallback when it is not. The disc is the simulation's: `splat_gas` (threaded, about `2 ms` a frame, run by `update_gas_texture_system`) splats every clump's streak into a gas texture (`gas_image`), which the shader reads at each crossing, seeing through the gaps to the images behind. Each piece of gas shines with `g⁴` times its flux at `g T` (`kerr_ray::disc_colour`), tone-mapped at `BLACK_HOLE_EXPOSURE`; rays that reach the sky end on the lensed sky (`sky.rs`), added in the fragment once the march has returned, where the sky's footprint from pixel to pixel can be taken. `BlackHoleView` and `V` (`toggle_black_hole_view_system`) switch the disc to a flat test pattern; `N` (`toggle_stars_system`) steps the sky through off, the generated stars and the real sky (`PerformanceSettings::sky`); `O` (`toggle_outline_system`, `BlackHoleOutline`, off by default) outlines the event horizon itself in `BLACK_HOLE_OUTLINE_COLOUR`, where `kerr_ray::horizon_measure` is zero. The shader writes its own depth (the first gas the light crossed, the hole's centre for the shadow, the very back for the sky), and the material is opaque while the sky is on, so bodies show against the sky and trails behind the disc or the shadow are hidden by them. |
| `light_streams.rs` | Rays of light falling in on a black hole from every direction and bending round it (stepped with the Kerr equation, so a spinning hole drags them): bursts of rays from points spread over a sphere round the hole, fired on a simulated-time schedule from a fixed seed, drawn as a short fading streak where it is. Not added to the app at present (`experiment_6` shows only its disc). `LightStreams` (pure state: emit, advance, capture, remove), `Photon` and `Photon::streak`, `stream_source`, `advance_light_streams_system`, `draw_light_streams_system`, `LightStreamsPlugin`. Render-only. |
| `trail.rs` | Motion trails: `TrailPath` (pure path + fade), `Trails`, `TrailConfig`, the record/toggle/draw systems, `TrailPlugin`. Drawn with gizmos; toggled by `T`. | Above `TRAIL_MAX_BODIES` (`1000`) bodies no trails are kept: a planet of thousands of particles would be a smear, and the recording is O(n²).
| `gpu_particles.rs` | A scene of particles drawn straight from the physics' buffer on the GPU: one instanced draw, no entity per particle, nothing copied back. |
| `stream.rs` | The fluid experiments (`experiment_11`'s stream, `experiment_12`'s creek) run and drawn, in metres: `StreamViewPlugin` builds the one the in-place app's `Showing` state names when it switches to it (`spawn_stream_system`; `fluid_setup`, coarsened to `STREAM_CPU_MAX_CELLS` when there is no GPU; everything scoped to that state, and its resources removed by `leave_stream_system` when it is left), steps it each frame (capped at `0.1 s` of real time) on the GPU or the CPU, and draws its bed (`bed_mesh`, with its pictures laid over it by `bed_material`) and its water: a flat mesh, a vertex per cell (`water_mesh`), placed by the surface shader (`water_surface.rs`). `Stream` holds the tracers (`fluid::twin::Tracer`, renewed at the inlet when spent), and `TracerTrails` the fading curve behind each, drawn as the bodies' trails are (a `render::trail::TrailPath` a tracer, the last `1.2 s` of its travel, a point every `3 cm` or sooner where it turns) and the panel's `StreamReadout`; the scene is lit by a high sun off to the side and a little downstream (`STREAM_SUN_TOWARDS`), so the waterfall's face is lit, and an ambient light standing in for light bounced off the valley (`STREAM_AMBIENT_BRIGHTNESS`); on the CPU, `Stream::step_on_cpu` steps the `f64` water, writes its cells into the surface's buffer (`WaterBuffer`), and moves the tracers and takes the figures with the twin's functions. The pure parts are tested without a window. |
| `reactor.rs` | `experiment_14`, the fusion reactor, run and drawn: `ReactorViewPlugin` builds the run when the app enters it (`spawn_reactor_system`), moves it (`run_reactor_system`: the discharge, the ions as many, as hot and fusing as often as it says, new ones coming out of the pellet in flight, the streaks of gas and exhaust, the field worked out again on another thread when the pressure, field or current has moved), starts another when asked, dims the glow as the plasma thins and flashes it as one disrupts (`reactor_glow_system`), and removes it on leaving. `ReactorView`, or `ReactorProblem` saying why not. `ion_groups`, the ions; `landed` and `streak_counts`, how much is seen; `ring_mesh`, `swept_mesh`, `section_mesh`, `line_segments`, `machine_corners`, what is drawn; `ReactorPart`, the views' switches, among them the `Lid` that closes the machine; `Look`, what the panel can take the camera to. |
| `reactor_water.rs` | `DrawnWater`: what cools the reactor, water or salt, its streaks written each frame; `pipe_mesh` and `channel_mesh`, what it goes in. |
| `reactor_magnets.rs` | `DrawnMagnets`: the field of the reactor's coils, as see-through surfaces coloured by strength (`field_meshes`), open where the machine is, and its map for the panel (`Mapped`); `reactor_magnets_system` makes each anew as what the coils carry changes, off the frame's thread and only while it is shown. |
| `reactor_strain.rs` | How hard what holds the reactor together is strained as it runs: `reactor_strain_system` works it and its picture out again on another thread when the plasma or the solenoid's flux has changed enough. |
| `stellarator.rs` | `experiment_14` with our stellarator in it: `begin_stellarator` has it worked out on another thread, `finish_stellarator_system` builds the scene, `run_stellarator_system` moves it. `Sheets`, surfaces from rows of places: the coils' cases, the shell, the hub, the blanket, its plates and the mouths in it, the glow, the field and the cut; `steel_meshes` colours the steel by how hard it is strained. |
| `hybrid.rs` | What is drawn only of our hybrid, in the tokamaks' scene: its bent cases with the shell between them (`steel_meshes`), coloured by strain while the panel shows the stress (`hybrid_steel_system`), and its rings and solenoid (`rings_meshes`). |
| `showing.rs` | The in-place app's state, `Showing` (the experiment picker, or a fluid experiment), and switching it without a restart: `ShowingPlugin`, the `Switching` sets (`Leave`, then `Enter`), `leave_system` (despawns what the state left spawned, scoped to it by `StateScoped`) and `enter_picker_system` (the picker's camera). Driven by Bevy's transition event rather than `OnEnter`/`OnExit`, which skip a transition to the state already showing, so setting the same state again is Restart, in place. `Showing::of` says which runs the app can show; the rest start the program again. |
| `stream_gpu.rs` | The water on the GPU: `StreamGpuPlugin` (added by `main.rs`) takes Bevy's render device after the renderer makes it and, unless `RGA_GPU_PHYSICS` is off, offers it as a `StreamDevice`, a handle on which each fluid experiment built puts its water and tracers on (`StreamGpu`, holding a `compute::shallow_water::GpuShallowWater`). Each frame `step_on_gpu` collects the advance the GPU has finished without waiting (its tracers and figures only: the water stays on the GPU, where the surface is drawn from it), renews spent tracers, and queues the next with the time owed (`gpu_step_budget`). A failed GPU hands the water to the CPU. `StreamBackend` says which, on the panel. |
| `gas.rs` | `experiment_13`, gas past a shape, run and drawn in metres: `GasViewPlugin` builds the run when the in-place app enters it (`spawn_gas_system`, from `GasSettings` by `build_gas`), steps it on the GPU each frame without waiting (`step_gas_system`, `GpuGas`, `GpuGasTracers`), and removes it on leaving (`leave_gas_system`). The shape is its Blender model, a mesh a material (`shape_parts`, smooth where its faces meet within `GAS_SMOOTH_EDGE_DEG`), the slice a plane whose fragment shader reads the gas's fields (`GasSliceMaterial`, `assets/shaders/gas_slice.wgsl`: speed, pressure coefficient or vorticity), the smoke and the flow lines camera-facing ribbons placed from the GPU's segments (`GasSegmentsMaterial`, `assets/shaders/gas_segments.wgsl`, `segments_mesh`). `force_figures` turns the GPU's force history into the panel's `GasReadout`: drag, lift, the lift's swing and the shedding's Strouhal number over the settled half, the lift averaged over each two steps, and no shedding shown that the box's sound could make (`sound_round_steps`). `GridView` places the lattice in the world, `smoke_opacity` how faint each streak is for how many there are, `rake_at` the smoke's rake, one layer at the slice's height, which `gas_layer_keys_system` raises and lowers (`layer_moved`), `expected_strouhal` Roshko's value for a cylinder. Without a GPU, or one too small for the box, `GasProblem` says why. The rocket's exhaust is a third set of ribbons, as faint as `exhaust_opacity` says. |
| `water_jet.rs` | A waterfall's falling sheet drawn from the GPU's parcels where they lie: `WaterJetMaterial`, an `ExtendedMaterial` whose shaders (`assets/shaders/water_jet.wgsl`) read the solver's parcel buffer (`WaterJet`, `JetView`), over `jet_mesh`, a quad between each two rows and each two launches. Joined to the brink at the top and reaching the water at the foot; the colour of quick water at first, whitening in streaks as it falls. `FallingSheet` marks its entity, gone if the GPU fails, as the CPU has no sheet. |
| `water_surface.rs` | The water's surface drawn from the cells where they lie: `WaterMaterial`, an `ExtendedMaterial` of `StandardMaterial` whose vertex shader (`assets/shaders/water_surface.wgsl`) reads the cells buffer (`WaterSurface`, `SurfaceGrid`), and the shader's `f32` twin: `surface_point` (the cell's water surface, the outermost moved to the grid's edge; a dry cell, or one under a `1 cm` film, at the level of the water round it, `wet_level`, but at least `5 cm` under its bed), `surface_normal`, `surface_colour` and `water_colour` (by Froude number, white past critical; and white and nearly opaque where the surface tilts steeply, `WATER_SURFACE_AERATED`, as falling water is aerated; and where a setup says its water is clear, `SurfaceGrid::clear`, hiding the bed by its depth). |
| `grid.rs` | The floor's tracing grid: `floor_grid_segments` (pure geometry), `spawn_floor_grid`, `FloorGridPlugin`, `FloorGridLine`, `GridLineKind`, `GridSegment`. **Render-only entities** — nothing here is a `Scene` prop. |
| `wormhole_ray.rs` | The `f32` twin of `assets/shaders/wormhole.wgsl`, in throat radii: `march_past` follows a pixel's light to the first body it left (`offset`, `meets`) or the near or the far sky, `far_frame` turns directions into the far side's axes, and the two skies and the test pattern. Held to the `f64` paths. |
| `wormhole_camera.rs` | The camera's way through the wormhole: `wormhole_camera_system`, which turns the free-fly displacement into that path, in `PostUpdate` after everything else that moves the camera. |
| `exposure.rs` | `ExposurePlugin`: in a scene with a star, sets the camera for the light on the body it looks at (`exposure_at`), so that Mercury is not burnt out nor Neptune black, and keeps night sides as faint everywhere (`fill_light`). |
| `origin.rs` | `DrawOriginPlugin`: draws a scene lit by its own star as counted from near the camera, in double precision until then, so that nothing shakes far from the middle (`DrawOrigin`). |
| `surfaces.rs` | The Sun, the planets, five moons and Saturn's rings drawn from their Blender models and maps ([`assets/planets/`](../../assets/planets/README.md)): `SURFACES`, `dress_bodies_system` (loads one once its body looks larger than a dot, off the main thread, and puts it in place of the ball), `with_smaller_copies` (mipmaps, which Bevy does not make), `turn_bodies_system` (poles and spin from `attitude.rs`, moons facing their planet, no faster than can be followed), `light_rings_system`, `SurfacesPlugin`. |
| `weather.rs` | The Earth's clouds, carried by the winds of `fluid/atmosphere.rs`: `Weather`, on a body with a picture of its clouds, works the next hour out off the main thread and hands the shader (`eclipse.wgsl`, `cloud_cover`) the hours before and after now. It keeps the time the body is seen to turn by, so at a fast clock a day of weather goes with each turn seen, and at a slow one at least three hours a second (`paced`), or the clouds would seem to stand still. `WeatherSeed` fixes which weather; otherwise it is new each time. `WeatherPlugin`. |
| `sky.rs` | The real sky behind the black hole, the binary and the wormhole, and the twin of `assets/shaders/sky.wgsl`, which their shaders import. The twin: each pixel's footprint on the sky (`jacobian`, `largest_stretch`, `footprint_reach`), the Hipparcos and Tycho-2 stars as DNGR's point sources (`point_star_light`: a truncated Gaussian a pixel or two across holding the star's light times its magnification, capped at `SKY_MAX_MAGNIFICATION`), gathered from the star cells round the pixel (`cells_round`, `point_stars`), handing over to the stars' glow as the footprint outgrows the cells (`glow_weight`); the sky turned so the galactic plane lies level (`sky_from_world`). Also `SkyUniform` and `SkyBinding` (the uniform and textures each ray-marching material binds at `10` to `15`), and the loader: `load_sky` reads `assets/sky/` (made by `fetch-sky`, see [`sky/`](../sky/README.md)) into a cube map with mips for the Milky Way, a cube array for the glow and two `u32` tables for the stars, falling back to smaller detail levels, or to 1 × 1 stand-ins and the generated stars when there are none; `SkyPlugin` (added by `BlackHoleViewPlugin`) loads it at start and again when the detail level changes. |
| `wormhole_view.rs` | The wormhole drawn on the GPU: `WormholeMaterial` on a sphere round the camera, `sync_wormhole_view_system`, `WormholeViewPlugin`. Shares the black hole's view and star keys and its quality settings. Bodies are in its uniform, drawn by the shader (`with_bodies`). |
| `kerr_ray.rs` | The `f32` twin of the planned GPU black-hole ray-marcher (phase 0 of `notes.md`), written function for function as the WGSL will be. `march` follows the light reaching the camera from one pixel backwards along its exact Kerr path, in Hamiltonian form in Kerr–Schild coordinates and `r_g` (`metric_pieces`, `rates`, `rk4`, `start_momentum`), recording each crossing of the disc's plane (`RayCrossing`, with its image order) until it reaches the disc, the shadow, or the sky (`RayEnd`). `redshift` gives `g` from the light's momentum at the disc, and `disc_colour` the colour the camera sees there (`DiscShading`, `profile_at`, `blackbody`), with the gas's four-velocity from `emitter` (a circular orbit, or the plunge inside the ISCO from the ISCO orbit's conserved energy and angular momentum). `composite` sees through partly covered gas (`march_with`, `texture_coordinates`). It is what the shader is checked against. `tone_map` exposes the picture; `star_field` scatters stars over the whole sky (hashed cells, each star kept only in its own cell). `horizon_measure` says how far a straight sight line passes inside the event horizon's spheroid, zero where it grazes it and smooth across that, for the outline. |
| `bridge.rs` | `transform_from(&Body) -> Transform`, the pure per-variant sizing math, plus `sync_scene_to_ecs_system`, which rewrites each mirrored entity's `Transform` every frame. |
| `plugin.rs` | `ScenePlugin`: adopts `Scene` as a `Resource`, spawns the world at `Startup` (`spawn_scene_entities`; the directional light and ambient fill only when `ExperimentSpec::general_lighting` is set), reconciles the mirror every frame (`sync_mirror_entities_system`), and registers the per-frame `step` → `mirror` → `sync` chain. Also `MirroredBody`, `clamp_dt` (now a delegate to `time::clamp_real_step`), `advance_clocks_system`, `step_scene_system`, and the `Resource` impls for `Scene` and both clocks. | **GPU physics:** `GpuPhysicsPlugin` (added by `main.rs`) finds a GPU and inserts the `compute::particles::GpuParticles` stepper and a `PhysicsBackend` saying where the physics runs; `step_scene_system` copies the `GpuSolver` resource (the algorithms, from `collision.toml` and the menu) into the stepper and hands a scene made only of particles to the GPU and records trails once a frame after it, and steps everything else on the CPU. The mirror sync keeps its live ids in a set, so it is O(n) at thousands of particles, and particles share one low-polygon mesh and one material per colour (`ParticleAssets`, `PARTICLE_MESH_SUBDIVISIONS`) so Bevy batches them.

## Constants

Every tunable value this layer reads lives in `constants.rs` — none are declared in
an implementation file, per
[`.claude/steering/constants.md`](../../.claude/steering/constants.md). Each one
documents why it holds that value, who reads it, and what changes if it moves, so
this README does not restate them; open `constants.rs` to see the layer's whole
tuning surface at once.

The shipped scene's clock scale is **not** here: `TWO_BODY_TIME_SCALE` describes the
scene `core/` builds, and both layers read it, so it lives in the crate-level
`src/constants.rs`.

### Shadows are computed, not sampled

`eclipse.rs` and `assets/shaders/eclipse.wgsl` draw the shadow one body casts on another — Io's black
dot crossing Jupiter, and the total eclipse when Io passes behind it.

**Shadow maps cannot do this**, and not by a little: at Jupiter's distance from the Sun, one texel of a
1024² cube face is 17× Jupiter's radius and 656× Io's; resolving Io's shadow would take ~671,000 texels
per face. So `shadows_enabled` is off and always will be. Instead, every body is a sphere and there is
one star, so "how much of the star can this point see" has a closed form — the overlap area of two
discs on the sky — which is exact at any scale.

The arithmetic exists **twice**, in Rust (`star_visible_fraction`, tested) and in WGSL (running). That
is managed rather than avoided: the Rust version is the reference, a test reads the shader as text and
pins its four case boundaries and shared constants, and **a change is not verified until someone has
looked at it**. See [`assets/README.md`](../../assets/README.md).

Two details:

- **Each body gets its own uniform**, so it can be excluded from its own occluder list. A sphere's
  surface is exactly at its own radius, and self-occlusion would make the terminator depend on
  floating-point noise rather than on the lighting.
- **A surface facing away from the star is never shadowed.** That exclusion has a cost: nothing
  stops an occluder's umbra at the receiver, so Io's shadow used to pass through Jupiter and darken
  its ambient-lit night side as well. `star_visible_fraction_all` and the shader's `star_visible`
  therefore take the surface normal and return full visibility when it points away from the star.
  There is no direct light there to shadow.
- **A miss is decided before any trigonometry.** This is the costliest shader in `experiment_3`, and
  from almost every fragment almost every occluder misses, so both sides first test
  `cos θ ≤ cos α cos β − sin α sin β` from divisions and square roots, and only an overlapping
  occluder pays for `asin` and `acos`. The test rejects only below a `1e-6` margin
  (`MISS_COSINE_MARGIN`). Without it, at tiny angles `cos(α + β)` rounds to exactly `1`, and an
  occluder squarely on the star would count as a miss. A test checks the shortcut against the
  original formula, bit for bit, over two million configurations.
- **`init_asset` and `MaterialPlugin` are both guarded** on the plugins that provide what they need —
  `AssetPlugin` and the render sub-app — because `MinimalPlugins` has neither. That is what lets a
  headless test register `Assets<BodyMaterial>` by hand and still exercise the whole spawn path.

### Rings and flattened planets

Saturn's rings shade it and it shades them, by the same shader: `ring_light` follows the light back
through the rings' plane, and Saturn is one more ball in the rings' own list. Bodies are drawn flattened
but shade each other as balls of their mean radius, so Saturn's shadow on its rings is up to `7%` of its
radius too tall and `3%` too narrow.

### Space is dark, and a star lights its own scene

The camera clears to `BACKGROUND_COLOR`, a near-black — Bevy's default mid grey has almost no
contrast against the `4.6`-px Sun `experiment_3` opens with. Not pure black, so a window that failed
to render is still distinguishable from one that rendered empty space.

A prop with a positive `Prop::luminosity_solar` becomes a **point light at its own position**, and
the fixed directional light is spawned only when no prop in the scene has one — both at once would
wash out the terminator that lighting exists to produce. Nothing declares which; it follows from the
scene.

Two details worth knowing:

- **The light is a *child* of the body, not a component on it**, and that distinction was a real bug.
  Putting the `PointLight` on the mesh entity looks free — `PointLightBundle` adds only three
  components beyond `PbrBundle`, and transform propagation comes with it — and the scene goes dark the
  moment the camera looks away from the star. `extract_lights` skips any light whose entity has
  `ViewVisibility == false`, and `check_visibility` frustum-culls exactly those entities that **have
  an `Aabb`**: a mesh entity gets one from `calculate_bounds` and a light-only entity never does. A
  child has no bounds to cull against, and `InheritedVisibility` is unaffected by culling. The
  consequence is that `sync_mirror_entities_system` despawns **recursively**, or an absorbed star
  leaves its light behind.
- **The intensity is derived.** The Sun delivers `120,000 lux` at Earth's `149.6`-unit orbit and
  Bevy's illuminance is `intensity / (4π d²)`, so `STAR_LUMENS_PER_SOLAR_LUMINOSITY` is `3.375e10`.
  The falloff is right at every orbit, which means Mercury clips to white and Neptune is nearly
  black — both of which are true.

A star's material is also emissive (`STAR_EMISSIVE_SCALE`), because its light source is inside it and
reflected light alone would render its surface black.

### Sizes are never adjusted here

`transform_from` draws a `Body::Sphere` at its stored radius and nothing else. There is no
exaggeration and no minimum apparent size — amendment A17 removed the floor that briefly existed,
because lifting sub-pixel bodies to a visible minimum made every body on screen the same size,
including the Sun. A body smaller than a pixel is not drawn, the orbits are read from their trails,
and the camera is the instrument for choosing scale.

`CAMERA_FAR_UNITS` **is** here, though the camera's *pose* is not: where the camera starts is a
property of the experiment and arrives in the spec, while how far it can see is a property of
the renderer. It is 20,000 units rather than Bevy's default 1000, because the default would
clip away Saturn, Uranus, Neptune, and most of the floor in `experiment_3`. Reversed-Z depth
means the cost of a distant far plane is close to nothing — precision is set by the near plane.

`CAMERA_NEAR_UNITS` is `1e-4` units (100 km) rather than Bevy's default `0.1` (100,000 km).
Bodies are drawn at true size, so the only way to see a moon is to get close to it, and the
default near plane kept the camera lock 55 Io radii from Io. Bevy's infinite reversed-Z projection
stores `near / distance` in a 32-bit float, so the smaller near plane costs no measurable precision
anywhere in the scene. `plugin_tests::the_camera_lock_can_bring_io_close_enough_to_fill_the_view`
pins it.

## The mirror is reconciled every frame, not established once

`spawn_scene_entities` runs on `Startup`, which was sufficient for exactly as long as the scene
was fixed at build time. Two changes broke that in opposite directions: the `B` key **adds** a
prop, and a black hole **removes** one. So `sync_mirror_entities_system` now runs every frame,
spawning an entity for any prop without one and despawning any entity whose prop has gone.

Requirement 3.5's invariant — `count_entities_with::<MirroredBody>() == scene.props.len()` — is
therefore *maintained* rather than established. Without it, a placed object would be simulated,
pulling on everything, and drawn nowhere; an absorbed one would leave an entity frozen at a dead
prop's last position, because `sync_scene_to_ecs_system` deliberately leaves an unknown id's
transform alone (Requirement 9.2).

Order matters and the plugin fixes it: `step` → `sync_mirror_entities_system` →
`sync_scene_to_ecs_system`. The other way round, a new entity would spend its first frame at the
origin — a visible flash at the centre of the world, for an object placed forty units in front of
the viewer. Both properties have tests.

## The grid is scenery, not physics

`grid.rs` spawns the floor's tracing grid as **render-only entities**, marked
`FloorGridLine` and deliberately *not* `MirroredBody`. Three reasons, in order of how much
they matter:

1. `Scene.props` stays the list of things being *simulated*, so the overlay's prop count
   and per-prop readout keep meaning what they say — 42 grid lines would drown them.
2. Gravitation and contact are `O(n²)` over props; scenery in that loop costs real time to
   compute nothing.
3. The mirror invariant `count_entities_with::<MirroredBody>() == scene.props.len()` keeps
   holding, which the headless integration test asserts.

The grid **measures the floor** rather than assuming it: `spawn_floor_grid` reads the plane
prop's own `half_size` out of the `Scene` and grids all of it, so widening the floor widens the
grid with no second edit.

It does that at **two spacings**, because the shipped floor is 5000 units to the side and a
single 5-unit rule over it would be four thousand entities whose distant half is finer than the
pixels available to draw it:

| Tier | Spacing | Extent | Job |
| --- | --- | --- | --- |
| Axes | — | the whole floor | Where the origin is, from anywhere on the plane |
| Coarse | `GRID_COARSE_SPACING_UNITS` (100) | the whole floor | The plane is never bare |
| Fine | `GRID_SPACING_UNITS` (5) | `GRID_CORE_EXTENT_UNITS` (60) | Measuring the motion that actually happens |

~250 entities, with the resolution where the bodies are. `GridLayout` carries the four numbers
and `GridLayout::for_floor` derives them from a floor; a floor *smaller* than the core extent
gets fine lines that match it exactly, since a grid overhanging its own surface looks broken.

Two invariants the tests pin, because both failures are subtle on screen: the coarse spacing is
a whole multiple of the fine one, so the tiers line up instead of interleaving into a beat
pattern; and **no offset is ever drawn twice**, since two coincident lines read as one thicker
line and make the spacing look irregular. Lines are lifted `GRID_LIFT_UNITS` above the surface
because two coplanar surfaces z-fight, which flickers as the camera moves — that lift is
required, not decorative.

## Trails: ten units of path by default, fading out

`trail.rs` draws the last `TRAIL_LENGTH_UNITS` (10 — two fine grid cells) of each moving body's
path, brightest at the body and invisible at the far end, in the body's own colour, at
`TRAIL_LINE_WIDTH_PX` (6 px, three times Bevy's gizmo default). `T` toggles it; on by default.

Seven decisions worth knowing:

- **The head and the anchor are different points.** `points[0]` is the live head, always exactly
  where the body is; `points[1..]` are committed samples, and the spacing test measures from
  `points[1]` — **never from the head**, which is overwritten when a move is too small to
  commit. Comparing against the head destroys the anchor the comparison needs, and a body moving
  less than `TRAIL_MIN_SAMPLE_SPACING_UNITS` per frame then records *nothing at all*, however far
  it travels. Both shipped scenes are in exactly that range. That was a real bug; three tests and
  a property now cover the region it lived in.
- **An experiment may override the length, and the spacing follows.** Ten units is two grid
  cells — right for a scene 30 units across, and an invisible stub on an orbit 940 units around.
  An `ExperimentSpec` may set `trail_length_units`, which `apply_experiment_trail_length` reads
  once at `Startup`; `experiment_3` asks for 400 units. The **sample spacing is derived from the
  length** (`length / TRAIL_TARGET_SEGMENTS`, floored at `TRAIL_MIN_SAMPLE_SPACING_UNITS`), so the
  cost per body is flat whatever is asked for. Keeping the 0.05-unit default for a 400-unit trail
  would want 8000 samples, hit the 512 cap, and draw a trail a twentieth of its stated length —
  which reads as the length constant not working rather than the spacing.
- **Spacing is distance travelled, and turns earn extra samples.** The spacing test adds up how
  far the body has gone along its path since `points[1]`, not the straight line back to it. A
  straight-line test skips any turn that goes out and back within one spacing. Europa's path has
  near-cusps like that, and its trail missed them by `0.04` units. A sample is also committed once
  the path has turned `TRAIL_MAX_TURN_RADIANS` (`10°`), provided it has travelled
  `TRAIL_MIN_SPACING_FRACTION` (`1/16`) of a spacing. That way samples gather at bends, and a body
  jittering in place still cannot fill its buffer.
- **Trails are sampled at the physics substeps, and moons at their own spacing.** One solar-system
  frame is `11%` of Io's orbit, so `step_scene_system` records after every substep through
  `Scene::step_steered` (`step_observed` plus the mission's hook that flies a powered spacecraft
  before each substep), at `0.27 ms` a frame in release. `core::scene::moon_primary` finds the moons (inside a
  heavier body's Hill sphere, at most `MOON_MAX_MASS_RATIO` of its mass), and each is sampled
  `TRAIL_MOON_SAMPLES_PER_ORBIT` (`64`) times per orbit. At the scene's `1.56`-unit spacing a moon's
  loop fell between two samples. Points stay in world coordinates, so Io's trail shows its real
  backward loops, and Earth's Moon's trail is almost straight because its real path is.
- **Length is distance, not time.** Under a variable timestep a fixed sample count would give a
  trail whose length varied with the frame rate and the clock scale. The tail is trimmed to
  *exactly* 10 units by sliding the last point along its own segment, so the trail does not pulse
  in and out by a sample's worth as new points arrive.
- **The fade is what makes it a trail.** Alpha is interpolated by *distance along the path*, not
  by sample index — samples are unevenly spaced, since a body accelerating leaves longer gaps,
  and an index-based fade would make the fast part of a path fade faster than the slow part.
- **Gizmos, not entities.** The geometry changes every frame, so immediate-mode drawing is the
  right tool; an entity-per-segment scheme would spawn and despawn hundreds per second. The cost
  is that `draw_trails_system` cannot be tested headlessly, which is why the length and fade live
  in `TrailPath`, which is pure and carries most of the tests. Trails have their **own gizmo config group**
  (`TrailGizmos`) so their width is a trail setting rather than a global for every gizmo the app
  might later draw, and `TrailPlugin` registers the draw system **only** when a
  `GizmoConfigStore` exists — so a headless app records trails without pretending it can paint
  them.

Recording continues while trails are hidden, so `T` reads as a view setting rather than something
destructive. Like the grid, trails are **outside the model**: `Trails` is a render-layer resource
derived from prop positions, never state on `Prop`.

The `T` binding lives here rather than in `input/controls.rs` because it controls a render
setting, and putting it there would mean `input` depending on `render` — inverting the direction
that already exists. `trail_tests` checks it collides with neither the camera's keys nor the
clock's.

## Rules and invariants

- **Bevy imports are welcome here.** That is the point of the split: `core/` is
  restricted, this layer is not (Requirement 15.3).
- **The sizing contract spans three files and nothing couples them.** Validation
  lives in `core/scene.rs`, the scale math in `bridge.rs`, and the unit-mesh
  assumption in `plugin.rs`. `transform_from` supplies the *entire* scale
  (sphere `splat(radius)`, cuboid `2 × half_extents`, plane
  `(2 × half_size, 1, 2 × half_size)`, line `(length, 1, 1)`), which is only
  correct because `spawn_scene_entities` spawns unit-sized meshes. **Change one
  side and the scene silently mis-renders — no test will fail.**
- **The sync system must never mutate `Scene`.** Enforced at compile time by
  `Res<Scene>` rather than `ResMut` (Requirement 9.3). Keep it that way — and note
  that this is now the *only* guarantee, because `Scene::step` legitimately mutates
  every movable prop each tick, so no runtime test can distinguish sync's writes
  from the integrator's.
- **Ordering: `step_scene_system` then `sync_scene_to_ecs_system`,** via an
  `.after()` edge in `ScenePlugin::build` (Requirement 2.1). No test asserts
  this edge, so do not remove it on the strength of a green suite.
- **`transform_from` is total.** It must never panic, including for a degenerate
  `Line` where `from == to` (Requirement 14.2). The totality argument depends on
  Bevy's `glam_assert` feature being *off*; enabling it would break this.
- **The plugin ships `Scene::two_body_gravity()`, not `Scene::demo()`.** The
  container plane plus two Earth-mass spheres 30 units apart, released from rest.
  `demo()` remains the bare container that `two_body_gravity()` builds on.
- **`SceneConfig::time_scale` is why the simulation is visible at all.** The
  clamped frame delta is multiplied by it before reaching `Scene::step`. The shipped
  value is `TWO_BODY_TIME_SCALE = 5e6`, because two Earth masses `3e10 m` apart take
  about 6.5 years to fall together — at real time you would watch a still image. That
  scale makes one approach take ~41 seconds, at ~a day of simulated time per frame.
  The forces, masses, and formulas are untouched; only the amount of simulated time a
  frame represents changes. `Default` is `1.0` (real time), and the plugin overrides
  it deliberately.
- **The needed scale depends entirely on the scene, in either direction.** This
  astronomical pair needs a scale far *above* one because gravitation at that range is
  slow. An earlier metre-scale pair needed `4e-7`, far *below* one, because their
  orbital period was microseconds. Do not assume the constant should be small.
- **Scene lengths are world units, not metres.** `1 unit = 1e9 m`; see
  `core/README.md`. This layer never converts — `transform_from` passes units straight
  into `Transform`, so the render scale *is* the world scale, and only
  `core/integrator.rs` talks to SI.
- **Clamp first, then scale.** `max_dt` caps the *real* frame delta so a window
  drag cannot produce a huge step; `time_scale` then converts that real interval
  into simulated time. Reversing the order would let a stalled frame through.
- **`clamp_dt` order is load-bearing.** The `!is_finite() || < 0.0` test comes
  first so `NaN` — which fails every ordering comparison — lands in the `0.0`
  branch instead of slipping through a `min`.
- **Colours are linear-space throughout.** `to_bevy_color` uses `linear_rgba`
  with no gamma conversion, because `scene::Color` is already linear and
  `StandardMaterial` wants linear.

## Where the tests are

- `tst/render/bridge_tests.rs` — Proptest properties over
  `transform_from` per variant, plus three headless `App` tests for the sync
  system.
- `tst/render/plugin_tests.rs` — Plugin registration, entity-count
  invariant, `clamp_dt` branches, a `step_scene_system` smoke test, the camera's far plane
  against the floor's diagonal, and every catalog experiment spawned through the plugin.
- `tst/render/grid_tests.rs` — the pure layout, the tiering, and the spawned entities.
- `tst/render/trail_tests.rs` — `TrailPath` recording and fade (pure), the `T`
  binding, the headless-recording path, the per-experiment length plumbing, which bodies count as
  moons, and a moon's trail checked against every substep position the integrator produced.

## Adding a file here

- If it converts model data into a Bevy type, it belongs in `bridge.rs` or a new
  sibling — keep such functions pure and total so they stay testable without an
  `App`.
- If it registers systems or resources, it belongs in `plugin.rs`.
- Any new mesh must be unit-sized, or you must change `transform_from` in the
  same commit and say so in both files' docs.
- New `Update` systems that write `Transform` need an explicit ordering relation
  to `sync_scene_to_ecs_system`. Today the camera system gets away without one
  only because the camera entity carries no `MirroredBody`.
