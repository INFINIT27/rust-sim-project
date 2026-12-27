"""The shapes of the gas experiment (experiment_13), modelled in Blender.

Run inside Blender (5.3 was used): `build_all(root)` rebuilds a scene named "Gas shapes" holding one
object a shape, writes each to `assets/models/<shape>.obj` with its materials in `.mtl`, and the
scene to `assets/models/gas_shapes.blend`. See tools/blender/README.md.

Every model is in one frame: x downwind from the nose, y across, z up. Each is made of closed
shells, wound outwards, which may overlap: the app counts a point inside any of them as solid. The
sources of the published shapes are given where their numbers are; everything marked generic is of
no particular make.
"""

import math
import os

import bmesh
import bpy
import numpy as np

SCENE = "Gas shapes"

# Name: linear base colour, roughness, metallic.
MATERIALS = {
    "plain": ((0.55, 0.56, 0.58), 0.45, 0.0),
    "white_paint": ((0.80, 0.81, 0.82), 0.25, 0.0),
    "blue_paint": ((0.015, 0.07, 0.32), 0.22, 0.2),
    "black_paint": ((0.012, 0.012, 0.013), 0.35, 0.0),
    "red_paint": ((0.42, 0.02, 0.015), 0.25, 0.1),
    "silver_paint": ((0.42, 0.44, 0.47), 0.25, 0.6),
    "glass": ((0.012, 0.016, 0.022), 0.06, 0.0),
    "rubber": ((0.012, 0.012, 0.013), 0.85, 0.0),
    "alloy": ((0.55, 0.56, 0.58), 0.28, 0.9),
    "carbon": ((0.02, 0.02, 0.022), 0.4, 0.1),
    "dark": ((0.006, 0.006, 0.007), 0.8, 0.0),
    "lamp": ((0.85, 0.87, 0.9), 0.08, 0.0),
    "tail_lamp": ((0.5, 0.008, 0.006), 0.12, 0.0),
    "concrete": ((0.36, 0.35, 0.33), 0.85, 0.0),
    "asphalt": ((0.04, 0.04, 0.043), 0.9, 0.0),
    "road_line": ((0.75, 0.75, 0.70), 0.7, 0.0),
}


# ---------------------------------------------------------------------------------------------
# Solids: each function returns one closed shell, (corners, faces, a material a face)
# ---------------------------------------------------------------------------------------------


def curve(points, x):
    """A smooth curve through `points` (x, y...), never past them (Fritsch and Carlson's monotone
    cubic with harmonic-mean slopes), at `x`."""
    p = np.asarray(points, float)
    xs, ys = p[:, 0], p[:, 1:]
    h = np.diff(xs)[:, None]
    d = np.diff(ys, axis=0) / h
    m = np.zeros_like(ys)
    m[0], m[-1] = d[0], d[-1]
    for i in range(1, len(xs) - 1):
        for k in range(ys.shape[1]):
            a, b = d[i - 1, k], d[i, k]
            m[i, k] = 0.0 if a * b <= 0 else 2 * a * b / (a + b)
    i = int(np.clip(np.searchsorted(xs, x, side="right") - 1, 0, len(xs) - 2))
    t = float(np.clip((x - xs[i]) / h[i, 0], 0.0, 1.0))
    return (
        (1 + 2 * t) * (1 - t) ** 2 * ys[i]
        + t * (1 - t) ** 2 * h[i] * m[i]
        + t * t * (3 - 2 * t) * ys[i + 1]
        + t * t * (t - 1) * h[i] * m[i + 1]
    )


def eased(a, b, n):
    """`n + 1` stations from `a` to `b`, closer together at both ends."""
    return [a + (b - a) * 0.5 * (1 - math.cos(math.pi * k / n)) for k in range(n + 1)]


def loft(rings, material, caps="fan"):
    """A skin over `rings` of equally many points, its ends closed: by a fan about their middle, or
    (`zip`) by strips between a section's two sides, point k facing point n - 1 - k."""
    n = len(rings[0])
    corners = [tuple(map(float, p)) for ring in rings for p in ring]
    faces, mats = [], []
    of = material if callable(material) else (lambda ring, point: material)
    for r in range(len(rings) - 1):
        for k in range(n):
            j = (k + 1) % n
            faces.append((r * n + k, r * n + j, (r + 1) * n + j, (r + 1) * n + k))
            mats.append(of(r, k))
    for r in (0, len(rings) - 1):
        near = 0 if r == 0 else len(rings) - 2
        if caps == "zip":
            for k in range(n // 2 - 1):
                a, b = k, n - 1 - k
                quad = (r * n + a, r * n + a + 1, r * n + b - 1, r * n + b)
                faces.append(quad)
                mats.append(of(near, k))
        else:
            middle = len(corners)
            corners.append(tuple(np.mean(np.asarray(rings[r], float), axis=0)))
            for k in range(n):
                faces.append((middle, r * n + k, r * n + (k + 1) % n))
                mats.append(of(near, k))
    return corners, faces, mats


def frame(axis):
    """Two unit vectors square to `axis` and to each other."""
    a = np.asarray(axis, float) / np.linalg.norm(axis)
    helper = np.array([0.0, 0.0, 1.0]) if abs(a[2]) < 0.9 else np.array([1.0, 0.0, 0.0])
    u = np.cross(helper, a)
    u /= np.linalg.norm(u)
    return a, u, np.cross(a, u)


def revolve(profile, base, axis, material, segments=64):
    """A solid of revolution: `profile` is (along, radius) pairs, its ends capped flat."""
    a, u, v = frame(axis)
    base = np.asarray(base, float)
    rings = []
    for along, radius in profile:
        radius = max(radius, 1e-5)
        rings.append(
            [
                base
                + a * along
                + radius * (u * math.cos(t) + v * math.sin(t))
                for t in (2 * math.pi * k / segments for k in range(segments))
            ]
        )
    if callable(material):
        return loft(rings, lambda ring, _: material(ring))
    return loft(rings, material)


def hoop(outline, base, axis, material, segments=72):
    """A ring: the closed `outline` of (along, radius) pairs swept round an axis it does not meet."""
    a, u, v = frame(axis)
    base = np.asarray(base, float)
    n = len(outline)
    corners, faces = [], []
    for k in range(segments):
        t = 2 * math.pi * k / segments
        out = u * math.cos(t) + v * math.sin(t)
        corners += [tuple(map(float, base + a * h + out * q)) for h, q in outline]
        j = (k + 1) % segments
        for i in range(n):
            faces.append((k * n + i, k * n + (i + 1) % n, j * n + (i + 1) % n, j * n + i))
    return corners, faces, [material] * len(faces)


def tube(path, radius, material, segments=12):
    """A round tube along `path`."""
    path = [np.asarray(p, float) for p in path]
    rings, u = [], None
    for i, p in enumerate(path):
        along = path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]
        along = along / np.linalg.norm(along)
        if u is None:
            _, u, _ = frame(along)
        u = u - along * np.dot(u, along)
        u /= np.linalg.norm(u)
        v = np.cross(along, u)
        rings.append(
            [
                p + radius * (u * math.cos(t) + v * math.sin(t))
                for t in (2 * math.pi * k / segments for k in range(segments))
            ]
        )
    return loft(rings, material)


def ellipsoid(centre, radii, material, segments=32, rings=16):
    """An ellipsoid."""
    c, r = np.asarray(centre, float), np.asarray(radii, float)
    skin = []
    for i in range(rings + 1):
        t = math.pi * min(max(i / rings, 0.004), 0.996)
        skin.append(
            [
                c
                + r
                * np.array(
                    [
                        -math.cos(t),
                        math.sin(t) * math.cos(2 * math.pi * k / segments),
                        math.sin(t) * math.sin(2 * math.pi * k / segments),
                    ]
                )
                for k in range(segments)
            ]
        )
    return loft(skin, material)


def grid_box(xs, ys, zs, material):
    """A box whose faces are ruled at `xs`, `ys` and `zs`; `material(axis, side, u, v)` names each
    cell's, by its middle along the other two axes."""
    axes = [list(xs), list(ys), list(zs)]
    index, corners, faces, mats = {}, [], [], []

    def corner(key):
        if key not in index:
            index[key] = len(corners)
            corners.append(tuple(axes[a][key[a]] for a in range(3)))
        return index[key]

    for axis in range(3):
        b, c = (axis + 1) % 3, (axis + 2) % 3
        for side in (0, 1):
            for i in range(len(axes[b]) - 1):
                for j in range(len(axes[c]) - 1):
                    quad = []
                    for di, dj in ((0, 0), (1, 0), (1, 1), (0, 1)):
                        key = [0, 0, 0]
                        key[axis] = 0 if side == 0 else len(axes[axis]) - 1
                        key[b], key[c] = i + di, j + dj
                        quad.append(corner(tuple(key)))
                    faces.append(tuple(quad if side else reversed(quad)))
                    mats.append(
                        material(
                            axis,
                            side,
                            0.5 * (axes[b][i] + axes[b][i + 1]),
                            0.5 * (axes[c][j] + axes[c][j + 1]),
                        )
                    )
    return corners, faces, mats


