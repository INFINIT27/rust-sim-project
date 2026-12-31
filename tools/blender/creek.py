"""The ground of experiment_12's creek, modelled in Blender: a small valley with a waterfall, a step and a narrows.

Run it with Blender, no window needed (the README in this directory says how):

    blender --background --factory-startup --python tools/blender/creek.py -- <repository>

It writes, to assets/creek/:

    ground.bin         the heights, which the water runs over and the app draws
    ground.jpg         the colours
    ground_slopes.jpg  the grain finer than the water's cells, as a normal map: looks only
    creek.blend        the scene itself (not in git)

All three are the same scene looked at from straight above, so they agree. x runs down the creek from
the inlet, y across it from the right bank, z up, in metres. The whole place is made up: no real creek
was measured. What is asked of it is in the constants below.
"""
import os
import sys

import numpy as np

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from grounds import Noise, Scene, broken_rock, run, smoothstep, write

LENGTH, WIDTH = 100.0, 18.0
# The heights' and the pictures' pixels. Two heights to a cell of the water; and a picture 8000 pixels
# long, as 8192 is the most some graphics cards take.
HEIGHT_PIXEL, PICTURE_PIXEL = 0.025, 0.0125
SEED = 12

# The bends: how far they swing, how long a pair of them is, and over how much of each end they grow.
BEND, BEND_LENGTH, BEND_EASE = 2.5, 45.0, 11.0
HALF_WIDTH = 2.9
BANK, SLOPE = 0.75, 0.014
# A rise between each two bends and a dip in each; a bar of gravel on the inside of each.
RIFFLE, BAR = 0.08, 0.34
# The waterfall: a cliff straight across the valley. The brink's place, how far it drops, and how far
# down the valley its face runs, on average, are also in src/projects/fluids/constants.rs (a test holds
# them together): the water leaves the ground at the brink and falls.
FALL_X, FALL_DROP, FALL_FACE = 45.0, 1.5, 0.75
POOL_DEPTH, POOL_HALF = 0.6, 2.4
# A step of rock, with a pool under it.
STEP_X, STEP_DROP = 58.0, 0.30
# The narrows: from, to, and half the channel's width in them; their walls' height.
NARROWS_FROM, NARROWS_TO, NARROWS_HALF, WALL = 76.0, 84.0, 1.5, 1.15
# The steeper run it leaves the scene by, which keeps what is downstream out of it.
RUN_X, RUN_SLOPE = 95.5, 0.08


def swing(x):
    return smoothstep(0, BEND_EASE, x) * (1 - smoothstep(LENGTH - BEND_EASE, LENGTH, x))


def middle(x):
    return WIDTH / 2 + BEND * swing(x) * np.sin(2 * np.pi * x / BEND_LENGTH)


def narrow(x):
    """1 in the narrows, 0 outside them."""
    return smoothstep(NARROWS_FROM - 3.0, NARROWS_FROM, x) * (1 - smoothstep(NARROWS_TO, NARROWS_TO + 3.5, x))


def half_width(x):
    wide = HALF_WIDTH + 0.30 * np.sin(x / 3.3) + 0.22 * np.sin(x / 1.4 + 1)
    return wide + (NARROWS_HALF - wide) * narrow(x)


def hump(x, at, reach):
    return np.exp(-(((x - at) / reach) ** 2))


def valley(x, face=FALL_FACE, step=STEP_X):
    """The even bed: its slope, the waterfall, the step and the run at the end."""
    z = SLOPE * (LENGTH - x) - RUN_SLOPE * np.maximum(x - RUN_X, 0)
    z = z + STEP_DROP * (1 - smoothstep(step, step + 0.35, x))
    return z + FALL_DROP * (1 - smoothstep(FALL_X, FALL_X + face, x))


def water_level(x):
    """About where the water stands, for where stones are wet and where moss grows. Paint only."""
    return valley(x) + 0.20 + 0.12 * hump(x, 48.0, 2.5) + 0.08 * narrow(x)


