"""Starlet with more detail, for the realistic look (STG-16): the shape of `starlet.py` in velvet like the night, with tiny
stars in it, horns with rings, thin skin between the rays of its wings, and a moon of gold. Made up for Hobha (STG-15).

    blender --background --python assets/blender/fine/starlet_fine.py -- FILE"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fine import Fine, ball, eyeballs, inside, limb, lumps, made, melted, onto, painted, soft, unit  # noqa: E402
from sculpt import box, outline  # noqa: E402

MAIN, DEEP, LIGHT, PALE = 0x39429C, 0x191D50, 0x6872CC, 0xC9CDF2
HORN, RING, GOLD, OLD, NIGHT = 0xCFCBE6, 0x6A6AAE, 0xF4CD62, 0xD9A83C, 0x1A1D44
WEB, EDGE, CLAW, STAR = 0x8E90DC, 0x4C55B4, 0xB9BAD8, 0xFFF3C8


def coat(*more):
    """Dark blue, darker behind, with lighter tufts like clouds of stars."""
    back = lambda p: soft(-p[:, 2] + 0.06 * lumps(p, 141, 0.12), 0.0, 0.36) * 0.65
    tufts = lambda p: soft(lumps(p, 142, 0.08) + 0.5 * lumps(p, 143, 0.2), 0.1, 1.8) * 0.4
    return painted(MAIN, (back, DEEP), (tufts, LIGHT), *more)


def sky(one, shape, count, middle, free, bone, seed):
    """Tiny stars all over a shape, but not where `free` says no."""
    random = np.random.default_rng(seed)
    way = unit(random.standard_normal((count * 3, 3)))
    at = onto(shape, np.array(middle) + 0.8 * way, -way)
    at = at[free(at)][:count]
    one.specks(shape, at, 0.0032 + 0.0042 * random.random(len(at)) ** 2, STAR, bone)


def head(one):
    skull = melted(0.13, ball((0, 1.42, 0), (0.39, 0.335, 0.35)), ball((0, 1.27, 0.04), (0.34, 0.18, 0.27)))
    plain = melted(0.08, skull, ball((0, 1.225, 0.29), (0.17, 0.1, 0.135)))
    face = eyeballs(plain, 0.162, 1.42, 0.165, 0.2, out=0.02)
    muzzle = melted(0.05, ball((0, 1.2, 0.41), (0.21, 0.125, 0.3)), ball((0, 1.1, 0.2), (0.17, 0.1, 0.25)))
    rings = lambda p: np.maximum.reduce([inside(ball((side * 0.162, 1.42, 0.3), (0.125, 0.14, 0.3)), 0.02)(p) for side in (1, -1)]) * 0.35
    one.add_skin("velvet", face, coat((rings, LIGHT), (inside(muzzle, 0.03, 144, 0.014), PALE)), "head", (-0.47, 1.0, -0.43), (0.47, 1.84, 0.5), 0.0375)
    one.face(face, eyes=(0.162, 1.42, 0.21, 0.23), mouth=(0, 1.19, 0.165, 0.14))
    sky(one, face, 60, (0, 1.42, 0), lambda p: (p[:, 1] > 1.18) & ((p[:, 2] < 0.16) | (p[:, 1] > 1.6)), "head", 145)
    one.whiskers(face, ((0.13, 1.235, 0.22, 0.04), (0.155, 1.21, 0.24, 0.0), (0.135, 1.185, 0.21, -0.04)), 0xE9EAFF)
    for side in (1, -1):
        nostril = onto(face, [(side * 0.045, 1.288, 0.7)], (0, 0, -1))[0]
        one.dome(nostril, (side * 0.35, 0.2, 0.9), 0.0145, NIGHT, "head", kind="horn", flat=0.35)
        for x, y, size in ((0.265, 1.285, 0.0135), (0.31, 1.32, 0.0095), (0.305, 1.25, 0.0095)):  # stars on its cheeks
            at = onto(face, [(side * x, y, 0.6)], (0, 0, -1))
            one.dome(at[0], (side * 0.7, 0, 0.7), size, GOLD, "head", kind="glow", flat=0.5)
    # The star shines to both sides, and has an edge of gold around it.
    one.star((0, 1.665, 0.285), 0.13, GOLD, "head", wide=0.3, deep=0.22, lean=0.6)
    s, c = np.sin(0.6), np.cos(0.6)
    for x, y in ((1, 0.34), (0.34, 1)):
        corners = np.array([(x, 0, 0), (-x, 0, 0), (0, y, 0), (0, -y, 0), (0, 0, 0.06), (0, 0, -0.06)]) * 0.152
        one.add_solid(corners @ np.array([[1, 0, 0], [0, c, -s], [0, s, c]]) + (0, 1.665, 0.285), OLD, "head", edge=0.003, kind="steel")

    def sides(side, _):
        horn = limb((side * 0.19, 1.66, -0.05, 0.085), (side * 0.255, 1.79, -0.11, 0.066), (side * 0.3, 1.89, -0.13, 0.042), (side * 0.32, 1.95, -0.12, 0.02))
        turn = lambda p: (p[:, 1] - 1.7) * 2 * np.pi / 0.07
        ringed = lambda p: horn(p) - 0.005 * np.cos(turn(p)) * soft(1.95 - p[:, 1], 0, 0.08)
        dark = lambda p: soft(-np.cos(turn(p)), 0.1, 1.0) * soft(1.93 - p[:, 1], 0, 0.06) * 0.75
        one.add_skin("horn", ringed, painted(HORN, (dark, RING), (lambda p: soft(1.74 - p[:, 1], 0, 0.1) * 0.6, RING)), "head", *box(side, 0.06, 0.42, 1.53, 2.0, -0.24, 0.08), 0.0225)
        # A frill of thin skin with three rays below them.
        flat = outline([(-0.05, 0.1), (0.05, 0.125), (0.155, 0.165), (0.12, 0.07), (0.185, 0.02), (0.115, -0.03), (0.125, -0.125), (0.04, -0.095), (-0.05, -0.08)], steps=5)
        place = lambda p: np.stack([side * (0.355 + p[:, 0]), 1.42 + p[:, 1], -0.03 + p[:, 2] - 0.35 * np.maximum(p[:, 0], 0)], axis=1)
        membrane(one, flat, place, "head", side, (-0.11, -0.19), (0.25, 0.23), (-0.02, 0.01), ((0.148, 0.155), (0.176, 0.02), (0.118, -0.115)), 0.0165)

    one.pair(sides)


def membrane(one, flat, place, bone, side, low, high, root, tips, thick):
    """Thin skin that is held by rays."""
    far = lambda p: np.hypot(p[:, 0] - root[0], p[:, 1] - root[1])
    tone = painted(WEB, (lambda p: 1 - soft(far(p), 0.04, 0.13), EDGE), (lambda p: soft(flat(p), -0.02, -0.004) * 0.7, EDGE), (lambda p: soft(lumps(p, 146, 0.05), 0.2, 1.2) * 0.35, 0xC9A6DC))
    one.add_flat("wing", flat, 0.012, tone, bone, low, high, 0.0265, place)
    for x, y in tips:
        line = np.array([(root[0] + t * (x - root[0]), root[1] + t * (y - root[1]) + 0.05 * abs(y) * t * (1 - t), 0) for t in (0, 0.35, 0.7, 1.0)])
        line = place(line)
        one.add_ray(line, thick, thick * 0.5, MAIN, bone)


def body(one):
    trunk = melted(0.14, ball((0, 0.77, 0), (0.365, 0.34, 0.33)), ball((0, 0.98, 0), (0.26, 0.17, 0.22)))
    belly = ball((0, 0.76, 0.38), (0.255, 0.31, 0.26))
    one.add_skin("velvet", trunk, coat((inside(belly, 0.045, 147, 0.02), PALE)), "body", (-0.45, 0.35, -0.41), (0.45, 1.24, 0.41), 0.039)
    sky(one, trunk, 55, (0, 0.8, 0), lambda p: (p[:, 1] > 0.5) & (p[:, 1] < 1.04) & (belly(p) > 0.04), "body", 148)
    feet = lambda p: soft(p[:, 2] + 0.02 * lumps(p, 149, 0.05), 0.37, 0.45) * 0.9
    hands = lambda p: soft(-p[:, 1] + 0.015 * lumps(p, 150, 0.05), -0.74, -0.68) * 0.9
    one.paws(coat((hands, PALE)), coat((feet, PALE)), CLAW, grain=(0.0275, 0.0285), long=0.95)

    def wing(side, name):
        root = (side * 0.1, 0.9, -0.27)
        one.bone(f"wing_{name}", "body", root)
        flat = outline([(-0.02, -0.03), (0.06, 0.13), (0.17, 0.25), (0.33, 0.29), (0.31, 0.17), (0.335, 0.07), (0.225, 0.05), (0.2, -0.05), (0.1, -0.02), (0.04, -0.085)], steps=5)
        place = lambda p: np.stack([root[0] + side * p[:, 0], root[1] + p[:, 1], root[2] + p[:, 2] - 0.4 * np.maximum(p[:, 0], 0)], axis=1)
        membrane(one, flat, place, f"wing_{name}", side, (-0.08, -0.15), (0.4, 0.36), (0.0, 0.0), ((0.322, 0.281), (0.325, 0.074), (0.19, -0.042)), 0.019)

    one.pair(wing)

    one.bone("tail", "body", (0, 0.54, -0.28))
    stem = limb((0, 0.57, -0.22, 0.11), (0.03, 0.53, -0.4, 0.078), (0.09, 0.56, -0.52, 0.052), (0.13, 0.63, -0.56, 0.036))
    one.add_skin("velvet", stem, coat(), "tail", (-0.15, 0.4, -0.66), (0.22, 0.72, -0.06), 0.0315)
    # The moon: thick in the middle of its curve, with two points, and some old craters.
    turn = np.linspace(-2.75, 0.55, 9)
    moon = np.stack([0.13 + 0.125 * np.cos(turn), 0.77 + 0.125 * np.sin(turn), np.full(9, -0.56), 0.008 + 0.047 * np.sin(np.linspace(0, np.pi, 9)) ** 0.8], axis=1)
    sickle = limb(*moon)
    random = np.random.default_rng(151)
    holes = [ball((*moon[k, :2] + random.uniform(-0.02, 0.02, 2), -0.56 + way * 0.052), random.uniform(0.012, 0.02)) for k in (3, 4, 5) for way in (1, -1)]
    dented = lambda p: np.maximum(sickle(p), -np.min([hole(p) for hole in holes], axis=0) * 0.5)
    one.add_skin("steel", dented, GOLD, "tail", (-0.08, 0.56, -0.66), (0.34, 0.92, -0.46), 0.0205)


one = Fine("starlet", shoulder=(0.29, 0.95, 0.04), velvet=(0.36, (0.86, 0.9, 1.0)))
head(one)
body(one)
made(one)