def round_box(centre, half, rounding, material, arc=5, flat=1):
    """A box with rounded edges, exactly: each point of a box round it drawn in to `rounding` of the
    box within (a sphere when the rounding is half its size)."""
    half = np.asarray(half, float)
    inner = np.maximum(half - rounding, 0.0)
    rows = []
    for a in range(3):
        outer = [
            inner[a] + rounding * math.tan(math.pi / 4 * k / arc) for k in range(1, arc + 1)
        ]
        middle = (
            [0.0]
            if inner[a] == 0.0
            else [-inner[a] + 2 * inner[a] * k / flat for k in range(flat + 1)]
        )
        rows.append([-v for v in reversed(outer)] + middle + outer)
    corners, faces, mats = grid_box(*rows, lambda *_: material)
    drawn = []
    for p in corners:
        p = np.asarray(p)
        near = np.clip(p, -inner, inner)
        d = p - near
        drawn.append(tuple(np.asarray(centre) + near + rounding * d / np.linalg.norm(d)))
    return drawn, faces, mats


def turned(shell, about, axis, degrees):
    """`shell` turned about an axis (0 x, 1 y, 2 z) through a point."""
    corners, faces, mats = shell
    s, c = math.sin(math.radians(degrees)), math.cos(math.radians(degrees))
    b, d = (axis + 1) % 3, (axis + 2) % 3
    out = []
    for p in corners:
        q = [p[a] - about[a] for a in range(3)]
        q[b], q[d] = c * q[b] - s * q[d], s * q[b] + c * q[d]
        out.append(tuple(q[a] + about[a] for a in range(3)))
    return out, faces, mats


def mirrored(shells):
    """The shells, and each again across y = 0."""
    twins = []
    for corners, faces, mats in shells:
        twins.append(
            ([(x, -y, z) for x, y, z in corners], [tuple(reversed(f)) for f in faces], mats)
        )
    return list(shells) + twins


def spread(outline, points):
    """Angles that walk the closed curve `outline(angle)` in `points` even strides."""
    fine = [2 * math.pi * k / 4096 for k in range(4097)]
    at = np.array([outline(t) for t in fine])
    walked = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(at, axis=0), axis=1))])
    return [float(np.interp(walked[-1] * k / points, walked, fine)) for k in range(points)]


def section(half_width, low, high, widest, top, bottom, angles):
    """A smooth closed section (y, z): superellipses above and below its widest height."""
    middle = low + widest * (high - low)
    out = []
    for t in angles:
        c, s = math.cos(t), math.sin(t)
        n = top if s >= 0 else bottom
        y = half_width * math.copysign(abs(c) ** (2 / n), c)
        z = middle + (high - middle if s >= 0 else middle - low) * math.copysign(
            abs(s) ** (2 / n), s
        )
        out.append((y, z))
    return out


