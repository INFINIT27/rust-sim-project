"""What the grounds of the water experiments share: noise, broken rock, paint, stones, and the look from above.

`stream.py` and `creek.py` each say what their ground is; this makes a scene of it and writes its files. x
runs down the water from the inlet, y across it from the right bank, z up, in metres.
"""
import math
import os
import struct
import sys

import bpy
import numpy as np

# The side of the ground mesh's squares, before the stones are laid on it.
MESH = 0.04


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


class Noise:
    """Smooth noise in two dimensions, about -1 to 1, from a table of random values."""

    def __init__(self, seed):
        self.table = np.random.default_rng(seed).uniform(-1, 1, (256, 256))

    def at(self, x, y):
        i, j = np.floor(x).astype(int), np.floor(y).astype(int)
        u, v = x - i, y - j
        u, v = u * u * u * (u * (6 * u - 15) + 10), v * v * v * (v * (6 * v - 15) + 10)
        t = lambda a, b: self.table[(j + b) % 256, (i + a) % 256]
        return (t(0, 0) * (1 - u) + t(1, 0) * u) * (1 - v) + (t(0, 1) * (1 - u) + t(1, 1) * u) * v

    def layers(self, x, y, count, fall=0.5):
        total, size = 0, 1.0
        for k in range(count):
            total = total + size * self.at(x * 2**k + 17.3 * k, y * 2**k + 9.1 * k)
            size *= fall
        return total


def broken_rock(x, y, zone, along, width, seed, count):
    """Rock broken into blocks, each a little higher, lower or tilted: their heights, and the joints between.

    `count` blocks between the two `along` x and over `width`; only what is in `zone` is worked out."""
    rng = np.random.default_rng(seed)
    seeds = np.stack([rng.uniform(along[0], along[1], count), rng.uniform(0, width, count)], 1)
    near = np.full(x.shape, 9.0)
    second = np.full(x.shape, 9.0)
    which = np.zeros(x.shape, int)
    for k, (a, b) in enumerate(seeds):
        away = np.where(zone, np.hypot((x - a) * 1.5, y - b), 9.0)
        nearer = away < near
        second = np.where(nearer, near, np.minimum(second, away))
        which = np.where(nearer, k, which)
        near = np.where(nearer, away, near)
    tall, tilt_x, tilt_y = rng.uniform(-0.11, 0.11, count), rng.uniform(-0.09, 0.09, count), rng.uniform(-0.07, 0.07, count)
    blocks = tall[which] + tilt_x[which] * (x - seeds[which, 0]) + tilt_y[which] * (y - seeds[which, 1])
    return blocks, 0.10 * (1 - smoothstep(0.0, 0.09, second - near))


def nodes_of(name):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    tree = material.node_tree
    tree.nodes.clear()
    return material, tree


