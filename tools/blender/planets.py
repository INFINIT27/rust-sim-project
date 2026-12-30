"""The planets, their moons and Saturn's rings, modelled in Blender from survey maps.

Run inside Blender (5.3 was used): `build_planets(root)` reads the maps in `assets/planets/download/`
(see assets/planets/README.md for where each comes from), and writes for each body its shape
(`<body>.glb`), its colours (`<body>.jpg`), its relief (`<body>_relief.jpg`) where a height map was
used, and the scene as `assets/planets/planets.blend`. See tools/blender/README.md.

A body is in units of its mean radius, its north pole along Blender's +z (glTF's +y), longitude 0
along +x and east anticlockwise seen from the north. Its map runs from 180 W on the left to 180 E on
the right, north up.
"""

import math
import os
from concurrent.futures import ThreadPoolExecutor

import bpy
import numpy as np
import OpenImageIO as oiio

SCENE = "Planets"

# Radii in km: the two equatorial axes (the first through longitude 0) and the polar one, from the
# IAU's 2015 report (Archinal et al. 2018, Celest. Mech. Dyn. Astr. 130, 22) as NAIF's pck00011.tpc
# gives them; and the mean radius each scene uses, in `src/projects/interstellar/constants.rs`.
RADII_KM = {
    "sun": ((695700.0, 695700.0, 695700.0), 695700.0),
    "mercury": ((2440.53, 2440.53, 2438.26), 2439.7),
    "venus": ((6051.8, 6051.8, 6051.8), 6051.8),
    "earth": ((6378.1366, 6378.1366, 6356.7519), 6371.0),
    "moon": ((1737.4, 1737.4, 1737.4), 1737.4),
    "mars": ((3396.19, 3396.19, 3376.20), 3389.5),
    "jupiter": ((71492.0, 71492.0, 66854.0), 69911.0),
    "io": ((1829.4, 1819.4, 1815.7), 1821.6),
    "europa": ((1562.6, 1560.3, 1559.5), 1560.8),
    "ganymede": ((2631.2, 2631.2, 2631.2), 2634.1),
    "callisto": ((2410.3, 2410.3, 2410.3), 2410.3),
    "saturn": ((60268.0, 60268.0, 54364.0), 58232.0),
    "uranus": ((25559.0, 25559.0, 24973.0), 25362.0),
    "neptune": ((24764.0, 24764.0, 24341.0), 24622.0),
}

# Geometric albedo in red (Rc, 641 nm), green (V, 549 nm) and blue (B, 436 nm): the planets from
# Mallama, Krobusek and Pavlov (2017), Table 7 (arXiv:1609.05048). The Earth is not here: its
# ground and its clouds are drawn as their maps have them.
ALBEDO = {
    "mercury": (0.158, 0.142, 0.105),
    "venus": (0.658, 0.689, 0.658),
    "mars": (0.250, 0.170, 0.088),
    "jupiter": (0.513, 0.538, 0.443),
    "saturn": (0.646, 0.499, 0.339),
    "uranus": (0.264, 0.488, 0.561),
    "neptune": (0.226, 0.442, 0.562),
}
# Visual geometric albedo alone, from NSSDC's Jovian satellite and Moon fact sheets. The hue is the
# map's own, or where the map is grey the one the app drew the moon in before: chosen.
VISUAL_ALBEDO = {"moon": 0.12, "io": 0.62, "europa": 0.68, "ganymede": 0.44, "callisto": 0.19}
CHOSEN_HUE = {"europa": (0.80, 0.74, 0.65), "callisto": (0.36, 0.33, 0.30)}

# How bright a body's surface is drawn for its geometric albedo: the same for all, so that they keep
# their order. A Lambert sphere would need 1.5 (its geometric albedo is 2/3 of its surface's
# reflectance), which would put Venus and Europa past white; 1.2 keeps room for their bright spots.
BRIGHTNESS = 1.2

# How much of a map's differences in hue are kept, and in brightness, where its colours were
# stretched or are of other filters than the eye's: Mars's blue is violet, Jupiter's red is
# near-infrared, Hubble's are narrow bands. The mean is measured; these powers are chosen by eye.
KEPT = {
    "mars": (0.35, 1.0),
    "jupiter": (0.55, 0.75),
    "saturn": (0.25, 0.8),
    "uranus": (0.35, 0.7),
    "neptune": (0.35, 0.8),
    "ganymede": (0.6, 0.8),
    "io": (1.0, 0.8),
    "europa": (1.0, 0.9),
}
LIGHT = np.array([0.2126, 0.7152, 0.0722])

