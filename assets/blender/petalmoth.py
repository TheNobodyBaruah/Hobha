"""Petalmoth (Fairy): a fluffy moth with a thick collar, big round tips on its antennae, and wings folded behind its
stool. Made up for Hobha (STG-15). The colours are those of `ui/src/stage/cast.ts`."""

import numpy as np

from figure import Figure
from sculpt import ball, both, box, limb, melted, moved, outline, plate

MAIN, SOFT, PALE = 0xF28BB2, 0xFFF0D9, 0xFFD3E4
STALK, CHEEK, NOSE = 0xB4547C, 0xFF6F9C, 0x9A3F66


def figure():
    one = Figure("petalmoth", shoulder=(0.25, 0.95, 0.05))
    head(one)
    body(one)
    one.pair(lambda side, name: wing(one, side, name))
    return one


def head(one):
    skull = melted(0.1, ball((0, 1.41, 0), (0.355, 0.33, 0.33)), ball((0, 1.27, 0.06), (0.32, 0.17, 0.24)))
    # Fluffy cheeks like small clouds. They end behind the eyes, which lie on a smooth face.
    lobes = [((0.355, 1.385, -0.02), 0.07), ((0.4, 1.29, 0.0), 0.078), ((0.34, 1.195, 0.02), 0.075)]
    fluff = [ball((side * x, y, z), size) for side in (1, -1) for (x, y, z), size in lobes]
    face = melted(0.05, skull, ball((0, 1.235, 0.25), (0.12, 0.08, 0.1)))
    muzzle = ball((0, 1.215, 0.34), (0.15, 0.1, 0.3))
    cheeks = [ball((side * 0.255, 1.265, 0.24), (0.055, 0.04, 0.1)) for side in (1, -1)]
    one.add(melted(0.035, face, *fluff), MAIN, "head", (-0.52, 1.02, -0.4), (0.52, 1.8, 0.46), grain=0.045, areas=[(muzzle, SOFT), (both(*cheeks), CHEEK)])
    one.add(ball((0, 1.29, 0.348), (0.026, 0.018, 0.02)), NOSE, "head", (-0.05, 1.25, 0.3), (0.05, 1.33, 0.4), grain=0.014)
    one.face(face, eyes=(0.145, 1.415, 0.235, 0.265), mouth=(0, 1.215, 0.15, 0.14))

    # Soft hair between the antennae, in three thick locks that fall forwards.
    hair = melted(
        0.05,
        limb((0, 1.69, 0.0, 0.09), (0.0, 1.77, 0.08, 0.08), (0.015, 1.77, 0.18, 0.055), (0.035, 1.72, 0.25, 0.016)),
        limb((0.07, 1.68, 0.0, 0.075), (0.115, 1.74, 0.07, 0.062), (0.165, 1.725, 0.14, 0.016)),
        limb((-0.07, 1.68, 0.0, 0.075), (-0.115, 1.74, 0.07, 0.062), (-0.165, 1.725, 0.14, 0.016)),
    )
    one.add(hair, SOFT, "head", (-0.25, 1.55, -0.14), (0.25, 1.9, 0.34), grain=0.031)

    def antenna(side, name):
        one.bone(f"antenna_{name}", "head", (side * 0.11, 1.68, 0.02))
        stalk = limb((side * 0.11, 1.66, 0.02, 0.03), (side * 0.13, 1.83, 0.03, 0.026), (side * 0.22, 1.96, 0.06, 0.024), (side * 0.31, 1.99, 0.08, 0.022))
        one.add(stalk, STALK, f"antenna_{name}", *box(side, 0.04, 0.38, 1.6, 2.06, -0.05, 0.14), grain=0.027)
        tip = ball((side * 0.33, 1.985, 0.085), 0.1)
        band = lambda p: np.abs((p[:, 0] * side - 0.33) * 0.9 + (p[:, 1] - 1.985) * 0.3) - 0.022
        one.add(tip, SOFT, f"antenna_{name}", *box(side, 0.19, 0.47, 1.85, 2.13, -0.06, 0.23), grain=0.04, areas=[(band, MAIN)])

    one.pair(antenna)


