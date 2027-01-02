"""Emberling with more detail, for the realistic look (STG-16): the shape of `emberling.py` in red velvet, with horns that have
rings and glow at their tips, hooves of horn, and a small iron stove in its belly. Made up for Hobha (STG-15).

    blender --background --python assets/blender/fine/emberling_fine.py -- FILE"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fine import Fine, ball, eyeballs, flattened, grown, inside, limb, lumps, made, melted, moved, painted, soft  # noqa: E402
from sculpt import outline, ring, without  # noqa: E402

MAIN, DEEP, LIGHT, CREAM = 0xB5482C, 0x702A1A, 0xCF7442, 0xF0DCBE
HORN, PALE, HOOF, NOSE, IRON = 0x4A3128, 0x8A6A52, 0x3B2620, 0x4A2220, 0x4A4644
GLOW, FIRE, FLAME = 0xFFB347, 0xF0661E, 0xFFF0B0


def coat(*more):
    """Red, darker behind, with lighter tufts."""
    back = lambda p: soft(-p[:, 2] + 0.06 * lumps(p, 41, 0.12), 0.0, 0.36) * 0.75
    tufts = lambda p: soft(lumps(p, 42, 0.05) + 0.4 * lumps(p, 43, 0.16), 0.4, 1.5) * 0.32
    return painted(MAIN, (back, DEEP), (tufts, LIGHT), *more)


def box(side, a, b, *rest):
    low, high, back, front = rest
    return (min(side * a, side * b), low, back), (max(side * a, side * b), high, front)


def head(one):
    skull = melted(0.12, ball((0, 1.42, 0), (0.385, 0.35, 0.35)), *[ball((side * 0.17, 1.27, 0.08), (0.21, 0.165, 0.2)) for side in (1, -1)])
    plain = melted(0.07, skull, ball((0, 1.235, 0.27), (0.16, 0.1, 0.14)))
    face = eyeballs(plain, 0.155, 1.425, 0.175, 0.21, out=0.02)
    muzzle = melted(0.05, ball((0, 1.215, 0.36), (0.185, 0.12, 0.3)), ball((0, 1.1, 0.2), (0.16, 0.1, 0.25)))
    brows = melted(0.03, *[ball((side * 0.15, 1.6, 0.3), (0.06, 0.02, 0.25)) for side in (1, -1)])
    cheeks = lambda p: np.maximum.reduce([inside(ball((side * 0.29, 1.275, 0.22), (0.08, 0.06, 0.14)), 0.03)(p) for side in (1, -1)]) * 0.6
    tone = coat((cheeks, LIGHT), (lambda p: inside(brows, 0.034, 44, 0.008)(p) * 0.6, 0xE2A878), (inside(muzzle, 0.03, 45, 0.014), CREAM))
    one.add_skin("velvet", face, tone, "head", (-0.48, 1.0, -0.42), (0.48, 1.84, 0.51), 0.0345)
    one.face(face, eyes=(0.155, 1.425, 0.225, 0.245), mouth=(0, 1.205, 0.16, 0.14))
    nose = melted(0.025, *[ball((side * 0.022, 1.31, 0.4), (0.03, 0.021, 0.024)) for side in (1, -1)], ball((0, 1.293, 0.405), (0.017, 0.02, 0.018)))
    one.add_skin("horn", nose, NOSE, "head", (-0.09, 1.25, 0.34), (0.09, 1.36, 0.46), 0.0125)

    def ear(side, name):
        """It hangs, and is a little hollow in front."""
        bone = f"ear_{name}"
        one.bone(bone, "head", (side * 0.33, 1.53, 0))
        line = limb((side * 0.3, 1.55, 0, 0.055), (side * 0.395, 1.48, 0, 0.083), (side * 0.43, 1.34, 0, 0.097), (side * 0.42, 1.19, 0, 0.045))
        hollow = limb((side * 0.36, 1.5, 0.075, 0.03), (side * 0.43, 1.36, 0.085, 0.066), (side * 0.425, 1.235, 0.07, 0.032))
        shape = without(flattened(line, 2, 0, 0.58), hollow, 0.03)
        inner = lambda p: inside(lambda q: line(q * np.array([1, 1, 0])) + 0.036, 0.014)(p) * soft(p[:, 2], -0.01, 0.014)
        one.add_skin("velvet", shape, coat((inner, 0xE9B79A)), bone, *box(side, 0.2, 0.57, 1.1, 1.66, -0.1, 0.1), 0.0245)

    one.pair(ear)

    # Hair like a small flame, blown to one side.
    hair = melted(
        0.03,
        limb((0, 1.7, 0.08, 0.08), (-0.02, 1.8, 0.11, 0.066), (0.01, 1.875, 0.12, 0.04), (0.05, 1.925, 0.12, 0.012)),
        limb((-0.07, 1.7, 0.1, 0.06), (-0.115, 1.765, 0.13, 0.044), (-0.125, 1.835, 0.14, 0.011)),
        limb((0.07, 1.69, 0.12, 0.058), (0.12, 1.74, 0.15, 0.042), (0.155, 1.805, 0.15, 0.011)),
        limb((0.02, 1.69, 0.17, 0.045), (0.03, 1.74, 0.21, 0.034), (0.065, 1.785, 0.225, 0.01)),
    )
    tone = painted(0xF6D9A4, (lambda p: soft(-p[:, 1] + 0.02 * lumps(p, 46, 0.05), -1.78, -1.69) * 0.85, LIGHT), (lambda p: soft(p[:, 1] + 0.6 * np.abs(p[:, 0]), 1.84, 1.93) * 0.6, GLOW))
    one.add_skin("velvet", hair, tone, "head", (-0.22, 1.58, -0.04), (0.24, 1.98, 0.3), 0.022)

    def horn(side, _):
        """Rings all along, as a goat has them, and a tip like glowing coal."""
        a, b, c = (np.array((side * x, y, z)) for x, y, z in ((0.17, 1.68, 0.0), (0.205, 1.78, -0.02), (0.25, 1.835, -0.042)))
        line = limb((*a, 0.066), (*b, 0.053), (*c, 0.036))
        along = lambda p: (p - a) @ ((c - a) / np.linalg.norm(c - a))
        rings = lambda p: line(p) - 0.0055 * np.sin(along(p) * 2 * np.pi / 0.032)
        tone = painted(HORN, (lambda p: soft(np.sin(along(p) * 2 * np.pi / 0.032), 0.1, 1.0) * 0.55, PALE), (lambda p: soft(along(p), 0.13, 0.19) * 0.85, 0xC2551C))
        one.add_skin("horn", rings, tone, "head", *box(side, 0.06, 0.35, 1.58, 1.94, -0.15, 0.1), 0.0172)
        tip = limb((side * 0.256, 1.842, -0.045, 0.0505), (side * 0.3, 1.872, -0.066, 0.039), (side * 0.352, 1.88, -0.083, 0.011))
        hot = painted(FIRE, (lambda p: soft(side * p[:, 0], 0.26, 0.32), GLOW), (lambda p: soft(side * p[:, 0], 0.32, 0.355), FLAME))
        one.add_skin("glow", tip, hot, "head", *box(side, 0.17, 0.41, 1.76, 1.97, -0.17, 0.04), 0.019)

    one.pair(horn)


def body(one):
    trunk = melted(0.14, ball((0, 0.78, 0), (0.36, 0.34, 0.325)), ball((0, 1.0, 0), (0.25, 0.17, 0.22)))
    belly = ball((0, 0.79, 0.36), (0.255, 0.3, 0.25))
    chest = melted(0.03, *[limb((x, 1.04, 0.19, 0.05), (x * 1.3, 0.99, 0.243, 0.032), (x * 1.2, 0.95 + 0.3 * abs(x), 0.262, 0.014)) for x in (-0.07, 0, 0.07)])
    tone = coat((inside(belly, 0.04, 47, 0.018), CREAM), (inside(grown(chest, 0.012), 0.014), CREAM))
    one.add_skin("velvet", melted(0.05, trunk, chest), tone, "body", (-0.44, 0.36, -0.41), (0.44, 1.26, 0.41), 0.0425)

    # The window of a small stove: an iron ring with rivets, two bars, and a fire behind them.
    at = np.array((0, 0.775, 0.318))
    for x in (-0.055, 0.055):
        one.add_tube([(x, 0.64, 0.344), (x, 0.775, 0.352), (x, 0.91, 0.344)], 0.0105, IRON, "body", around=8, steps=3, kind="steel")
    one.add_skin("steel", ring(tuple(at), 0.16, 0.031), IRON, "body", (-0.22, 0.55, 0.25), (0.22, 1, 0.4), 0.0198)
    for k in range(8):
        angle = (k + 0.5) / 8 * 2 * np.pi
        one.dome(at + (0.16 * np.cos(angle), 0.16 * np.sin(angle), 0.029), (0, 0, 1), 0.0125, 0x8C8580, "body")
    flame = moved(outline([(0, -0.135), (0.075, -0.1), (0.088, -0.03), (0.06, 0.03), (0.045, -0.005), (0.01, 0.115), (-0.03, 0.03), (-0.055, 0.055), (-0.085, -0.03), (-0.075, -0.1)]), tuple(at))
    heart = moved(outline([(0, -0.125), (0.042, -0.09), (0.03, -0.045), (0.002, 0.015), (-0.03, -0.045), (-0.042, -0.09)]), tuple(at))
    fire = painted(0x7A1E08, (inside(grown(flame, 0.016), 0.02), FIRE), (inside(flame, 0.01), 0xFF9A2E), (inside(heart, 0.014), FLAME))
    one.add_skin("glow", ball((0, 0.775, 0.29), (0.155, 0.155, 0.045)), fire, "body", (-0.2, 0.57, 0.2), (0.2, 0.98, 0.38), 0.021)

    def arm(side, name):
        bone = f"arm_{name}"
        shape = limb((side * 0.28, 0.98, 0.03, 0.078), (side * 0.36, 0.85, 0.05, 0.086), (side * 0.384, 0.735, 0.075, 0.081))
        one.add_skin("velvet", shape, coat((lambda p: soft(-p[:, 1] + 0.012 * lumps(p, 48, 0.04), -0.755, -0.69) * 0.8, DEEP)), bone, *box(side, 0.16, 0.5, 0.58, 1.1, -0.1, 0.22), 0.0305)
        hoof(limb((side * 0.385, 0.71, 0.08, 0.066), (side * 0.389, 0.655, 0.095, 0.07), (side * 0.39, 0.634, 0.1, 0.066)), np.array((side * 0.39, 0.6, 0.13)), (0, -0.85, 0.5), bone, *box(side, 0.28, 0.5, 0.53, 0.8, -0.02, 0.21))

    def hoof(shape, gap, way, bone, low, high):
        """Two toes of horn with a gap between them."""
        way = np.array(way) / np.linalg.norm(way)
        split = lambda p: np.hypot(p[:, 0] - gap[0], np.minimum((p - gap) @ way + 0.03, 0) * 1.2) - 0.016
        tone = painted(HOOF, (lambda p: soft(-((p - gap) @ way) + 0.01 * np.sin((p @ way) * 400), 0.03, 0.1) * 0.5, PALE))
        one.add_skin("horn", without(shape, split, 0.022), tone, bone, low, high, 0.0215)

    def leg(side, _):
        shape = limb((side * 0.15, 0.56, 0.1, 0.128), (side * 0.18, 0.54, 0.3, 0.116), (side * 0.188, 0.548, 0.385, 0.108))
        one.add_skin("velvet", shape, coat((lambda p: soft(p[:, 2] + 0.014 * lumps(p, 49, 0.04), 0.35, 0.44) * 0.8, DEEP)), "feet", *box(side, -0.02, 0.35, 0.38, 0.74, -0.08, 0.56), 0.033)
        hoof(limb((side * 0.188, 0.55, 0.41, 0.086), (side * 0.19, 0.553, 0.47, 0.094), (side * 0.19, 0.555, 0.492, 0.088)), np.array((side * 0.19, 0.555, 0.58)), (0, 0, 1), "feet", *box(side, 0.06, 0.33, 0.42, 0.7, 0.28, 0.62))

    one.pair(arm)
    one.pair(leg)

    one.bone("tail", "body", (0, 0.66, -0.3))
    tail = melted(0.02, limb((0, 0.64, -0.26, 0.06), (0, 0.72, -0.39, 0.066), (0, 0.84, -0.43, 0.06), (0, 0.93, -0.41, 0.012)), *[limb((side * 0.02, 0.78, -0.42, 0.045), (side * 0.055, 0.86, -0.44, 0.022), (side * 0.07, 0.905, -0.43, 0.008)) for side in (1, -1)])
    one.add_skin("velvet", tail, coat((lambda p: soft(p[:, 1] + 0.012 * lumps(p, 50, 0.04), 0.79, 0.85), CREAM)), "tail", (-0.13, 0.53, -0.54), (0.13, 0.99, -0.14), 0.0275)


one = Fine("emberling", shoulder=(0.3, 0.98, 0.04), velvet=(0.3, (1.0, 0.86, 0.8)))
head(one)
body(one)
made(one)