def ground(x, y):
    """The ground without its stones, and how much of each place is grass, rock, gravel and joints in the rock."""
    big, small = Noise(SEED), Noise(SEED + 1)
    gorge = narrow(x)
    half = half_width(x) + (0.40 - 0.25 * gorge) * big.layers(x / 2.1, y / 2.1, 3)
    side = (y - middle(x)) / half
    out = np.abs(side)
    turn = swing(x) * np.sin(2 * np.pi * x / BEND_LENGTH) * np.sign(side)
    # The outer bank of a bend is cut steep, the inner one slopes; the narrows' walls are steeper yet.
    steep = (0.40 - 0.20 * turn) * (1 - gorge) + 0.24 * gorge
    lift = smoothstep(1.0, 1.0 + steep, out)
    bank = (BANK + (WALL - BANK) * gorge + 0.14 * big.layers(x / 3.7, y / 3.7, 3)) * lift
    face = lift * (1 - lift) * 4
    bank = bank - face * 0.14 * np.abs(small.layers(x / 0.6, y / 1.6, 3))
    meadow = 0.05 * np.maximum((out - 1.0 - steep) * half, 0) + 0.05 * small.layers(x / 0.9, y / 0.9, 3) * lift

    # The step does not run straight across.
    step = STEP_X + 0.75 * big.layers(y / 1.7, y * 0 + 8.1, 3)

    # The bed: a shallow dish, riffles and pools, bars, and lumps of gravel.
    dish = 0.10 * np.minimum(out, 1.0) ** 2
    level = 1 - np.maximum.reduce([gorge, hump(x, FALL_X + 1, 3.5), hump(x, STEP_X, 2.0)])
    riffles = RIFFLE * swing(x) * np.cos(4 * np.pi * x / BEND_LENGTH) * level
    bar = BAR * smoothstep(0.10, 0.95, out) * np.maximum(-turn, 0) - 0.05 * smoothstep(0.2, 0.7, out) * np.maximum(turn, 0)
    lumps = 0.045 * big.layers(x / 1.2, y / 1.2, 3) + 0.014 * small.layers(x / 0.15, y / 0.15, 3)
    bed = dish + (riffles + bar * level + lumps) * (1 - lift)
    # What falling water scours: a wide pool under the waterfall and a small one under the step.
    pool = POOL_DEPTH * hump(x, FALL_X + 2.4, POOL_HALF / 1.6) * smoothstep(FALL_X + 0.4, FALL_X + 1.3, x) * (1 - smoothstep(0.9, 1.35, out))
    pool = pool + 0.16 * hump(x, step + 1.2, 0.7) * (1 - smoothstep(0.7, 1.0, out))

    # The cliff: straight at its brink, and its foot nearer or further along it, in ledges.
    jut = 1 + 0.28 * np.clip(big.layers(y / 1.1, y * 0 + 5.7, 3), -1, 1)
    z = valley(x, FALL_FACE * jut, step) + bed + bank + meadow - pool
    fallen = (x - FALL_X) / (FALL_FACE * jut)
    shelf = 0.10 * np.sin(5 * np.pi * np.clip(fallen, 0, 1)) * np.clip(fallen, 0, 1) * np.clip(1 - fallen, 0, 1) * 4
    z = z + shelf

    # Bare, broken rock: the waterfall's lip and face over the whole valley, the step's in the channel,
    # and the narrows' walls and bed.
    lip = smoothstep(FALL_X - 1.6, FALL_X - 0.5, x + 0.5 * small.layers(x / 0.8, y / 0.8, 2)) * (1 - smoothstep(FALL_X + 1.1, FALL_X + 1.7, x))
    lip = lip * np.maximum(1 - lift, smoothstep(FALL_X - 0.45, FALL_X - 0.05, x + 0.2 * small.layers(x / 0.5, y / 0.5, 2)))
    ledge = smoothstep(step - 1.5, step - 0.6, x) * (1 - smoothstep(step + 0.6, step + 1.1, x)) * (1 - smoothstep(1.2, 1.7, out))
    walls = gorge * (1 - smoothstep(1.35, 1.9, out + 0.25 * small.layers(x / 0.7, y / 0.7, 3)))
    rock = np.maximum.reduce([lip, ledge, walls])
    blocks, joint = np.zeros(x.shape), np.zeros(x.shape)
    for k, (a, b, count) in enumerate(((42.5, 47.5, 200), (56.0, 59.6, 150), (72.5, 88.0, 620))):
        zone = (x > a) & (x < b)
        there, between = broken_rock(x, y, zone, (a, b), WIDTH, SEED + 2 + k, count)
        blocks, joint = np.where(zone, there, blocks), np.where(zone, between, joint)
    # Lower blocks where the water is shallow: it should run over them, not round.
    z = z + rock * (blocks * (0.45 + 0.55 * lift) - joint * (0.5 + 0.5 * lift))

    grass = smoothstep(0.80, 1.0, lift + 0.16 * small.layers(x / 0.35, y / 0.35, 3)) * (1 - rock)
    gravel = 1 - smoothstep(0.02, 0.35, lift + 0.1 * small.layers(x / 0.5, y / 0.5, 2))
    return z, grass, rock * (1 - grass), gravel * (1 - rock), rock * joint / 0.10


