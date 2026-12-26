"""Clankcub (Steel): a bear robot like a capsule, with bolts for ears, a visor, and a key in its back that winds it up.
Made up for Hobha (STG-15). The colours are those of `ui/src/stage/cast.ts`."""

import numpy as np

from figure import Figure
from sculpt import ball, bar, limb, melted

MAIN, SOFT, TRIM = 0x8FA3B8, 0xD8F3F0, 0x5FB7B2
DARK, METAL = 0x24343D, 0x5D6D7E


def figure():
    one = Figure("clankcub", shoulder=(0.31, 0.95, 0.04))
    head(one)
    body(one)
    return one


def rounded(x, y, wide, high):
    """A field with round corners on the front, such as a screen."""

    def field(p):
        inside = (np.abs((p[:, 0] - x) / wide) ** 4 + np.abs((p[:, 1] - y) / high) ** 4) ** 0.25 - 1
        return np.maximum(inside * min(wide, high), 0.02 - p[:, 2])

    return field


def around(face, points, away=0.0):
    """Puts points on the front of a shape."""
    p = np.array([(x, y, 0.6) for x, y in points], float)
    for _ in range(80):
        p[:, 2] -= np.clip(face(p) * 0.7, -0.05, 0.05)
    p[:, 2] += away
    return p


def ring(middle, wide, high, flat=False, count=12):
    turn = np.arange(count) / count * 2 * np.pi
    x, y = wide * np.cos(turn), high * np.sin(turn)
    return np.stack([x, 0 * x, y] if flat else [x, y, 0 * x], axis=1) + middle


def head(one):
    skull = melted(0.1, ball((0, 1.46, 0), (0.365, 0.335, 0.35)), ball((0, 1.32, 0), (0.365, 0.29, 0.35)))
    face = melted(0.06, skull, ball((0, 1.21, 0.27), (0.15, 0.085, 0.09)))
    visor, frame = rounded(0, 1.44, 0.312, 0.142), rounded(0, 1.44, 0.336, 0.166)
    grille = rounded(0, 1.2, 0.165, 0.085)
    one.add(face, MAIN, "head", (-0.45, 0.94, -0.43), (0.45, 1.88, 0.45), grain=0.043, areas=[(frame, METAL), (visor, DARK), (grille, SOFT)])
    one.face(face, eyes=(0.145, 1.44, 0.185, 0.2), mouth=(0, 1.2, 0.155, 0.125))

    # A bar over the visor that goes up while it thinks.
    one.bone("brow", "head", (0, 1.58, 0.02))
    turn = np.linspace(-1.25, 1.25, 7)
    one.add_tube(np.stack([0.345 * np.sin(turn), 1.605 + 0.012 * np.cos(turn), 0.352 * np.cos(turn)], axis=1), 0.03, TRIM, "brow", around=8, steps=3)

    def ear(side, _):
        at = np.array([side * 0.285, 1.745, 0])
        one.add_solid(bar(at - [0, 0, 0.055], at + [0, 0, 0.055], 0.125), TRIM, "head", edge=0.016)
        one.add_solid(bar(at + [0, 0, 0.04], at + [0, 0, 0.09], 0.066, 10), MAIN, "head", edge=0.012)
        one.add_solid(bar(at + [-0.045, 0, 0.088], at + [0.045, 0, 0.088], 0.011, 4), DARK, "head", edge=0.003)

    one.pair(ear)
    # A seam over the top of the head, and a rivet on each side.
    for side in (1, -1):
        one.add_solid(bar((side * 0.34, 1.36, 0), (side * 0.395, 1.36, 0), 0.055, 10), METAL, "head", edge=0.012)


def body(one):
    trunk = melted(0.1, ball((0, 0.83, 0), (0.35, 0.29, 0.325)), ball((0, 0.7, 0), (0.355, 0.27, 0.33)))
    plate, edge = rounded(0, 0.77, 0.2, 0.185), rounded(0, 0.77, 0.224, 0.209)
    one.add(trunk, MAIN, "body", (-0.43, 0.34, -0.41), (0.43, 1.2, 0.41), grain=0.049, areas=[(edge, METAL), (plate, SOFT)])
    one.add_tube(ring((0, 1.075, 0), 0.2, 0.19, flat=True), 0.042, METAL, "body", closed=True, steps=2)
    for x, y in ((-0.13, 0.875), (0.13, 0.875), (-0.13, 0.665), (0.13, 0.665)):
        at = around(trunk, [(x, y)])[0]
        one.add_solid(bar(at - [0, 0, 0.02], at + [0, 0, 0.012], 0.022, 8), TRIM, "body", edge=0.005)
    # A round gauge in the middle.
    at = around(trunk, [(0, 0.775)])[0]
    one.add_solid(bar(at - [0, 0, 0.02], at + [0, 0, 0.012], 0.068, 14), TRIM, "body", edge=0.008)
    one.add_solid(bar(at, at + [0, 0, 0.018], 0.047, 14), DARK, "body", edge=0.004)
    one.add_solid(bar(at + [-0.012, -0.012, 0.02], at + [0.022, 0.026, 0.02], 0.007, 4), SOFT, "body", edge=0.002)

    one.arms(MAIN, TRIM, thick=0.084)
    one.legs(MAIN, TRIM, out=0.18, thick=0.11)
    for side, name in ((1, "left"), (-1, "right")):  # bolts that hold the arms
        one.add_solid(bar((side * 0.31, 0.95, 0.04), (side * 0.41, 0.945, 0.045), 0.05), METAL, f"arm_{name}", edge=0.01)

    # The key turns around its own shaft.
    one.bone("key", "body", (0, 0.82, -0.32))
    one.add_solid(bar((0, 0.82, -0.27), (0, 0.82, -0.325), 0.07, 12), METAL, "body", edge=0.012)
    one.add_solid(bar((0, 0.82, -0.3), (0, 0.82, -0.5), 0.03, 8), METAL, "key", edge=0.008)
    for side in (1, -1):
        one.add_tube(ring((side * 0.1, 0.82, -0.49), 0.08, 0.07), 0.025, TRIM, "key", closed=True, steps=2)
