"""Pebblepuff with more detail, for the realistic look (STG-16): the shape of `pebblepuff.py`, broken out of cracked rock, with
clear quartz on its shoulders and back, and a little lichen. Made up for Hobha (STG-15).

    blender --background --python assets/blender/fine/pebblepuff_fine.py -- FILE"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fine import Fine, ball, eyeballs, inside, limb, lumps, made, melted, onto, painted, paw, soft, unit  # noqa: E402
from pebblepuff import stone  # noqa: E402
from sculpt import crystal, without  # noqa: E402

MAIN, DEEP, PALE, SAND = 0xB5784A, 0x80522F, 0xD3A272, 0xDCC29A
NOSE, CLAW, LICHEN, QUARTZ, SMOKE = 0x54331F, 0xB9A68A, 0x8E9468, 0xE6F2F7, 0xC6DEE8


def broken(shape, seed, count, depth, keep=None):
    """Flat places on a round shape, as if pieces had been struck off. `keep` says where it stays round."""
    random = np.random.default_rng(seed)
    ways = unit(random.standard_normal((count, 3)))
    middle = np.array([0, 0, 0])
    spots = onto(shape, middle + ways * 3 + [0, 1, 0], -ways)
    step = 1e-3
    away = unit(np.stack([(shape(spots + np.eye(3)[i] * step) - shape(spots - np.eye(3)[i] * step)) for i in range(3)], 1))
    deep = random.uniform(0.25, 1.0, count) * depth

    def field(p):
        round_ = shape(p)
        cut = np.full(len(p), -9.0)
        for at, n, d in zip(spots, away, deep):
            cut = np.maximum(cut, (p - at) @ n + d)
        much = 1.0 if keep is None else 1 - keep(p)
        return -melted(0.012, lambda q: -round_, lambda q: -(cut - (1 - much) * 0.2))(p)

    return field


def rock_of(*more):
    large = lambda p: soft(lumps(p, 21, 0.2), 0.0, 1.0) * 0.6
    light = lambda p: soft(lumps(p, 22, 0.11), 0.2, 1.1) * 0.6
    lichen = lambda p: soft(lumps(p, 23, 0.035) + 0.9 * lumps(p, 24, 0.17), 1.15, 1.5) * 0.75 * soft(p[:, 1] - p[:, 2] * 0.6, 0.6, 1.1)
    return painted(MAIN, (large, DEEP), (light, PALE), *more, (lichen, LICHEN))


def head(one):
    skull = melted(0.12, ball((0, 1.41, 0), (0.42, 0.36, 0.36)), ball((0, 1.25, 0.05), (0.37, 0.18, 0.28)))
    skull = without(skull, lambda p: 1.68 - p[:, 1], 0.05)
    plain = melted(0.07, skull, ball((0, 1.235, 0.26), (0.18, 0.1, 0.12)))
    # The face stays round, so that eyes and mouth lie well on it.
    face_part = lambda p: soft(p[:, 2], 0.12, 0.2)
    rough = broken(plain, 41, 34, 0.032, face_part)
    face = eyeballs(rough, 0.155, 1.43, 0.16, 0.19, out=0.02, seam=0.025)
    muzzle = ball((0, 1.215, 0.36), (0.235, 0.125, 0.3))
    one.add_skin("rock", face, rock_of((inside(muzzle, 0.03, 25, 0.01), SAND)), "head", (-0.5, 0.99, -0.44), (0.5, 1.78, 0.5), 0.0285)
    nose = melted(0.015, ball((0, 1.308, 0.378), (0.047, 0.026, 0.026)), ball((0, 1.285, 0.388), (0.022, 0.024, 0.018)))
    one.add_skin("horn", nose, NOSE, "head", (-0.09, 1.24, 0.32), (0.09, 1.37, 0.44), 0.0125)
    one.face(face, eyes=(0.155, 1.43, 0.21, 0.22), mouth=(0, 1.2, 0.18, 0.15))

    def block(at, size, turn, seed, colour, edge=0.014):
        one.add_solid(stone(at, size, turn, seed=seed), colour, "head", edge=edge, kind="rock")
        one.recolour(painted(colour, (lambda p: soft(lumps(p, seed, 0.06), 0.1, 1.0) * 0.5, PALE), (lambda p: soft(lumps(p, seed + 50, 0.05), 0.9, 1.4) * 0.6, LICHEN)))

    for side, turn in ((1, -0.06), (-1, 0.1)):
        block((side * 0.16, 1.59, 0.275), (0.135, 0.032, 0.085), turn, 3 + side, DEEP)
        block((side * 0.4, 1.46, -0.02), (0.07, 0.11, 0.12), side * 0.12, 8 + side, DEEP, 0.018)
    # Plates that lie on the flat top, one over the other.
    for i, (x, y, z, w, h, d, turn) in enumerate((
        (-0.16, 1.672, 0.06, 0.15, 0.045, 0.14, 0.05), (0.13, 1.668, 0.07, 0.15, 0.042, 0.13, -0.06), (-0.14, 1.668, -0.17, 0.15, 0.05, 0.11, 0.02),
        (0.14, 1.672, -0.16, 0.14, 0.048, 0.12, -0.04), (-0.03, 1.722, -0.05, 0.16, 0.04, 0.15, 0.04), (0.06, 1.765, -0.06, 0.095, 0.034, 0.09, -0.06),
    )):  # fmt: skip
        block((x, y, z), (w, h, d), turn, 60 + i, MAIN if i % 2 else DEEP, 0.012)
    # Small crystals that grow out of a crack at the back of the head.
    for foot, tip, wide in (((-0.24, 1.62, -0.2), (-0.33, 1.76, -0.28), 0.03), ((-0.18, 1.64, -0.24), (-0.2, 1.75, -0.35), 0.024), ((0.27, 1.58, -0.2), (0.35, 1.69, -0.29), 0.027)):
        one.add_solid(crystal(foot, tip, wide), QUARTZ, "head", edge=0.003, kind="crystal")


def body(one):
    trunk = melted(0.14, ball((0, 0.78, 0), (0.42, 0.35, 0.355)), ball((0, 0.98, 0), (0.33, 0.19, 0.25)))
    belly = ball((0, 0.76, 0.38), (0.29, 0.26, 0.25))
    one.add_skin("rock", broken(trunk, 42, 46, 0.04), rock_of((inside(belly, 0.03, 26, 0.02), SAND)), "body", (-0.5, 0.36, -0.44), (0.5, 1.26, 0.44), 0.0325)

    def claws(tips, root, bone, size):
        for tip in tips:
            way = (tip - root) / np.linalg.norm(tip - root)
            one.add_solid(crystal(tip - way * size * 0.9, tip + way * size * 1.9, size * 0.72, sides=6, shoulder=0.3), CLAW, bone, edge=0.0015, kind="horn")

    def arm(side, name):
        x, y, z = 0.35, 0.95, 0.04
        line = limb((side * (x - 0.02), y, z, 0.088), (side * (x + 0.065), y - 0.12, z + 0.03, 0.094), (side * (x + 0.095), y - 0.235, z + 0.055, 0.082))
        wrist = np.array((side * (x + 0.095), y - 0.24, z + 0.06))
        tips = [wrist + (side * a, -b, c) for a, b, c in ((-0.045, 0.075, 0.045), (0.005, 0.09, 0.05), (0.05, 0.075, 0.03))]
        shape = broken(melted(0.02, line, paw(wrist, tips, 0.045, 0.027, 0.015)), 43 + side, 20, 0.016)
        dark = lambda p: soft(-p[:, 1], -(y - 0.19), -(y - 0.27)) * 0.6
        low = (min(side * 0.17, side * 0.61), 0.53, -0.14), (max(side * 0.17, side * 0.61), 1.12, 0.26)
        one.add_skin("rock", shape, rock_of((dark, DEEP)), f"arm_{name}", *low, 0.0225)
        claws(tips, wrist, f"arm_{name}", 0.022)
        # Plates on the upper arm, like shoulder pieces.
        for k, (a, b, c, s) in enumerate(((0.055, 0.015, 0.035, 0.05), (0.1, -0.075, 0.05, 0.043), (0.065, -0.05, -0.045, 0.042))):
            one.add_solid(stone((side * (x + a), y + b, z + c), (s * 0.7, s, s), side * 0.5, seed=80 + k + side), MAIN, f"arm_{name}", edge=0.009, kind="rock")
            one.recolour(rock_of())

    one.pair(arm)

    def leg(side, _):
        out = 0.2
        line = limb((side * (out - 0.045), 0.55, 0.1, 0.126), (side * (out - 0.01), 0.535, 0.28, 0.115), (side * out, 0.55, 0.41, 0.104))
        heel = np.array((side * out, 0.565, 0.43))
        tips = [heel + (side * a, b, c) for a, b, c in ((-0.07, 0.085, 0.045), (0.0, 0.1, 0.05), (0.07, 0.082, 0.042))]
        shape = broken(melted(0.02, line, paw(heel, tips, 0.055, 0.036, 0.016)), 45 + side, 22, 0.018)
        sole = lambda p: soft(p[:, 2], 0.45, 0.5) * 0.7
        low = (min(side * -0.02, side * 0.41), 0.36, -0.1), (max(side * -0.02, side * 0.41), 0.76, 0.6)
        one.add_skin("rock", shape, rock_of((sole, SAND)), "feet", *low, 0.025)
        claws(tips, heel, "feet", 0.026)

    one.pair(leg)

    # Clear quartz: large ones as before, and small ones around the foot of each.
    group = [
        ((-0.3, 0.98, -0.08), (-0.55, 1.3, -0.12), 0.092, QUARTZ), ((-0.35, 0.95, -0.02), (-0.57, 1.08, 0.02), 0.06, SMOKE),
        ((-0.2, 1.0, -0.17), (-0.33, 1.32, -0.33), 0.066, SMOKE), ((0.31, 0.97, -0.09), (0.52, 1.17, -0.14), 0.078, QUARTZ),
        ((0.18, 0.96, -0.2), (0.27, 1.3, -0.4), 0.086, QUARTZ), ((0.0, 0.85, -0.27), (0.03, 1.12, -0.5), 0.08, SMOKE),
        ((-0.16, 0.74, -0.3), (-0.24, 0.9, -0.5), 0.058, QUARTZ), ((0.17, 0.7, -0.3), (0.24, 0.8, -0.46), 0.05, SMOKE),
    ]  # fmt: skip
    random = np.random.default_rng(50)
    for foot, tip, wide, colour in group:
        one.add_solid(crystal(foot, tip, wide), colour, "body", edge=0.004, kind="crystal")
        foot, tip = np.array(foot), np.array(tip)
        for _ in range(3):
            lean = random.uniform(-0.45, 0.45, 3) * np.linalg.norm(tip - foot)
            start = foot + 0.18 * (tip - foot) + random.uniform(-0.6, 0.6, 3) * wide
            one.add_solid(crystal(start, start + 0.42 * (tip - foot) + 0.5 * lean, wide * random.uniform(0.26, 0.42)), QUARTZ, "body", edge=0.002, kind="crystal")
    for name, (foot, tip, wide, _) in (("right", group[0]), ("left", group[3])):
        foot, tip = np.array(foot), np.array(tip)
        at = foot + 0.66 * (tip - foot) + np.array([0, 0.02, wide * 1.25])
        one.bone(f"glint_{name}", "body", tuple(at))
        one.star(at, 0.07, 0xFFFFFF, f"glint_{name}")


one = Fine("pebblepuff", shoulder=(0.35, 0.95, 0.04))
head(one)
body(one)
made(one)