def build_creek(root):
    made = Scene(LENGTH, WIDTH, ground, water_level, SEED + 9)
    rng = made.rng
    large, middling, little = made.kinds(9, 5, "Boulder"), made.kinds(8, 4, "Rock"), made.kinds(8, 3, "Cobble")
    across = lambda a, side: float(middle(np.array(a)) + side * half_width(np.array(a)))
    # Clear of the brink, the face and the step, which the water should have to itself.
    clear = lambda a, before, after: not (FALL_X - before < a < FALL_X + after or abs(a - STEP_X) < before)

    def scatter(kinds, count, ends, spread, size, keep):
        while count:
            a, side = rng.uniform(ends[0], LENGTH - ends[1]), spread()
            if not keep(a, side):
                continue
            made.lay(kinds, a, across(a, side), size(), rng.uniform(0.5, 0.60))
            count -= 1

    # Boulders a knee high, most of them out of the water.
    scatter(large, 75, (4, 6), lambda: rng.uniform(-0.95, 0.95), lambda: rng.uniform(0.28, 0.66), lambda a, s: clear(a, 1.6, 4.5) and not (narrow(a) > 0.5 and abs(s) < 0.6))
    # Blocks that came off the cliff, at its foot.
    for a, side, size in ((46.5, -0.85, 0.46), (46.9, 0.80, 0.42), (47.6, 1.02, 0.55), (47.4, -1.05, 0.50), (48.6, -0.78, 0.36), (49.3, 0.66, 0.34)):
        made.lay(large, a, across(a, side), size, 0.5)
    scatter(middling, 330, (1.2, 0.5), lambda: rng.normal(0, 0.72), lambda: float(np.clip(rng.lognormal(-1.85, 0.32), 0.10, 0.32)), lambda a, s: abs(s) < 1.12 and clear(a, 1.0, 1.4))
    scatter(little, 9000, (0.7, 0.1), lambda: rng.uniform(-1.02, 1.02), lambda: float(np.clip(rng.lognormal(-2.70, 0.38), 0.035, 0.15)), lambda a, s: clear(a, 0.5, 1.2) and not (narrow(a) > 0.5 and rng.uniform() < 0.7))
    return write(made, root, "creek", HEIGHT_PIXEL, PICTURE_PIXEL)


if __name__ == "__main__" and "--" in sys.argv:
    run(build_creek, "creek")
