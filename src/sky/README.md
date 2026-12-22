# `src/sky/` — the real sky's data

> **Purpose:** The real sky behind the black holes and the wormhole, as data: NASA's Milky Way
> maps and the Hipparcos and Tycho-2 stars, downloaded and turned into the files in `assets/sky/`
> by `fetch-sky`, and read back at start-up.
> **Edit here to:** change a source, the catalogue merge, a star's colour, the far side's shuffle,
> the calibration, the cube-map layout, or the files' format.
> **Not here:** drawing the sky through a lens (the footprint, the point stars, the uniform, the
> loader) is [`render/sky.rs`](../render/sky.rs) and `assets/shaders/sky.wgsl`. The menu's sky
> settings are in [`performance/`](../performance/README.md).

Nothing here draws. Bevy-free but for `bevy::math`; it borrows `render::kerr_ray::blackbody` so
the stars' colours are the renderer's own, and `projects::interstellar::random::Rng` for the far
side's shuffle.

## Making the files

```sh
cargo run --release --bin fetch-sky              # the 8k Milky Way (the default detail)
cargo run --release --bin fetch-sky -- 4k 16k    # these detail levels
cargo run --release --bin fetch-sky -- all       # 4k, 8k and 16k
```

The downloads (about 260 MB for the catalogues and the calibration map, plus 35, 131 or 414 MB a
detail level) go to `assets/sky/download/` and are kept, so a second run only makes the files
again. `assets/sky/` is git-ignored; without it the renderer draws its generated stars, so CI and
a fresh clone need none of this.

| File | What it holds | GPU memory |
| --- | --- | --- |
| `milkyway_4k.cube`, `_8k`, `_16k` | NASA's Gaia Milky Way as a cube map of 1024, 2048 or 4096-texel faces, with every mip level, `RGB9_E5`. | 34, 134, 537 MB |
| `starglow.cube` | The stars splatted onto two 512-texel cube maps (near and far), for where a pixel's footprint outgrows the point stars. | 17 MB |
| `stars.bin`, `stars_elsewhere.bin` | The 1,480,582 merged stars, sorted into 256 × 256 cells a face; the second shuffled for the wormhole's far side. | 25 MB each |

**Detail levels:** a cube face a quarter of the equirectangular map's width holds the same
detail, so NASA's 16k map needs 4096-texel faces, not 16384-texel textures.

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the layer; `milkyway_file`. |
| `constants.rs` | The published values (the galactic pole, the epochs, the catalogues' limits) and the dials (cells, glow size, supersampling, calibration patches), each with its source; the sources' URLs and file names; `DETAILS`. |
| `frame.rs` | `equatorial`, `ra_dec`, `galactic_from_icrs` (Gaia DR3 docs §4.1.7, Eq. 4.61–4.62), `carried` (proper motion to J2000). |
| `catalogue.rs` | `CatalogueStar`; reading HEASARC's `.tdat` tables by field name (`read_tdat`, `read_hipparcos`, `read_tycho2`, Johnson V and B − V from Tycho's BT and VT by `johnson_from_tycho`); `merge` (Hipparcos to V 8, Tycho-2 from 8 to 11.5, as NASA's maps do); `temperature_from_b_minus_v` (Ballesteros 2012, Eq. 14) and `star_colour`; `shuffled`, the far side's stars (each moved within a cap that shrinks with magnitude, so the Milky Way's faint stars keep its shape and the bright ones land anywhere). |
| `cube.rs` | Cube-map faces (`face_uv`, `direction`, the Vulkan spec's face table), `texel_solid_angle`, star cells even in angle (`cell_of`), the `RGB9_E5` texel (EXT_texture_shared_exponent), mips (`downsample`, `face_with_mips`), `render_face` (threaded). |
| `files.rs` | The files' formats: `GpuStar` (direction, V and temperature packed in 16 bits each), `StarFile`, `CubeFile`, each with a magic word and a version; `read`. |
| `fetch.rs` | What `fetch-sky` does: `download` (the system's `curl`, to `.part` then renamed), `Equirect` (NASA's plate carrée, read with `exr`), `calibrate` (the map's light against `Σ 10^(−0.4 V)` patch by patch, fitted per range of magnitudes), `star_glow`, `write_cube`, `fetch`. |
| `../bin/fetch_sky.rs` | The `fetch-sky` binary's arguments. |

## Rules and invariants

- **The calibration says NASA's map is not on Pogson's scale.** Measured 2026-12-21: a V = 0
  star's light is `3.93e-5` (map luminance × sr) fitted on stars of V 10–11.5, `1.09e-4` on
  V 8–10 and `1.87e-4` brighter: the map draws brighter stars relatively brighter, a choice for
  a picture. The points are drawn at the faintest range's scale, where they meet the Gaia field
  without a step, and keep Pogson's contrast above it (`Calibration::flux_scale`).
- **A file says its format.** Each starts with a magic word and `SKY_FILE_VERSION`; a file of
  another version is refused with a message to run `fetch-sky` again. Change the format, raise the
  version.
- **The cell layout is shared with the shader.** `cell_of` is mirrored in `sky.wgsl`; a change to
  it is a change to both, and to `STAR_CELLS_PER_FACE_EDGE`.
- **Credits.** The sources are public domain; `assets/README.md` credits NASA's SVS (Ernie Wright,
  USRA), ESA's Hipparcos and Tycho-2, and HEASARC, and says none endorses this project.

## Where the tests are

[`tst/sky/`](../../tst/sky/README.md): no test downloads anything. The catalogue readers are
tested on a few real rows, the calibration on a map painted from made-up stars, the files by
writing and reading back.

## Adding a file

A new module here gets a `tst/sky/<name>_tests.rs` (wired in with the `#[path]` stub at the end
of the file), a row in the table above, and its public items re-exported from `lib.rs`.
