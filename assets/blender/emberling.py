"""Emberling (Fire): a chubby goat kid with floppy ears, small horns with glowing tips, and a stove window in its
belly. Made up for Hobha (STG-15). The colours are those of `ui/src/stage/cast.ts`."""

import numpy as np

from figure import Figure
from sculpt import ball, both, box, flattened, limb, melted, moved, outline, ring, without

MAIN, SOFT, GLOW = 0xE8503A, 0xFBE9CF, 0xFFB347
DARK, NOSE, CHEEK = 0x4A2F2A, 0x7A3230, 0xF58A62
FIRE, FLAME = 0xF57A28, 0xFFF0B0


def figure():
    one = Figure("emberling", shoulder=(0.3, 0.98, 0.04))
    head(one)
    body(one)
    return one


def head(one):
    skull = melted(
        0.12,
        ball((0, 1.42, 0), (0.385, 0.35, 0.35)),
        ball((0.17, 1.27, 0.08), (0.21, 0.165, 0.2)),
        ball((-0.17, 1.27, 0.08), (0.21, 0.165, 0.2)),
    )
    face = melted(0.07, skull, ball((0, 1.235, 0.27), (0.16, 0.1, 0.14)))
    muzzle = ball((0, 1.22, 0.36), (0.175, 0.115, 0.3))
    cheeks = [ball((side * 0.29, 1.265, 0.24), (0.058, 0.042, 0.1)) for side in (1, -1)]
    areas = [(muzzle, SOFT), (both(*cheeks), CHEEK)]
    one.add(face, MAIN, "head", (-0.46, 1, -0.42), (0.46, 1.82, 0.5), grain=0.043, areas=areas)
    nose = melted(0.03, ball((0.02, 1.31, 0.395), (0.028, 0.019, 0.022)), ball((-0.02, 1.31, 0.395), (0.028, 0.019, 0.022)))
    one.add(nose, NOSE, "head", (-0.1, 1.26, 0.33), (0.1, 1.36, 0.46), grain=0.016)

    def ear(side, name):
        one.bone(f"ear_{name}", "head", (side * 0.33, 1.53, 0))
        line = limb((side * 0.3, 1.55, 0, 0.055), (side * 0.395, 1.48, 0, 0.083), (side * 0.43, 1.34, 0, 0.097), (side * 0.42, 1.19, 0, 0.045))
        front = lambda p: np.maximum(line(p * np.array([1, 1, 0])) + 0.034, 0.012 - p[:, 2])
        one.add(flattened(line, 2, 0, 0.55), MAIN, f"ear_{name}", *box(side, 0.2, 0.57, 1.1, 1.65, -0.1, 0.1), grain=0.028, areas=[(front, SOFT)])

    one.pair(ear)

    # Hair like a small flame, blown to one side.
    hair = melted(
        0.05,
        limb((0, 1.7, 0.08, 0.085), (-0.02, 1.8, 0.11, 0.068), (0.01, 1.875, 0.12, 0.042), (0.05, 1.93, 0.12, 0.014)),
        limb((-0.07, 1.7, 0.1, 0.065), (-0.115, 1.765, 0.13, 0.046), (-0.125, 1.835, 0.14, 0.014)),
        limb((0.07, 1.69, 0.12, 0.062), (0.12, 1.74, 0.15, 0.044), (0.155, 1.805, 0.15, 0.014)),
    )
    one.add(hair, SOFT, "head", (-0.22, 1.58, -0.04), (0.24, 1.98, 0.28), grain=0.027)

    def horn(side, _):
        line = limb((side * 0.17, 1.68, 0.0, 0.065), (side * 0.205, 1.78, -0.02, 0.052), (side * 0.265, 1.85, -0.05, 0.038))
        one.add(line, DARK, "head", *box(side, 0.06, 0.35, 1.58, 1.94, -0.14, 0.1), grain=0.026)
        tip = limb((side * 0.262, 1.848, -0.048, 0.05), (side * 0.3, 1.875, -0.066, 0.044), (side * 0.35, 1.88, -0.082, 0.012))
        one.add(tip, GLOW, "head", *box(side, 0.17, 0.41, 1.76, 1.97, -0.17, 0.04), grain=0.025, kind="glow")

    one.pair(horn)
    one.face(face, eyes=(0.155, 1.425, 0.23, 0.255), mouth=(0, 1.21, 0.165, 0.15))


