"""The ground of experiment_11's stream, modelled in Blender: its bed, banks, rock ledge, boulders and stones.

Run it with Blender, no window needed (the README in this directory says how):

    blender --background --factory-startup --python tools/blender/stream.py -- <repository>

It writes, to assets/stream/:

    ground.bin         the heights, which the water runs over and the app draws
    ground.jpg         the colours
    ground_slopes.jpg  the grain finer than the water's cells, as a normal map: looks only
    stream.blend       the scene itself (not in git)

All three are the same scene looked at from straight above, so they agree. x runs down the stream from
the inlet, y across it from the right bank, z up, in metres. The whole place is made up: no real
stream was measured. What is asked of it is in the constants below.
"""
import os
import sys

import numpy as np

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from grounds import Noise, Scene, broken_rock, run, smoothstep, write

LENGTH, WIDTH = 60.0, 14.0
# The heights' and the pictures' pixels.
HEIGHT_PIXEL, PICTURE_PIXEL = 0.02, 0.01
SEED = 11

# The stream bends gently from side to side.
BEND, BEND_LENGTH = 1.1, 41.0
HALF_WIDTH = 3.3
BANK = 1.25
# A ledge of rock across it, that holds the water back.
LEDGE_X, LEDGE_RISE, LEDGE_DROP = 38.0, 0.34, 0.75
# The bed's fall, and the steeper run it leaves the scene by, which keeps what is downstream out of it.
SLOPE, RUN_X, RUN_SLOPE = 0.018, 55.5, 0.10

# Large boulders, placed by hand: x, how far from the middle (in half widths), size.
BOULDERS = [
    (9.5, -0.45, 0.85), (11.0, -0.20, 0.55), (17.5, 0.35, 1.05), (18.9, 0.62, 0.6), (24.5, -0.55, 0.8),
    (27.0, 0.15, 0.9), (28.3, 0.02, 0.5), (32.5, 0.7, 0.75), (36.6, -1.08, 0.7), (37.0, 1.1, 0.75),
    (43.8, 0.5, 0.7), (46.5, -0.6, 0.85), (50.5, 0.25, 0.75), (52.0, -0.35, 0.6),
]


def middle(x):
    return WIDTH / 2 + BEND * np.sin(2 * np.pi * (x - 4) / BEND_LENGTH)


def half_width(x):
    narrow = 0.75 * np.exp(-(((x - LEDGE_X) / 2.5) ** 2))
    return HALF_WIDTH + 0.35 * np.sin(x / 3.1) + 0.25 * np.sin(x / 1.27 + 1) - narrow


def floor(x):
    """The bed along the middle, without the ledge: a pool below it, and the steep run at the end."""
    z = 1.6 - SLOPE * x - LEDGE_DROP * smoothstep(LEDGE_X, LEDGE_X + 2.6, x)
    z = z - 0.40 * np.exp(-(((x - LEDGE_X - 4.6) / 1.5) ** 2))
    z = z - RUN_SLOPE * np.maximum(x - RUN_X, 0) + 0.14 * np.exp(-(((x - RUN_X + 0.4) / 1.2) ** 2))
    return z + 0.07 * np.sin(x / 2.4) * (1 - smoothstep(32, 35, x))


def water_level(x):
    """About where the water stands, for where stones are wet and where moss grows. Paint only."""
    pool = 1.6 - SLOPE * LEDGE_X + LEDGE_RISE + 0.24
    above = np.maximum(pool, 1.6 - SLOPE * x + 0.30)
    below = 1.6 - LEDGE_DROP - SLOPE * x - RUN_SLOPE * np.maximum(x - RUN_X, 0) + 0.32
    return above + (below - above) * smoothstep(LEDGE_X, LEDGE_X + 1.8, x)