# How bright the thickest cloud on the Earth is drawn, in linear light: chosen, a little under white,
# so that ice and cloud do not run together.
CLOUD = 0.8

# Where a map's middle is, and how its values are coded.
MAPS = {
    "mercury": dict(file="mercury.tif", centre=0, width=4096, grey=True),
    "mars": dict(file="mars.tif", centre=0, width=4096),
    "earth": dict(file="earth.jpg", centre=0, width=4096),
    "moon": dict(file="moon.tif", centre=0, width=4096),
    "jupiter": dict(file="jupiter.tif", centre=0, width=3600),
    "io": dict(file="io.tif", centre=0, width=4096, linear=True),
    "europa": dict(file="europa.tif", centre=180, width=4096, linear=True, grey=True),
    "ganymede": dict(file="ganymede.tif", centre=180, width=4096),
    "callisto": dict(file="callisto.tif", centre=180, width=4096, grey=True),
}
# Maps whose latitude is measured on the flattened surface (planetographic) and not from its centre.
# The Earth's is geodetic; the Hubble maps' is taken to be, as their pages do not say.
PLANETOGRAPHIC = {"earth", "saturn", "uranus", "neptune"}

# Saturn's rings: inner and outer edge in km and normal optical depth, least and most (NSSDC's
# Saturnian rings fact sheet). The Cassini division is what lies between B and A.
RINGS_KM = [
    ("C", 74658.0, 91975.0, 0.05, 0.35),
    ("B", 91975.0, 117507.0, 0.4, 2.5),
    ("Cassini", 117507.0, 122340.0, 0.0, 0.1),
    ("A", 122340.0, 136780.0, 0.4, 1.0),
]
RING_INNER_KM, RING_OUTER_KM = 74658.0, 136780.0
RING_WIDTH = 4096


def to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def to_srgb(c):
    c = np.clip(c, 0.0, 1.0)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def read_map(path, width, linear=False, scale=1.0, bad=None):
    """An equirectangular map averaged down to `width` by half of it: (values, how much of each
    pixel was mapped). Averaged in linear light; what is black in every channel was not mapped."""
    source = oiio.ImageInput.open(path)
    spec = source.spec()
    w, h, n = spec.width, spec.height, min(spec.nchannels, 3)
    height = width // 2
    # Each source column's share in each output column, as one running sum.
    edges = np.arange(width + 1) * w / width
    low = np.minimum(edges.astype(int), w - 1)
    part = (edges - low)[:, None]
    out = np.zeros((height, width, n), "f4")
    seen = np.zeros((height, width), "f4")
    for y in range(height):
        top = int(y * h / height)
        end = max(top + 1, int((y + 1) * h / height))
        rows = np.asarray(
            source.read_scanlines(top, end, 0, 0, n, oiio.FLOAT), "f4"
        ).reshape(end - top, w, n)
        good = np.isfinite(rows).all(2) & ((rows != 0).any(2) if bad is None else rows[..., 0] > bad)
        rows = np.where(good[..., None], rows * scale, 0)
        if not linear:
            rows = to_linear(rows)
        line = np.concatenate([rows.sum(0), good.sum(0)[:, None]], 1)
        total = np.concatenate([np.zeros((1, n + 1)), np.cumsum(line, 0, dtype="f8")])
        at = total[low] + part * line[low]
        mean = np.diff(at, axis=0)
        count = mean[:, n]
        out[y] = mean[:, :n] / np.maximum(count, 1e-9)[:, None]
        seen[y] = count / ((end - top) * w / width)
    source.close()
    return out, seen


