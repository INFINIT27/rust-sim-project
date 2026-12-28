"""The turbine hall beside our own reactors in experiment_14, modelled in Blender.

Run inside Blender (5.3 was used), as tools/blender/README.md says: `build_hall(root)` rebuilds a scene named "Turbine hall" and
writes `assets/models/turbine_hall.obj`, `.mtl` and `.blend`. It uses the helpers of `gas_shapes.py` beside it.

Metres, z up, the middle of its floor at the origin. The reactor stands towards -y. What is here is what a plant that takes its heat out by
molten salt needs (`ROUTE_SALT` in `src/physics_utils/plasma/constants.rs`): an exchanger where the salt warms carbon dioxide; a turbine, a
generator and a compressor on one shaft; a recuperator, where what leaves the turbine warms what goes back; a cooler, and towers that give
its heat to the air; a tank and a pump for the salt; a transformer and a pylon. **Generic, all of it**, in form, size and place: no such plant
has been built. The pipes and the wires are not here but drawn by the app, which knows what goes through them: `NOZZLES` are where they
join, and are also in `src/projects/fluids/reactor_hall.rs`, whose axes are `(x, z, -y)` of these.
"""

import math
import os

import bpy
import numpy as np

GAS = {"__name__": "gas_shapes"}

MATERIALS = {
    "floor": ((0.20, 0.20, 0.205), 0.9, 0.0),
    "frame_steel": ((0.10, 0.16, 0.24), 0.5, 0.5),
    "salt_steel": ((0.44, 0.40, 0.35), 0.35, 0.85),
    "gas_steel": ((0.47, 0.50, 0.54), 0.3, 0.85),
    "machine_paint": ((0.05, 0.20, 0.30), 0.4, 0.2),
    "generator_paint": ((0.42, 0.30, 0.06), 0.4, 0.2),
    "bolted": ((0.22, 0.24, 0.27), 0.45, 0.8),
    "insulator": ((0.40, 0.20, 0.12), 0.25, 0.0),
    "tower_wall": ((0.42, 0.43, 0.43), 0.8, 0.0),
}

# Where each pipe or wire joins.
NOZZLES = {
    "salt_in": (-4.0, -8.0, 5.2), "salt_out": (-12.0, -8.0, 5.2), "tank_in": (-19.0, -8.0, 6.6), "pump_out": (-19.0, -11.6, 1.6),
    "gas_heated": (-2.2, -8.0, 3.2), "gas_to_heat": (-13.8, -8.0, 3.2),
    "turbine_in": (-0.6, 0.0, 5.0), "turbine_out": (3.6, 0.0, 5.4), "compressor_in": (-9.6, 0.0, 4.7), "compressor_out": (-6.4, 0.0, 4.7),
    "recuperator_hot_in": (4.0, 8.0, 5.0), "recuperator_hot_out": (-5.0, 8.0, 5.0), "recuperator_cold_in": (-7.0, 8.0, 3.2),
    "recuperator_cold_out": (6.0, 8.0, 3.2), "cooler_in": (-11.0, 8.0, 4.6), "cooler_out": (-17.0, 8.0, 4.6),
    "water_warm": (-12.0, 9.5, 3.0), "water_cool": (-16.0, 9.5, 3.0), "tower_top": (-8.0, 21.0, 6.0), "tower_foot": (-14.0, 17.2, 1.0),
    "generator_out": (11.0, 0.0, 5.2), "transformer_in": (20.0, 0.0, 6.0), "transformer_out": (22.0, 0.0, 6.6), "pylon": (34.0, 0.0, 19.0),
}  # fmt: skip


def box(centre, size, material, rounding=0.06):
    return GAS["round_box"](centre, [0.5 * s for s in size], rounding, material, arc=2)


