# `assets/planets/` — the Sun, the planets and their moons

> **Purpose:** the models and maps that the Sun, the planets, five moons and Saturn's rings are drawn
> from.
> **Edit here to:** nothing by hand. They are made by
> [`tools/blender/planets.py`](../../tools/blender/README.md): change them there.
> **Not here:** how they are loaded, turned and lit
> ([`src/render/surfaces.rs`](../../src/render/README.md)), and how each is turned in space
> ([`src/projects/interstellar/attitude.rs`](../../src/projects/interstellar/README.md)).

| File | What it is |
| --- | --- |
| `<body>.glb` | The body's shape, in units of its mean radius: north `+Y`, longitude `0` along `+X`, `90°` east along `−Z`. |
| `<body>.jpg` | Its colours, sRGB: `180°` west at the left edge, north at the top, a degree as wide as it is high. |
| `earth.jpg` | Its ground and seas alone. |
| `earth_clouds.jpg` | Its clouds alone: how much of the ground each place's hide. The app lays them over the ground and its winds carry them (`src/render/weather.rs`). |
| `earth_rough.jpg` | How rough the Earth's ground is (green): the sea shines, the land does not. |
| `moon_relief.jpg`, `mars_relief.jpg` | Their slopes, as a normal map: red east, green north. True, not exaggerated. |
| `saturn_rings.glb`, `saturn_rings.png` | The rings, and their colour and how much they hide along their radius. |

Not in git: `planets.blend`, the same in one Blender file, and `download/`, the maps below as they came
(`2.7 GB`). Only the script needs them; the app and the tests do not.
[`planet_maps.sh`](../../tools/blender/README.md) fetches them again.

## Where they come from

Shapes: the IAU's radii (Archinal et al. 2018, Celest. Mech. Dyn. Astr. 130, 22, read in NAIF's
`pck00011.tpc`). How bright each is overall: its measured geometric albedo (Mallama, Krobusek and Pavlov
2017, arXiv:1609.05048; for the moons, NASA's fact sheets), `1.2` times over so that the dark ones can
be seen.

| Body | Map | Credit |
| --- | --- | --- |
| Mercury | MESSENGER colour mosaic, `Mercury_MESSENGER_ClrMosaic_global_665m_v3` | USGS Astrogeology, NASA, JHUAPL |
| Venus | None: as the eye sees it, an all but blank cloud of its measured colour | |
| Earth | Blue Marble Next Generation, August 2004, with the sea floor's shading; clouds from Blue Marble 2002, `cloud_combined_2048` | NASA Earth Observatory; Reto Stöckli |
| Moon | CGI Moon Kit, colour and heights (<https://science.nasa.gov/svs/cgi-moon-kit>) | NASA's Scientific Visualization Studio; LRO |
| Mars | Viking colour mosaic, `Mars_Viking_ClrMosaic_global_925m`; heights from MOLA, `megt90n000eb` | USGS Astrogeology, NASA; PDS Geosciences Node |
| Jupiter | Cassini's map of December 2000, PIA07782 | NASA/JPL/Space Science Institute |
| Io, Europa, Ganymede, Callisto | Galileo and Voyager mosaics | USGS Astrogeology, NASA |
| Saturn, Uranus, Neptune | Hubble's OPAL maps (2022, 2022, 2021), as bands | A. Simon and the OPAL team, [10.17909/T9G593](https://doi.org/10.17909/T9G593), CC BY 4.0 |
| Saturn's rings | Cassini's natural-colour sweep, PIA11142, placed by NASA's Saturnian Rings Fact Sheet | NASA/JPL/Space Science Institute |
| Sun | Invented spots, see below | |

The planetary maps are at <https://planetarymaps.usgs.gov/mosaic>.

## Saturn's hexagon

The six-sided jet stream round its north pole is in Hubble's map, but blurred. Its corners' longitude and
the colours either side of it are measured there; its outline is Cassini's (Sayanagi et al., *Saturn's Polar
Atmosphere*, arXiv:1609.09626, section 12.2.2). How dark its two edge lines are is chosen. In January 2000 the
pole is in its winter night: run the clock on some ten years to see it in the Sun.

## What is not measured

- **The Earth's clouds** are real ones, but put together from three days (NASA's picture of 2002). From there simulated winds carry them:
  a weather that could be, not the one that was. How much each hides is its brightness in NASA's picture, and how
  bright the thickest is, `0.8`, is chosen. Past `62°` south and `74°` north, where the picture shows ice or
  nothing, they are evened out to the mean of the ten degrees before.
- **The Sun's spots.** No whole map of it in visible light was found open to all, so how many there are, how large and
  where within their bands is made up. How dark they are is Planck's law at a spot's temperature, and the
  bands (Hathaway 2015, arXiv:1502.07020) and the size of the granules are the real ones.
- **Mercury's, Europa's and Callisto's colour** is one colour each: their maps are in shades of grey, or in false colour.
- **Neptune's north and Uranus's south** were turned from Hubble and are filled from what lies next to them.
- **Jupiter's longitudes**: its map does not say which system they are in, and its spots drift anyway.
- **How much the rings hide** is each ring's published range, shared out by brightness.
- **The Hubble maps' latitudes** are taken as planetographic; their pages do not say.
