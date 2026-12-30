"""The fusion reactor of experiment_14, modelled in Blender: a tokamak of ITER's size, cut open.

Run inside Blender (5.3 was used), as tools/blender/README.md says: `build_reactor(root)` rebuilds a
scene named "Reactor", writes `assets/models/reactor.obj` with its materials in `.mtl`, the wedge left out of it as
`reactor_lid.obj`, both again with a long leg to the divertor (`reactor_long.obj`, `reactor_long_lid.obj`) and with twenty-four coils besides (`reactor_long_24.obj`,
`reactor_long_24_lid.obj`), and the scene to `assets/models/reactor.blend`. It uses the helpers of `gas_shapes.py` beside it.

Metres, z up, the machine's middle at the origin and its axis along z. A wedge `CUT_DEG` wide about +x is
left out, for the app's camera to look in through; the lid is what would fill it, for the machine seen whole.

Published, from https://en.wikipedia.org/wiki/ITER (read 2026-12-26): the vacuum vessel's outer diameter
19.4 m, inner diameter 6.5 m, height 11.3 m and two shells 60 mm thick; 18 toroidal field coils, D-shaped;
a central solenoid 18 m tall and 4.3 m wide; 440 blanket modules; 54 divertor cassettes. Generic:
everything else, among it the coils' sections, how many rings the poloidal field has and where, how the
modules are laid out, the cassettes' section and the ports.

The way of the fuel in and of the exhaust out is ITER's in kind (its "Design Requirements and Guidelines, Level
2", 2001, chapter 9: pellets from the inner side, their injector and the cryopumps at the divertor's level, gas
let in at the top) and generic in every size. The ducts go in through holes cut in both the vessel's shells, and
are open along one side beyond the coils, so that what is in them can be seen. `PLATES`, `DOME`, `DUCT`, `PUMPS_DEG`, `TUBE_*` and `GAS_*` are
also in `src/projects/fluids/constants.rs`, which draws what goes through them; angles run the other way there.

The long leg is after ARC's (A. Q. Kuang et al. (2018), arXiv:1809.10555, sections 2 and 5): as long and as far out for the plasma's
half width, `2.65 m` and `1.42 m` here. Where its plate, its walls and its pump ducts are is generic. It does not fit in ITER's shape: the
vessel and the coils go `LONG_DOWN` further down there and `LONG_OUT` further out (`deepened`).
"""

import math
import os

import bpy
import numpy as np

GAS = {"__name__": "gas_shapes"}
CUT_DEG = 100.0
POINTS = 96

VESSEL = dict(inner=3.25, outer=9.7, half_height=5.65, lean=0.35)
SHELL_M = 0.06
GAP_M = 0.23
TF_COILS = 18
BLANKET_MODULES = (11, 40)  # rows up the wall, modules round: 440
CASSETTES = 54

