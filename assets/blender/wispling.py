"""Wispling (Ghost): a round imp whose head runs out into a drooping curl with a small light at its end, with glowing eyes
and a tail like smoke. Made up for Hobha (STG-15). The colours are those of `ui/src/stage/cast.ts`."""

import numpy as np

from figure import Figure, follows
from sculpt import ball, box, limb, melted

MAIN, SOFT, LIGHT = 0x8B63D2, 0xCDB8F2, 0xFFD95E
CORE = 0xFFF3B8


def figure():
    one = Figure("wispling", shoulder=(0.26, 0.95, 0.04))
    head(one)
    body(one)
    return one


def head(one):
    skull = melted(0.12, ball((0, 1.4, 0), (0.375, 0.34, 0.345)), ball((0, 1.27, 0.05), (0.32, 0.17, 0.25)))
    face = melted(0.07, skull, ball((0, 1.225, 0.26), (0.14, 0.085, 0.1)))
    curl = limb((0, 1.62, -0.03, 0.225), (0.02, 1.82, -0.05, 0.155), (0.11, 1.98, -0.04, 0.108), (0.265, 2.03, -0.01, 0.078), (0.375, 1.93, 0.02, 0.056), (0.355, 1.82, 0.04, 0.034))
    one.bone("curl", "head", (0, 1.58, -0.02))
    # The curl grows out of the head. Everything below 1.6 stays with the head, so the eyes never move on it.
    soft = follows("curl", "head", lambda p: p[:, 1] - 1.6 + 2 * np.maximum(p[:, 0] - 0.25, 0) * (p[:, 1] > 1.66), 0.24)
    muzzle = ball((0, 1.205, 0.34), (0.165, 0.105, 0.3))
    end = lambda p: 0.24 - p[:, 0] + 2 * np.maximum(1.7 - p[:, 1], 0)
    one.add(melted(0.09, face, curl), MAIN, soft, (-0.5, 0.98, -0.44), (0.5, 2.18, 0.46), grain=0.0435, areas=[(muzzle, SOFT), (end, SOFT)])
    for side in (1, -1):
        ear = limb((side * 0.31, 1.4, -0.02, 0.08), (side * 0.43, 1.425, -0.04, 0.058), (side * 0.49, 1.47, -0.06, 0.036), (side * 0.52, 1.515, -0.075, 0.014))
        one.add(ear, MAIN, "head", *box(side, 0.18, 0.62, 1.26, 1.58, -0.18, 0.12), grain=0.026)
    one.face(face, eyes=(0.15, 1.405, 0.23, 0.25), mouth=(0, 1.2, 0.165, 0.15))

    light = melted(0.04, ball((0.345, 1.755, 0.05), 0.058), limb((0.345, 1.755, 0.05, 0.05), (0.352, 1.83, 0.045, 0.012)))
    core = ball((0.34, 1.745, 0.11), (0.03, 0.034, 0.05))
    one.add(light, LIGHT, "curl", (0.25, 1.66, -0.04), (0.44, 1.88, 0.15), grain=0.019, areas=[(core, CORE)], kind="glow")


def body(one):
    trunk = melted(0.13, ball((0, 0.76, 0), (0.33, 0.33, 0.3)), ball((0, 0.98, 0), (0.22, 0.17, 0.2)))
    belly = ball((0, 0.75, 0.34), (0.21, 0.25, 0.25))
    one.add(trunk, MAIN, "body", (-0.42, 0.34, -0.4), (0.42, 1.24, 0.4), grain=0.048, areas=[(belly, SOFT)])
    one.arms(MAIN, SOFT)

    one.legs(MAIN, SOFT, out=0.175)

    one.bone("tail", "body", (0, 0.58, -0.2))
    tail = limb((0, 0.6, -0.18, 0.12), (0.05, 0.56, -0.38, 0.115), (-0.03, 0.66, -0.52, 0.09), (-0.06, 0.82, -0.56, 0.062), (0.03, 0.94, -0.55, 0.034), (0.06, 1.0, -0.53, 0.01))
    end = lambda p: 0.7 - p[:, 1] - 0.5 * (p[:, 2] + 0.52)
    one.add(tail, MAIN, "tail", (-0.22, 0.4, -0.7), (0.23, 1.06, -0.02), grain=0.04, areas=[(end, SOFT)])