def ground(x, y):
    """The ground without its stones, and how much of each place is grass, rock, gravel and joints in the rock."""
    big, small = Noise(SEED), Noise(SEED + 1)
    half = half_width(x) + 0.45 * big.layers(x / 2.3, y / 2.3, 3)
    side = (y - middle(x)) / half
    out = np.abs(side)
    turn = np.sin(2 * np.pi * (x - 4) / BEND_LENGTH) * np.sign(side)
    # The outer bank of a bend is cut steep, the inner one slopes.
    steep = 0.42 - 0.22 * turn
    lift = smoothstep(1.0, 1.0 + steep, out)
    bank = (BANK + 0.18 * big.layers(x / 3.7, y / 3.7, 3)) * lift
    # Slips and gullies down its face.
    face = lift * (1 - lift) * 4
    bank = bank - face * 0.22 * np.abs(small.layers(x / 0.7, y / 1.9, 3))
    meadow = 0.05 * np.maximum((out - 1.0 - steep) * half, 0) + 0.05 * small.layers(x / 0.9, y / 0.9, 3) * lift
    dish = 0.22 * np.minimum(out, 1.0) ** 2
    bar = 0.42 * smoothstep(0.15, 0.95, out) * np.maximum(-turn, 0) * (out < 1.6)
    bar = bar * (1 - np.exp(-(((x - LEDGE_X) / 5.0) ** 2)))
    lumps = (0.07 * big.layers(x / 1.3, y / 1.3, 3) + 0.018 * small.layers(x / 0.16, y / 0.16, 3)) * (1 - lift)
    z = floor(x) + dish + bar * (1 - lift) + bank + meadow + lumps
    # The ledge: beds of rock broken into blocks, each a little higher, lower or tilted.
    zone = np.abs(x - LEDGE_X) < 4.5
    blocks, joint = broken_rock(x, y, zone, (LEDGE_X - 3.5, LEDGE_X + 4), WIDTH, SEED + 2, 260)
    crest = LEDGE_X + 0.5 * big.layers(y / 1.9, y * 0 + 3.3, 2)
    along = x - crest
    shape = smoothstep(-2.6, -0.4, along) * (1 - smoothstep(0.1, 1.9, along))
    # A notch where most of the water goes over.
    notch = 0.20 * np.exp(-(((y - middle(np.array(LEDGE_X)) + 0.7) / 0.8) ** 2))
    stone = smoothstep(-2.9, -1.2, along) * (1 - smoothstep(1.7, 2.9, along))
    z = z + (LEDGE_RISE - notch) * shape * (1 - lift) + stone * (blocks - joint)
    grass = smoothstep(0.80, 1.0, lift + 0.16 * small.layers(x / 0.35, y / 0.35, 3)) * (1 - stone * (1 - smoothstep(1.35, 1.7, out)))
    gravel = 1 - smoothstep(0.02, 0.35, lift + 0.1 * small.layers(x / 0.5, y / 0.5, 2))
    return z, grass, stone * (1 - grass), gravel * (1 - stone), stone * joint / 0.10


def build_stream(root):
    made = Scene(LENGTH, WIDTH, ground, water_level, SEED + 3)
    rng = made.rng
    large, middling, little = made.kinds(9, 6, "Boulder"), made.kinds(8, 5, "Rock"), made.kinds(8, 3, "Cobble")
    for a, side, size in BOULDERS:
        made.lay(large, a, float(middle(np.array(a)) + side * half_width(np.array(a))), size * 1.12, rng.uniform(0.5, 0.56))
    count = 0
    while count < 170:
        a, side = rng.uniform(1.2, LENGTH - 0.5), rng.normal(0, 0.75)
        if abs(side) > 1.12 or (abs(a - LEDGE_X) < 2.2 and abs(side) < 0.8):
            continue
        b = float(middle(np.array(a)) + side * half_width(np.array(a)))
        made.lay(middling, a, b, float(np.clip(rng.lognormal(-1.55, 0.35), 0.12, 0.42)) * 1.2, rng.uniform(0.5, 0.62))
        count += 1
    count = 0
    while count < 5200:
        a, side = rng.uniform(0.7, LENGTH - 0.1), rng.uniform(-1.02, 1.02)
        if abs(a - LEDGE_X) < 1.6 and abs(side) < 0.9 and rng.uniform() < 0.85:
            continue
        b = float(middle(np.array(a)) + side * half_width(np.array(a)))
        made.lay(little, a, b, float(np.clip(rng.lognormal(-2.65, 0.38), 0.035, 0.17)) * 1.2, rng.uniform(0.5, 0.62))
        count += 1
    return write(made, root, "stream", HEIGHT_PIXEL, PICTURE_PIXEL)


if __name__ == "__main__" and "--" in sys.argv:
    run(build_stream, "stream")
