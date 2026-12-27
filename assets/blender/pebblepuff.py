"""Pebblepuff (Rock): a stocky cub of stone with a flat top, heavy brows, and crystals on its shoulders and back. Made up
for Hobha (STG-15). The colours are those of `ui/src/stage/cast.ts`."""

import numpy as np

from figure import Figure
from sculpt import ball, crystal, melted, without

MAIN, SOFT, CRYSTAL = 0xC8824B, 0xECD6B0, 0xCFEAF5
DEEP, NOSE, PALE = 0xA9683A, 0x6B4028, 0xA9D6E8


def figure():
    one = Figure("pebblepuff", shoulder=(0.35, 0.95, 0.04))
    head(one)
    body(one)
    return one


def stone(at, size, turn=0.0, seed=0):
    """The corners of a block that is not quite even, like a stone that was broken off."""
    chance = np.random.default_rng(seed)
    corners = np.array([(x, y, z) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)], float)
    corners = corners * (1 + chance.uniform(-0.18, 0.08, corners.shape)) * size
    corners[corners[:, 1] > 0, 0] *= 0.82
    s, c = np.sin(turn), np.cos(turn)
    return corners @ np.array([[c, s, 0], [-s, c, 0], [0, 0, 1]]) + at


def head(one):
    skull = melted(0.12, ball((0, 1.41, 0), (0.42, 0.36, 0.36)), ball((0, 1.25, 0.05), (0.37, 0.18, 0.28)))
    skull = without(skull, lambda p: 1.68 - p[:, 1], 0.09)  # a flat top
    face = melted(0.07, skull, ball((0, 1.235, 0.26), (0.18, 0.1, 0.12)))
    muzzle = ball((0, 1.215, 0.36), (0.225, 0.12, 0.3))
    one.add(face, MAIN, "head", (-0.5, 0.99, -0.44), (0.5, 1.78, 0.48), grain=0.043, areas=[(muzzle, SOFT)])
    one.add(ball((0, 1.305, 0.375), (0.045, 0.027, 0.024)), NOSE, "head", (-0.08, 1.26, 0.32), (0.08, 1.36, 0.43), grain=0.016)
    one.face(face, eyes=(0.155, 1.43, 0.21, 0.22), mouth=(0, 1.2, 0.18, 0.15))

    # Low brows, a lid of stone that lies on the flat top, and a block on each side.
    for side, turn in ((1, -0.06), (-1, 0.1)):
        one.add_solid(stone((side * 0.16, 1.585, 0.27), (0.135, 0.032, 0.09), turn, seed=3 + side), DEEP, "head", edge=0.014)
        one.add_solid(stone((side * 0.4, 1.46, -0.02), (0.075, 0.11, 0.12), side * 0.12, seed=8 + side), DEEP, "head", edge=0.018)
    one.add_solid(stone((-0.05, 1.672, -0.03), (0.235, 0.06, 0.21), 0.03, seed=5), DEEP, "head", edge=0.02)
    one.add_solid(stone((0.1, 1.735, -0.04), (0.13, 0.055, 0.12), -0.05, seed=12), MAIN, "head", edge=0.018)


def body(one):
    trunk = melted(0.14, ball((0, 0.78, 0), (0.42, 0.35, 0.355)), ball((0, 0.98, 0), (0.33, 0.19, 0.25)))
    belly = ball((0, 0.76, 0.38), (0.28, 0.25, 0.25))
    one.add(trunk, MAIN, "body", (-0.5, 0.36, -0.44), (0.5, 1.26, 0.44), grain=0.05, areas=[(belly, SOFT)])
    one.arms(MAIN, DEEP, thick=0.09)
    one.legs(MAIN, SOFT, out=0.2, thick=0.115)

    # Crystals: a group on one shoulder, a smaller one on the other, and a few along the back. None is higher than the
    # eyes, because high ones look like ears.
    group = [
        ((-0.3, 0.98, -0.08), (-0.55, 1.3, -0.12), 0.092, CRYSTAL),
        ((-0.35, 0.95, -0.02), (-0.57, 1.08, 0.02), 0.06, PALE),
        ((-0.2, 1.0, -0.17), (-0.33, 1.32, -0.33), 0.066, PALE),
        ((0.31, 0.97, -0.09), (0.52, 1.17, -0.14), 0.078, CRYSTAL),
        ((0.18, 0.96, -0.2), (0.27, 1.3, -0.4), 0.086, CRYSTAL),
        ((0.0, 0.85, -0.27), (0.03, 1.12, -0.5), 0.08, PALE),
        ((-0.16, 0.74, -0.3), (-0.24, 0.9, -0.5), 0.058, CRYSTAL),
        ((0.17, 0.7, -0.3), (0.24, 0.8, -0.46), 0.05, PALE),
    ]
    for foot, tip, wide, colour in group:
        one.add_solid(crystal(foot, tip, wide), colour, "body", edge=0.007)
    for name, (foot, tip, wide, _) in (("right", group[0]), ("left", group[3])):
        foot, tip = np.array(foot), np.array(tip)
        at = foot + 0.66 * (tip - foot) + np.array([0, 0.02, wide * 1.25])
        one.bone(f"glint_{name}", "body", tuple(at))
        one.star(at, 0.07, 0xFFFFFF, f"glint_{name}")