# (R, z): each plate from its foot up, the inner first; the top of the dome between them.
PLATES = (((4.90, -4.97), (4.22, -4.22)), ((5.55, -4.97), (6.45, -4.15)))
DOME = (5.22, -4.45)
# From the vessel's wall under the divertor into a pump, and where round the ring those are. The duct is `DUCT_IN`
# wide inside; from `DUCT[SLOT_FROM]` on it is open along a side.
DUCT = (
    (6.36, -4.99), (6.52, -5.27), (6.72, -5.49), (7.0, -5.6), (8.3, -5.6), (12.3, -5.6), (13.6, -5.6),
)  # fmt: skip
DUCT_IN, DUCT_OUT = 0.31, 0.36
SLOT_FROM = 4
# What is cut out of the vessel for it: from a little inside the wall.
DUCT_HOLE = ((6.24, -4.78),) + DUCT[:4]
PUMPS_DEG = (60.0, 100.0, 140.0, 220.0, 260.0, 300.0)
# The pellets' guide tube: from the injector, under the plasma and up the inner wall to its mouth.
TUBE_DEG = 52.0
TUBE = (
    (12.6, -5.0), (9.4, -5.05), (7.4, -5.12), (6.0, -5.16), (5.1, -5.08), (4.45, -4.72), (4.02, -4.05),
    (3.82, -3.1), (3.74, -2.0), (3.73, -0.8), (3.74, 0.3), (3.78, 0.85), (3.90, 1.02), (4.06, 1.0),
)  # fmt: skip
# The same with a long outer leg: how much further down and out the machine goes, and the plate at the leg's end.
LONG_DOWN, LONG_OUT = 1.6, 1.1
LONG_PLATES = (PLATES[0], ((6.27, -6.104), (7.12, -5.75)))
# What is between the two legs, and what is outside the outer one.
LONG_BETWEEN = [
    DOME, (5.06, -4.75), (5.35, -5.2), (5.7, -5.85), (5.98, -6.2), (6.14, -6.10), (5.98, -5.75),
    (5.62, -5.10), (5.42, -4.62),
]  # fmt: skip
LONG_OUTSIDE = [
    (6.30, -4.15), (6.22, -4.6), (6.55, -5.15), (6.9, -5.5), (7.15, -5.42), (7.3, -5.1), (7.2, -4.5), (7.1, -4.0),
]  # fmt: skip
# What carries all that: a bent plate along the vessel's wall under each cassette, on a rail at either end. The middle of it from the inner rail
# to the outer; how deep it is and between which shares of its cassette, up to `CARRIER_NARROWS` and from there on, where the ducts go by on both sides.
CARRIER = (
    (4.24, -4.85), (4.33, -5.25), (4.45, -5.70), (4.60, -6.02), (4.82, -6.25), (5.15, -6.42), (5.55, -6.54), (5.95, -6.61),
    (6.35, -6.66), (6.70, -6.65), (7.02, -6.54), (7.30, -6.39), (7.56, -6.16), (7.76, -5.88), (7.92, -5.55), (8.04, -5.20), (8.12, -4.90),
)  # fmt: skip
CARRIER_NARROWS = 9
CARRIER_DEEP = (0.24, 0.30)
CARRIER_SPAN = ((0.04, 0.96), (0.39, 0.61))
RAILS = (
    [(4.02, -4.86), (4.04, -5.06), (4.21, -5.06), (4.16, -4.86)],
    [(8.17, -5.15), (8.30, -5.15), (8.36, -4.92), (8.22, -4.92)],
)
# What stands between it and each of the parts: a pair, one to each side of the cassette, or where the carrier is narrow one in the middle. The plate at
# the leg's end has both kinds. Made as wide as they are to bear what a failing plasma does to them: `reactor_frame` in the Rust.
PAIRED, MIDDLE = ((0.08, 0.30), (0.70, 0.92)), ((0.39, 0.61),)
STRUTS = (
    (PAIRED, [(4.47, -5.35), (4.80, -6.08), (4.86, -4.96), (4.60, -4.98)]),
    (PAIRED, [(5.42, -6.40), (6.02, -6.53), (5.98, -6.17), (5.70, -5.82)]),
    (PAIRED, [(6.36, -6.58), (6.66, -6.56), (6.62, -6.14), (6.38, -6.23)]),
    (MIDDLE, [(6.92, -6.50), (7.14, -6.42), (7.08, -5.93), (6.86, -6.03)]),
    (MIDDLE, [(7.14, -5.40), (7.86, -5.45), (7.95, -4.95), (7.29, -5.05)]),
)
# The short one is too close to the wall for a carrier: its parts stand on the wall itself.
SHORT_STRUTS = (
    (PAIRED, [(4.36, -4.72), (4.50, -4.90), (4.56, -4.85), (4.42, -4.62)]),
    (PAIRED, [(5.10, -5.30), (5.34, -5.32), (5.34, -4.88), (5.10, -4.88)]),
    (MIDDLE, [(5.90, -5.23), (6.16, -5.12), (6.10, -4.75), (5.78, -4.94)]),
    (MIDDLE, [(6.72, -4.81), (7.15, -4.48), (6.90, -4.21), (6.50, -4.51)]),
)
# The long one with more coils, each as wide at its inner leg, and elsewhere, as `MORE_WIDE` has it, and what goes in and out in the gaps they leave: all
# but the pellets' tube in the middle of one. As `REACTOR_SLIM_DIVERTOR` in the Rust, where angles run the other way.
MORE_COILS, MORE_WIDE, MORE_CASSETTES = 24, (0.54, 0.62), 48
MORE_PUMPS_DEG = (60.0, 105.0, 150.0, 210.0, 255.0, 300.0)
MORE_GAS_DEG, MORE_TUBE_DEG = (60.0, 135.0, 225.0, 300.0), 50.2
LONG_DUCT_BY = (1.06, -1.07)
LONG_TUBE = (
    (12.6, -6.3), (9.4, -6.4), (8.0, -6.5), (6.8, -6.62), (5.8, -6.45), (5.2, -5.95), (4.66, -5.25), (4.40, -4.75),
) + TUBE[6:]  # fmt: skip
# The long one's toroidal coils: bent so that their own pull does not bend them further, in a machine between the two they are for, `COIL_FOR`: how far from
# the axis its plasma's middle and its coils' face are, and how much larger it is across than this model. Their inner leg's middle; half their height and
# how far down their middle is, along the winding's middle; how deep their case is at the inner leg and elsewhere. The leg is deeper than ITER's, towards the axis, as it is
# pulled harder; what is left inside it for the solenoid is `LONG_SOLENOID`, from how far out to how far.
COIL_FOR = (11.0, 11.0 - 0.7 * 11.0 * 2.0 / 6.2 - 1.1, 0.7 * 11.0 / 6.2)
COIL_LEG, COIL_HALF, COIL_LOW, COIL_DEEP = 2.585, 7.6, 0.8, (1.07, 1.0)
SOLENOID, LONG_SOLENOID = (1.35, 2.15), (1.35, 1.90)
COIL_FACE = 3.12
# What braces the coils against one another: from where to where along their middle, as near as it goes by, and how thick. Keys where they leave the inner leg, then plates
# clear of the ports, the ducts and the gas pipes; from the top down. As `REACTOR_BRACES_*` in the Rust.
BRACES = (
    ((2.71, 3.7), (3.9, 6.2), 0.5), ((6.2, 6.4), (8.0, 5.6), 0.13), ((9.75, 3.9), (10.6, 1.5), 0.13),
    ((10.6, -1.5), (9.75, -3.9), 0.13), ((6.9, -6.1), (5.0, -6.45), 0.13), ((3.9, -6.2), (2.71, -3.7), 0.5),
)  # fmt: skip
LONG_BRACES = (
    ((2.585, 3.7), (3.9, 6.0), 0.5), ((6.3, 6.8), (8.8, 6.1), 0.2), ((11.0, 4.7), (13.05, 1.2), 0.2),
    ((13.25, -1.2), (11.3, -5.9), 0.2), ((9.9, -7.2), (6.0, -8.4), 0.2), ((3.9, -7.6), (2.585, -5.3), 0.5),
)  # fmt: skip
GAS_DEG = (55.0, 135.0, 225.0, 305.0)
GAS_PIPE = ((5.9, 7.2), (5.75, 6.0), (5.55, 5.0), (5.35, 4.3))