def drum(start, stop, radius, material, along="x", dish=0.35):
    """A pressure vessel lying along `along` from `start`, its middle, to `stop`, with dished ends."""
    a, b = np.asarray(start, float), np.asarray(stop, float)
    long = float(np.linalg.norm(b - a))
    deep = dish * radius
    ends = [(deep * (1 - math.cos(t)), radius * math.sin(t)) for t in np.linspace(0.0, math.pi / 2, 8)]
    profile = ends + [(long - d, r) for d, r in reversed(ends)]
    return GAS["revolve"](profile, a, b - a, material, 48)


def flange(at, axis, radius, material="bolted", thick=0.22):
    a = np.asarray(axis, float) / np.linalg.norm(axis)
    base = np.asarray(at, float) - 0.5 * thick * a
    return GAS["revolve"]([(0.0, radius), (thick, radius)], base, a, material, 40)


def bar(start, stop, radius, material, sides=16):
    a, b = np.asarray(start, float), np.asarray(stop, float)
    return GAS["revolve"]([(0.0, radius), (float(np.linalg.norm(b - a)), radius)], a, b - a, material, sides)


def nozzle(name, down, radius):
    """A stub from `down` below a joint, or towards it from `down` as a point, up to it, with its flange."""
    at = NOZZLES[name]
    start = (at[0], at[1], at[2] - down) if isinstance(down, float) else down
    way = np.asarray(at, float) - np.asarray(start, float)
    return [bar(start, at, radius, "bolted"), flange(at, way, 1.5 * radius)]


def saddles(xs, y, high, wide, material="floor"):
    return [box((x, y, 0.5 * high), (0.7, wide, high), material) for x in xs]


