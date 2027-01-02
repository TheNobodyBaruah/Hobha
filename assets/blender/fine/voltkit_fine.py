"""Voltkit with more detail, for the realistic look (STG-16): the shape of `voltkit.py` in yellow velvet, with a dark mask,
hollow ears, whiskers and claws, and the glowing wire in a real lamp foot. Made up for Hobha (STG-15).

    blender --background --python assets/blender/fine/voltkit_fine.py -- FILE"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fine import Fine, ball, eyeballs, flattened, inside, limb, lumps, made, melted, painted, soft  # noqa: E402
from sculpt import bar, without  # noqa: E402

MAIN, DEEP, LIGHT, CREAM = 0xE2A81C, 0xA86A10, 0xF6D257, 0xF8E8BE
DARK, GREY, NOSE, CLAW = 0x2A2624, 0x5A5250, 0x1E1A1C, 0x4A423C
STEEL, BRASS, WIRE, HOT = 0x9A9690, 0xC89A4A, 0xF5A81C, 0xFFD24A


def coat(*more):
    """Yellow like honey, darker behind, with lighter tufts."""
    back = lambda p: soft(-p[:, 2] + 0.06 * lumps(p, 71, 0.12), 0.0, 0.36) * 0.7
    tufts = lambda p: soft(lumps(p, 72, 0.07) + 0.4 * lumps(p, 73, 0.16), 0.4, 1.3) * 0.5
    return painted(MAIN, (back, DEEP), (tufts, LIGHT), *more)


def head(one):
    skull = melted(0.14, ball((0, 1.42, -0.01), (0.46, 0.265, 0.34)), ball((0, 1.28, 0.05), (0.39, 0.165, 0.27)))
    # Fur that stands out to the sides, below the mask.
    tufts = []
    for side in (1, -1):
        tufts.append(limb((side * 0.34, 1.31, 0, 0.1), (side * 0.45, 1.262, -0.01, 0.066), (side * 0.53, 1.24, -0.02, 0.026)))
    snout = melted(0.08, skull, ball((0, 1.24, 0.28), (0.13, 0.085, 0.14)))
    plain = melted(0.07, snout, *tufts)
    face = eyeballs(plain, 0.185, 1.43, 0.155, 0.18, out=0.02)
    stripe = lambda p: np.abs(p[:, 1] - 1.43 - 0.12 * np.maximum(-p[:, 2], 0)) - 0.088 - 0.09 * np.abs(p[:, 0]) + 0.05 * soft(0.07 - np.abs(p[:, 0]), 0, 0.07)
    mask = lambda p: inside(stripe, 0.022, 74, 0.006)(p) * 0.96
    crown = lambda p: 1 - soft(np.hypot(p[:, 0] / (0.075 + 0.1 * np.maximum(-p[:, 2], 0)), np.maximum(1.52 - p[:, 1], 0) / 0.12) + 0.12 * lumps(p, 75, 0.05), 0.75, 1.15)
    edge = lambda p: inside(lambda q: stripe(q) - 0.036, 0.026, 76, 0.007)(p) * 0.75
    muzzle = melted(0.05, ball((0, 1.215, 0.4), (0.19, 0.12, 0.3)), ball((0, 1.1, 0.2), (0.2, 0.1, 0.25)))
    tone = coat((edge, CREAM), (crown, CREAM), (mask, DARK), (inside(muzzle, 0.026, 77, 0.012), CREAM))
    one.add_skin("velvet", face, tone, "head", (-0.6, 1.0, -0.42), (0.6, 1.76, 0.51), 0.0272)
    one.face(face, eyes=(0.185, 1.43, 0.2, 0.21), mouth=(0, 1.2, 0.15, 0.13))
    nose = melted(0.02, ball((0, 1.297, 0.408), (0.045, 0.027, 0.028)), ball((0, 1.276, 0.415), (0.022, 0.024, 0.02)))
    one.add_skin("horn", nose, NOSE, "head", (-0.08, 1.23, 0.35), (0.08, 1.345, 0.465), 0.0115)
    one.whiskers(face, ((0.11, 1.25, 0.26, 0.045), (0.135, 1.225, 0.29, 0.0), (0.115, 1.2, 0.25, -0.045)), 0xFFF6DC, dots=GREY)

    def ear(side, _):
        """Round and hollow, with a pale edge."""
        at = np.array((side * 0.32, 1.645, -0.03))
        hollow = ball(at + (side * -0.004, 0.006, 0.065), (0.068, 0.07, 0.06))
        shape = without(flattened(ball(tuple(at), 0.108), 2, at[2], 0.6), hollow, 0.025)
        far = lambda p: np.hypot(p[:, 0] - at[0], p[:, 1] - at[1])
        inner = lambda p: soft(0.072 - far(p), 0, 0.03) * soft(p[:, 2], -0.04, -0.015)
        rim = lambda p: soft(far(p), 0.088, 0.104) * soft(p[:, 2], -0.05, 0.0) * 0.5
        low = (min(side * 0.16, side * 0.48), 1.49, -0.15), (max(side * 0.16, side * 0.48), 1.8, 0.09)
        one.add_skin("velvet", shape, painted(DARK, (rim, GREY), (inner, 0xC9A98A)), "head", *low, 0.0195)

    one.pair(ear)

    # The wire sits in the foot of a lamp: a nut, a thread of brass, and a black ring around the wire.
    one.add_solid(bar((0, 1.655, -0.02), (0, 1.7, -0.02), 0.078, 6), STEEL, "head", edge=0.006, kind="steel")
    for k in range(3):
        one.add_solid(bar((0, 1.7 + 0.015 * k, -0.02), (0, 1.713 + 0.015 * k, -0.02), 0.056 - 0.002 * k, 14), BRASS, "head", edge=0.004, kind="steel")
    one.add_solid(bar((0, 1.744, -0.02), (0, 1.765, -0.02), 0.043, 12), DARK, "head", edge=0.005, kind="rubber")
    loop = np.array([(-0.028, 1.74, -0.02), (-0.03, 1.79, -0.02), (-0.105, 1.87, -0.02), (-0.085, 1.975, -0.02), (0, 2.015, -0.02), (0.085, 1.975, -0.02), (0.105, 1.87, -0.02), (0.03, 1.79, -0.02), (0.028, 1.74, -0.02)])
    one.add_tube(loop, 0.0185, WIRE, "head", around=10, kind="glow")
    one.recolour(painted(WIRE, (lambda p: soft(p[:, 1], 1.8, 1.97), HOT)))


def body(one):
    trunk = melted(0.13, ball((0, 0.77, 0), (0.355, 0.335, 0.32)), ball((0, 0.98, 0), (0.26, 0.17, 0.22)))
    belly = melted(0.08, ball((0, 0.75, 0.36), (0.245, 0.28, 0.25)), ball((0, 1.0, 0.25), (0.13, 0.17, 0.2)))
    one.add_skin("velvet", trunk, coat((inside(belly, 0.045, 78, 0.02), CREAM)), "body", (-0.44, 0.36, -0.41), (0.44, 1.24, 0.41), 0.0365)
    feet = lambda p: soft(p[:, 2] + 0.02 * lumps(p, 79, 0.05), 0.35, 0.43) * 0.94
    hands = lambda p: soft(-p[:, 1] + 0.015 * lumps(p, 80, 0.05), -0.76, -0.7) * 0.94
    one.paws(coat((hands, DARK)), coat((feet, DARK)), CLAW, thick=0.081, long=0.7)

    one.bone("tail", "body", (0, 0.58, -0.27))
    tail = limb((0, 0.6, -0.22, 0.075), (0, 0.6, -0.4, 0.105), (0, 0.72, -0.53, 0.11), (0, 0.88, -0.56, 0.085), (0, 0.99, -0.53, 0.016))
    fluffy = lambda p: tail(p) - 0.007 * lumps(p, 81, 0.05)
    rings = lambda p: inside(lambda q: np.abs((q[:, 1] - q[:, 2] - 0.93) % 0.24 - 0.12) - 0.055, 0.02, 82, 0.007)(p) * 0.95
    one.add_skin("velvet", fluffy, coat((rings, DARK)), "tail", (-0.18, 0.42, -0.73), (0.18, 1.07, -0.1), 0.0315)


one = Fine("voltkit", shoulder=(0.29, 0.95, 0.04), velvet=(0.34, (1.0, 0.92, 0.8)))
head(one)
body(one)
made(one)