class Paint:
    """A material's colour and bumps, and what of it to look at: 'colour', 'normal' or 'height'."""

    def __init__(self, name, of_object=False):
        self.of_object = of_object
        self.material, self.tree = nodes_of(name)
        self.place = self.node("ShaderNodeNewGeometry")

    def node(self, kind, **settings):
        node = self.tree.nodes.new(kind)
        for key, value in settings.items():
            setattr(node, key, value)
        return node

    def join(self, a, b):
        self.tree.links.new(a, b)

    def value(self, name):
        kind = "OBJECT" if self.of_object else "GEOMETRY"
        return self.node("ShaderNodeAttribute", attribute_name=name, attribute_type=kind).outputs["Fac"]

    def math(self, how, a, b):
        node = self.node("ShaderNodeMath", operation=how)
        for socket, given in zip(node.inputs, (a, b)):
            if isinstance(given, (int, float)):
                socket.default_value = given
            else:
                self.join(given, socket)
        return node.outputs[0]

    def noise(self, scale, detail=6.0, stretch=None):
        node = self.node("ShaderNodeTexNoise")
        node.inputs["Scale"].default_value = scale
        node.inputs["Detail"].default_value = detail
        self.join(self.spot(stretch), node.inputs["Vector"])
        return node.outputs[0]

    def spot(self, stretch=None):
        if stretch is None:
            return self.place.outputs["Position"]
        node = self.node("ShaderNodeMapping")
        node.inputs["Scale"].default_value = stretch
        self.join(self.place.outputs["Position"], node.inputs["Vector"])
        return node.outputs[0]

    def stones(self, scale):
        node = self.node("ShaderNodeTexVoronoi")
        node.inputs["Scale"].default_value = scale
        self.join(self.spot(), node.inputs["Vector"])
        return node.outputs["Distance"], node.outputs["Color"]

    def ramp(self, value, stops):
        node = self.node("ShaderNodeValToRGB")
        ramp = node.color_ramp
        while len(ramp.elements) < len(stops):
            ramp.elements.new(0.5)
        for element, (at, colour) in zip(ramp.elements, stops):
            element.position = at
            element.color = (*colour, 1)
        self.join(value, node.inputs[0])
        return node.outputs[0]

    def mix(self, share, a, b, how="MIX"):
        node = self.node("ShaderNodeMixRGB", blend_type=how)
        for socket, given in zip(node.inputs, (share, a, b)):
            if isinstance(given, (int, float)):
                socket.default_value = given
            elif isinstance(given, tuple):
                socket.default_value = (*given, 1)
            else:
                self.join(given, socket)
        return node.outputs[0]

    def finish(self, colour, bumps):
        """`bumps` is a height in metres."""
        bump = self.node("ShaderNodeBump")
        bump.inputs["Strength"].default_value = 1.0
        bump.inputs["Distance"].default_value = 1.0
        self.join(bumps, bump.inputs["Height"])
        up = self.node("ShaderNodeVectorMath", operation="MULTIPLY_ADD")
        self.join(bump.outputs[0], up.inputs[0])
        up.inputs[1].default_value = (0.5, 0.5, 0.5)
        up.inputs[2].default_value = (0.5, 0.5, 0.5)
        split = self.node("ShaderNodeSeparateXYZ")
        self.join(self.place.outputs["Position"], split.inputs[0])
        self.seen = {"colour": colour, "normal": up.outputs[0], "height": split.outputs[2]}
        self.light = self.node("ShaderNodeEmission")
        self.join(self.light.outputs[0], self.node("ShaderNodeOutputMaterial").inputs[0])
        self.show("colour")
        return self

    def show(self, what):
        self.join(self.seen[what], self.light.inputs["Color"])


def wetness(p):
    """1 under and just over the water, 0 well above it."""
    split = p.node("ShaderNodeSeparateXYZ")
    p.join(p.place.outputs["Position"], split.inputs[0])
    level = p.value("level")
    over = p.math("SUBTRACT", split.outputs[2], level)
    node = p.node("ShaderNodeMapRange")
    node.inputs["From Min"].default_value = 0.02
    node.inputs["From Max"].default_value = 0.16
    node.inputs["To Min"].default_value = 1.0
    node.inputs["To Max"].default_value = 0.0
    p.join(p.math("ADD", over, p.math("MULTIPLY", p.math("SUBTRACT", p.noise(3.0), 0.5), 0.15)), node.inputs["Value"])
    return node.outputs[0]


def rock_colour(p):
    base = p.ramp(p.noise(1.6), [(0.3, (0.13, 0.125, 0.12)), (0.5, (0.24, 0.23, 0.215)), (0.72, (0.36, 0.34, 0.31))])
    specks = p.ramp(p.noise(60.0, 2.0), [(0.38, (0.55, 0.55, 0.55)), (0.6, (1.15, 1.15, 1.15))])
    return p.mix(1.0, base, specks, "MULTIPLY")


def rock_bumps(p):
    rough = p.math("MULTIPLY", p.noise(9.0, 8.0), 0.035)
    return p.math("ADD", rough, p.math("MULTIPLY", p.noise(45.0, 3.0), 0.005))