MATERIALS = {
    "vessel_steel": ((0.36, 0.38, 0.41), 0.38, 0.85),
    "tungsten": ((0.16, 0.16, 0.17), 0.42, 0.75),
    "tungsten_dark": ((0.085, 0.085, 0.09), 0.5, 0.7),
    "coil_case": ((0.20, 0.23, 0.28), 0.45, 0.7),
    "winding": ((0.50, 0.24, 0.11), 0.38, 0.8),
    "solenoid": ((0.42, 0.21, 0.10), 0.42, 0.75),
    "port_steel": ((0.27, 0.29, 0.32), 0.45, 0.8),
    "guide_tube": ((0.78, 0.60, 0.26), 0.28, 0.9),
    "pump_case": ((0.46, 0.50, 0.54), 0.3, 0.85),
    "carrier": ((0.40, 0.43, 0.47), 0.42, 0.85),
    "brace": ((0.30, 0.34, 0.40), 0.4, 0.8),
    "strut": ((0.47, 0.50, 0.53), 0.38, 0.85),
}


def d_shape(inner, outer, half_height, lean, points=POINTS):
    """A D in (R, z), counter-clockwise from the outside: the shape of a tokamak's plasma."""
    middle, half, alpha = 0.5 * (inner + outer), 0.5 * (outer - inner), math.asin(lean)
    turns = [2 * math.pi * k / points for k in range(points)]
    return [
        (middle + half * math.cos(t + alpha * math.sin(t)), half_height * math.sin(t))
        for t in turns
    ]


def reach(from_, out, outline):
    """How far from the point `from_`, the way `out`, the closed `outline` is."""
    best = math.inf
    for (r0, z0), (r1, z1) in zip(outline, list(outline[1:]) + [outline[0]]):
        dr, dz = r1 - r0, z1 - z0
        det = out[1] * dr - out[0] * dz
        if abs(det) > 1e-12:
            t = ((z0 - from_[1]) * dr - (r0 - from_[0]) * dz) / det
            s = (out[0] * (z0 - from_[1]) - out[1] * (r0 - from_[0])) / det
            if t > 0.0 and -1e-9 <= s <= 1.0 + 1e-9:
                best = min(best, t)
    return best


def eased(t):
    t = min(1.0, max(0.0, t))
    return t * t * (3 - 2 * t)


def deepened(outline):
    """An (R, z) outline with its bottom down and out, to hold a long leg; as it was above `z = -2.2` and at the inner side."""
    moved = []
    for r, z in outline:
        share = eased((-z - 2.2) / 3.45)
        moved.append((r + LONG_OUT * share * eased((r - 4.0) / 1.5), z - LONG_DOWN * share))
    return moved


def unbent(leg, outer, steps=1000):
    """The half of a coil from `outer`, at its middle, up and round to its straight inner leg at `leg`, that its own pull does not bend: the field it stands in
    falls off as `1/R`, so it is bent as `1/(k R)` there, with `k = ½ ln (outer / leg)`. As `coils::unbent` in the Rust."""
    k, turn = 0.5 * math.log(outer / leg), math.pi / steps
    way, r, z = [(outer, 0.0)], outer, 0.0
    for i in range(steps):
        a = 0.5 * math.pi + (i + 0.5) * turn
        half = r * math.exp(0.5 * turn * k * math.cos(a))
        r, z = r * math.exp(turn * k * math.cos(a)), z + turn * k * half * math.sin(a)
        way.append((r, z))
    return way


