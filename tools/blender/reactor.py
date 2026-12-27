"""The fusion reactor of experiment_14, modelled in Blender: a tokamak of ITER's size, cut open.

Run inside Blender (5.3 was used), as tools/blender/README.md says: `build_reactor(root)` rebuilds a
scene named "Reactor", writes `assets/models/reactor.obj` with its materials in `.mtl`, the wedge left out of it as
`reactor_lid.obj`, and the scene to `assets/models/reactor.blend`. It uses the helpers of `gas_shapes.py` beside it.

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
}


def d_shape(inner, outer, half_height, lean, points=POINTS):
    """A D in (R, z), counter-clockwise from the outside: the shape of a tokamak's plasma."""
    middle, half, alpha = 0.5 * (inner + outer), 0.5 * (outer - inner), math.asin(lean)
    turns = [2 * math.pi * k / points for k in range(points)]
    return [
        (middle + half * math.cos(t + alpha * math.sin(t)), half_height * math.sin(t))
        for t in turns
    ]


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


def plate(outer, inner, half_width, turn, material):
    """A coil standing in the plane at angle `turn`: what is between two (R, z) outlines, so thick."""
    n = len(outer)
    side = (-math.sin(turn), math.cos(turn), 0.0)
    corners = []
    for w in (-half_width, half_width):
        for r, z in list(outer) + list(inner):
            x, y, h = at(r, z, turn)
            corners.append((x + w * side[0], y + w * side[1], h))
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


def reactor(lid=False):
    """The machine's shells but for the opening; with `lid`, all that the opening leaves out and nothing else."""
    cut = math.radians(CUT_DEG)
    start, stop = 0.5 * cut, 2 * math.pi - 0.5 * cut
    first, last, pieces = (-start, start, 40) if lid else (start, stop, 104)
    shells = []

    # The vacuum vessel: two shells, with a hole through both for each pump's duct.
    middle = 0.5 * (DUCT_IN + DUCT_OUT)
    holes = [
        tube_bar(DUCT_HOLE, middle, math.radians(degrees), "vessel_steel")
        for degrees in (() if lid else PUMPS_DEG)
    ]
    outside = d_shape(**VESSEL)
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
        for k in range(round_):
            each = 2 * math.pi / round_
            left, right = (k + 0.03) * each, (k + 0.97) * each
            if (left < start or right > stop) != lid:
                continue
            tone = "tungsten" if (row + k) % 2 else "tungsten_dark"
            shells.append(swept(outline, left, right, tone, 2))

    # The divertor: cassettes along the bottom, each two plates and the dome between them. Gas goes down
    # through the gaps beside the dome, and round under the outer plate to a duct.
    (foot_in, top_in), (foot_out, top_out) = PLATES
    parts = (
        ("tungsten", [(4.12, -3.95), (4.3, -4.5), (4.62, -5.0), foot_in, top_in, (4.24, -3.95)]),
        ("tungsten_dark", [(5.06, -4.92), (5.38, -4.92), (5.40, -4.75), (5.32, -4.52), DOME,
                           (5.12, -4.52), (5.04, -4.75)]),
        ("tungsten", [foot_out, (5.75, -4.98), (6.4, -4.6), (7.05, -4.12), (7.1, -4.0), top_out]),
    )  # fmt: skip
    each = 2 * math.pi / CASSETTES
    for k in range(CASSETTES):
        left, right = (k + 0.04) * each, (k + 0.96) * each
        if (left >= start and right <= stop) != lid:
            for tone, outline in parts:
                shells.append(swept(outline, left, right, tone, 2))

    # The pumps: a duct from the vessel out between two coils, and a pump at its end, both open along the side
    # that looks up and to the opening.
    for degrees in () if lid else PUMPS_DEG:
        turn = math.radians(degrees)
        towards = math.radians(135.0 if degrees < 180.0 else 45.0)
        slot = (towards - math.radians(60.0), towards + math.radians(60.0))
        shells.append(tube(DUCT[: SLOT_FROM + 1], DUCT_IN, DUCT_OUT, turn, "port_steel"))
        shells.append(tube([DUCT[SLOT_FROM], (12.25, -5.6)], DUCT_IN, DUCT_OUT, turn, "port_steel", slot=slot))
        shells.append(tube([(8.2, -5.6), (8.4, -5.6)], DUCT_OUT, 0.46, turn, "coil_case"))
        shells.append(tube([(12.25, -5.6), (12.45, -5.6)], DUCT_IN, 1.0, turn, "coil_case"))
        shells.append(tube([(12.45, -5.6), (14.6, -5.6)], 0.78, 0.85, turn, "pump_case", slot=slot))
        shells.append(pipe([(14.6, -5.6), (14.75, -5.6)], 0.95, turn, "coil_case", 32))

    # The pellets' guide tube and the injector it comes from, beside the opening; the gas valves at the top.
    if not lid:
        turn = math.radians(TUBE_DEG)
        shells.append(pipe(TUBE, 0.045, turn, "guide_tube"))
        shells.append(pipe([(12.5, -5.0), (14.2, -5.0)], 0.32, turn, "guide_tube", 24))
    for degrees in () if lid else GAS_DEG:
        turn = math.radians(degrees)
        shells.append(pipe(GAS_PIPE, 0.05, turn, "guide_tube"))
        shells.append(pipe([(5.9, 7.15), (5.95, 7.6)], 0.2, turn, "guide_tube", 20))

    # The toroidal field coils: a steel case, and the winding standing proud of both its faces.
    case = (d_shape(2.3, 11.2, 6.9, 0.45), d_shape(3.12, 10.3, 6.0, 0.45))
    winding = (between(*case, 0.28), between(*case, 0.72))
    for k in range(TF_COILS):
        turn = 2 * math.pi * (k + 0.5) / TF_COILS
        if (start < turn < stop) != lid:
            shells.append(plate(*case, 0.36, turn, "coil_case"))
            shells.append(plate(*winding, 0.385, turn, "winding"))

    # The poloidal field coils: rings outside those.
    for r, z, wide, high_ in (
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
    for k in range(0 if lid else 6):
        low_, high_ = -6.45 + 2.15 * k + 0.04, -6.45 + 2.15 * (k + 1) - 0.04
        outline = [(low_, 1.35), (high_, 1.35), (high_, 2.15), (low_, 2.15)]
        shells.append(hoop(outline, (0, 0, 0), (0, 0, 1), "solenoid", 72))
    if not lid:
        core = [(-9.0, 1.3), (9.0, 1.3)]
        shells.append(revolve(core, (0, 0, 0), (0, 0, 1), "coil_case", 72))
    for z in () if lid else (-6.75, 6.75):
        rim = [(z - 0.25, 1.3), (z + 0.25, 1.3), (z + 0.25, 2.1), (z - 0.25, 2.1)]
        shells.append(hoop(rim, (0, 0, 0), (0, 0, 1), "coil_case", 72))

    # Ports at the midplane, between the coils.
    for k in range(TF_COILS):
        turn = 2 * math.pi * k / TF_COILS
        if (start + 0.15 < turn < stop - 0.15) != lid:
            shells.append(block(9.45, 12.6, 0.85, 1.05, turn, "port_steel"))
            shells.append(block(12.6, 12.85, 1.05, 1.25, turn, "coil_case"))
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
        for name in ("reactor_lid", "reactor"):
            old = bpy.data.objects.get(name)
            if old:
                mesh = old.data
                bpy.data.objects.remove(old)
                bpy.data.meshes.remove(mesh)
            shells = reactor(lid=name == "reactor_lid")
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
