"""Sproutkin (Grass): a forest sprite with a head like a bulb, two big curled leaves with veins, and petals around its
neck. Made up for Hobha (STG-15). The colours are those of `ui/src/stage/cast.ts`."""

import numpy as np

from figure import Figure
from sculpt import ball, limb, melted, moved, outline

MAIN, SOFT, PETAL = 0x56B85C, 0xEAD2A8, 0xF3A6C0
LEAF, VEIN, DEEP, SEED = 0x7FD07F, 0x3D8F47, 0xE07BA0, 0x8A6A3E


def figure():
    one = Figure("sproutkin", shoulder=(0.25, 0.94, 0.04))
    head(one)
    body(one)
    return one


def head(one):
    skull = melted(
        0.13,
        ball((0, 1.38, 0), (0.365, 0.315, 0.345)),
        ball((0, 1.27, 0.04), (0.33, 0.17, 0.26)),
        limb((0, 1.58, -0.01, 0.19), (0, 1.7, -0.02, 0.095), (0, 1.79, -0.02, 0.045)),
    )
    face = melted(0.07, skull, ball((0, 1.23, 0.26), (0.14, 0.085, 0.1)))
    muzzle = ball((0, 1.21, 0.34), (0.18, 0.11, 0.3))
    # Pale marks around the bulb, like those of an onion.
    around = lambda p: np.abs((np.arctan2(p[:, 0], p[:, 2] + 0.02) + np.pi / 7) % (np.pi / 3.5) - np.pi / 7) * np.hypot(p[:, 0], p[:, 2] + 0.02)
    stripes = lambda p: np.hypot(around(p) / 0.032, (p[:, 1] - 1.6) / 0.085) * 0.032 - 0.032
    one.add(face, MAIN, "head", (-0.45, 1.0, -0.43), (0.45, 1.88, 0.45), grain=0.043, areas=[(muzzle, SOFT), (stripes, LEAF)])
    one.face(face, eyes=(0.15, 1.405, 0.22, 0.25), mouth=(0, 1.205, 0.165, 0.15))
    for side in (1, -1):  # freckles like small seeds
        for x, y in ((0.235, 1.285), (0.275, 1.265), (0.245, 1.245)):
            at = np.array([[side * x, y, 0.5]])
            for _ in range(60):
                at[:, 2] -= np.clip(face(at) * 0.7, -0.05, 0.05)
            one.dot(at[0], 0.0095, VEIN)

    one.pair(lambda side, name: leaf(one, side, name))


def leaf(one, side, name):
    """It stands up here, as when the creature listens. Hobha lets it hang to the side a little."""
    root = (side * 0.02, 1.76, -0.02)
    one.bone(f"leaf_{name}", "head", root)
    flat = outline([(-0.02, -0.03), (0.07, 0.03), (0.165, 0.13), (0.2, 0.26), (0.17, 0.37), (0.21, 0.455), (0.11, 0.46), (0.03, 0.38), (-0.02, 0.26), (-0.03, 0.12)])
    middle = lambda p: p[:, 0] - 0.075 - 0.09 * np.sin(np.clip((p[:, 1] - 0.1) / 0.36, 0, 1) * np.pi / 2) + 0.55 * np.maximum(0.13 - p[:, 1], 0)
    # It bends forwards at the tip, and its middle lies deeper than its sides.
    place = lambda p: np.stack([root[0] + side * p[:, 0], root[1] + p[:, 1] - 0.25 * np.maximum(p[:, 1] - 0.3, 0), root[2] + p[:, 2] - 0.18 * p[:, 1] + 1.5 * np.maximum(p[:, 1] - 0.12, 0) ** 2 + 1.2 * middle(p) ** 2], axis=1)
    one.add_plate(flat, 0.05, LEAF, f"leaf_{name}", (-0.1, -0.1), (0.28, 0.54), 0.036, [], place)
    # A vein on both faces, with two pairs of branches.
    x = lambda y: 0.075 + 0.09 * np.sin(np.clip((y - 0.1) / 0.36, 0, 1) * np.pi / 2) - 0.55 * np.maximum(0.13 - y, 0)
    lines = [[(x(y), y) for y in np.linspace(0.03, 0.4, 6)]]
    for y in (0.15, 0.25):
        lines += [[(x(y), y), (x(y) + 0.045, y + 0.055)], [(x(y), y), (x(y) - 0.045, y + 0.065)]]
    for face in (0.021, -0.021):
        for line in lines:
            one.add_tube(place(np.array([(*at, face) for at in line])), 0.0095 if len(line) > 2 else 0.007, VEIN, f"leaf_{name}", around=5, steps=2)


def body(one):
    trunk = melted(0.13, ball((0, 0.76, 0), (0.33, 0.325, 0.31)), ball((0, 0.97, 0), (0.22, 0.17, 0.2)))
    belly = ball((0, 0.75, 0.35), (0.22, 0.26, 0.25))
    one.add(trunk, MAIN, "body", (-0.41, 0.35, -0.39), (0.41, 1.22, 0.39), grain=0.048, areas=[(belly, SOFT)])
    one.arms(MAIN, SOFT, thick=0.077)
    one.legs(MAIN, SOFT, out=0.17, thick=0.1)

    # Seven petals that lie on the shoulders, one over the edge of the other.
    for i in range(7):
        angle = i / 7 * 2 * np.pi
        flat = outline([(-0.045, 0), (0.045, 0), (0.115, 0.1), (0.105, 0.19), (0.035, 0.225), (0, 0.205), (-0.035, 0.225), (-0.105, 0.19), (-0.115, 0.1)])
        spot = ball((0, 0.05, 0), (0.05, 0.085, 1))

        def place(p, angle=angle):
            far = 0.1 + p[:, 1] * 0.95
            high = 1.075 - 0.9 * np.maximum(p[:, 1], 0) ** 1.4 - 1.4 * p[:, 0] ** 2 + p[:, 2] + 0.12 * p[:, 0]
            s, c = np.sin(angle), np.cos(angle)
            return np.stack([far * s + p[:, 0] * c, high, (far * c - p[:, 0] * s) * 0.95], axis=1)

        one.add_plate(flat, 0.045, PETAL, "body", (-0.17, -0.06), (0.17, 0.28), 0.05, [(spot, DEEP)], place)