def body(one):
    trunk = melted(0.14, ball((0, 0.78, 0), (0.36, 0.34, 0.325)), ball((0, 1.0, 0), (0.25, 0.17, 0.22)))
    belly = ball((0, 0.8, 0.36), (0.25, 0.3, 0.25))
    one.add(trunk, MAIN, "body", (-0.44, 0.36, -0.41), (0.44, 1.26, 0.41), grain=0.05, areas=[(belly, SOFT)])

    # The window of a small stove, with a flame behind its bars.
    window = (0, 0.775, 0.318)
    for x in (-0.075, 0.075):
        bar = limb((x, 0.64, 0.342, 0.012), (x, 0.91, 0.342, 0.012))
        one.add(bar, DARK, "body", (x - 0.03, 0.6, 0.31), (x + 0.03, 0.95, 0.37), grain=(0.0125, 0.04, 0.0125))
    one.add(ring(window, 0.16, 0.03), DARK, "body", (-0.22, 0.55, 0.25), (0.22, 1, 0.4), grain=0.0235)
    flame = outline([(0, -0.12), (0.075, -0.085), (0.075, -0.01), (0.04, 0.02), (0.012, 0.115), (-0.03, 0.045), (-0.075, 0.0), (-0.075, -0.085)])
    heart = outline([(0, -0.115), (0.04, -0.08), (0.028, -0.03), (0.002, 0.03), (-0.03, -0.03), (-0.04, -0.08)])
    areas = [(moved(flame, window), GLOW), (moved(heart, window), FLAME)]
    one.add(ball((0, 0.775, 0.29), (0.155, 0.155, 0.045)), FIRE, "body", (-0.2, 0.57, 0.2), (0.2, 0.98, 0.38), grain=0.03, areas=areas, kind="glow")

    def arm(side, name):
        shape = limb((side * 0.28, 0.98, 0.03, 0.08), (side * 0.36, 0.85, 0.05, 0.088), (side * 0.385, 0.71, 0.08, 0.08))
        hoof = lambda p: p[:, 1] - 0.71 - 0.3 * (p[:, 2] - 0.08)
        one.add(shape, MAIN, f"arm_{name}", *box(side, 0.16, 0.5, 0.58, 1.1, -0.1, 0.22), grain=0.041, areas=[(hoof, DARK)])

    def leg(side, _):
        shape = limb((side * 0.15, 0.56, 0.1, 0.13), (side * 0.18, 0.54, 0.3, 0.115), (side * 0.19, 0.55, 0.43, 0.1))
        hoof = lambda p: 0.43 - p[:, 2]
        one.add(cloven(shape, side * 0.19, 0.5), MAIN, "feet", *box(side, -0.02, 0.35, 0.38, 0.74, -0.08, 0.6), grain=0.042, areas=[(hoof, DARK)])

    one.pair(arm)
    one.pair(leg)

    one.bone("tail", "body", (0, 0.66, -0.3))
    tail = limb((0, 0.64, -0.26, 0.06), (0, 0.72, -0.39, 0.065), (0, 0.84, -0.43, 0.06), (0, 0.93, -0.41, 0.015))
    tip = lambda p: 0.82 - p[:, 1]
    one.add(tail, MAIN, "tail", (-0.11, 0.54, -0.54), (0.11, 0.99, -0.16), grain=0.032, areas=[(tip, SOFT)])


def cloven(shape, x, z):
    """A hoof has a small gap in the middle."""
    gap = lambda p: np.hypot(p[:, 0] - x, np.maximum(z - p[:, 2], 0) * 0.5) - 0.02
    return without(shape, gap, 0.02)