def hall():
    shells = [box((3.0, 4.0, -0.4), (62.0, 42.0, 0.8), "floor")]

    # The salt: its exchanger, its tank and the pump that sends it back.
    shells += [drum((-14.0, -8.0, 3.2), (-2.0, -8.0, 3.2), 1.5, "salt_steel")]
    shells += [flange((x, -8.0, 3.2), (1, 0, 0), 1.68) for x in (-12.9, -3.1)]
    shells += saddles((-11.0, -5.0), -8.0, 1.9, 2.4)
    shells += nozzle("salt_in", 0.8, 0.42) + nozzle("salt_out", 0.8, 0.42)
    shells += [drum((-19.0, -8.0, 0.3), (-19.0, -8.0, 6.0), 2.1, "salt_steel", dish=0.25)]
    shells += [box((-19.0, -8.0, 0.2), (4.6, 4.6, 0.4), "floor")]
    shells += nozzle("tank_in", 0.8, 0.42)
    shells += [drum((-19.0, -11.6, 0.4), (-19.0, -11.6, 1.5), 0.75, "machine_paint", dish=0.2)]
    shells += [bar((-19.0, -11.6, 0.9), (-19.0, -9.5, 0.9), 0.4, "bolted")]
    shells += [bar((-19.0, -12.0, 1.3), (-19.0, -12.0, 3.0), 0.42, "machine_paint", 28)]

    # The shaft: compressor, turbine, generator, on one bed.
    shells += [box((2.0, 0.0, 0.7), (28.0, 3.4, 1.4), "floor")]
    shells += [bar((-10.6, 0.0, 3.2), (15.0, 0.0, 3.2), 0.28, "bolted", 24)]
    turbine = [(0.0, 0.7), (0.0, 1.05), (1.6, 1.15), (5.2, 1.75), (5.8, 1.75), (6.0, 1.2), (6.0, 0.7)]
    shells += [GAS["revolve"](turbine[1:-1], (-1.6, 0, 3.2), (1, 0, 0), "machine_paint", 48)]
    shells += [flange((x, 0.0, 3.2), (1, 0, 0), r) for x, r in ((-1.5, 1.3), (1.4, 1.5), (4.2, 1.95))]
    shells += nozzle("turbine_in", 1.0, 0.32) + nozzle("turbine_out", 0.8, 0.5)
    compressor = [(0.0, 1.35), (0.5, 1.4), (3.6, 0.95), (4.4, 0.95)]
    shells += [GAS["revolve"](compressor, (-10.2, 0, 3.2), (1, 0, 0), "machine_paint", 48)]
    shells += [flange((x, 0.0, 3.2), (1, 0, 0), r) for x, r in ((-10.0, 1.55), (-6.0, 1.15))]
    shells += nozzle("compressor_in", 0.6, 0.4) + nozzle("compressor_out", 0.9, 0.3)
    shells += [drum((7.4, 0.0, 3.2), (13.6, 0.0, 3.2), 1.6, "generator_paint", dish=0.15)]
    shells += [GAS["hoop"]([(-0.09, 1.55), (0.09, 1.55), (0.09, 1.74), (-0.09, 1.74)], (x, 0, 3.2), (1, 0, 0), "bolted", 48)
               for x in (8.6, 9.8, 11.0, 12.2)]  # fmt: skip
    shells += [box((x, 0.0, 1.9), (0.9, 2.2, 1.2), "bolted") for x in (-9.2, -4.9, 0.4, 5.3, 8.4, 12.6)]
    shells += nozzle("generator_out", 0.6, 0.35)

    # Its heat used twice, and what is left given to the water.
    shells += [drum((-7.0, 8.0, 3.2), (6.0, 8.0, 3.2), 1.35, "gas_steel")]
    shells += saddles((-4.0, 3.0), 8.0, 2.0, 2.2)
    shells += nozzle("recuperator_hot_in", 0.7, 0.42) + nozzle("recuperator_hot_out", 0.7, 0.42)
    shells += [drum((-17.8, 8.0, 3.0), (-10.2, 8.0, 3.0), 1.15, "gas_steel")]
    shells += saddles((-16.0, -12.0), 8.0, 2.0, 1.9)
    shells += nozzle("cooler_in", 0.8, 0.4) + nozzle("cooler_out", 0.8, 0.4)
    shells += nozzle("water_warm", (-12.0, 8.6, 3.0), 0.4) + nozzle("water_cool", (-16.0, 8.6, 3.0), 0.4)

    # The cooling towers: four cells, a fan in each.
    for k in range(4):
        x = -17.0 + 6.0 * k
        shells += [box((x, 21.0, 2.9), (5.7, 7.0, 4.0), "tower_wall")]
        shells += [box((x + dx, 21.0 + dy, 0.45), (0.5, 0.5, 0.9), "frame_steel") for dx in (-2.4, 2.4) for dy in (-3.1, 3.1)]
        rim = [(0.0, 2.2), (0.0, 2.35), (1.6, 2.5), (1.6, 2.35)]
        shells += [GAS["hoop"](rim, (x, 21.0, 4.8), (0, 0, 1), "tower_wall", 48)]
        shells += [bar((x, 21.0, 4.8), (x, 21.0, 5.9), 0.3, "bolted")]
        for blade in range(6):
            shell = box((x + 1.2, 21.0, 5.6), (2.0, 0.5, 0.08), "bolted", 0.03)
            shells += [GAS["turned"](shell, (x, 21.0, 5.6), 2, 60.0 * blade + 15.0 * k)]

    # The way to the grid.
    shells += [box((21.0, 0.0, 2.3), (4.4, 3.0, 3.4), "machine_paint"), box((21.0, 0.0, 0.3), (6.0, 4.6, 0.6), "floor")]
    for side in (-1.75, 1.75):
        for k in range(7):
            shells += [box((19.3 + 0.55 * k, side, 2.3), (0.12, 0.5, 2.6), "bolted", 0.03)]
    for name in ("transformer_in", "transformer_out"):
        x, y, z = NOZZLES[name]
        for dy in (-0.9, 0.0, 0.9):
            shells += [bar((x, y + dy, 3.8), (x, y + dy, z), 0.09, "insulator")]
            shells += [flange((x, y + dy, 4.1 + 0.3 * k), (0, 0, 1), 0.2, "insulator", 0.08) for k in range(int((z - 4.1) / 0.3))]
    foot, waist, top = 2.2, 0.7, 23.0
    legs = [(sx, sy) for sx in (-1, 1) for sy in (-1, 1)]
    at = lambda sx, sy, z: (34.0 + sx * w(z), sy * w(z), z)
    w = lambda z: foot + (waist - foot) * min(z / 14.0, 1.0)
    for sx, sy in legs:
        shells += [bar(at(sx, sy, 0.0), at(sx, sy, 14.0), 0.13, "gas_steel", 8), bar(at(sx, sy, 14.0), at(sx, sy, top), 0.1, "gas_steel", 8)]
    heights = [0.0, 4.0, 7.5, 10.8, 14.0, 17.0, 20.0, top]
    for low, high in zip(heights, heights[1:]):
        for (ax, ay), (bx, by) in (((-1, -1), (1, -1)), ((1, -1), (1, 1)), ((1, 1), (-1, 1)), ((-1, 1), (-1, -1))):
            shells += [bar(at(ax, ay, low), at(bx, by, high), 0.055, "gas_steel", 6), bar(at(bx, by, low), at(ax, ay, high), 0.055, "gas_steel", 6)]
    for z, reach in ((20.0, 5.5),):
        for sy in (-1, 1):
            shells += [bar((34.0, 0.0, z + 0.6), (34.0, sy * reach, z), 0.12, "gas_steel", 8), bar((34.0, 0.0, z - 0.6), (34.0, sy * reach, z), 0.12, "gas_steel", 8)]
    for y in (-5.0, 0.0, 5.0):
        shells += [bar((34.0, y, 19.0), (34.0, y, 20.0), 0.1, "insulator", 10)]

    # A frame over the shaft for its crane, open so it can be seen into.
    for x in (-13.0, -4.0, 5.0, 14.5):
        shells += [box((x, y, 5.5), (0.45, 0.45, 11.0), "frame_steel", 0.04) for y in (-4.0, 4.4)]
        shells += [box((x, 0.2, 11.2), (0.4, 8.85, 0.5), "frame_steel", 0.04)]
    shells += [box((0.75, y, 9.2), (28.0, 0.35, 0.5), "frame_steel", 0.04) for y in (-3.6, 4.0)]
    shells += [box((-9.0, 0.2, 9.8), (1.2, 7.8, 0.7), "generator_paint", 0.05), box((-9.0, -1.0, 10.4), (1.8, 1.6, 0.6), "bolted", 0.05)]
    return shells