def long_coil():
    """The middle of the long one's coils, counter-clockwise from the bottom of the inner leg, in the model's metres."""
    major, face, across = COIL_FOR
    leg = face + across * (COIL_LEG - COIL_FACE)
    low, high = 1.2 * leg, 6.0 * leg
    for _ in range(50):
        outer = 0.5 * (low + high)
        low, high = (outer, high) if max(z for _, z in unbent(leg, outer)) < COIL_HALF * across else (low, outer)
    half = [unbent(leg, outer)[20 * i] for i in range(51)]
    inner = major - 2.0 * across

    def modelled(r, z):
        if r >= inner:
            r = 6.2 + (r - major) / across
        elif r >= face:
            r = COIL_FACE + (r - face) / (inner - face) * (4.2 - COIL_FACE)
        else:
            r = COIL_FACE + (r - face) / across
        return r, z / across - COIL_LOW

    way = [modelled(r, -z) for r, z in reversed(half)] + [modelled(r, z) for r, z in half[1:]]
    top, bottom = way[-1], way[0]
    return way + [(top[0], top[1] + (bottom[1] - top[1]) * i / 20) for i in range(1, 20)]


def beside(outline, by):
    """`outline`, closed and counter-clockwise, moved in by `by(R)`."""
    moved = [inward(outline, by(r))[k] for k, (r, _) in enumerate(outline)]
    return moved


def bar(way, deep):
    """What is within half of `deep` of the open (R, z) `way`, closed."""
    p = np.asarray(way, float)
    along = np.gradient(p, axis=0)
    along /= np.linalg.norm(along, axis=1)[:, None]
    side = 0.5 * deep * np.stack([-along[:, 1], along[:, 0]], axis=1)
    return [tuple(q) for q in p - side] + [tuple(q) for q in (p + side)[::-1]]