def body(one):
    trunk = melted(0.12, ball((0, 0.77, 0), (0.315, 0.33, 0.3)), ball((0, 0.98, 0), (0.22, 0.16, 0.2)))
    belly = ball((0, 0.74, 0.34), (0.23, 0.27, 0.25))
    stripe = lambda y: lambda p: np.maximum(belly(p), np.abs(p[:, 1] - y - 0.4 * p[:, 0] ** 2) - 0.032)
    areas = [(belly, SOFT), (stripe(0.76), PALE), (stripe(0.615), PALE)]
    one.add(trunk, MAIN, "body", (-0.42, 0.34, -0.4), (0.42, 1.22, 0.4), grain=0.048, areas=areas)

    # The collar: two rows of tufts, one above the gaps of the other.
    def row(count, turn, high, far, low, thick):
        for i in range(count):
            angle = (i + turn) / count * 2 * np.pi
            x, z = np.sin(angle), np.cos(angle) * 0.94
            long = 1 + 0.08 * np.sin(i * 2.4)
            yield limb((x * 0.13, high, z * 0.13, thick), (x * far * 0.8, high - 0.02, z * far * 0.8, thick * 0.8), (x * far * long, high - low * long, z * far * long, 0.034))

    collar = melted(0.03, *row(11, 0, 1.0, 0.325, 0.13, 0.095), *row(9, 0.5, 1.06, 0.26, 0.06, 0.08))
    one.add(collar, SOFT, "body", (-0.45, 0.76, -0.42), (0.45, 1.22, 0.42), grain=0.0475)

    def arm(side, name):
        shape = limb((side * 0.23, 0.95, 0.05, 0.072), (side * 0.315, 0.83, 0.08, 0.08), (side * 0.345, 0.7, 0.11, 0.078))
        glove = lambda p: p[:, 1] - 0.735 - 0.25 * (p[:, 2] - 0.1)
        one.add(shape, MAIN, f"arm_{name}", *box(side, 0.12, 0.46, 0.58, 1.08, -0.08, 0.26), grain=0.041, areas=[(glove, SOFT)])

    def leg(side, _):
        shape = limb((side * 0.13, 0.55, 0.1, 0.115), (side * 0.165, 0.535, 0.28, 0.105), (side * 0.175, 0.555, 0.42, 0.1))
        sole = lambda p: 0.4 - p[:, 2]
        one.add(shape, MAIN, "feet", *box(side, -0.02, 0.32, 0.39, 0.72, -0.08, 0.58), grain=0.042, areas=[(sole, SOFT)])

    one.pair(arm)
    one.pair(leg)


def wing(one, side, name):
    """Two parts, like petals, thin and slightly bent backwards."""
    root = (side * 0.05, 0.88, -0.27)
    one.bone(f"wing_{name}", "body", root)
    upper = [(0, -0.05), (0.16, -0.02), (0.33, 0.07), (0.44, 0.24), (0.455, 0.42), (0.37, 0.52), (0.29, 0.5), (0.2, 0.42), (0.1, 0.28), (0.02, 0.12)]
    lower = [(0, 0.05), (0.18, 0.04), (0.34, -0.02), (0.41, -0.14), (0.36, -0.27), (0.26, -0.31), (0.2, -0.39), (0.1, -0.34), (0.03, -0.16)]
    spots = {"upper": (0.34, 0.34, 0.07, 0.09), "lower": (0.25, -0.16, 0.06, 0.065)}
    for kind, line, edge, inside, deep in (("upper", upper, MAIN, PALE, 0.0), ("lower", lower, STALK, MAIN, -0.035)):
        flat = outline(line)
        bent = lambda p, shape: shape(np.stack([side * p[:, 0], p[:, 1], p[:, 2] + 0.35 * p[:, 0] ** 2], axis=1))
        place = (root[0], root[1], root[2] + deep)
        there = lambda shape: moved(lambda p: bent(p, shape), place)
        x, y, wide, high = spots[kind]
        spot = ball((x, y, 0), (wide, high, 1))
        eye = ball((x + 0.005, y + 0.005, 0), (wide * 0.5, high * 0.5, 1))
        areas = [(there(lambda p: flat(p) + 0.05), inside), (there(spot), SOFT), (there(eye), CHEEK if kind == "upper" else STALK)]
        low, high = box(side, -0.08, 0.56, 0.42, 1.48, -0.46, -0.18)
        one.add(there(plate(flat, 0.042)), edge, f"wing_{name}", low, high, grain=(0.045, 0.045, 0.021), areas=areas)
