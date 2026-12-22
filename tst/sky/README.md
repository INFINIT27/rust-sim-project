# `tst/sky/` — tests for the real sky's data

> **Purpose:** Unit tests for [`src/sky/`](../../src/sky/README.md): the frames, the catalogues,
> the cube maps, the files, and what `fetch-sky` does.
> **Edit here to:** add or change a test of the sky's data.
> **Not here:** the tests of drawing the sky (the point stars, the footprint, the uniform, the
> shader's text) are [`tst/render/sky_tests.rs`](../render/sky_tests.rs).

No test here downloads anything or needs `assets/sky/`: every input is written in the test.

## What lives here

| File | Tests |
| --- | --- |
| `frame_tests.rs` | The galactic rotation against the matrix the Gaia DR3 documentation prints (Eq. 4.62, to `1e-9`); the north galactic pole to galactic north; Sgr A* (Reid & Brunthaler 2004) within `0.1°` of the galactic centre; `ra_dec` inverting `equatorial`; a proper motion moving a star by its rate times the years. |
| `catalogue_tests.rs` | Ballesteros' Eq. 14 by hand; colours outside the range clamped; Tycho's BT and VT to Johnson V and B − V; HEASARC's tables read by field name (a real Hipparcos row and two real Tycho-2 rows, the others made up), keeping Tycho-2 to the faint limit; the merge splitting at eighth magnitude and dropping doubles; the shuffle moving bright stars far and faint ones little. |
| `cube_tests.rs` | `face_uv` and `direction` inverting each other; each axis in the middle of its face; texels' solid angles adding up to the sphere; cells covering every index, staying on their face and even in angle; `RGB9_E5` round-tripping within its precision, clamping and rounding into the next exponent, and laid out as the extension says; a face carrying every mip level; downsampling keeping the mean; a rendered face sampling its own directions. |
| `files_tests.rs` | A star packing its magnitude and temperature; every star in the cell its direction falls in; star and cube files reading back what was written; a damaged or old file refused with a reason. |
| `fetch_tests.rs` | NASA's map orientation (right ascension zero in the middle, increasing leftwards); sampling and solid angles; the calibration recovering the scale a map was painted with from 60,000 made-up stars (two ranges of magnitude, within `3 %`), and refusing a map without the stars; the glow holding each star's light; detail levels found by name. |

## Adding a test

A `src/sky/<name>.rs` has its tests in `<name>_tests.rs` here, pulled in by the `#[path]` stub at
the end of the source file (see [`tst/README.md`](../README.md)). Set every input in the test;
do not read the constants' defaults as inputs.
