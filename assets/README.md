# `assets/` — the shaders and models, the runtime files that are not Rust

> **Purpose:** The fragment shaders: eclipse shadows, and the ray-marched black hole; the gas experiment's shapes, and the fusion reactor.
> **Edit here to:** change how eclipse shadows or the black hole look on the GPU, and make the same
> change to their Rust twins: `star_visible_fraction` in `src/render/eclipse.rs`, and
> `src/render/kerr_ray.rs`.
> **Not here:** the material and the CPU copy of the shadow math, in
> [`src/render/`](../src/render/README.md). The floor-eclipse switch is in
> [`src/performance/`](../src/performance/README.md).

Bevy resolves `ShaderRef::Path` against this directory. It holds the shaders below, and
`logo.svg`, the project's logo (a body with a moon on its orbit, above a wave: gravity and water),
which the root `README.md` shows. The app does not load it: `src/icon.rs` draws the same shapes
in pixels for the window's icon, and `tst/icon_tests.rs` holds that drawing to this file's numbers.

| File | Job |
| --- | --- |
| `shaders/eclipse.wgsl` | The fragment shader that draws eclipse shadows. Mirrors `star_visible_fraction` in [`src/render/eclipse.rs`](../src/render/eclipse.rs). |
| `shaders/wormhole.wgsl` | The fragment shader that ray-marches the wormhole: each pixel's light followed back to the near or the far sky. Mirrors [`src/render/wormhole_ray.rs`](../src/render/wormhole_ray.rs); its stars are the same text as `black_hole.wgsl`'s (both checked by tests). |
| `shaders/black_hole.wgsl` | The fragment shader that ray-marches the black hole: each pixel's light followed backwards along its exact Kerr path to the disc, the shadow, or the sky. A transcription of [`src/render/kerr_ray.rs`](../src/render/kerr_ray.rs), where the physics is tested; `black_hole_view_tests::the_shader_mirrors_its_twin` checks this file's text for the twin's functions and thresholds. Drawn on a sphere by [`src/render/black_hole_view.rs`](../src/render/black_hole_view.rs). While the outline is on (`O`) it also outlines the event horizon, where its mirror of `horizon_measure` is zero. |
| `shaders/water_jet.wgsl` | The shaders that draw a waterfall's falling sheet: the surface through the solver's parcels, read from their buffer, whitening in streaks as it falls. Used by [`src/render/water_jet.rs`](../src/render/water_jet.rs); `water_jet_tests` holds its buffers to the solver's. |
| `shaders/water_surface.wgsl` | The vertex shader that places the fluid experiments' water: each vertex moved to its cell's water surface, read from the solver's cells buffer, and coloured by its Froude number, white past critical and white and nearly opaque where the surface tilts past `32°` to `53°`, as water falling down the creek's waterfall is; the stream's is clear where it is shallow. Mirrors its twin in [`src/render/water_surface.rs`](../src/render/water_surface.rs); `water_surface_tests::the_shader_mirrors_its_twin` checks its text. |
| `shaders/gas_slice.wgsl` | The fragment shader that colours `experiment_13`'s slice through the gas: each pixel reads the gas's fields where it falls (the GPU's `[u, ρ]` buffer, interpolated between nodes) and shows the speed, the pressure coefficient or the vorticity about the vertical. The diverging maps are dark at nothing so the white smoke reads over them; the solid is grey. Used by [`src/render/gas.rs`](../src/render/gas.rs) (`GasSliceMaterial`). |
| `shaders/gas_segments.wgsl` | The vertex and fragment shaders that draw `experiment_13`'s smoke streaks and flow lines: each segment a ribbon facing the camera, placed from the segments buffer the GPU's tracers write (`src/compute/gas_tracers.wgsl`), faded, the lines coloured by their speed, the rocket's exhaust by how much faster than the wind it goes. Used by [`src/render/gas.rs`](../src/render/gas.rs) (`GasSegmentsMaterial`). |
| `shaders/reactor_segments.wgsl` | The vertex and fragment shaders that draw `experiment_14`'s ions' trails and field lines: a ribbon a segment, in metres, placed from the buffer `src/compute/plasma_ions.wgsl` writes, never thinner than some pixels (fainter instead), added to what is behind. |
| `shaders/reactor_glow.wgsl` | The fragment shader of the plasma's glow: a surface of it as a thin shining shell, brighter seen edge on. |
| `shaders/sky.wgsl` | Imported by the three ray-marching shaders, by its path so that they wait for it: the real sky seen over each pixel's footprint, the Milky Way map sampled over it and the stars as DNGR's point sources, handing over to their glow as the lens shrinks the sky. Mirrors [`src/render/sky.rs`](../src/render/sky.rs); `sky_tests::the_shader_mirrors_its_twin` checks its text. Loaded by `SkyPlugin`, which keeps it loaded so the imports resolve. |
| `models/` | `experiment_13`'s shapes, an `.obj` and its `.mtl` each, and `gas_shapes.blend`, the Blender file they come from. Made by [`tools/blender/gas_shapes.py`](../tools/blender/README.md): change them there. Read by `src/fluid/gas_mesh.rs`. In an `.mtl`, `Kd` is linear RGB. |
| `models/reactor.*` | `experiment_14`'s vessel, coils and the braces between them, cut open: `.obj`, `.mtl` and `.blend`, made by [`tools/blender/reactor.py`](../tools/blender/README.md). `models/reactor_lid.*` is the piece cut out, drawn with it when `cut_open` is off. `models/reactor_long*` are the same with a long leg to the divertor, our second and third reactors'; `models/reactor_long_24*` those with twenty-four coils for eighteen, our fourth's. |
| `planets/` | The Sun, the planets, their moons and Saturn's rings: a `.glb` and its maps each, made by [`tools/blender/planets.py`](../tools/blender/README.md) from NASA, USGS and Hubble maps, credited in [`planets/README.md`](planets/README.md). Read by [`src/render/surfaces.rs`](../src/render/README.md). |
| `creek/` | The ground of `experiment_12`, made by `creek.py` in the same place: the same three files. No place that exists. |
| `stream/` | The ground of `experiment_11`, made by [`tools/blender/stream.py`](../tools/blender/README.md): `ground.bin`, its heights, which the water runs over ([`src/projects/fluids/ground.rs`](../src/projects/fluids/ground.rs) says how they are laid out); `ground.jpg`, its colours, and `ground_slopes.jpg`, its grain finer than the water's cells, as a normal map. No place that exists. |
| `sky/` | **Not in git** (`.gitignore`): the real sky's files, made by `cargo run --release --bin fetch-sky` (see [`src/sky/`](../src/sky/README.md)). `milkyway_{4k,8k,16k}.cube`, `starglow.cube`, `stars.bin`, `stars_elsewhere.bin`, and `download/` with what was downloaded. Without them the black holes and the wormhole show the generated stars. |
| `shaders/binary_black_hole.wgsl` | The fragment shader that ray-marches two black holes: each pixel's light followed backwards through their superposed Kerr–Schild metric into either hole or out to the sky through the circumbinary disc's gas texture (the sky, or a test pattern on the sky and disc with `V`). A transcription of [`src/render/binary_ray.rs`](../src/render/binary_ray.rs); `binary_view_tests::the_shader_mirrors_its_twin` checks its text. Drawn on a sphere by [`src/render/binary_view.rs`](../src/render/binary_view.rs). |
| `shaders/higher_hole.wgsl` | The fragment shader that ray-marches a black hole with four to ten dimensions, through four directions of space: seen from our space, which may be beside it, with the stars and the haze of that slice of space and the bodies placed by it. Mirrors [`src/render/higher_hole_ray.rs`](../src/render/higher_hole_ray.rs) and, for the stars and the haze, [`src/render/higher_hole_sky.rs`](../src/render/higher_hole_sky.rs). |

## Why there is a shader at all

Shadows here cannot come from a shadow map, and the numbers are not close. A Bevy point light casts
through a cube map whose face spans 90°, so a 1024² map resolves `1.53e-3` radians per texel — which
at Jupiter's distance from the Sun is **17× Jupiter's whole radius**, and 656× Io's. At 4096² it is
still 4.3× Jupiter's radius. Resolving Io's shadow would need about **671,000 texels per cube face**.

So the shadow is *computed* rather than sampled. Every body is a sphere and there is one star, so "how
much of the star can this point see" has a closed form: the overlap area of two discs on the sky. That
is exact at any scale, has no resolution limit, and costs a few instructions per occluder.

## The rule for changing it

**The arithmetic exists twice** — once in Rust as `star_visible_fraction`, where it can be tested, and
once here, where it runs. That is a real hazard, and it is managed rather than avoided:

- The Rust version is the reference. Change it first, and let its tests tell you the answer.
- `eclipse_tests::the_shader_mirrors_the_reference_thresholds` reads this file as **text** and asserts
  its four case boundaries and its two shared constants are the ones Rust uses. It catches a threshold
  edited on one side only, which is the divergence that would actually happen.
- It cannot catch the shader being wrong in a way the source text does not show. **A shader change is
  not verified until someone has looked at it** — `cargo run --release -- solar-system`, fly to
  Jupiter, and watch a moon cross its disc.

## Failure modes worth knowing

A missing or misnamed shader is a **runtime** error, not a compile error: the app logs an
asset-not-found and the bodies draw wrongly or not at all. A WGSL syntax error or a bind-group
mismatch is also runtime, and Bevy logs it loudly — so `cargo run` with the log in view is part of
verifying any change here, and a silent log is the first piece of evidence that a change is sound.

`MAX_OCCLUDERS` and the `array<vec4<f32>, 16>` length are written here **and** in
`MAX_ECLIPSE_OCCLUDERS`, because WGSL cannot import a Rust constant. A mismatch either truncates
silently or overflows the uniform, so a test pins the pair.

## Getting the path right

Bevy resolves this directory **relative to the executable**, not to the working directory. So
`./target/release/physics-sandbox` looks for `target/release/assets/` and finds nothing, while
`cargo run` works because it sets the working directory to the crate root. Every shader load in this
project went through `cargo run` for its whole life, so that gap stayed hidden until someone ran the
binary directly.

`point_bevy_at_the_assets_directory` in `src/main.rs` closes it by setting `BEVY_ASSET_ROOT` before the
app is built. Two things follow for anyone adding an asset:

- **Test by running the binary, not just `cargo run`.** A missing asset is an `ERROR` log line and a
  material that still draws — the window does not tell you, and neither does the test suite.
- **A binary copied out of this tree falls back to exe-relative lookup**, which is correct: the
  override only applies when the compile-time source directory still exists and still has an `assets/`
  in it. Ship the directory next to the executable.

## Credits for the real sky

The files in `sky/` are made from public-domain data; none of these bodies endorses this project.

- **The Milky Way:** NASA's Scientific Visualization Studio, *Deep Star Maps 2020*
  (<https://svs.gsfc.nasa.gov/4851>), by Ernie Wright (USRA), from ESA's Gaia data. NASA's media
  are not copyrighted; acknowledge NASA as the source and imply no endorsement (the SVS's usage
  guidelines).
- **The stars:** ESA's *Hipparcos and Tycho Catalogues* (ESA SP-1200, 1997) and the *Tycho-2
  Catalogue* (Høg et al. 2000, A&A 355, L27), as HEASARC serves them
  (<https://heasarc.gsfc.nasa.gov/>).