def fill(image, seen):
    """`image` with its unmapped places filled smoothly from round them: averages of ever larger
    blocks, then back down."""
    known = np.where(seen > 0.5, 1.0, 0.0)
    levels = [(image * known[..., None], known)]
    while levels[-1][1].shape[0] > 1 and levels[-1][1].shape[0] % 2 == 0:
        c, k = levels[-1]
        add = lambda a: a[0::2, 0::2] + a[1::2, 0::2] + a[0::2, 1::2] + a[1::2, 1::2]
        total = add(k)
        levels.append((add(c) / np.maximum(total, 1e-9)[..., None] * (total > 0)[..., None],
                       (total > 0).astype("f8")))
        # Averages from here on, each block that has any data counting once.
    coarse = levels[-1][0]
    if (levels[-1][1] == 0).any():
        mean = levels[-1][0].sum((0, 1)) / max(levels[-1][1].sum(), 1)
        coarse = np.where(levels[-1][1][..., None] > 0, coarse, mean)
    for c, k in reversed(levels[:-1]):
        up = coarse.repeat(2, 0).repeat(2, 1)
        up = (up + np.roll(up, 1, 1) + np.roll(up, -1, 1)
              + np.pad(up, ((1, 0), (0, 0), (0, 0)), "edge")[:-1]
              + np.pad(up, ((0, 1), (0, 0), (0, 0)), "edge")[1:]) / 5
        coarse = np.where(k[..., None] > 0, c, up)
    return coarse


def latitudes(height):
    return math.pi / 2 - (np.arange(height) + 0.5) * math.pi / height


def matched(image, name):
    """`image` with its mean over the sphere brought to the body's measured colour, and its
    differences from that kept as `KEPT` says."""
    weight = np.cos(latitudes(image.shape[0]))[:, None, None]
    average = lambda a: (a * weight).sum((0, 1)) / (weight.sum() * image.shape[1])
    mean = average(image)
    if name in ALBEDO:
        target = BRIGHTNESS * np.array(ALBEDO[name])
    else:
        hue = np.array(CHOSEN_HUE.get(name, mean))
        target = hue / (hue @ LIGHT) * BRIGHTNESS * VISUAL_ALBEDO[name]
    keep_hue, keep_light = KEPT.get(name, (1.0, 1.0))
    each = np.maximum(image / mean, 1e-3)
    light = (each @ LIGHT)[..., None]
    out = (each / light) ** keep_hue * light**keep_light
    out = out * (target / average(out))
    # Bright spots run up to white smoothly from 0.8.
    return np.where(out > 0.8, 1 - 0.2 * np.exp(-(out - 0.8) / 0.2), out)


