"""Voltkit (Electric): a badger kit with a broad, flat head, a dark stripe over its eyes, and a loop of wire that glows on
its head. Made up for Hobha (STG-15). The colours are those of `ui/src/stage/cast.ts`."""

import numpy as np

from figure import Figure
from sculpt import ball, bar, box, flattened, limb, melted

MAIN, SOFT, WIRE = 0xF5C731, 0xFFF3C4, 0xFFF27A
DARK, METAL, NOSE = 0x4A484F, 0x8A8790, 0x3A3336


def figure():
    one = Figure("voltkit", shoulder=(0.29, 0.95, 0.04))
    head(one)
    body(one)
    return one


def head(one):
    skull = melted(0.14, ball((0, 1.42, -0.01), (0.46, 0.265, 0.34)), ball((0, 1.28, 0.05), (0.39, 0.165, 0.27)))
    # Fur that stands out to the sides, below the stripe.
    tufts = [limb((side * 0.36, 1.31, 0, 0.09), (side * 0.47, 1.265, -0.01, 0.055), (side * 0.545, 1.255, -0.02, 0.014)) for side in (1, -1)]
    face = melted(0.08, skull, ball((0, 1.24, 0.28), (0.13, 0.085, 0.14)))
    stripe = lambda p: np.abs(p[:, 1] - 1.435 - 0.12 * np.maximum(-p[:, 2], 0)) - 0.085 - 0.09 * np.abs(p[:, 0])
    crown = lambda p: np.hypot(p[:, 0] / (0.075 + 0.1 * np.maximum(-p[:, 2], 0)), np.maximum(1.5 - p[:, 1], 0) / 0.12) - 1
    muzzle = ball((0, 1.215, 0.4), (0.185, 0.115, 0.3))
    areas = [(stripe, DARK), (lambda p: crown(p) * 0.075, SOFT), (muzzle, SOFT)]
    one.add(melted(0.05, face, *tufts), MAIN, "head", (-0.6, 1.02, -0.42), (0.6, 1.76, 0.5), grain=0.043, areas=areas)
    one.add(ball((0, 1.292, 0.405), (0.042, 0.028, 0.026)), NOSE, "head", (-0.07, 1.25, 0.35), (0.07, 1.34, 0.46), grain=0.015)
    one.face(face, eyes=(0.185, 1.43, 0.205, 0.215), mouth=(0, 1.208, 0.16, 0.14))

    def ear(side, _):
        shape = flattened(ball((side * 0.32, 1.645, -0.03), 0.105), 2, -0.03, 0.6)
        inside = lambda p: np.maximum(np.hypot(p[:, 0] - side * 0.32, p[:, 1] - 1.65) - 0.06, -0.015 - p[:, 2])
        one.add(shape, DARK, "head", *box(side, 0.16, 0.48, 1.49, 1.8, -0.15, 0.09), grain=0.03, areas=[(inside, SOFT)])

    one.pair(ear)

    # The loop sits in a small metal foot, like the wire in a lamp.
    one.add_solid(bar((0, 1.655, -0.02), (0, 1.72, -0.02), 0.075, 8), METAL, "head", edge=0.012)
    one.add_solid(bar((0, 1.71, -0.02), (0, 1.755, -0.02), 0.05, 8), DARK, "head", edge=0.01)
    loop = [(-0.028, 1.74, -0.02), (-0.03, 1.79, -0.02), (-0.105, 1.87, -0.02), (-0.085, 1.975, -0.02), (0, 2.015, -0.02), (0.085, 1.975, -0.02), (0.105, 1.87, -0.02), (0.03, 1.79, -0.02), (0.028, 1.74, -0.02)]
    one.add_tube(loop, 0.02, WIRE, "head", around=10, kind="glow")


def body(one):
    trunk = melted(0.13, ball((0, 0.77, 0), (0.355, 0.335, 0.32)), ball((0, 0.98, 0), (0.26, 0.17, 0.22)))
    belly = ball((0, 0.76, 0.36), (0.24, 0.28, 0.25))
    one.add(trunk, MAIN, "body", (-0.44, 0.36, -0.41), (0.44, 1.24, 0.41), grain=0.049, areas=[(belly, SOFT)])
    one.arms(MAIN, DARK)
    one.legs(MAIN, DARK, out=0.185)

    one.bone("tail", "body", (0, 0.58, -0.27))
    tail = limb((0, 0.6, -0.22, 0.075), (0, 0.6, -0.4, 0.105), (0, 0.72, -0.53, 0.11), (0, 0.88, -0.56, 0.085), (0, 0.99, -0.53, 0.02))
    rings = lambda p: np.abs((p[:, 1] - p[:, 2] - 0.93) % 0.24 - 0.12) - 0.055
    one.add(tail, MAIN, "tail", (-0.17, 0.42, -0.72), (0.17, 1.06, -0.1), grain=0.04, areas=[(rings, DARK)])