def brace(middle, from_, to, thick, half_width, turn, pitch, material):
    """A plate along the closed coil outline `middle` between the points of it nearest `from_` and `to`, from the side of the coil at angle `turn` to that of the
    next one, `pitch` further round. `half_width(R)`: how far in the coil that is, from its middle."""
    p = np.asarray(middle, float)
    first, last = (int(np.argmin(np.hypot(*(p - np.asarray(q)).T))) for q in (to, from_))  # the outline goes the other way
    way = [p[(first + i) % len(p)] for i in range((last - first) % len(p) + 1)]
    outline = bar(way, thick)
    halves = [half_width(r) for r, _ in way]
    corners = []
    for side in (0, 1):
        for (r, z), half in zip(outline, halves + halves[::-1]):
            edge = math.asin(half / r)
            corners.append(at(r, z, turn + edge if side == 0 else turn + pitch - edge))
    n = len(outline)
    faces = [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    faces += [tuple(range(n)), tuple(n + i for i in reversed(range(n)))]
    return corners, faces, [material] * len(faces)


def inward(outline, by):
    """A closed counter-clockwise outline moved in by `by`, along its corners' normals."""
    p = np.asarray(outline, float)
    along = np.roll(p, -1, axis=0) - np.roll(p, 1, axis=0)
    along /= np.linalg.norm(along, axis=1)[:, None]
    return [tuple(q) for q in p + by * np.stack([-along[:, 1], along[:, 0]], axis=1)]


def at(r, z, turn):
    return (r * math.cos(turn), r * math.sin(turn), z)


def swept(outline, start, stop, material, segments):
    """A block: the closed (R, z) `outline` swept round the axis from one angle to another, capped."""
    n, corners, faces = len(outline), [], []
    for k in range(segments + 1):
        turn = start + (stop - start) * k / segments
        corners += [at(r, z, turn) for r, z in outline]
    for k in range(segments):
        for i in range(n):
            j = (i + 1) % n
            faces.append((k * n + i, k * n + j, (k + 1) * n + j, (k + 1) * n + i))
    faces += [tuple(range(n)), tuple(segments * n + i for i in reversed(range(n)))]
    return corners, faces, [material] * len(faces)


def swept_shell(outer, inner, start, stop, material, segments):
    """A hollow ring: what is between two (R, z) outlines of as many points, swept and capped."""
    n, corners, faces = len(outer), [], []
    for k in range(segments + 1):
        turn = start + (stop - start) * k / segments
        corners += [at(r, z, turn) for r, z in list(outer) + list(inner)]
    step = 2 * n
    for k in range(segments):
        for i in range(n):
            j = (i + 1) % n
            a, b = k * step, (k + 1) * step
            faces.append((a + i, a + j, b + j, b + i))
            faces.append((a + n + j, a + n + i, b + n + i, b + n + j))
    for base in (0, segments * step):
        for i in range(n):
            j = (i + 1) % n
            faces.append((base + i, base + n + i, base + n + j, base + j))
    return corners, faces, [material] * len(faces)


def plate(outer, inner, half_widths, turn, material):
    """A coil standing in the plane at angle `turn`: what is between two (R, z) outlines, half as thick at each of their points as `half_widths` has it."""
    n = len(outer)
    side = (-math.sin(turn), math.cos(turn), 0.0)
    corners = []
    for sign in (-1, 1):
        for (r, z), half in zip(list(outer) + list(inner), list(half_widths) * 2):
            x, y, h = at(r, z, turn)
            corners.append((x + sign * half * side[0], y + sign * half * side[1], h))
    faces, m = [], 2 * n
    for i in range(n):
        j = (i + 1) % n
        faces.append((i, j, m + j, m + i))
        faces.append((n + j, n + i, m + n + i, m + n + j))
        faces.append((i, n + i, n + j, j))
        faces.append((m + i, m + j, m + n + j, m + n + i))
    return corners, faces, [material] * len(faces)


def block(r0, r1, half_width, half_height, turn, material):
    """A box from `r0` to `r1` out along `turn`."""
    out = (math.cos(turn), math.sin(turn))
    corners = [
        (r * out[0] - w * out[1], r * out[1] + w * out[0], z)
        for r in (r0, r1)
        for w, z in (
            (-half_width, -half_height),
            (half_width, -half_height),
            (half_width, half_height),
            (-half_width, half_height),
        )
    ]
    faces = [(0, 1, 2, 3), (7, 6, 5, 4)]
    faces += [(i, (i + 1) % 4, 4 + (i + 1) % 4, 4 + i) for i in range(4)]
    return corners, faces, [material] * 6


def pipe(way, radius, turn, material, sides=14):
    """A round bar along the (R, z) points `way`, in the plane at angle `turn`, capped. The path is rounded."""
    p = np.asarray(way, float)
    for _ in range(3):  # Chaikin's corner cutting, the ends kept
        q = np.empty((2 * len(p), 2))
        q[0], q[-1] = p[0], p[-1]
        q[1:-1:2], q[2::2] = 0.75 * p[:-1] + 0.25 * p[1:], 0.25 * p[:-1] + 0.75 * p[1:]
        p = q
    along = np.gradient(p, axis=0)
    along /= np.linalg.norm(along, axis=1)[:, None]
    side = np.array([-math.sin(turn), math.cos(turn), 0.0])
    corners, faces = [], []
    for (r, z), (dr, dz) in zip(p, along):
        middle, up = np.array(at(r, z, turn)), np.array(at(-dz, dr, turn))
        for k in range(sides):
            a = 2 * math.pi * k / sides
            corners.append(tuple(middle + radius * (math.cos(a) * side + math.sin(a) * up)))
    n = len(p)
    for i in range(n - 1):
        for k in range(sides):
            j = (k + 1) % sides
            faces.append((i * sides + k, (i + 1) * sides + k, (i + 1) * sides + j, i * sides + j))
    faces += [tuple(range(sides)), tuple((n - 1) * sides + k for k in reversed(range(sides)))]
    return corners, faces, [material] * len(faces)


def tube(way, inner, outer, turn, material, sides=32, slot=None):
    """A hollow pipe along the (R, z) points `way` in the plane at angle `turn`, its ends open. `slot`: the angles
    round it, from the way the ring turns towards up, between which its wall is left out."""
    p = np.asarray(way, float)
    along = np.gradient(p, axis=0)
    along /= np.linalg.norm(along, axis=1)[:, None]
    side = np.array([-math.sin(turn), math.cos(turn), 0.0])
    first, last = slot or (0.0, 0.0)
    span = 2 * math.pi - (last - first)
    count = sides if slot is None else sides + 1
    angles = [last + span * k / sides for k in range(count)]
    corners, faces = [], []
    for (r, z), (dr, dz) in zip(p, along):
        middle, up = np.array(at(r, z, turn)), np.array(at(-dz, dr, turn))
        for radius in (outer, inner):
            for a in angles:
                corners.append(tuple(middle + radius * (math.cos(a) * side + math.sin(a) * up)))
    ring = 2 * count
    around = range(count if slot is None else count - 1)
    for i in range(len(p) - 1):
        a, b = i * ring, (i + 1) * ring
        for k in around:
            j = (k + 1) % count
            faces.append((a + k, b + k, b + j, a + j))
            faces.append((a + count + j, b + count + j, b + count + k, a + count + k))
        if slot is not None:
            e = count - 1
            faces.append((a, a + count, b + count, b))
            faces.append((a + e, b + e, b + count + e, a + count + e))
    for base, turned in ((0, False), ((len(p) - 1) * ring, True)):
        for k in around:
            j = (k + 1) % count
            face = (base + k, base + j, base + count + j, base + count + k)
            faces.append(face[::-1] if turned else face)
    return corners, faces, [material] * len(faces)


def between(curve_a, curve_b, t):
    return [tuple((1 - t) * np.asarray(a) + t * np.asarray(b)) for a, b in zip(curve_a, curve_b)]


def tube_bar(way, radius, turn, material, sides=32):
    """A round bar along `way` as it is, its corners not rounded: what `tube` is cut from."""
    p = np.asarray(way, float)
    along = np.gradient(p, axis=0)
    along /= np.linalg.norm(along, axis=1)[:, None]
    side = np.array([-math.sin(turn), math.cos(turn), 0.0])
    corners = []
    for (r, z), (dr, dz) in zip(p, along):
        middle, up = np.array(at(r, z, turn)), np.array(at(-dz, dr, turn))
        for k in range(sides):
            a = 2 * math.pi * k / sides
            corners.append(tuple(middle + radius * (math.cos(a) * side + math.sin(a) * up)))
    faces = []
    for i in range(len(p) - 1):
        for k in range(sides):
            j = (k + 1) % sides
            faces.append((i * sides + k, (i + 1) * sides + k, (i + 1) * sides + j, i * sides + j))
    faces += [tuple(range(sides)), tuple((len(p) - 1) * sides + k for k in reversed(range(sides)))]
    return corners, faces, [material] * len(faces)


def reactor(lid=False, long=False, more=False):
    """The machine's shells but for the opening; with `lid`, all that the opening leaves out and nothing else.
    `long`: with a long outer leg to the divertor. `more`: that, with more and narrower coils."""
    count = MORE_COILS if more else TF_COILS
    pumps_deg, gas_deg, tube_deg = (MORE_PUMPS_DEG, MORE_GAS_DEG, MORE_TUBE_DEG) if more else (PUMPS_DEG, GAS_DEG, TUBE_DEG)
    formed = deepened if long else list
    by = LONG_DUCT_BY if long else (0.0, 0.0)
    duct = [(r + by[0] * (r < 12.0), z + by[1]) for r, z in DUCT]
    duct_hole = [(r + by[0], z + by[1]) for r, z in DUCT_HOLE]
    low_z = duct[-1][1]
    cut = math.radians(CUT_DEG)
    start, stop = 0.5 * cut, 2 * math.pi - 0.5 * cut
    first, last, pieces = (-start, start, 40) if lid else (start, stop, 100 if more else 104)  # so that no duct's hole is cut along an edge
    shells = []

    # The vacuum vessel: two shells, with a hole through both for each pump's duct.
    middle = 0.5 * (DUCT_IN + DUCT_OUT)
    holes = [
        tube_bar(duct_hole, middle, math.radians(degrees), "vessel_steel")
        for degrees in (() if lid else pumps_deg)
    ]
    outside = formed(d_shape(**VESSEL))
    shell = swept_shell(outside, inward(outside, SHELL_M), first, last, "vessel_steel", pieces)
    shells.append(GAS["carved"](shell, holes) if holes else shell)
    second = inward(outside, SHELL_M + GAP_M)
    wall = inward(second, SHELL_M)
    shell = swept_shell(second, wall, first, last, "vessel_steel", pieces)
    shells.append(GAS["carved"](shell, holes) if holes else shell)

    # The blanket: modules between the wall and a front that stands off ITER's plasma, all but the
    # bottom, each a little apart from the next.
    back = d_shape(3.68, 9.27, 5.2, 0.35, 720)
    front = d_shape(4.06, 8.42, 4.05, 0.45, 720)
    rows, round_ = BLANKET_MODULES
    low, high = -48.0, 226.0
    for row in range(rows):
        a = low + (high - low) * (row + 0.03) / rows
        b = low + (high - low) * (row + 0.97) / rows
        turns = [int(round(2 * (a + (b - a) * k / 5))) % 720 for k in range(6)]
        outline = [back[k] for k in turns] + [front[k] for k in reversed(turns)]
        # What holds each to the wall: four short stubs, from in its back into the wall behind.
        stubs = []
        for share in (0.2, 0.8):
            k = int(round(2 * (a + (b - a) * share))) % 720
            ends = []
            for i in ((k - 6) % 720, (k + 6) % 720):
                (r, z), (r0, z0), (r1, z1) = back[i], back[i - 1], back[(i + 1) % 720]
                d = math.hypot(r1 - r0, z1 - z0)
                out = ((z1 - z0) / d, -(r1 - r0) / d)
                far = reach((r, z), out, wall)
                ends.append(((r - 0.03 * out[0], z - 0.03 * out[1]), (r + (far + 0.02) * out[0], z + (far + 0.02) * out[1])))
            stubs.append([ends[0][0], ends[0][1], ends[1][1], ends[1][0]])
        for k in range(round_):
            each = 2 * math.pi / round_
            left, right = (k + 0.03) * each, (k + 0.97) * each
            if (left < start or right > stop) != lid:
                continue
            tone = "tungsten" if (row + k) % 2 else "tungsten_dark"
            shells.append(swept(outline, left, right, tone, 2))
            for stub in stubs:
                for share in (0.2, 0.72):
                    shells.append(swept(stub, (k + share) * each, (k + share + 0.08) * each, "strut", 1))

    # The divertor: cassettes along the bottom, each two plates and the dome between them. Gas goes down
    # through the gaps beside the dome, and round under the outer plate to a duct.
    (foot_in, top_in), (foot_out, top_out) = PLATES
    inner = [(4.12, -3.95), (4.3, -4.5), (4.62, -5.0), foot_in, top_in, (4.24, -3.95)]
    foot, top = LONG_PLATES[1]
    parts = (
        ("tungsten", inner),
        ("tungsten_dark", LONG_BETWEEN),
        ("tungsten_dark", LONG_OUTSIDE),
        ("tungsten", [foot, (6.36, -6.26), (7.10, -5.95), top]),
    ) if long else (
        ("tungsten", inner),
        ("tungsten_dark", [(5.06, -4.92), (5.38, -4.92), (5.40, -4.75), (5.32, -4.52), DOME,
                           (5.12, -4.52), (5.04, -4.75)]),
        ("tungsten", [foot_out, (5.75, -4.98), (6.4, -4.6), (7.05, -4.12), (7.1, -4.0), top_out]),
    )  # fmt: skip
    cassettes = MORE_CASSETTES if more else CASSETTES
    each = 2 * math.pi / cassettes
    held = [("strut", span, outline) for spans, outline in (STRUTS if long else SHORT_STRUTS) for span in spans]
    if long:
        held.append(("carrier", CARRIER_SPAN[0], bar(CARRIER[: CARRIER_NARROWS + 1], CARRIER_DEEP[0])))
        held.append(("carrier", CARRIER_SPAN[1], bar(CARRIER[CARRIER_NARROWS:], CARRIER_DEEP[1])))
        shells += [swept(rail, first, last, "carrier", pieces) for rail in RAILS]
    for k in range(cassettes):
        left, right = (k + 0.04) * each, (k + 0.96) * each
        if (left >= start and right <= stop) != lid:
            for tone, outline in parts:
                shells.append(swept(outline, left, right, tone, 2))
            for tone, (from_, to), outline in held:
                shells.append(swept(outline, (k + from_) * each, (k + to) * each, tone, 2))

    # The pumps: a duct from the vessel out between two coils, and a pump at its end, both open along the side
    # that looks up and to the opening.
    for degrees in () if lid else pumps_deg:
        turn = math.radians(degrees)
        towards = math.radians(135.0 if degrees < 180.0 else 45.0)
        slot = (towards - math.radians(60.0), towards + math.radians(60.0))
        shells.append(tube(duct[: SLOT_FROM + 1], DUCT_IN, DUCT_OUT, turn, "port_steel"))
        shells.append(tube([duct[SLOT_FROM], (12.25, low_z)], DUCT_IN, DUCT_OUT, turn, "port_steel", slot=slot))
        shells.append(tube([(8.2 + by[0], low_z), (8.4 + by[0], low_z)], DUCT_OUT, 0.46, turn, "coil_case"))
        shells.append(tube([(12.25, low_z), (12.45, low_z)], DUCT_IN, 1.0, turn, "coil_case"))
        shells.append(tube([(12.45, low_z), (14.6, low_z)], 0.78, 0.85, turn, "pump_case", slot=slot))
        shells.append(pipe([(14.6, low_z), (14.75, low_z)], 0.95, turn, "coil_case", 32))

    # The pellets' guide tube and the injector it comes from, beside the opening; the gas valves at the top.
    if not lid:
        turn = math.radians(tube_deg)
        way = LONG_TUBE if long else TUBE
        shells.append(pipe(way, 0.045, turn, "guide_tube"))
        shells.append(pipe([(12.5, way[0][1]), (14.2, way[0][1])], 0.25 if more else 0.32, turn, "guide_tube", 24))
    for degrees in () if lid else gas_deg:
        turn = math.radians(degrees)
        shells.append(pipe(GAS_PIPE, 0.05, turn, "guide_tube"))
        shells.append(pipe([(5.9, 7.15), (5.95, 7.6)], 0.2, turn, "guide_tube", 20))

    # The toroidal field coils: a steel case, and the winding standing proud of both its faces.
    case = (d_shape(2.3, 11.2, 6.9, 0.45), d_shape(3.12, 10.3, 6.0, 0.45))
    if long:
        middle = long_coil()
        half = lambda r: 0.5 * (COIL_DEEP[0] + (COIL_DEEP[1] - COIL_DEEP[0]) * eased((r - COIL_LEG) / 0.6))
        case = (beside(middle, lambda r: -half(r)), beside(middle, half))
    winding = (between(*case, 0.28), between(*case, 0.72))

    def half_wide(r):
        """Half as wide as a case is where its middle is `r` out."""
        return 0.5 * (MORE_WIDE[0] + (MORE_WIDE[1] - MORE_WIDE[0]) * eased((r - COIL_LEG) / 0.6)) if more else 0.36

    # A coil so near the opening that its inner side would stand in it goes with what is cut out.
    first_coil, last_coil = (start + math.radians(3.0), stop - math.radians(3.0)) if more else (start, stop)
    halves = [half_wide(r) for r, _ in (middle if long else case[0])]
    for k in range(count):
        turn = 2 * math.pi * (k + 0.5) / count
        if (first_coil < turn < last_coil) != lid:
            shells.append(plate(*case, halves, turn, "coil_case"))
            shells.append(plate(*winding, [half + 0.025 for half in halves], turn, "winding"))

    # What braces them, in each bay between two.
    middle = between(*case, 0.5)
    pitch = 2 * math.pi / count
    for k in range(count):
        # With the coils it is fast to: what is by the opening goes with the coil that is cut out.
        kept = all(first_coil < (k + side) * pitch < last_coil for side in (-0.5, 0.5))
        if kept != lid:
            for from_, to, thick in LONG_BRACES if long else BRACES:
                shells.append(brace(middle, from_, to, thick, lambda r: half_wide(r) - 0.01, (k - 0.5) * pitch, pitch, "brace"))

    # The poloidal field coils: rings outside those.
    for r, z, wide, high_ in (
        (4.0, 7.75, 0.95, 0.9), (8.7, 7.6, 0.7, 0.65), (13.65, 3.2, 0.7, 0.95),
        (13.75, -4.6, 0.65, 0.95), (9.3, -9.1, 0.8, 0.8), (4.35, -9.2, 1.3, 0.9),
    ) if long else (
        (4.0, 7.75, 0.95, 0.9), (8.7, 6.9, 0.7, 0.65), (12.0, 3.3, 0.7, 0.95),
        (12.0, -2.4, 0.65, 0.95), (8.7, -6.9, 0.8, 0.8), (4.2, -7.75, 1.3, 0.9),
    ):  # fmt: skip
        ring = [
            (r + 0.5 * wide * sx * (1 - 0.2 * c), z + 0.5 * high_ * sz * (0.8 + 0.2 * c))
            for sx, sz, c in (
                (1, -1, 1), (1, -1, 0), (1, 1, 0), (1, 1, 1),
                (-1, 1, 1), (-1, 1, 0), (-1, -1, 0), (-1, -1, 1),
            )
        ]  # fmt: skip
        shells.append(swept(ring, first, last, "winding", pieces))

    # The central solenoid: a stack of modules round its structure. The opening leaves it whole.
    hoop, revolve = GAS["hoop"], GAS["revolve"]
    near, far = LONG_SOLENOID if long else SOLENOID
    for k in range(0 if lid else 6):
        low_, high_ = -6.45 + 2.15 * k + 0.04, -6.45 + 2.15 * (k + 1) - 0.04
        outline = [(low_, near), (high_, near), (high_, far), (low_, far)]
        shells.append(hoop(outline, (0, 0, 0), (0, 0, 1), "solenoid", 72))
    if not lid:
        core = [(-9.0, 1.3), (9.0, 1.3)]
        shells.append(revolve(core, (0, 0, 0), (0, 0, 1), "coil_case", 72))
    for z in () if lid else (-6.75, 6.75):
        rim = [(z - 0.25, 1.3), (z + 0.25, 1.3), (z + 0.25, far - 0.05), (z - 0.25, far - 0.05)]
        shells.append(hoop(rim, (0, 0, 0), (0, 0, 1), "coil_case", 72))

    # Ports at the midplane, between the coils.
    for k in range(count):
        turn = 2 * math.pi * k / count
        if (start + 0.15 < turn < stop - 0.15) != lid:
            end = 14.2 if long else 12.6  # past the coils
            shells.append(block(9.45, end, 0.85, 1.05, turn, "port_steel"))
            shells.append(block(end, end + 0.25, 1.05, 1.25, turn, "coil_case"))
    return shells


def build_reactor(root):
    """Rebuilds the reactor and writes its files; returns its size."""
    path = os.path.join(root, "tools", "blender", "gas_shapes.py")
    exec(compile(open(path, encoding="utf-8").read(), path, "exec"), GAS)
    GAS["MATERIALS"].update(MATERIALS)
    GAS["NAMES"][:] = list(GAS["MATERIALS"])
    window = bpy.context.window  # None when Blender runs without one
    home = window.scene if window else None
    scene = bpy.data.scenes.get("Reactor") or bpy.data.scenes.new("Reactor")
    models = os.path.join(root, "assets", "models")
    try:
        if window:
            window.scene = scene
        for name in ("reactor_long_24_lid", "reactor_long_24", "reactor_long_lid", "reactor_long", "reactor_lid", "reactor"):
            old = bpy.data.objects.get(name)
            if old:
                mesh = old.data
                bpy.data.objects.remove(old)
                bpy.data.meshes.remove(mesh)
            shells = reactor(lid=name.endswith("lid"), long="long" in name, more="24" in name)
            mesh = GAS["mesh_of"](name, shells)
            GAS["write_obj"](mesh, os.path.join(models, name), name, "reactor.py")
            ob = bpy.data.objects.new(name, mesh)
            scene.collection.objects.link(ob)
        bpy.data.libraries.write(os.path.join(models, "reactor.blend"), {scene}, compress=True)
    finally:
        if window:
            window.scene = home
    xyz = np.array([v.co for v in mesh.vertices])
    return {
        "shells": len(shells),
        "triangles": sum(len(p.vertices) - 2 for p in mesh.polygons),
        "low": [round(float(v), 3) for v in xyz.min(0)],
        "high": [round(float(v), 3) for v in xyz.max(0)],
        "kb": os.path.getsize(os.path.join(models, "reactor.obj")) // 1024,
    }