def clouds(folder, width):
    """How much of the ground NASA's clouds hide, 0 to 1, `width` pixels round. The map is a picture of
    the clouds alone, white on black; its brightness as shown is taken for how much they hide."""
    image, _ = read_map(os.path.join(folder, "earth_clouds.tif"), 2048, linear=True, bad=-1.0)
    grey = image.mean(2)
    # Up to `width` by straight lines between the middles of its pixels.
    def finer(a, n, axis, wrap):
        at = (np.arange(n) + 0.5) * a.shape[axis] / n - 0.5
        low = np.floor(at).astype(int)
        pick = lambda i: np.take(a, i % a.shape[axis] if wrap else np.clip(i, 0, a.shape[axis] - 1), axis)
        part = (at - low)[:, None] if axis == 0 else (at - low)[None]
        return pick(low) * (1 - part) + pick(low + 1) * part
    return finer(finer(grey, width // 2, 0, False), width, 1, True)


def surface(folder, name):
    m = MAPS[name]
    image, seen = read_map(os.path.join(folder, m["file"]), m["width"], m.get("linear", False))
    image = fill(image.astype("f8"), seen)
    if m["centre"] == 180:
        image = np.roll(image, image.shape[1] // 2, 1)
    if m.get("grey") or image.shape[2] == 1:
        image = np.repeat(image.mean(2, keepdims=True), 3, 2)
    return image if name == "earth" else matched(image, name)


def banded(folder, name):
    """A giant from Hubble's map: its colour by latitude (the middle value along each), filled where
    the rings or the night hid it, and for Neptune its clouds."""
    image, seen = read_map(os.path.join(folder, name + ".tif"), {"saturn": 1800}.get(name, 720))
    height = image.shape[0]
    row = np.zeros((height, 3))
    good = np.zeros(height, bool)
    for y in range(height):
        # A row counts when all of it was mapped: the edges of what was seen are fringed.
        if min(seen[y].mean(), (image[y] > 0.004).all(1).mean()) > 0.98:
            row[y] = np.median(image[y], 0)
            good[y] = True
    # And no nearer such an edge than 8 degrees; the map's own top and bottom are not edges.
    margin = height * 8 // 180
    wide = np.pad(good, margin, "edge")
    good = np.array([wide[y: y + 2 * margin + 1].all() for y in range(height)])
    at = np.arange(height)
    row = np.stack([np.interp(at, at[good], row[good, c]) for c in range(3)], 1)
    out = np.repeat(row[:, None], image.shape[1], 1)
    if name == "neptune":
        detail = np.clip(image / np.maximum(row[:, None], 1e-4), 0.6, 1.8)
        # The detail fades in over 10 degrees from where the map is good.
        near = np.convolve(np.pad(good.astype(float), margin, "edge"), np.ones(2 * margin + 1), "valid")
        share = np.clip(near / (2 * margin + 1) * 2 - 1, 0, 1)[:, None, None]
        out = out * (1 + (detail - 1) * share)
    if name == "saturn":
        out = hexagon(row, out)
    return matched(out, name)


# Saturn's six-sided jet stream round its north pole. Hubble's map shows it, blurred: six waves are the
# strongest in the edge it has at 77.35 N. Its corners' longitude is measured from that map, as are
# the colours either side of the edge. Its shape is Cassini's: Sayanagi et al., "Saturn's Polar
# Atmosphere" (arXiv:1609.09626), section 12.2.2, "very close to a simple sinusoidal function" between
# 78.0 and 78.9 N, planetographic, with a dark line along its inner and its outer side, 2.8 degrees
# apart.
HEXAGON_CORNER, HEXAGON_SIDE = 78.0, 78.9
HEXAGON_LINES = 2.8
HEXAGON_CORNER_EAST = 49.3                   # and every 60 degrees from there
HEXAGON_BLUR = (75.0, 80.0)                  # between these Hubble's edge is smeared out
HEXAGON_LINE = np.array([0.93, 0.90, 0.82])  # how dark its lines are, darkest in blue: chosen


def hexagon(row, image):
    """Saturn's map with the edge that averaging along each latitude smeared put back: `row` is its
    colour by latitude."""
    height, width = image.shape[:2]
    lat = np.degrees(latitudes(height))
    lon = np.linspace(-180, 180, width, endpoint=False)[None]
    colour_at = lambda north: row[np.argmin(np.abs(lat - north))]
    outer, inner = (colour_at(north) for north in HEXAGON_BLUR)
    middle, swing = (HEXAGON_CORNER + HEXAGON_SIDE) / 2, (HEXAGON_SIDE - HEXAGON_CORNER) / 2
    # How far inside its edge, in degrees.
    edge = middle - swing * np.cos(np.radians(6 * (lon - HEXAGON_CORNER_EAST)))
    inside = lat[:, None] - edge
    share = np.clip(inside / 0.4 + 0.5, 0, 1)[..., None]
    blurred = (lat > HEXAGON_BLUR[0]) & (lat < HEXAGON_BLUR[1])
    out = np.where(blurred[:, None, None], outer + (inner - outer) * share, image)
    for line in (-HEXAGON_LINES / 2, HEXAGON_LINES / 2):
        near = np.exp(-(((inside - line) / 0.35) ** 2))[..., None]
        out = out * (1 + (HEXAGON_LINE - 1) * near)
    return out


def venus(width=1024):
    """Venus as the eye sees it: cloud, almost without marks. Magellan's maps are radar, of a ground
    no light from which gets out. Its colour is measured; the faint bands are invented."""
    lat = latitudes(width // 2)[:, None]
    lon = np.linspace(-math.pi, math.pi, width, endpoint=False)[None]
    # Bands swept back from the equator, the shape they have in ultraviolet, at 1 % here.
    wave = np.sin(2 * (lon + 1.6 * np.abs(lat)) + 5 * lat) * np.cos(lat) ** 2
    shade = 1 + 0.01 * wave
    return matched(np.repeat(shade[..., None], 3, 2), "venus")


# The Sun's surface: its effective temperature (IAU 2015 Resolution B3, 5772 K); a spot's umbra, from
# the 3,000 to 4,500 K of https://en.wikipedia.org/wiki/Sunspot; its penumbra, between the two.
SUN_K, UMBRA_K, PENUMBRA_K = 5772.0, 4000.0, 5400.0
# Its colour as a black body, linear: `SOLAR_SYSTEM_SUN_COLOR` in the app.
SUN_COLOUR = (1.0, 0.8904, 0.7942)
# Where spots are half way through a cycle: bands that start some 25 degrees from the equator and
# drift towards it (Hathaway 2015, Living Rev. Sol. Phys. 12, 4, section 4.9; arXiv:1502.07020).
SPOT_LATITUDE, SPOT_SPREAD = 16.0, 5.0


def sun(width=4096, groups=14, seed=11):
    """The Sun in visible light. No whole map of it in this light is open to all, so its spots are
    invented: how many, how large and where within their bands. Their darkness and bands are not,
    nor the size of its granules (1,500 km, https://en.wikipedia.org/wiki/Solar_granule); how much
    lighter those are than their edges, 3 %, is chosen."""
    random = np.random.default_rng(seed)
    height = width // 2
    km = 2 * math.pi * RADII_KM["sun"][1] / width
    lat = latitudes(height)[:, None]
    lon = (np.arange(width)[None] + 0.5) * 2 * math.pi / width - math.pi
    # Planck's law gives how much darker each channel is at a lower temperature.
    waves = np.array([641e-9, 549e-9, 436e-9])
    glow = lambda k: 1 / (np.exp(0.0143877688 / (waves * k)) - 1)
    # Granules: noise as fine as the map can hold.
    grain = random.normal(size=(height, width))
    grain = (grain + np.roll(grain, 1, 1) + np.roll(grain, 1, 0)) / math.sqrt(3)
    dark = np.zeros((height, width))   # 0 quiet, 1 penumbra, 2 umbra
    for _ in range(groups):
        side = random.choice([-1, 1])
        la = side * math.radians(random.normal(SPOT_LATITUDE, SPOT_SPREAD))
        lo = random.uniform(-math.pi, math.pi)
        size = float(np.clip(random.lognormal(math.log(16000), 0.5), 6000, 45000))   # radius, km
        for k in range(random.integers(3, 9)):
            # The group trails off eastward, a little further from the equator (Joy's law).
            along = 0.0 if k == 0 else random.uniform(0.5, 6.0)
            r = size * (1.0 if k == 0 else random.uniform(0.15, 0.7))
            c_la = la + side * along * size * 0.1 / 695700 + random.normal(0, 0.4) * size / 695700
            c_lo = lo - along * size / 695700 / math.cos(la)
            top = max(0, int((math.pi / 2 - c_la) / math.pi * height - 2 * r / km))
            rows = slice(top, min(height, top + int(4 * r / km) + 2))
            dx = (np.mod(lon - c_lo + math.pi, 2 * math.pi) - math.pi) * np.cos(lat[rows]) * 695700
            dy = (lat[rows] - c_la) * 695700
            turn = np.arctan2(dy, dx)
            ragged = 1 + 0.10 * np.sin(3 * turn + k) + 0.07 * np.sin(7 * turn + 2 * k) + 0.03 * np.sin(23 * turn)
            far = np.hypot(dx, dy) / (r * ragged)
            spot = np.clip((1 - far) * 8, 0, 1) + np.clip((0.45 - far) * 10, 0, 1)
            dark[rows] = np.maximum(dark[rows], spot)
    quiet = np.array(SUN_COLOUR)
    half = np.clip(dark, 0, 1)[..., None]
    full = np.clip(dark - 1, 0, 1)[..., None]
    out = quiet * (1 + (glow(PENUMBRA_K) / glow(SUN_K) - 1) * half
                   + (glow(UMBRA_K) - glow(PENUMBRA_K)) / glow(SUN_K) * full)
    return np.clip(out * (0.97 + 0.03 * np.clip(grain, -2, 1))[..., None], 0, 1)


def heights(folder, name, width):
    """A height map in km above the body's figure, 180 W on the left."""
    if name == "moon":
        source = oiio.ImageInput.open(os.path.join(folder, "moon_height.tif"))
        s = source.spec()
        h = np.asarray(source.read_image(oiio.FLOAT)).reshape(s.height, s.width)
        source.close()
    else:
        h = np.fromfile(os.path.join(folder, "mars_height.img"), ">i2").reshape(2880, 5760) / 1000.0
        h = np.roll(h, 2880, 1)
    return resized(h.astype("f8"), width)


def resized(h, width):
    """`h` averaged down (its size need not divide by the new one)."""
    for axis, new in ((0, width // 2), (1, width)):
        old = h.shape[axis]
        h = np.moveaxis(h, axis, 0)
        total = np.concatenate([np.zeros((1,) + h.shape[1:]), np.cumsum(h, 0)])
        edges = np.arange(new + 1) * old / new
        low = np.minimum(edges.astype(int), old - 1)
        at = total[low] + (edges - low)[:, None] * h[low]
        h = np.moveaxis(np.diff(at, axis=0) * new / old, 0, axis)
    return h


def relief_map(h, radius_km):
    """The slopes of `h` as a tangent-space normal map: red east, green north, blue up, at their
    true steepness."""
    height, width = h.shape
    lat = latitudes(height)[:, None]
    east = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) / (
        2 * radius_km * np.maximum(np.cos(lat), 0.02) * 2 * math.pi / width)
    p = np.pad(h, ((1, 1), (0, 0)), "edge")
    north = (p[:-2] - p[2:]) / (2 * radius_km * math.pi / height)
    n = np.stack([-east, -north, np.ones_like(h)], 2)
    return n / np.linalg.norm(n, axis=2, keepdims=True) * 0.5 + 0.5


def write_jpeg(path, image, quality):
    """`image`, 0 to 1 as stored, to an 8-bit JPEG with full-resolution colour."""
    data = np.ascontiguousarray(np.clip(image, 0, 1).astype("f4"))
    spec = oiio.ImageSpec(data.shape[1], data.shape[0], data.shape[2], "uint8")
    spec["Compression"] = "jpeg:%d" % quality
    spec["jpeg:subsampling"] = "4:4:4"
    out = oiio.ImageOutput.create(path)
    out.open(path, spec)
    out.write_image(data)
    out.close()


def rings(folder):
    """Saturn's rings along their radius, RGBA: from Cassini's natural-colour sweep (PIA11142),
    placed by the edges of the A and B rings. How much they hide is each ring's published range of
    optical depth, shared out by brightness, which is a guess."""
    source = oiio.ImageInput.open(os.path.join(folder, "saturn_rings.tif"))
    s = source.spec()
    # The middle rows: the sweep runs outward along them.
    mid = s.height // 2
    rows = np.asarray(source.read_scanlines(mid - 8, mid + 8, 0, 0, 3, oiio.FLOAT)).reshape(16, s.width, 3)
    source.close()
    line = to_linear(rows.mean(0))
    grey = line.mean(1)
    smooth = np.convolve(grey, np.ones(9) / 9, "same")
    # The A ring's outer edge: the last place, going out, as bright as a third of the ring.
    a_level = np.percentile(smooth[int(0.86 * s.width): int(0.90 * s.width)], 50)
    bright = np.nonzero(smooth[: int(0.95 * s.width)] > a_level / 3)[0]
    a_outer = bright[-1]
    # The B ring's outer edge: the steepest fall between 0.6 and 0.75 of the way across.
    lo, hi = int(0.6 * s.width), int(0.75 * s.width)
    step = smooth[lo + 12: hi + 12] - smooth[lo - 12: hi - 12]
    b_outer = lo + int(np.argmin(step))
    km = (136780.0 - 117507.0) / (a_outer - b_outer)
    radius = 136780.0 + (np.arange(s.width) - a_outer) * km
    at = RING_INNER_KM + (np.arange(RING_WIDTH) + 0.5) * (RING_OUTER_KM - RING_INNER_KM) / RING_WIDTH
    colour = np.stack([np.interp(at, radius, line[:, c]) for c in range(3)], 1)
    depth = np.zeros(RING_WIDTH)
    for _, inner, outer, least, most in RINGS_KM:
        here = (at >= inner) & (at < outer)
        light = colour[here].mean(1)
        a, b = np.percentile(light, [2, 98])
        depth[here] = least + (most - least) * np.clip((light - a) / (b - a), 0, 1)
        gap = light < 0.12 * np.percentile(light, 50)
        depth[np.nonzero(here)[0][gap]] = 0.0
    hidden = 1 - np.exp(-depth)
    # What is drawn is colour times how much is hidden, so the colour is what remains.
    # The brightest is brought to 0.85 of white with its hue kept: Cassini's exposure is not known.
    body = colour / np.maximum(hidden, 0.05)[:, None]
    body = body / np.maximum(np.percentile(body.max(1), 99), body.max(1))[:, None] * 0.85
    print("rings: %.3f km a pixel, B ends at %d, A at %d" % (km, b_outer, a_outer))
    return np.concatenate([to_srgb(body), hidden[:, None]], 1), km


def globe(name, columns, rows, height=None):
    """The body's shape in units of its mean radius: corners, the outward normals of its smooth
    figure (the relief's own slopes are in its map), texture places, and faces."""
    (a, b, c), mean = RADII_KM[name]
    lat = math.pi / 2 - np.arange(rows + 1) * math.pi / rows
    lon = -math.pi + np.arange(columns + 1) * 2 * math.pi / columns
    la, lo = np.meshgrid(lat, lon, indexing="ij")
    away = np.stack([np.cos(la) * np.cos(lo), np.cos(la) * np.sin(lo), np.sin(la)], 2)
    axes = np.array([a, b, c])
    if name in PLANETOGRAPHIC:
        place = away * axes**2 / np.sqrt(((away * axes) ** 2).sum(2, keepdims=True))
        normal = away
    else:
        place = away / np.sqrt(((away / axes) ** 2).sum(2, keepdims=True))
        normal = place / axes**2
        normal = normal / np.linalg.norm(normal, axis=2, keepdims=True)
    if height is not None:
        hh = resized(height, columns)
        hh = np.concatenate([hh, hh[:, :1]], 1)
        hh = (hh + np.roll(np.concatenate([hh[:, -2:-1], hh[:, :-1]], 1), 0, 1)) / 2
        hh = np.concatenate([hh[:1].mean() * np.ones((1, columns + 1)), (hh[1:] + hh[:-1]) / 2,
                             hh[-1:].mean() * np.ones((1, columns + 1))])
        place = place + normal * hh[..., None]
    i = np.arange(rows * (columns + 1)).reshape(rows, columns + 1)[:, :-1].ravel()
    faces = np.stack([i, i + columns + 1, i + columns + 2, i + 1], 1)
    uv = np.stack([(lo + math.pi) / (2 * math.pi), 0.5 + la / math.pi], 2)
    return (place / mean).reshape(-1, 3), normal.reshape(-1, 3), uv.reshape(-1, 2), faces


def ring_shape(columns=256):
    turn = np.arange(columns + 1) * 2 * math.pi / columns
    mean = RADII_KM["saturn"][1]
    # The straight edges between corners would cut inside the outer edge, so it is moved out.
    grow = 1 / math.cos(math.pi / columns)
    corners, uv = [], []
    for k, r in enumerate((RING_INNER_KM / mean, RING_OUTER_KM / mean * grow)):
        corners.append(np.stack([r * np.cos(turn), r * np.sin(turn), 0 * turn], 1))
        uv.append(np.stack([np.full_like(turn, k), turn / (2 * math.pi)], 1))
    i = np.arange(columns)
    n = columns + 1
    faces = np.stack([i, i + n, i + n + 1, i + 1], 1)
    corners = np.concatenate(corners)
    return corners, np.tile([0.0, 0.0, 1.0], (len(corners), 1)), np.concatenate(uv), faces


def add(scene, name, shape, x):
    corners, normals, uv, faces = shape
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(corners.tolist(), [], faces.tolist())
    layer = mesh.uv_layers.new(name="UVMap")
    index = np.empty(len(mesh.loops), "i4")
    mesh.loops.foreach_get("vertex_index", index)
    layer.data.foreach_set("uv", uv[index].astype("f4").ravel())
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), bool))
    mesh.normals_split_custom_set_from_vertices(normals.tolist())
    thing = bpy.data.objects.new(name, mesh)
    thing.location.x = x
    scene.collection.objects.link(thing)
    return thing


def paint(thing, folder, name, relief):
    """A material in the .blend from the maps beside it, for looking at in Blender. The app makes its
    own from the same maps."""
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    shader = nodes["Principled BSDF"]
    shader.inputs["Roughness"].default_value = 1.0
    ending = ".png" if name == "saturn_rings" else ".jpg"
    picture = nodes.new("ShaderNodeTexImage")
    picture.image = bpy.data.images.load(os.path.join(folder, name + ending))
    links.new(picture.outputs["Color"], shader.inputs["Base Color"])
    if ending == ".png":
        links.new(picture.outputs["Alpha"], shader.inputs["Alpha"])
    if relief:
        slope = nodes.new("ShaderNodeTexImage")
        slope.image = bpy.data.images.load(os.path.join(folder, name + "_relief.jpg"))
        slope.image.colorspace_settings.name = "Non-Color"
        bump = nodes.new("ShaderNodeNormalMap")
        links.new(slope.outputs["Color"], bump.inputs["Color"])
        links.new(bump.outputs["Normal"], shader.inputs["Normal"])
    thing.data.materials.append(material)


def build_planets(root):
    folder = os.path.join(root, "assets", "planets")
    maps = os.path.join(folder, "download")
    relief = {}

    def picture(name):
        if name == "venus":
            image = venus()
        elif name == "sun":
            image = sun()
        elif name in ("saturn", "uranus", "neptune"):
            image = banded(maps, name)
        else:
            image = surface(maps, name)
        if name == "earth":
            ground, cover = image, clouds(maps, image.shape[1])[..., None]
            image = ground * (1 - cover) + CLOUD * cover
        write_jpeg(os.path.join(folder, name + ".jpg"), to_srgb(image), 90)
        if name == "earth":
            # Water is smooth and shines; land, ice and cloud do not. Water: darker in red than blue.
            # How rough: a sea in a wind of 7 m/s has slopes of mean square 0.04 (Cox and Munk 1954,
            # J. Opt. Soc. Am. 44, 838, as usually quoted; not read), and roughness is its fourth root.
            water = np.clip((ground[..., 2] - 1.3 * ground[..., 0]) * 40, 0, 1) * (1 - cover[..., 0])
            rough = np.stack([np.ones_like(water), 1 - 0.56 * water, 0 * water], 2)
            small = (rough[0::2, 0::2] + rough[1::2, 0::2] + rough[0::2, 1::2] + rough[1::2, 1::2]) / 4
            write_jpeg(os.path.join(folder, "earth_rough.jpg"), small, 88)
        if name in ("moon", "mars"):
            relief[name] = heights(maps, name, 4096)
            write_jpeg(os.path.join(folder, name + "_relief.jpg"),
                       relief_map(relief[name], RADII_KM[name][1]), 92)
        return name

    with ThreadPoolExecutor(5) as pool:
        for name in pool.map(picture, RADII_KM):
            print("map of", name)
    ring, _ = rings(maps)
    data = np.repeat(ring[None], 4, 0).astype("f4")
    out = oiio.ImageBuf(oiio.ImageSpec(RING_WIDTH, 4, 4, "uint8"))
    out.set_pixels(oiio.ROI(), np.ascontiguousarray(data))
    out.write(os.path.join(folder, "saturn_rings.png"))

    if SCENE in bpy.data.scenes:
        bpy.data.scenes.remove(bpy.data.scenes[SCENE])
    scene = bpy.data.scenes.new(SCENE)
    bpy.context.window.scene = scene
    things = []
    for k, name in enumerate(RADII_KM):
        size = (360, 180) if name in relief else (256, 128)
        thing = add(scene, name, globe(name, *size, relief.get(name)), 3.0 * k)
        paint(thing, folder, name, name in relief)
        things.append(thing)
    ring_thing = add(scene, "saturn_rings", ring_shape(), 3.0 * list(RADII_KM).index("saturn"))
    paint(ring_thing, folder, "saturn_rings", False)
    things.append(ring_thing)
    for thing in things:
        for other in things:
            other.select_set(other is thing)
        bpy.context.view_layer.objects.active = thing
        x, thing.location.x = thing.location.x, 0.0
        bpy.ops.export_scene.gltf(
            filepath=os.path.join(folder, thing.name + ".glb"), export_format="GLB",
            use_selection=True, use_active_scene=True, export_materials="NONE", export_yup=True, export_apply=False,
            export_normals=True, export_texcoords=True, export_animations=False)
        thing.location.x = x
    path = os.path.join(folder, "planets.blend")
    bpy.ops.wm.save_as_mainfile(filepath=path, compress=True)
    bpy.ops.file.make_paths_relative()
    bpy.ops.wm.save_mainfile(compress=True)
