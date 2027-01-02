"""Wispling with more detail, for the realistic look (STG-16): the shape of `wispling.py` in purple velvet, with hollow ears,
a small nose, whiskers, a light that hangs in the end of its curl, and smoke at the end of its tail. Made up for Hobha (STG-15).

    blender --background --python assets/blender/fine/wispling_fine.py -- FILE"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fine import Fine, ball, eyeballs, inside, limb, lumps, made, melted, painted, soft  # noqa: E402
from figure import follows  # noqa: E402
from sculpt import box, without  # noqa: E402

MAIN, DEEP, LIGHT, PALE = 0x7C50C4, 0x402470, 0xA98AE0, 0xD3C3EC
NOSE, CLAW, GLOW, CORE, SMOKE = 0x4A2C66, 0x4B3470, 0xFFD95E, 0xFFF6CC, 0xD9CCF2


def coat(*more):
    """Purple, darker behind, with lighter tufts."""
    back = lambda p: soft(-p[:, 2] + 0.06 * lumps(p, 111, 0.12), 0.0, 0.36) * 0.7
    tufts = lambda p: soft(lumps(p, 112, 0.09) + 0.5 * lumps(p, 113, 0.2), 0.0, 1.8) * 0.3
    return painted(MAIN, (back, DEEP), (tufts, LIGHT), *more)


def head(one):
    skull = melted(0.12, ball((0, 1.4, 0), (0.375, 0.34, 0.345)), ball((0, 1.27, 0.05), (0.32, 0.17, 0.25)))
    plain = melted(0.07, skull, *[ball((side * 0.045, 1.228, 0.27), (0.11, 0.082, 0.1)) for side in (1, -1)])
    curl = limb((0, 1.62, -0.03, 0.225), (0.02, 1.82, -0.05, 0.155), (0.11, 1.98, -0.04, 0.108), (0.265, 2.03, -0.01, 0.078), (0.375, 1.93, 0.02, 0.056), (0.355, 1.82, 0.04, 0.034))
    # Soft folds where the curl bends.
    bent = lambda p: curl(p) + 0.005 * np.sin(38 * (p[:, 0] + 0.8 * p[:, 1])) * soft(p[:, 1], 1.78, 1.9)
    face = melted(0.09, eyeballs(plain, 0.15, 1.405, 0.175, 0.21, out=0.021), bent)
    one.bone("curl", "head", (0, 1.58, -0.02))
    # As in `wispling.py`: everything below 1.6 stays with the head, so the eyes never move on it.
    joint = follows("curl", "head", lambda p: p[:, 1] - 1.6 + 2 * np.maximum(p[:, 0] - 0.25, 0) * (p[:, 1] > 1.66), 0.24)
    muzzle = melted(0.05, ball((0, 1.21, 0.35), (0.17, 0.11, 0.3)), ball((0, 1.1, 0.2), (0.16, 0.1, 0.25)))
    end = lambda p: soft(p[:, 0] + 0.02 * lumps(p, 114, 0.05), 0.2, 0.31) * soft(p[:, 1], 1.7, 1.75) * 0.8
    rings = lambda p: np.maximum.reduce([inside(ball((side * 0.15, 1.405, 0.3), (0.125, 0.145, 0.3)), 0.02)(p) for side in (1, -1)]) * 0.4
    one.add_skin("velvet", face, coat((rings, LIGHT), (inside(muzzle, 0.03, 115, 0.014), PALE), (end, PALE)), joint, (-0.48, 0.99, -0.43), (0.48, 2.17, 0.47), 0.0322)
    one.face(face, eyes=(0.15, 1.405, 0.225, 0.245), mouth=(0, 1.2, 0.155, 0.14))
    nose = melted(0.018, *[ball((side * 0.014, 1.296, 0.366), (0.022, 0.014, 0.017)) for side in (1, -1)], ball((0, 1.283, 0.368), (0.012, 0.015, 0.013)))
    one.add_skin("horn", nose, NOSE, "head", (-0.06, 1.25, 0.32), (0.06, 1.33, 0.41), 0.0098)
    one.whiskers(face, ((0.1, 1.245, 0.21, 0.04), (0.122, 1.222, 0.23, 0.0), (0.105, 1.198, 0.2, -0.038)), 0xEFE6FF, dots=DEEP)

    def ear(side, _):
        """Pointed, with its end bent upwards, and a little hollow in front."""
        line = limb((side * 0.31, 1.395, -0.02, 0.082), (side * 0.43, 1.42, -0.04, 0.064), (side * 0.5, 1.47, -0.06, 0.038), (side * 0.545, 1.535, -0.075, 0.01))
        hollow = limb((side * 0.34, 1.4, 0.075, 0.046), (side * 0.43, 1.425, 0.035, 0.043), (side * 0.5, 1.475, -0.02, 0.018))
        inner = lambda p: inside(lambda q: hollow(q) - 0.006, 0.014)(p) * 0.85
        one.add_skin("velvet", without(line, hollow, 0.012), coat((inner, 0xC79BD0)), "head", *box(side, 0.2, 0.59, 1.28, 1.58, -0.14, 0.1), 0.0168)

    one.pair(ear)

    # The light hangs in the curl like a drop, with a tuft around its foot.
    light = melted(0.04, ball((0.345, 1.75, 0.05), 0.058), limb((0.345, 1.75, 0.05, 0.05), (0.352, 1.82, 0.045, 0.014)))
    one.add_skin("glow", light, painted(GLOW, (inside(ball((0.34, 1.745, 0.1), (0.036, 0.042, 0.05)), 0.016), CORE)), "curl", (0.25, 1.66, -0.04), (0.44, 1.87, 0.15), 0.0155)
    tufts = [limb((0.353, 1.83, 0.042, 0.03), (0.353 + 0.04 * np.sin(a), 1.8, 0.042 + 0.04 * np.cos(a), 0.02), (0.353 + 0.062 * np.sin(a), 1.768, 0.046 + 0.062 * np.cos(a), 0.007)) for a in np.arange(6) / 6 * 2 * np.pi]
    one.add_skin("velvet", melted(0.008, *tufts), PALE, "curl", (0.25, 1.73, -0.06), (0.46, 1.9, 0.15), 0.0145)


def body(one):
    trunk = melted(0.13, ball((0, 0.76, 0), (0.33, 0.33, 0.3)), ball((0, 0.98, 0), (0.22, 0.17, 0.2)))
    belly = ball((0, 0.75, 0.35), (0.215, 0.265, 0.25))
    one.add_skin("velvet", trunk, coat((inside(belly, 0.04, 116, 0.018), PALE)), "body", (-0.42, 0.34, -0.4), (0.42, 1.24, 0.4), 0.0375)
    feet = lambda p: soft(p[:, 2] + 0.02 * lumps(p, 117, 0.05), 0.36, 0.45) * 0.9
    hands = lambda p: soft(-p[:, 1] + 0.015 * lumps(p, 118, 0.05), -0.745, -0.68) * 0.9
    one.paws(coat((hands, PALE)), coat((feet, PALE)), CLAW, thick=0.077, out=0.175, grain=(0.0245, 0.0255), long=0.6)

    one.bone("tail", "body", (0, 0.58, -0.2))
    tail = limb((0, 0.6, -0.18, 0.12), (0.05, 0.56, -0.38, 0.115), (-0.03, 0.66, -0.52, 0.09), (-0.06, 0.82, -0.56, 0.062), (0.03, 0.94, -0.55, 0.034), (0.06, 1.0, -0.53, 0.01))
    curled = lambda p: tail(p) - 0.006 * lumps(p, 119, 0.06)
    pale = lambda p: soft(p[:, 1] + 0.5 * (p[:, 2] + 0.52) + 0.02 * lumps(p, 120, 0.05), 0.62, 0.84)
    one.add_skin("velvet", curled, coat((pale, PALE)), "tail", (-0.22, 0.4, -0.71), (0.24, 1.07, -0.02), 0.0325)
    smoke = melted(0.03, *[ball(at, size) for at, size in (((0.05, 0.98, -0.53), 0.042), ((0.085, 1.03, -0.515), 0.034), ((0.06, 1.085, -0.51), 0.026), ((0.09, 1.125, -0.5), 0.017))])
    one.add_skin("mist", smoke, SMOKE, "tail", (-0.04, 0.9, -0.62), (0.17, 1.18, -0.44), 0.019)


one = Fine("wispling", shoulder=(0.26, 0.95, 0.04), velvet=(0.56, (0.96, 0.92, 1.0)))
head(one)
body(one)
made(one)