def paint_ground():
    p = Paint("Ground")
    distance, each = p.stones(22.0)
    pebble = p.ramp(each, [(0.1, (0.10, 0.09, 0.075)), (0.45, (0.23, 0.20, 0.16)), (0.7, (0.34, 0.31, 0.26)), (0.95, (0.48, 0.45, 0.40))])
    shade = p.ramp(distance, [(0.35, (1, 1, 1)), (0.75, (0.35, 0.33, 0.30))])
    gravel = p.mix(1.0, pebble, shade, "MULTIPLY")
    gravel = p.mix(p.ramp(p.noise(0.9), [(0.45, (0, 0, 0)), (0.65, (0.7, 0.7, 0.7))]), gravel, (0.27, 0.225, 0.155))
    earth = p.ramp(p.noise(5.0, 9.0), [(0.3, (0.07, 0.045, 0.028)), (0.7, (0.21, 0.145, 0.09))])
    blades = p.noise(38.0, 5.0, (1.0, 0.45, 1.0))
    grass = p.ramp(blades, [(0.3, (0.022, 0.045, 0.010)), (0.52, (0.07, 0.125, 0.025)), (0.75, (0.19, 0.235, 0.065))])
    grass = p.mix(p.ramp(p.noise(0.55), [(0.42, (0, 0, 0)), (0.68, (0.55, 0.55, 0.55))]), grass, (0.17, 0.165, 0.06))
    colour = p.mix(p.value("gravel"), earth, gravel)
    joints = p.math("MULTIPLY", p.value("joint"), 0.7)
    colour = p.mix(p.value("rock"), colour, p.mix(joints, rock_colour(p), (0.05, 0.047, 0.042)))
    dark = p.math("MULTIPLY", wetness(p), 0.45)
    colour = p.mix(dark, colour, p.mix(1.0, colour, (0.32, 0.33, 0.30), "MULTIPLY"))
    colour = p.mix(p.value("grass"), colour, grass)
    pebbles = p.math("MULTIPLY", p.math("SUBTRACT", 0.6, distance), 0.022)
    bumps = p.math("MULTIPLY", pebbles, p.value("gravel"))
    bumps = p.math("ADD", bumps, p.math("MULTIPLY", rock_bumps(p), p.value("rock")))
    bumps = p.math("ADD", bumps, p.math("MULTIPLY", p.math("MULTIPLY", blades, 0.05), p.value("grass")))
    bumps = p.math("ADD", bumps, p.math("MULTIPLY", p.noise(12.0, 6.0), 0.012))
    return p.finish(colour, bumps)


def paint_stone():
    p = Paint("Stone", of_object=True)
    colour = rock_colour(p)
    tint = p.node("ShaderNodeObjectInfo")
    colour = p.mix(1.0, colour, p.ramp(tint.outputs["Random"], [(0, (0.7, 0.68, 0.64)), (0.5, (1.0, 0.95, 0.86)), (1, (1.35, 1.3, 1.22))]), "MULTIPLY")
    wet = wetness(p)
    # Moss on what faces up, above the water.
    split = p.node("ShaderNodeSeparateXYZ")
    p.join(p.place.outputs["Normal"], split.inputs[0])
    moss = p.ramp(p.math("MULTIPLY", split.outputs[2], p.noise(2.2)), [(0.50, (0, 0, 0)), (0.62, (0.85, 0.85, 0.85))])
    moss = p.math("MULTIPLY", moss, p.math("SUBTRACT", 1.0, wet))
    green = p.ramp(p.noise(28.0), [(0.3, (0.03, 0.05, 0.012)), (0.7, (0.13, 0.16, 0.04))])
    colour = p.mix(p.math("MULTIPLY", wet, 0.6), colour, p.mix(1.0, colour, (0.30, 0.31, 0.29), "MULTIPLY"))
    colour = p.mix(moss, colour, green)
    return p.finish(colour, rock_bumps(p))


def stone_mesh(name, seed, fine):
    """A boulder about one across its middle: a ball cut by planes, then worn."""
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=fine, radius=1)
    thing = bpy.context.object
    mesh = thing.data
    mesh.name = name
    at = np.empty(3 * len(mesh.vertices))
    mesh.vertices.foreach_get("co", at)
    at = at.reshape(-1, 3)
    way = at / np.linalg.norm(at, axis=1, keepdims=True)
    rng = np.random.default_rng(seed)
    planes = rng.normal(size=(15, 3))
    planes /= np.linalg.norm(planes, axis=1, keepdims=True)
    reach = rng.uniform(0.68, 1.0, 15) / np.maximum(way @ planes.T, 1e-3)
    # A smooth least of the planes' distances: rounded edges.
    size = (np.sum(np.minimum(reach, 9.0) ** -14.0, axis=1) + 1.1**-14.0) ** (-1 / 14.0)
    noise = Noise(seed + 50)
    worn = noise.layers(way[:, 0] * 2.6 + way[:, 2] * 1.7 + 40, way[:, 1] * 2.6 - way[:, 2] * 1.3 + 40, 4)
    at = way * (size * (1 + 0.055 * worn))[:, None]
    mesh.vertices.foreach_set("co", at.ravel())
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), bool))
    mesh.update()
    bpy.data.objects.remove(thing)
    return mesh


def attribute(mesh, name, values):
    mesh.attributes.new(name, "FLOAT", "POINT").data.foreach_set("value", np.asarray(values, np.float32).ravel())