def build_hall(root):
    """Rebuilds the hall and writes its files; returns its size."""
    path = os.path.join(root, "tools", "blender", "gas_shapes.py")
    exec(compile(open(path, encoding="utf-8").read(), path, "exec"), GAS)
    GAS["MATERIALS"].update(MATERIALS)
    GAS["NAMES"][:] = list(GAS["MATERIALS"])
    scene = bpy.data.scenes.get("Turbine hall") or bpy.data.scenes.new("Turbine hall")
    models = os.path.join(root, "assets", "models")
    old = bpy.data.objects.get("turbine_hall")
    if old:
        mesh = old.data
        bpy.data.objects.remove(old)
        bpy.data.meshes.remove(mesh)
    shells = hall()
    mesh = GAS["mesh_of"]("turbine_hall", shells)
    GAS["write_obj"](mesh, os.path.join(models, "turbine_hall"), "turbine_hall", "turbine_hall.py")
    scene.collection.objects.link(bpy.data.objects.new("turbine_hall", mesh))
    bpy.data.libraries.write(os.path.join(models, "turbine_hall.blend"), {scene}, compress=True)
    xyz = np.array([v.co for v in mesh.vertices])
    return {
        "shells": len(shells),
        "triangles": sum(len(p.vertices) - 2 for p in mesh.polygons),
        "low": [round(float(v), 3) for v in xyz.min(0)],
        "high": [round(float(v), 3) for v in xyz.max(0)],
        "kb": os.path.getsize(os.path.join(models, "turbine_hall.obj")) // 1024,
    }