def hull(controls, stations, material, top=2.6, bottom=4.0, widest=0.5, points=64, offset=0.0):
    """A body skinned over smooth sections: `controls` are (x, half width, low, high) or, with a
    fifth value, (…, y of its middle)."""
    rings = []
    typical = curve(controls, stations[len(stations) // 2])
    angles = spread(
        lambda t: section(typical[0], typical[1], typical[2], widest, top, bottom, [t])[0], points)
    for x in stations:
        v = curve(controls, x)
        y0 = offset + (v[3] if len(v) > 3 else 0.0)
        rings.append(
            [(x, y0 + y, z) for y, z in section(v[0], v[1], v[2], widest, top, bottom, angles)]
        )
    mat = material
    if callable(material):
        mat = lambda ring, k: material(
            0.5 * (stations[ring] + stations[min(ring + 1, len(stations) - 1)]),
            0.5 * (angles[k] + (angles[k + 1] if k + 1 < points else 2 * math.pi)),
        )
    return loft(rings, mat)


# ---------------------------------------------------------------------------------------------
# Wings: NACA four-digit sections (E. N. Jacobs, K. E. Ward and R. M. Pinkerton, NACA Report 460,
# 1933, p. 4), as src/fluid/gas_shapes.rs has them
# ---------------------------------------------------------------------------------------------


def naca_half(thickness, x):
    return (
        thickness
        / 0.20
        * (0.29690 * math.sqrt(x) - 0.126 * x - 0.3516 * x**2 + 0.2843 * x**3 - 0.1015 * x**4)
    )


def aerofoil(thickness, points=40):
    """A symmetric section (x, z) in chords, trailing edge round to trailing edge; one thicker than
    0.4 blends towards a circle (a blade's root)."""
    w = min(max((thickness - 0.40) / 0.60, 0.0), 1.0)
    w = w * w * (3 - 2 * w)
    side = []
    for k in range(points):
        # From the trailing edge to near the nose, closer together at both ends.
        x = 0.5 * (1 + math.cos(math.pi * k / (points - 0.5)))
        foil = naca_half(min(thickness, 0.40), x)
        circle = math.sqrt(max(x - x * x, 0.0))
        side.append((x, (1 - w) * foil + w * circle))
    if side[0][1] < 1e-6:
        side[0] = (side[0][0], 1e-4)
    return side + [(x, -z) for x, z in reversed(side)]


def panel(stations, place, material, points=40):
    """A wing panel over `stations` (span, leading edge, rise, chord, thickness, twist in degrees
    nose up), each section put in the world by `place(along, span, rise)`."""
    rings = []
    for span, lead, rise, chord, thickness, twist in stations:
        s, c = math.sin(math.radians(twist)), math.cos(math.radians(twist))
        rings.append(
            [
                place(lead + chord * (x * c + z * s), span, rise + chord * (z * c - x * s))
                for x, z in aerofoil(thickness, points)
            ]
        )
    return loft(rings, material, caps="zip")


def rounded_tip(stations, reach, steps=6):
    """`stations` with the last one rounded off over `reach` of span, its span kept."""
    span, lead, rise, chord, thickness, twist = stations[-1]
    before = stations[-2]
    f = (span - reach - before[0]) / (span - before[0])
    root = tuple(b + f * (t - b) for b, t in zip(before, stations[-1]))
    out = list(stations[:-1])
    for k in range(steps + 1):
        a = math.pi / 2 * k / steps
        shrink = max(math.cos(a), 0.12)
        along = math.sin(a)
        c = (root[3] + along * (chord - root[3])) * shrink
        lead_k = root[1] + along * (lead - root[1])
        whole = root[3] + along * (chord - root[3])
        out.append(
            (
                span - reach + reach * along,
                lead_k + 0.6 * (whole - c),
                root[2] + along * (rise - root[2]),
                c,
                thickness,
                twist,
            )
        )
    return out


# ---------------------------------------------------------------------------------------------
# The exact shapes: the solver has their formulas; these are the same surfaces, size 1
# ---------------------------------------------------------------------------------------------

BLOCK_ROUNDING = 0.1  # projects::fluids::gas has the same


def cylinder():
    """A cylinder of diameter 1 along z, 1 high; the app stretches it to its box."""
    return [revolve([(-0.5, 0.5), (0.5, 0.5)], (0, 0, 0), (0, 0, 1), "plain", 256)]


def sphere():
    """A ball of diameter 1."""
    return [round_box((0, 0, 0), (0.5,) * 3, 0.5, "plain", arc=20)]


def block():
    """A cube of side 1 with rounded edges."""
    return [round_box((0, 0, 0), (0.5,) * 3, BLOCK_ROUNDING, "plain", arc=12)]


def wing():
    """A NACA 0012 of chord 1 and span 1, its leading edge on the y axis. The app gives it its
    section, span and angle."""
    ends = [(-0.5, 0, 0, 1, 0.12, 0), (0.5, 0, 0, 1, 0.12, 0)]
    return [panel(ends, lambda a, s, r: (a, s, r), "white_paint", points=96)]


def building():
    """The CAARC tall building, 30 x 45 x 180 m (A. De Alwis et al., arXiv:2202.02795, section 3.1),
    a height of 1: a sharp plain prism. Its windows are painted on, flush."""
    deep, wide = 30 / 180, 45 / 180

    def ruled(length, bays, share):
        at = [-0.5 * length]
        for k in range(bays):
            left = -0.5 * length + length * k / bays
            step = length / bays
            at += [left + step * (0.5 - 0.5 * share), left + step * (0.5 + 0.5 * share)]
        return at + [0.5 * length]

    floors = 45
    zs = [0.0]
    for k in range(floors):
        zs += [(k + 0.28) / floors, (k + 0.88) / floors]
    zs.append(1.0)

    def glazed(v, length, bays, share):
        f = ((v / length + 0.5) * bays) % 1.0
        return abs(f - 0.5) < 0.5 * share

    def material(axis, side, u, v):
        if axis == 2:
            return "concrete"
        # The other two axes, in turn: (y, z) on the x faces, (z, x) on the y faces.
        across, z = (u, v) if axis == 0 else (v, u)
        length, bays = (wide, 15) if axis == 0 else (deep, 10)
        f = (z * floors) % 1.0
        window = 0.28 < f < 0.88 and glazed(across, length, bays, 0.78)
        return "glass" if window else "concrete"

    return [grid_box(ruled(deep, 10, 0.78), ruled(wide, 15, 0.78), zs, material)]


def bridge():
    """The BARC bridge deck (A. Chiarini and M. Quadrio, arXiv:2105.00910, Table 1, after Bruno et
    al. 2014): a sharp 5:1 rectangle, 1 deep; stood on end, as the box holds it. Its road is painted
    on one side."""
    xs = [-2.5, -2.3, -2.26, -0.03, 0.03, 2.26, 2.3, 2.5]
    zs = [-0.5 + k / 8 for k in range(9)]

    def material(axis, side, u, v):
        # The side the app first looks at.
        if axis != 1 or side == 1:
            return "concrete"
        z, x = u, v
        if abs(x) > 2.3:
            return "concrete"
        if abs(x) > 2.26 or (abs(x) < 0.03 and int((z + 0.5) * 8) % 2 == 0):
            return "road_line"
        return "asphalt"

    return [grid_box(xs, [-0.5, 0.5], zs, material)]


# ---------------------------------------------------------------------------------------------
# Ahmed's body, metres
# ---------------------------------------------------------------------------------------------


def car():
    """Ahmed's body with a 25 degree slant (S. R. Ahmed, G. Ramm and G. Faltin, SAE Technical Paper
    840300, 1984), its proportions from ERCOFTAC's QNET-CFD wiki, case AC1-05, "Description": 1.044
    m long, 0.389 wide, 0.288 high, 50 mm above the ground on stilts 30 mm across, a slant 222 mm
    long, the front's curvature centred 100 mm in from the front and from the upper, lower and side
    faces, sharp edges at the back. The wiki does not say where the stilts stand: their places here
    are ours. The app moves the slant's two edges to give any other angle."""
    length, wide, high, under, r = 1.044, 0.389, 0.288, 0.050, 0.100
    slant, angle = 0.222, math.radians(25)
    start = length - slant * math.cos(angle)
    side, up = 20, 14

    def ring(x, half, low, top):
        lo = [(-half + 2 * half * k / side, low) for k in range(side)]
        rt = [(half, low + (top - low) * k / up) for k in range(up)]
        hi = [(half - 2 * half * k / side, top) for k in range(side)]
        lf = [(-half, top - (top - low) * k / up) for k in range(up)]
        return [(x, y, z) for y, z in lo + rt + hi + lf]

    rings = []
    for k in range(25):
        a = math.pi / 2 * k / 24
        x, s = r * (1 - math.cos(a)), r * math.sin(a)
        rings.append(ring(x, wide / 2 - r + s, under + r - s, under + high - r + s))
    rings.append(ring(start, wide / 2, under, under + high))
    rings.append(ring(length, wide / 2, under, under + high - slant * math.sin(angle)))
    stilts = [
        revolve([(0, 0.015), (0.08, 0.015)], (x, 0.1635, 0), (0, 0, 1), "alloy", 24)
        for x in (0.202, 0.672)
    ]
    return [loft(rings, "silver_paint")] + mirrored(stilts)


# ---------------------------------------------------------------------------------------------
# The rocket: the Saturn V with Apollo, inches
# ---------------------------------------------------------------------------------------------

# C. Barret, "Review of Our National Heritage of Launch Vehicles Using Aerodynamic Surfaces and
# Current Use of These by Other Nations", NASA TP-3615, 1996, which reprints the sheets of MSFC's
# Saturn V Air Load Manual: Figure 44 (sheet 1.7011, 1964, SA-501: stations, diameters, cone
# angles), 42 (1.9101: the fin), 46 (1.9201: the engine shroud), 43 (the base). Stations are inches
# forward of the vehicle's datum; Figure 44's are faint in the scan, and were read with the lengths
# printed beside them, in calibres of 396 in, which they agree with to 1 in. Tip to nozzle exits
# they make 363.0 ft; NASA SP-4029's table gives 363.013 ft.
SATURN_TIP = 4240.6
SATURN_EXIT = -115.494
# Station, radius of the stack from the command module down: its cone (33 degrees), the service
# module, the adapter (8 deg 44 min), the instrument unit, the S-IVB, its interstage (16 deg 44 min),
# the S-II and the S-IC.
SATURN_CONE_TIP = 3890.278
SATURN_CONE_FOOT = 3776.0
SATURN_COMMAND = 3749.565
SATURN_SERVICE = 3603.6
SATURN_ADAPTER = 3258.556
SATURN_UNIT = 3222.555
SATURN_THIRD = 2746.5
SATURN_SECOND = 2519.0
SATURN_FIRST = 1541.0
SATURN_BASE = 112.0  # Figure 43, scaled off
# The escape motor's radius (0.066 calibres), and its skirt's (SP-4029: 4.000 ft across).
ESCAPE_MOTOR, ESCAPE_SKIRT = 0.5 * 0.066 * 396, 24.0
# The engines' circle and exits: R. A. Wasko, NASA TN D-3612, 1966, Figure 5, a 1/45 model: 8.09 in
# across the circle, 3.11 in across an exit (its shroud, 2.22 in, is Figure 46's 0.2526 calibres).
F1_CIRCLE, F1_EXIT = 0.5 * 8.09 * 45, 0.5 * 3.11 * 45


def saturn_panel(angle):
    """Whether the paint is black `angle` round from a fin: four black panels, four white, 45
    degrees each (TP-3615, Figure 18)."""
    return math.floor(angle / (math.pi / 4) + 1e-6) % 2 == 1


def rocket():
    """The Saturn V. Published: every station and diameter of the stack, the escape motor, shrouds,
    fins, engine positions and exits. Scaled off the same report's figures: the paint's bands, the
    escape tower, the tunnels and fairings along the sides. Generic: the service module's thrusters
    and the engines' contours between throat and exit."""
    at = lambda station: SATURN_TIP - station
    x = (1.0, 0.0, 0.0)
    around = lambda k, n: 2 * math.pi * k / n

    # The stack: station, radius, the paint from there down (panels: black and white by turns).
    cone = math.tan(math.radians(33))
    foot = 0.5 * 0.389 * 396
    stack = [
        (SATURN_CONE_TIP, 0.5, "white_paint"),
        (SATURN_CONE_TIP - 1.0, foot - cone * (SATURN_CONE_TIP - 1.0 - SATURN_CONE_FOOT), "white_paint"),
        (SATURN_CONE_FOOT, foot, "white_paint"),
        (SATURN_COMMAND, foot, "silver_paint"),
        (SATURN_SERVICE, foot, "white_paint"),
        (SATURN_ADAPTER, 130.0, "black_paint"),
        (SATURN_UNIT, 130.0, "black_paint"),
        (3122.0, 130.0, "white_paint"),
        (2851.0, 130.0, "black_paint"),
        (SATURN_THIRD, 130.0, "black_paint"),
        (2651.0, 130.0 + 68.0 * (SATURN_THIRD - 2651.0) / (SATURN_THIRD - SATURN_SECOND), "panels"),
        (SATURN_SECOND, 198.0, "white_paint"),
        (1835.0, 198.0, "black_paint"),
        (1755.0, 198.0, "panels"),
        (1408.0, 198.0, "white_paint"),
        (905.0, 198.0, "black_paint"),
        (833.0, 198.0, "panels"),
        (SATURN_BASE, 198.0, "dark"),
        (SATURN_BASE - 0.5, 1.0, "dark"),
    ]
    n = 96
    rings = [
        [(at(s), r * math.cos(around(k, n)), r * math.sin(around(k, n))) for k in range(n)]
        for s, r, _ in stack
    ]

    def paint(ring, k):
        name = stack[ring][2]
        if name != "panels":
            return name
        return "black_paint" if saturn_panel(around(k + 0.5, n)) else "white_paint"

    parts = [loft(rings, paint)]

    # The escape system: a 15 degree nose, the motor, its skirt, four nozzles, the tower.
    nose = ESCAPE_MOTOR / math.tan(math.radians(15))
    parts.append(revolve(
        [(0, 0.3), (nose, ESCAPE_MOTOR), (at(3986), ESCAPE_MOTOR), (at(3968), ESCAPE_SKIRT),
         (at(3962), ESCAPE_SKIRT), (at(3962) + 0.5, 1.0)],
        (0, 0, 0), x, "white_paint", 48))
    top, foot_of_tower = (at(3964), 17.0), (at(3846), 30.0)
    leg = lambda k, f: (
        top[0] + f * (foot_of_tower[0] - top[0]),
        (top[1] + f * (foot_of_tower[1] - top[1])) * math.cos(math.pi / 4 + math.pi / 2 * k),
        (top[1] + f * (foot_of_tower[1] - top[1])) * math.sin(math.pi / 4 + math.pi / 2 * k),
    )
    for k in range(4):
        parts.append(tube([leg(k, 0), leg(k, 1)], 1.8, "white_paint", 8))
        for f, g in ((0.0, 0.45), (0.45, 0.0), (0.45, 0.9), (0.9, 0.45)):
            parts.append(tube([leg(k, f), leg(k + 1, g)], 1.1, "white_paint", 8))
        parts.append(tube([leg(k, 0.45), leg(k + 1, 0.45)], 1.1, "white_paint", 8))
        a = math.pi / 2 * k
        c, s = math.cos(a), math.sin(a)
        parts.append(revolve(
            [(0, 3.0), (20, 7.0), (20.5, 0.5)], (at(3990), 13 * c, 13 * s),
            (math.cos(0.6), math.sin(0.6) * c, math.sin(0.6) * s), "alloy", 24))

    def along(first, last, radius, high, wide, angle, name):
        """A rounded fairing down the side, `high` proud of `radius`, `angle` degrees round."""
        half = (0.5 * (first - last), 0.5 * high + 3.0, 0.5 * wide)
        box = round_box((at(0.5 * (first + last)), radius + 0.5 * high - 3.0, 0), half,
                        0.45 * min(half), name)
        return turned(box, (0, 0, 0), 0, angle)

    # The service module's thruster quads.
    for k in range(4):
        parts.append(along(3712, 3690, foot, 6, 18, 45 + 90 * k, "alloy"))
    # The S-IVB: its tunnel, its two attitude-control modules.
    parts.append(along(3158, 2766, 130, 6, 14, 22, "white_paint"))
    parts += [along(2851, 2750, 130, 20, 40, a, "white_paint") for a in (67, 247)]
    # The S-II: five hydrogen lines, eight ullage rockets.
    parts += [along(1962, 1777, 198, 12, 20, 8 + 72 * k, "white_paint") for k in range(5)]
    parts += [along(1689, 1580, 198, 14, 16, 22.5 + 45 * k, "white_paint") for k in range(8)]
    # The S-IC: its two tunnels, 11 deg 15 min from the midway between fins, opposite each other.
    parts += [along(1530, 200, 198, 10, 24, a, "white_paint") for a in (56.25, 236.25)]

    # The base, four times over: a shroud, half of a 15 degree cone about the engine's axis, solid
    # to the base and a shell past it; a fin on it; an engine.
    slope = math.tan(math.radians(15))
    apex, start, end = 421.808, 362.096, 48.5
    middle = 0.4596 * 396
    m = 48

    def lip(station, radius, side):
        return [
            (at(station), middle + radius * math.sin(math.pi * k / m) * side,
             -radius * math.cos(math.pi * k / m))
            for k in range(m + 1)
        ]

    def shroud_paint(quarter):
        def name(ring, k):
            if k >= m:
                return "dark"
            half = -1 if k < m // 2 else 1
            return "black_paint" if saturn_panel(quarter * math.pi / 2 + 0.1 * half) else "white_paint"
        return name

    def fin_ring(r):
        """The fin's section at `r` from the vehicle's axis: a 10 degree wedge back to its spar,
        then nearly parallel to a blunt edge."""
        tip = 0.95 * 396
        lead = 136.277 + (tip - r) * math.tan(math.radians(30))
        spar, trail = 81.277 + 0.0877 * 396, 81.277
        thick = 0.5 * (0.0101 * 396) + (tip - r) * math.tan(math.radians(2 + 53 / 60 + 29 / 3600))
        back = thick * 0.0364 / 0.0388
        return [(at(lead), r, 0), (at(spar), r, thick), (at(trail), r, back), (at(trail), r, -back),
                (at(spar), r, -thick)]

    def engine(y, z):
        chamber = revolve(
            [(at(SATURN_BASE) - 2, 20), (at(60), 20), (at(48), 15), (at(40), 15.5), (at(39), 1)],
            (0, y, z), x, "alloy", 40)
        out = [(at(45) + t * (45 - SATURN_EXIT), 15 + (F1_EXIT - 15) * t**0.62)
               for t in (k / 20 for k in range(21))]
        back = [(a, r - 3.0) for a, r in reversed(out[2:])]
        bell = revolve([(at(45), 1)] + out + back + [(back[-1][0], 1)], (0, y, z), x,
                       lambda i: "alloy" if i < 22 else "dark", 64)
        # The turbine's exhaust, let in round the bell halfway down.
        r = 15 + (F1_EXIT - 15) * 0.5**0.62
        ring = hoop([(at(-35) - 9, r - 6), (at(-35) - 7, r + 4), (at(-35) + 7, r + 6),
                     (at(-35) + 9, r - 2)], (0, y, z), x, "alloy", 64)
        return [chamber, bell, ring]

    for q in range(4):
        cone_rings = [lip(s, slope * (apex - s), 1) for s in (start, 216.687, SATURN_BASE - 1)]
        shell_rings = [
            lip(s, slope * (apex - s), 1) + list(reversed(lip(s, slope * (apex - s) - 4.0, 1)))
            for s in (SATURN_BASE + 2, end)
        ]
        made = [
            loft(cone_rings, shroud_paint(q)),
            loft(shell_rings, shroud_paint(q), "zip"),
            loft([fin_ring(r) for r in (215.0, 0.95 * 396)], "alloy"),
        ] + engine(F1_CIRCLE, 0)
        # The two scoops that turn air into the base, either side of each shroud.
        made += [
            turned(round_box((at(104), 212, 0), (13, 13, 20), 2, "alloy"), (0, 0, 0), 0, a)
            for a in (36, 54)
        ]
        parts += [turned(p, (0, 0, 0), 0, 90 * q) for p in made]
    return parts + engine(0, 0)


# ---------------------------------------------------------------------------------------------
# The airliner, inches: the CRM's wing, the rest generic
# ---------------------------------------------------------------------------------------------

# J. C. Vassberg, M. A. DeHaan, S. M. Rivers and R. A. Wahls, "Development of a Common Research
# Model for Applied CFD Validation Studies", AIAA 2008-6919, Table 2, p. 5: yle, xle, zle, chord,
# t/c, twist. Its sections are symmetric NACA ones of the table's thickness: the paper gives the
# supercritical sections' camber only as a figure.
CRM_WING = [
    (0.000, 904.294, 174.126, 536.181, 0.1542, 6.7166),
    (115.675, 989.505, 175.722, 468.511, 0.1380, 4.4402),
    (173.513, 1032.133, 176.834, 434.674, 0.1280, 3.6063),
    (231.351, 1076.030, 177.361, 400.835, 0.1198, 3.0131),
    (289.188, 1120.128, 177.912, 366.996, 0.1137, 2.2419),
    (347.026, 1164.153, 178.886, 333.157, 0.1092, 1.5252),
    (404.864, 1208.203, 180.359, 299.317, 0.1060, 0.9379),
    (427.999, 1225.820, 181.071, 285.782, 0.1052, 0.7635),
    (462.701, 1252.246, 182.289, 277.288, 0.1038, 0.4285),
    (520.539, 1296.289, 184.904, 263.130, 0.1019, -0.2621),
    (578.377, 1340.329, 188.389, 248.973, 0.1000, -0.6782),
    (636.214, 1384.375, 192.736, 234.816, 0.0988, -0.9436),
    (694.052, 1428.416, 197.689, 220.658, 0.0978, -1.2067),
    (751.890, 1472.458, 203.294, 206.501, 0.0970, -1.4526),
    (809.727, 1516.504, 209.794, 192.344, 0.0962, -1.6350),
    (867.565, 1560.544, 217.084, 178.186, 0.0958, -1.8158),
    (925.402, 1604.576, 225.188, 164.029, 0.0955, -2.0301),
    (983.240, 1648.616, 234.082, 149.872, 0.0953, -2.2772),
    (1041.078, 1692.659, 243.635, 135.714, 0.0952, -2.5773),
    (1098.915, 1736.701, 253.691, 121.557, 0.0951, -3.1248),
    (1156.753, 1780.737, 263.827, 107.400, 0.0950, -3.7500),
]


def airliner():
    axis = 250.0
    # (x, half width, low, high): a drooped nose, a round barrel, an upswept tail.
    controls = [
        (0, 3, 225, 231), (8, 22, 205, 252), (30, 44, 185, 274), (80, 72, 162, 306),
        (150, 96, 144, 342), (240, 113, 134, 363), (340, 120, 130, 370), (1600, 120, 130, 370),
        (1800, 112, 146, 369), (2000, 88, 190, 364), (2200, 52, 248, 352), (2340, 24, 292, 336),
        (2400, 9, 308, 326),
    ]
    stations = eased(0, 340, 40) + [340 + 1260 * k / 210 for k in range(1, 211)]
    stations += [1600 + 800 * k / 50 for k in range(1, 51)]

    def skin(x, t):
        up, side = math.sin(t), abs(math.cos(t))
        if 88 < x < 160 and 0.36 < up < 0.80 and abs(x - 124) > 4:
            return "glass"
        # A row of cabin windows, one bay glazed in three.
        if 400 < x < 1594 and 0.17 < up < 0.30 and side > 0.5 and int((x - 340) / 6) % 3 == 0:
            return "glass"
        if up < -0.55:
            return "silver_paint"
        return "white_paint"

    fuselage = hull(controls, stations, skin, top=2.0, bottom=2.0, points=96)
    fairing = hull(
        [(840, 20, 150, 170), (900, 90, 122, 200), (1000, 136, 108, 215), (1350, 138, 106, 210),
         (1500, 100, 120, 200), (1620, 20, 150, 170)],
        eased(840, 1620, 40), "silver_paint", top=2.2, bottom=2.4, points=48)
    right = lambda a, s, r: (a, s, r)
    fine = []
    for a, b in zip(CRM_WING, CRM_WING[1:]):
        fine += [tuple(p + (q - p) * k / 2 for p, q in zip(a, b)) for k in range(2)]
    wing = panel(rounded_tip(fine + [CRM_WING[-1]], 14), right, "silver_paint", 36)
    tail = panel(
        rounded_tip([(0, 1990, 285, 330, 0.10, 0), (430, 2250, 325, 120, 0.10, 0)], 16),
        right, "white_paint", 28)
    fin = panel(
        rounded_tip([(330, 1930, 0, 420, 0.10, 0), (765, 2270, 0, 150, 0.10, 0)], 18),
        lambda a, s, r: (a, r, s), "blue_paint", 28)
    # The nacelle, hollow at the front to its fan and at the back to its core.
    ny, nz = 382.0, 90.0
    # From the fan's hub forward out of the inlet, round the lip, back along the cowl, in at the
    # nozzle and along the core to its plug.
    outline = [(885, 2), (885, 50)] + [
        (860, 51), (838, 52), (826, 54.5), (820, 58), (823, 62), (834, 65.5), (860, 69.5),
        (900, 72), (960, 72), (1020, 69), (1070, 63), (1095, 58.5), (1095, 55.5), (1060, 54),
        (1060, 40), (1110, 36), (1150, 28), (1152, 24), (1175, 14), (1200, 1),
    ]

    def cowl(i):
        if i == 0:
            return "carbon"
        if i < 4 or i in (14, 15):
            return "dark"
        if i < 8:
            return "alloy"
        return "white_paint" if i < 14 else "alloy"

    nacelle = revolve(outline, (0, ny, nz), (1, 0, 0), cowl, 64)
    spinner = revolve(
        [(850, 0.5), (856, 6), (868, 11), (886, 15)], (0, ny, nz), (1, 0, 0), "alloy", 32)
    blades = []
    for k in range(18):
        a = 2 * math.pi * k / 18
        c, s = math.cos(a), math.sin(a)
        blades.append(
            panel(
                [(12, 874, -4, 13, 0.08, -40), (50.5, 872, -7, 17, 0.05, -58)],
                lambda x, q, t, c=c, s=s: (x, ny + q * c - t * s, nz + q * s + t * c), "alloy", 6)
        )
    pylon = panel(
        [(140, 880, 0, 300, 0.055, 0), (162, 935, 0, 290, 0.055, 0), (186, 1040, 0, 230, 0.06, 0)],
        lambda a, s, r: (a, ny + r, s), "white_paint", 20)
    cone = revolve([(2385, 8), (2404, 5)], (0, 0, 317), (1, 0, 0), "dark", 24)
    return [fuselage, fairing, fin, cone] + mirrored(
        [wing, tail, nacelle, spinner, pylon] + blades)


# ---------------------------------------------------------------------------------------------
# Wheels
# ---------------------------------------------------------------------------------------------


def wheel(x, y, radius, half, rim, spokes, outward=1):
    """A tyre with rounded shoulders and a bulging wall, a dished rim, and spokes on its outside."""
    z = radius
    base, axis = (x, y, z), (0, outward, 0)
    tyre = [(-0.80 * half, rim * 0.93), (-0.94 * half, rim), (-half, 0.5 * (rim + radius))]
    for k in range(9):
        a = math.pi / 2 * k / 8
        s = 0.22 * half
        tyre.append((-0.96 * half + s * (1 - math.cos(a)), radius - s + s * math.sin(a)))
    tyre = tyre + [(-h, q) for h, q in reversed(tyre)]
    shells = [hoop(tyre, base, axis, "rubber", 72)]
    barrel = [(-0.75 * half, 0.02), (-0.75 * half, rim), (0.86 * half, rim), (0.92 * half, 0.97 * rim),
              (0.86 * half, 0.90 * rim), (0.25 * half, 0.86 * rim), (0.22 * half, 0.02)]
    shells.append(revolve(barrel, base, axis, lambda i: "dark" if i in (4, 5) else "alloy", 72))
    shells.append(
        revolve([(0.1 * half, 0.24 * rim), (0.66 * half, 0.22 * rim), (0.72 * half, 0.15 * rim),
                 (0.72 * half, 0.01)], base, axis, "alloy", 32))
    for k in range(spokes):
        a = 2 * math.pi * k / spokes
        spoke = round_box(
            (0.55 * rim, 0, 0), (0.42 * rim, 0.13 * half, 0.055 * rim), 0.02 * rim, "alloy", arc=2)
        corners = []
        for u, v, w in spoke[0]:
            q = (u * math.cos(a) - w * math.sin(a), u * math.sin(a) + w * math.cos(a))
            corners.append((x + q[0], y + outward * (0.60 * half + v), z + q[1]))
        shells.append((corners, spoke[1], spoke[2]))
    return shells


# ---------------------------------------------------------------------------------------------
# The saloon, generic, metres
# ---------------------------------------------------------------------------------------------

# The DrivAer notchback's wheelbase (AutoCFD5 Case 2's introduction, Ford's slides: 2.7862 m, and a
# frontal area of 2.17 m2, which a test holds this car's to). Its shape is generic.
SEDAN_WHEELBASE = 2.7862
SEDAN_LENGTH = SEDAN_WHEELBASE / 0.60


def sedan():
    length = SEDAN_LENGTH
    front, rear = 0.92, 0.92 + SEDAN_WHEELBASE
    tyre, y_wheel = 0.325, 0.775
    lower = [
        (0.0, 0.56, 0.30, 0.50), (0.03, 0.66, 0.25, 0.58), (0.12, 0.76, 0.205, 0.665),
        (0.35, 0.845, 0.18, 0.745), (0.8, 0.893, 0.17, 0.83), (1.35, 0.905, 0.165, 0.905),
        (1.7, 0.905, 0.165, 0.93), (3.3, 0.905, 0.17, 0.965), (3.95, 0.89, 0.19, 0.99),
        (4.3, 0.855, 0.24, 1.0), (4.5, 0.80, 0.30, 0.985), (4.60, 0.735, 0.36, 0.93),
        (length, 0.64, 0.44, 0.80),
    ]
    body = hull(lower, eased(0, 0.8, 34) + [0.8 + (3.9 - 0.8) * k / 70 for k in range(1, 71)]
                + [3.9 + (length - 3.9) * math.sin(math.pi / 2 * k / 34) for k in range(1, 35)],
                "blue_paint", top=3.4, bottom=5.0, widest=0.60, points=112)
    cut = []
    for x in (front, rear):
        for side in (1, -1):
            cut.append(revolve([(0.60, 0.375), (1.2, 0.375)], (x, 0, tyre + 0.01), (0, side, 0),
                               "dark", 72))
    body = carved(body, cut)
    # The cabin, skinned over plans that lean in as they rise: (height, windscreen's foot, rear
    # window's foot, half width).
    plan = [
        (0.86, 1.36, 4.07, 0.83), (0.93, 1.47, 3.98, 0.815), (1.05, 1.68, 3.83, 0.775),
        (1.20, 1.955, 3.60, 0.70), (1.32, 2.20, 3.37, 0.635), (1.38, 2.37, 3.22, 0.585),
        (1.415, 2.55, 3.05, 0.50), (1.435, 2.80, 2.90, 0.22),
    ]
    heights = [0.86 + (1.38 - 0.86) * k / 26 for k in range(27)]
    heights += [1.38 + 0.055 * math.sin(math.pi / 2 * k / 12) for k in range(1, 13)]
    around = 200

    def bowed(t):
        # Its two ends bow out: rounder in front and behind than at the corners.
        c, s = math.cos(t), math.sin(t)
        return math.copysign(abs(c) ** 0.42, c), math.copysign(abs(s) ** 0.55, s)

    typical = curve(plan, 1.15)
    walk = spread(
        lambda t: (0.5 * (typical[1] - typical[0]) * bowed(t)[0], typical[2] * bowed(t)[1]), around)
    rings = []
    for z in heights:
        x0, x1, w = curve(plan, z)
        rings.append([(0.5 * (x0 + x1) + 0.5 * (x1 - x0) * bowed(t)[0], w * bowed(t)[1], z)
                      for t in walk])

    def cabin(ring, k):
        z = heights[ring]
        if not 0.945 < z < 1.335:
            return "blue_paint"
        # By the place round the cabin alone, so every pillar runs clean from belt to roof.
        t = 0.5 * (walk[k] + (walk[k + 1] if k + 1 < around else 2 * math.pi))
        u, v = bowed(t)
        if abs(v) < 0.84:
            return "glass"
        if -0.80 < u < 0.74 and abs(v) > 0.9:
            return "carbon" if abs(u - 0.02) < 0.035 else "glass"
        return "blue_paint"

    parts = [body, loft(rings, cabin)]
    # The floor pan between the wheels, which closes the arches off.
    parts.append(round_box((2.32, 0, 0.36), (1.95, 0.60, 0.17), 0.05, "dark", flat=2))
    parts.append(round_box((0.035, 0, 0.36), (0.05, 0.40, 0.065), 0.03, "dark", flat=2))
    parts.append(round_box((0.05, 0, 0.545), (0.055, 0.27, 0.028), 0.02, "dark", flat=2))
    parts.append(round_box((length - 0.03, 0, 0.62), (0.045, 0.26, 0.055), 0.01, "white_paint"))
    parts.append(round_box((length - 0.09, 0, 0.36), (0.09, 0.56, 0.06), 0.03, "dark", flat=2))
    sides = []
    sides += wheel(front, y_wheel, tyre, 0.108, 0.225, 10)
    sides += wheel(rear, y_wheel, tyre, 0.108, 0.225, 10)
    sides.append(turned(ellipsoid((0.17, 0.60, 0.625), (0.17, 0.13, 0.05), "lamp"),
                        (0.17, 0.60, 0.625), 2, 28))
    sides.append(turned(ellipsoid((length - 0.12, 0.62, 0.83), (0.12, 0.16, 0.055), "tail_lamp"),
                        (length - 0.12, 0.62, 0.83), 2, -24))
    sides.append(ellipsoid((1.86, 0.965, 1.0), (0.075, 0.095, 0.065), "blue_paint", 24, 14))
    sides.append(round_box((1.925, 0.965, 1.0), (0.012, 0.075, 0.047), 0.01, "glass", arc=3))
    sides.append(tube([(1.85, 0.76, 0.93), (1.86, 0.90, 0.97)], 0.018, "carbon"))
    for x in (2.55, 3.45):
        sides.append(round_box((x, 0.905, 0.80), (0.10, 0.018, 0.013), 0.01, "silver_paint", arc=3))
    sides.append(round_box((2.31, 0.835, 0.215), (0.93, 0.055, 0.055), 0.03, "carbon", arc=3))
    sides.append(tube([(length - 0.20, 0.45, 0.31), (length - 0.02, 0.45, 0.31)], 0.035, "alloy", 20))
    return parts + mirrored(sides)


# ---------------------------------------------------------------------------------------------
# The open-wheel racing car, generic, of no team's design, metres
# ---------------------------------------------------------------------------------------------


def racecar():
    front, rear = 0.90, 4.10
    tub = [
        (0.10, 0.055, 0.17, 0.235), (0.16, 0.085, 0.155, 0.27), (0.6, 0.12, 0.17, 0.37),
        (1.1, 0.17, 0.15, 0.49), (1.6, 0.25, 0.09, 0.60), (2.0, 0.33, 0.06, 0.665),
        (2.4, 0.345, 0.055, 0.665), (2.9, 0.33, 0.055, 0.62), (3.3, 0.25, 0.06, 0.52),
    ]

    def livery(x, t):
        if x < 0.42:
            return "red_paint"
        return "white_paint" if math.sin(t) > 0.55 else "blue_paint"

    body = hull(tub, eased(0.10, 3.3, 110), livery, top=3.0, bottom=4.0, points=80)
    opening = ellipsoid((2.10, 0, 0.72), (0.46, 0.235, 0.36), "dark", 48, 24)
    body = carved(body, [opening])
    cover = hull(
        [(2.56, 0.10, 0.70, 0.93), (2.66, 0.14, 0.50, 0.965), (3.0, 0.20, 0.32, 0.93),
         (3.5, 0.17, 0.24, 0.78), (4.0, 0.10, 0.22, 0.56), (4.4, 0.06, 0.24, 0.42),
         (4.62, 0.03, 0.28, 0.36)],
        eased(2.56, 4.62, 70), lambda x, t: "white_paint" if math.sin(t) > 0.8 else "blue_paint",
        top=2.0, bottom=2.6, points=56)
    parts = [body, cover]
    parts.append(ellipsoid((2.565, 0, 0.84), (0.02, 0.075, 0.075), "dark", 24, 12))
    # The shark's fin of the cover, thin.
    parts.append(panel([(0.60, 3.0, 0, 1.35, 0.018, 0), (0.88, 3.05, 0, 0.95, 0.018, 0)],
                       lambda a, s, r: (a, r, s), "blue_paint", 14))
    # The driver's helmet and the head restraint; the halo.
    parts.append(ellipsoid((2.24, 0, 0.77), (0.145, 0.12, 0.135), "red_paint", 40, 24))
    parts.append(ellipsoid((2.185, 0, 0.785), (0.10, 0.108, 0.05), "glass", 32, 16))
    parts.append(round_box((2.47, 0, 0.72), (0.10, 0.15, 0.10), 0.04, "dark"))
    hoop = []
    for k in range(41):
        a = math.pi * (k / 40 - 0.5)
        hoop.append((2.52 - 0.80 * math.cos(a) ** 0.8, 0.30 * math.sin(a), 0.86 - 0.05 * abs(math.sin(a)) ** 3))
    parts.append(tube(hoop, 0.026, "carbon", 16))
    parts.append(tube([(1.72, 0, 0.855), (1.60, 0, 0.74), (1.52, 0, 0.60)], 0.022, "carbon", 14))
    # The floor, its plan narrowing to the tail, and the diffuser rising behind it.
    floor = []
    for x in [1.55 + 2.85 * k / 40 for k in range(41)]:
        w = float(curve([(1.55, 0.36), (1.8, 0.66), (2.3, 0.78), (3.3, 0.78), (3.75, 0.52), (4.4, 0.47)], x)[0])
        rise = 0.0 if x < 3.8 else 0.17 * ((x - 3.8) / 0.6) ** 1.3
        floor.append([(x, -w, 0.035 + rise), (x, w, 0.035 + rise), (x, w, 0.058 + rise), (x, -w, 0.058 + rise)])
    parts.append(loft(floor, "carbon"))
    parts.append(round_box((4.62, 0, 0.32), (0.04, 0.05, 0.04), 0.012, "tail_lamp"))
    for x, z, w in ((4.58, 0.40, 0.40),):
        parts.append(panel([(-w, x, z, 0.16, 0.10, -12), (w, x, z, 0.16, 0.10, -12)],
                           lambda a, s, r: (a, s, r), "carbon", 16))
    # The front wing: a main plane and three flaps, dropping towards the nose; nose down for
    # downforce.
    def swept(lead, rise, chord, twist, inner):
        out = []
        for k in range(-12, 13):
            s = 0.925 * k / 12
            f = abs(k) / 12
            if inner and f < inner:
                continue
            out.append((s, lead + 0.10 * f, rise + 0.03 * (1 - f) ** 2, chord * (1 - 0.15 * f), 0.09,
                        twist * (0.6 + 0.4 * f)))
        return out

    place = lambda a, s, r: (a, s, r)
    parts.append(panel(swept(0.0, 0.085, 0.26, -5, 0), place, "white_paint", 16))
    flaps = []
    for lead, rise, chord, twist in ((0.225, 0.115, 0.13, -14), (0.325, 0.150, 0.11, -22),
                                     (0.405, 0.195, 0.09, -30)):
        half = [s for s in swept(lead, rise, chord, twist, 0.16) if s[0] > 0]
        flaps.append(panel(half, place, "blue_paint", 14))
    sides = flaps
    sides.append(round_box((0.30, 0.932, 0.155), (0.26, 0.010, 0.115), 0.008, "red_paint", arc=2, flat=2))
    sides.append(round_box((0.17, 0.075, 0.15), (0.09, 0.010, 0.05), 0.008, "white_paint", arc=2))
    # The rear wing: a main plane and a flap between endplates, a pylon under each side.
    parts.append(panel([(-0.54, 4.50, 0.875, 0.30, 0.10, -10), (0.54, 4.50, 0.875, 0.30, 0.10, -10)],
                       place, "white_paint", 20))
    parts.append(panel([(-0.54, 4.775, 0.945, 0.17, 0.10, -30), (0.54, 4.775, 0.945, 0.17, 0.10, -30)],
                       place, "red_paint", 18))
    sides.append(round_box((4.72, 0.552, 0.80), (0.265, 0.010, 0.215), 0.008, "blue_paint", arc=2, flat=2))
    sides.append(tube([(4.52, 0.10, 0.36), (4.56, 0.10, 0.62), (4.62, 0.10, 0.89)], 0.018, "carbon"))
    # The side pods, undercut, their inlets dark.
    pod = [
        (1.98, 0.165, 0.24, 0.52, 0.42), (2.05, 0.20, 0.19, 0.555, 0.43), (2.4, 0.235, 0.11, 0.565, 0.45),
        (3.0, 0.22, 0.07, 0.50, 0.40), (3.5, 0.17, 0.06, 0.37, 0.29), (4.0, 0.10, 0.07, 0.25, 0.17),
        (4.25, 0.05, 0.09, 0.19, 0.12),
    ]
    sides.append(hull(pod, eased(1.98, 4.25, 60), lambda x, t: "white_paint" if -0.1 < math.sin(t) < 0.35
                      else "blue_paint", top=3.2, bottom=2.4, points=56))
    sides.append(ellipsoid((1.985, 0.42, 0.40), (0.02, 0.135, 0.095), "dark", 28, 12))
    # Suspension: wishbones, pushrods and a steering arm at the front; the same behind.
    arms = []
    for x, y_in, y_out, low, high in ((front, 0.15, 0.62, 0.21, 0.45), (rear, 0.10, 0.56, 0.22, 0.44)):
        for z_in, z_out in ((low, 0.20), (high, 0.44)):
            for dx in (-0.24, 0.24):
                arms.append(tube([(x + dx, y_in, z_in), (x, y_out, z_out)], 0.013, "carbon", 10))
        arms.append(tube([(x + 0.03, y_in, high + 0.02), (x + 0.02, y_out, 0.22)], 0.012, "carbon", 10))
    sides += arms
    sides += wheel(front, 0.755, 0.33, 0.155, 0.235, 12)
    sides += wheel(rear, 0.735, 0.335, 0.20, 0.235, 12)
    # Mirrors.
    sides.append(round_box((1.86, 0.56, 0.72), (0.035, 0.09, 0.03), 0.02, "white_paint", arc=3))
    sides.append(tube([(1.88, 0.31, 0.60), (1.87, 0.53, 0.71)], 0.010, "carbon", 10))
    return parts + mirrored(sides)


# ---------------------------------------------------------------------------------------------
# The NREL 5-MW turbine, metres
# ---------------------------------------------------------------------------------------------

# J. Jonkman, S. Butterfield, W. Musial and G. Scott, "Definition of a 5-MW Reference Wind Turbine
# for Offshore System Development", NREL/TP-500-38060, 2009. Table 1-1, p. 2: rotor 126 m, hub 3 m,
# tilt 5 degrees, precone 2.5; Table 4-1, p. 13: yaw bearing 87.6 m up, 1.96256 m from it up to the
# shaft, 5.01910 m along the shaft from the hub's centre to the yaw axis; Table 3-1, p. 7, the blade:
# radius, chord, twist, and its section's thickness, from its aerofoil's name (DU40 is 40 %; the
# cylinders 100 %); the NACA64 tip's is taken as 18 %. Root and tip added at their nearest station's.
# The sections are NACA four-digit ones of those thicknesses, not the DU and NACA 64 profiles; the
# tower, the nacelle, the spinner and the pitch axis (mid-chord at the round root, a quarter chord
# beyond) are generic.
NREL_BLADE = [
    (1.2, 3.542, 13.308, 1.00), (2.8667, 3.542, 13.308, 1.00), (5.6000, 3.854, 13.308, 1.00),
    (8.3333, 4.167, 13.308, 1.00), (11.7500, 4.557, 13.308, 0.40), (15.8500, 4.652, 11.480, 0.35),
    (19.9500, 4.458, 10.162, 0.35), (24.0500, 4.249, 9.011, 0.30), (28.1500, 4.007, 7.795, 0.25),
    (32.2500, 3.748, 6.544, 0.25), (36.3500, 3.502, 5.361, 0.21), (40.4500, 3.256, 4.188, 0.21),
    (44.5500, 3.010, 3.125, 0.18), (48.6500, 2.764, 2.319, 0.18), (52.7500, 2.518, 1.526, 0.18),
    (56.1667, 2.313, 0.863, 0.18), (58.9000, 2.086, 0.370, 0.18), (61.6333, 1.419, 0.106, 0.18),
    (63.0, 1.419, 0.106, 0.18),
]


def turbine():
    tilt, cone = math.radians(5), math.radians(2.5)
    bearing, shaft_up, overhang = 87.6, 1.96256, 5.01910
    down = np.array([math.cos(tilt), 0, -math.sin(tilt)])
    up = np.array([math.sin(tilt), 0, math.cos(tilt)])
    hub = np.array([0, 0, bearing + shaft_up]) - overhang * down
    tower = revolve(
        [(0, 3.35), (0.5, 3.35), (0.5, 3.0), (29.2, 2.645), (29.2, 2.69), (29.45, 2.69), (29.45, 2.64),
         (58.4, 2.29), (58.4, 2.335), (58.65, 2.335), (58.65, 2.285), (bearing - 0.3, 1.935),
         (bearing - 0.3, 2.15), (bearing + 0.4, 2.15)],
        (0, 0, 0), (0, 0, 1), "white_paint", 72)
    door = round_box((-2.93, 0, 2.0), (0.16, 0.45, 1.05), 0.1, "dark", arc=3)
    z0 = bearing + shaft_up
    nacelle = hull(
        [(-3.1, 1.45, z0 - 1.5, z0 + 1.55), (-2.6, 1.8, z0 - 1.85, z0 + 1.9), (0, 2.0, z0 - 1.95, z0 + 2.1),
         (6, 1.95, z0 - 1.75, z0 + 2.1), (8.6, 1.7, z0 - 1.2, z0 + 1.95), (9.2, 1.25, z0 - 0.7, z0 + 1.6)],
        eased(-3.1, 9.2, 50), "white_paint", top=5, bottom=4, points=72)
    cooler = round_box((7.4, 0, z0 + 2.45), (0.25, 1.4, 0.55), 0.1, "carbon", arc=3)
    mast = tube([(8.4, 0.6, z0 + 1.7), (8.4, 0.6, z0 + 3.2)], 0.06, "alloy")
    spinner = revolve(
        [(-2.45 + 2.45 * (1 - math.cos(math.pi / 2 * k / 20)), 1.85 * math.sin(math.pi / 2 * k / 20))
         for k in range(1, 21)] + [(1.7, 1.75), (1.9, 1.45)],
        hub, down, "white_paint", 72)
    # The blade's stations made finer, its section's thickness and chord along a smooth curve.
    radii = eased(1.2, 11.75, 18)[:-1] + [11.75 + (62.0 - 11.75) * k / 60 for k in range(61)]
    stations = []
    for r in radii:
        chord, twist, thickness = curve(NREL_BLADE, r)
        w = min(max((thickness - 0.40) / 0.60, 0.0), 1.0)
        axis = 0.25 + 0.25 * w
        s, c = math.sin(math.radians(twist)), math.cos(math.radians(twist))
        stations.append((r, -axis * chord * c, axis * chord * s, chord, thickness, twist))
    chord, twist, thickness = curve(NREL_BLADE, 63.0)
    s, c = math.sin(math.radians(twist)), math.cos(math.radians(twist))
    stations.append((63.0, -0.25 * chord * c, 0.25 * chord * s, chord, thickness, twist))
    stations = rounded_tip(stations, 0.9)
    blades = []
    for k in range(3):
        psi = 2 * math.pi * k / 3
        radial = up * math.cos(psi) + np.array([0, 1.0, 0]) * math.sin(psi)
        along = radial * math.cos(cone) - down * math.sin(cone)
        along /= np.linalg.norm(along)
        t = np.cross(down, along)
        t /= np.linalg.norm(t)
        n = np.cross(along, t)
        band = lambda ring, _: "red_paint" if 54.0 < stations[ring][0] < 59.0 else "white_paint"
        blades.append(
            panel(stations, lambda a, q, r, e=along, t=t, n=n: hub + q * e - a * t - r * n, band, 32))
    return [tower, door, nacelle, cooler, mast, spinner] + blades


SHAPES = {
    "cylinder": cylinder, "sphere": sphere, "block": block, "wing": wing, "car": car,
    "rocket": rocket, "airliner": airliner, "sedan": sedan, "racecar": racecar,
    "building": building, "turbine": turbine, "bridge": bridge,
}


# ---------------------------------------------------------------------------------------------
# Blender: meshes, materials, carving, export
# ---------------------------------------------------------------------------------------------


def material(name):
    colour, rough, metal = MATERIALS[name]
    m = bpy.data.materials.get("gas_" + name) or bpy.data.materials.new("gas_" + name)
    m.use_nodes = True
    m.diffuse_color = (*colour, 1)
    shader = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*colour, 1)
    shader.inputs["Roughness"].default_value = rough
    shader.inputs["Metallic"].default_value = metal
    return m


NAMES = list(MATERIALS)


def mesh_of(name, shells):
    """A Blender mesh of the shells, each checked closed and wound outwards."""
    joined = bmesh.new()
    for number, (corners, faces, mats) in enumerate(shells):
        bm = bmesh.new()
        made = [bm.verts.new(c) for c in corners]
        for f, m in zip(faces, mats):
            face = bm.faces.new([made[i] for i in f])
            face.material_index = NAMES.index(m)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        if bm.calc_volume(signed=True) < 0:
            bmesh.ops.reverse_faces(bm, faces=bm.faces)
        bad = sum(1 for e in bm.edges if not (e.is_manifold and e.is_contiguous))
        if bad:
            raise ValueError(f"{name}: shell {number} is open or badly wound at {bad} edges")
        part = bpy.data.meshes.new("part")
        bm.to_mesh(part)
        bm.free()
        joined.from_mesh(part)
        bpy.data.meshes.remove(part)
    # Four-sided faces that are not flat are split here, so the app splits them the same way.
    bmesh.ops.triangulate(joined, faces=[f for f in joined.faces if len(f.verts) > 4])
    mesh = bpy.data.meshes.new(name)
    joined.to_mesh(mesh)
    joined.free()
    for n in NAMES:
        mesh.materials.append(material(n))
    return mesh


def carved(shell, cutters):
    """`shell` less the `cutters`, by Blender's exact boolean; the cut keeps the cutter's material."""
    scene = bpy.context.scene
    base = bpy.data.objects.new("carved", mesh_of("carved", [shell]))
    scene.collection.objects.link(base)
    tools = []
    for i, cutter in enumerate(cutters):
        tool = bpy.data.objects.new(f"cutter{i}", mesh_of(f"cutter{i}", [cutter]))
        scene.collection.objects.link(tool)
        tools.append(tool)
        cut = base.modifiers.new(f"cut{i}", "BOOLEAN")
        cut.operation, cut.solver, cut.object = "DIFFERENCE", "EXACT", tool
    bpy.context.view_layer.update()
    seen = base.evaluated_get(bpy.context.evaluated_depsgraph_get())
    bm = bmesh.new()
    bm.from_mesh(seen.to_mesh())
    seen.to_mesh_clear()
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
    bm.verts.ensure_lookup_table()
    bm.verts.index_update()
    out = (
        [tuple(v.co) for v in bm.verts],
        [tuple(v.index for v in f.verts) for f in bm.faces],
        [NAMES[f.material_index] for f in bm.faces],
    )
    bm.free()
    for ob in [base] + tools:
        mesh = ob.data
        bpy.data.objects.remove(ob)
        bpy.data.meshes.remove(mesh)
    return out


def looks(slot):
    """A material's name in the files, its linear base colour, roughness and metalness."""
    shader = next(n for n in slot.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    colour = [float(f"{c:.6g}") for c in shader.inputs["Base Color"].default_value[:3]]
    rough, metal = (float(f"{shader.inputs[k].default_value:.6g}") for k in ("Roughness", "Metallic"))
    return slot.name.removeprefix("gas_").replace(" ", "_"), colour, rough, metal


def write_obj(mesh, path, name, tool="gas_shapes.py"):
    """The mesh as OBJ with its materials: corners, then each material's faces."""
    used = sorted({p.material_index for p in mesh.polygons})
    named = {m: looks(mesh.materials[m]) for m in used}
    lines = [f"# Made by tools/blender/{tool}; edit that, not this.", f"mtllib {name}.mtl"]
    lines += ["v " + " ".join(f"{c:.7g}" for c in v.co) for v in mesh.vertices]
    for m in used:
        lines.append(f"usemtl {named[m][0]}")
        lines += [
            "f " + " ".join(str(i + 1) for i in p.vertices)
            for p in mesh.polygons
            if p.material_index == m
        ]
    with open(path + ".obj", "w", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
    lines = ["# Linear base colour (Kd), roughness (Pr) and metalness (Pm)."]
    for title, colour, rough, metal in named.values():
        lines += [f"newmtl {title}", "Kd " + " ".join(map(str, colour)), f"Pr {rough}", f"Pm {metal}"]
    with open(path + ".mtl", "w", newline="\n") as f:
        f.write("\n".join(lines) + "\n")


def export_edited(root):
    """Writes the files of the shapes as they stand in the open file, after editing them by hand
    (`gas_shapes.blend`), modifiers applied. Raises if one is not closed."""
    graph = bpy.context.evaluated_depsgraph_get()
    written = []
    for name in SHAPES:
        ob = bpy.data.objects.get("gas_" + name)
        if ob is None:
            continue
        mesh = bpy.data.meshes.new_from_object(ob.evaluated_get(graph), depsgraph=graph)
        mesh.transform(ob.matrix_world)
        bm = bmesh.new()
        bm.from_mesh(mesh)
        bad = sum(1 for e in bm.edges if not (e.is_manifold and e.is_contiguous))
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
        bm.to_mesh(mesh)
        bm.free()
        try:
            if bad:
                raise ValueError(f"{name} is open or badly wound at {bad} edges")
            write_obj(mesh, os.path.join(root, "assets", "models", name), name)
        finally:
            bpy.data.meshes.remove(mesh)
        written.append(name)
    return written


def build_all(root, only=None):
    """Rebuilds the shapes (or those in `only`) and writes their files; returns a line a shape."""
    home = bpy.context.window.scene
    scene = bpy.data.scenes.get(SCENE) or bpy.data.scenes.new(SCENE)
    out = os.path.join(root, "assets", "models")
    report = {}
    try:
        bpy.context.window.scene = scene
        for place, (name, build) in enumerate(SHAPES.items()):
            if only and name not in only:
                continue
            old = bpy.data.objects.get("gas_" + name)
            if old:
                mesh = old.data
                bpy.data.objects.remove(old)
                bpy.data.meshes.remove(mesh)
            shells = build()
            mesh = mesh_of("gas_" + name, shells)
            write_obj(mesh, os.path.join(out, name), name)
            mesh.shade_smooth_by_angle(angle=math.radians(35)) if hasattr(
                mesh, "shade_smooth_by_angle") else None
            ob = bpy.data.objects.new("gas_" + name, mesh)
            scene.collection.objects.link(ob)
            xyz = np.array([v.co for v in mesh.vertices])
            report[name] = {
                "shells": len(shells),
                "triangles": sum(len(p.vertices) - 2 for p in mesh.polygons),
                "low": [round(float(v), 4) for v in xyz.min(0)],
                "high": [round(float(v), 4) for v in xyz.max(0)],
                "kb": os.path.getsize(os.path.join(out, name + ".obj")) // 1024,
            }
        if not only:
            bpy.data.libraries.write(os.path.join(out, "gas_shapes.blend"), {scene}, compress=True)
    finally:
        bpy.context.window.scene = home
    return report