class Scene:
    """A scene of a ground: a mesh from `ground(x, y)`, and the stones laid on it.

    `ground` gives the height, and how much of each place is grass, rock, gravel and joints in the rock;
    `water_level(x)` is about where the water stands, for the paint."""

    def __init__(self, length, width, ground, water_level, seed):
        self.length, self.width, self.water_level = length, width, water_level
        bpy.ops.wm.read_factory_settings(use_empty=True)
        self.paints = [paint_ground(), paint_stone()]
        self.home = bpy.context.scene.collection
        nx, ny = round(length / MESH) + 1, round(width / MESH) + 1
        x, y = np.meshgrid(np.linspace(0, length, nx), np.linspace(0, width, ny))
        self.z, grass, rock, gravel, joint = ground(x, y)
        mesh = bpy.data.meshes.new("Ground")
        first = (np.arange(ny - 1)[:, None] * nx + np.arange(nx - 1)).ravel()
        faces = np.stack([first, first + 1, first + 1 + nx, first + nx], 1)
        mesh.vertices.add(nx * ny)
        mesh.vertices.foreach_set("co", np.stack([x, y, self.z], -1).astype(np.float32).ravel())
        mesh.loops.add(faces.size)
        mesh.loops.foreach_set("vertex_index", faces.ravel().astype(np.int32))
        mesh.polygons.add(len(faces))
        mesh.polygons.foreach_set("loop_start", np.arange(0, faces.size, 4, dtype=np.int32))
        mesh.polygons.foreach_set("use_smooth", np.ones(len(faces), bool))
        mesh.update(calc_edges=True)
        for name, values in (("grass", grass), ("rock", rock), ("gravel", gravel), ("joint", joint), ("level", water_level(x))):
            attribute(mesh, name, values)
        mesh.materials.append(self.paints[0].material)
        self.home.objects.link(bpy.data.objects.new("Ground", mesh))
        self.rng = np.random.default_rng(seed)

    def height(self, a, b):
        ny, nx = self.z.shape
        return self.z[min(max(round(b / MESH), 0), ny - 1), min(max(round(a / MESH), 0), nx - 1)]

    def kinds(self, count, fine, name):
        """`count` stones to lay copies of."""
        made = [stone_mesh(f"{name} {k}", 100 * fine + k, fine) for k in range(count)]
        for mesh in made:
            mesh.materials.append(self.paints[1].material)
        return made

    def lay(self, kinds, a, b, size, sink):
        # Sunk by half at least: seen from above, what overhangs would stand as a pillar.
        rng = self.rng
        mesh = kinds[rng.integers(len(kinds))]
        stone = bpy.data.objects.new("Stone", mesh)
        flat = rng.uniform(0.62, 0.9)
        stone.scale = (size * rng.uniform(0.9, 1.25), size * rng.uniform(0.75, 1.0), size * flat)
        stone.rotation_euler = (rng.uniform(-0.3, 0.3), rng.uniform(-0.3, 0.3), rng.uniform(0, 2 * math.pi))
        stone.location = (a, b, self.height(a, b) + size * flat * (1 - 2 * sink))
        # Its own level, for the wet band: stones share meshes, so an object's property.
        stone["level"] = float(self.water_level(np.array(a)))
        self.home.objects.link(stone)


def looker(length, width):
    scene = bpy.context.scene
    camera = bpy.data.cameras.new("Above")
    camera.type = "ORTHO"
    camera.ortho_scale = length
    camera.clip_end = 50
    holder = bpy.data.objects.new("Above", camera)
    holder.location = (length / 2, width / 2, 20)
    scene.collection.objects.link(holder)
    scene.camera = holder
    scene.render.engine = "CYCLES"
    scene.cycles.max_bounces = 0
    scene.cycles.use_denoising = False
    scene.cycles.use_adaptive_sampling = False
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_mode = "RGB"
    scene.render.image_settings.color_depth = "32"
    return scene


def look(made, what, pixel, samples, folder):
    """The scene from straight above: rows from y = 0, each from x = 0."""
    scene = bpy.context.scene
    for paint in made.paints:
        paint.show(what)
    scene.render.resolution_x, scene.render.resolution_y = round(made.length / pixel), round(made.width / pixel)
    scene.cycles.samples = samples
    scene.cycles.pixel_filter_type = "BOX" if samples == 1 else "BLACKMAN_HARRIS"
    scene.cycles.filter_width = 0.01 if samples == 1 else 1.5
    path = os.path.join(folder, what + ".exr")
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    image = bpy.data.images.load(path)
    image.colorspace_settings.name = "Non-Color"
    out = np.empty(len(image.pixels), np.float32)
    image.pixels.foreach_get(out)
    out = out.reshape(image.size[1], image.size[0], image.channels)[..., :3]
    bpy.data.images.remove(image)
    os.remove(path)
    return out


def write_jpeg(path, values, quality):
    """`values` 0..1 as the file holds them, rows from y = 0; the file's first row is the last of them."""
    rows, columns, _ = values.shape
    image = bpy.data.images.new("out", columns, rows)
    image.colorspace_settings.name = "Non-Color"
    full = np.ones((rows, columns, 4), np.float32)
    full[..., :3] = np.clip(values, 0, 1)
    image.pixels.foreach_set(full.ravel())
    image.filepath_raw = path
    image.file_format = "JPEG"
    image.save(quality=quality)
    bpy.data.images.remove(image)


def blurred(z, across):
    """The mean of a square `across` pixels wide, an odd number, round each."""
    for axis in (0, 1):
        pad = [(0, 0), (0, 0)]
        pad[axis] = (across // 2 + 1, across // 2)
        sums = np.cumsum(np.pad(z, pad, mode="edge").astype(np.float64), axis)
        upper = np.take(sums, np.arange(across, sums.shape[axis]), axis)
        lower = np.take(sums, np.arange(0, sums.shape[axis] - across), axis)
        z = (upper - lower) / across
    return z


def write(made, root, name, height_pixel, picture_pixel):
    """Look at the scene and write `assets/<name>/`: its heights, its two pictures and the scene itself."""
    folder = os.path.join(root, "assets", name)
    os.makedirs(folder, exist_ok=True)
    looker(made.length, made.width)
    z = look(made, "height", height_pixel, 1, folder)[..., 0]
    colour = look(made, "colour", picture_pixel, 16, folder)
    normal = look(made, "normal", picture_pixel, 16, folder) * 2 - 1
    for paint in made.paints:
        paint.show("colour")
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(folder, name + ".blend"), compress=True)

    # Lowest place 0, in steps of a tenth of a millimetre.
    z = z - z.min()
    step = 1e-4
    with open(os.path.join(folder, "ground.bin"), "wb") as out:
        out.write(b"GRND" + struct.pack("<IIff", z.shape[1], z.shape[0], height_pixel, step))
        out.write(np.round(z / step).astype("<u2").tobytes())

    # A little darker and stronger than painted, for the app's bright sun.
    colour = 0.8 * np.clip(colour, 0, 1) ** 1.12
    srgb = np.where(colour <= 0.0031308, 12.92 * colour, 1.055 * np.maximum(colour, 1e-9) ** (1 / 2.4) - 0.055)
    write_jpeg(os.path.join(folder, "ground.jpg"), srgb, 88)

    # What the slopes have beyond those of the ground as the app draws it, from cells of 5 cm
    # with a slope between the middles of each two: about the mean over 10 cm.
    coarse = blurred(z, 2 * round(0.05 / height_pixel) + 1)
    along = np.gradient(coarse, height_pixel, axis=1)
    across = np.gradient(coarse, height_pixel, axis=0)
    twice = round(height_pixel / picture_pixel)
    larger = lambda v: np.repeat(np.repeat(v, twice, 0), twice, 1)
    steepness = np.maximum(normal[..., 2], 0.2)
    dx = np.clip(-normal[..., 0] / steepness - larger(along), -1.2, 1.2)
    dy = np.clip(-normal[..., 1] / steepness - larger(across), -1.2, 1.2)
    # Less of it on steep faces: a picture from above smears there, and its grain would turn to blotches.
    calm = 1 / (1 + 2.5 * larger(along**2 + across**2))
    dx, dy = dx * calm, dy * calm
    fine = np.stack([-dx, -dy, np.ones_like(dx)], -1)
    fine /= np.linalg.norm(fine, axis=-1, keepdims=True)
    write_jpeg(os.path.join(folder, "ground_slopes.jpg"), fine * 0.5 + 0.5, 85)
    return f"ok: {z.shape[1]} by {z.shape[0]}, {z.max():.2f} m from lowest to highest, Blender {bpy.app.version_string}"


def run(build, name):
    """`build(root)` for the folder after `--`, how it went going to `target/<name>-ground.txt`."""
    root = sys.argv[sys.argv.index("--") + 1]
    try:
        result = build(root)
    except Exception:
        import traceback

        result = traceback.format_exc()
    with open(os.path.join(root, "target", name + "-ground.txt"), "w", encoding="utf-8") as out:
        out.write(result)
