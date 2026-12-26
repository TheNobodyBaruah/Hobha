"""Starlet (Cosmic): a small star-dragon with tiny wings, a star on its forehead, and a tail that ends in a crescent
moon. Made up for Hobha (STG-15). The colours are those of `ui/src/stage/cast.ts`."""

import numpy as np

from figure import Figure
from sculpt import ball, box, limb, melted, outline

MAIN, SOFT, GOLD = 0x434A9E, 0xC9CDF2, 0xF4CD62
FIN, NIGHT = 0x6F78CF, 0x2C3170


def figure():
    one = Figure("starlet", shoulder=(0.29, 0.95, 0.04))
    head(one)
    body(one)
    return one


def head(one):
    skull = melted(0.13, ball((0, 1.42, 0), (0.39, 0.335, 0.35)), ball((0, 1.27, 0.04), (0.34, 0.18, 0.27)))
    face = melted(0.08, skull, ball((0, 1.225, 0.29), (0.17, 0.1, 0.135)))
    muzzle = ball((0, 1.2, 0.4), (0.21, 0.12, 0.3))
    one.add(face, MAIN, "head", (-0.47, 1.0, -0.43), (0.47, 1.84, 0.5), grain=0.043, areas=[(muzzle, SOFT)])
    one.face(face, eyes=(0.162, 1.42, 0.215, 0.235), mouth=(0, 1.195, 0.17, 0.145))

    def onto_face(x, y):
        at = np.array([[x, y, 0.6]])
        for _ in range(80):
            at[:, 2] -= np.clip(face(at) * 0.7, -0.05, 0.05)
        return at[0]

    for side in (1, -1):
        one.dot(onto_face(side * 0.045, 1.288), (0.016, 0.011, 0.011), NIGHT)
        for x, y, size in ((0.265, 1.285, 0.016), (0.31, 1.32, 0.011), (0.305, 1.25, 0.011)):  # stars on its cheeks
            one.dot(onto_face(side * x, y), size, GOLD)
    one.star((0, 1.665, 0.285), 0.13, GOLD, "head", wide=0.3, deep=0.3, lean=0.6)

    def sides(side, _):
        # Short, round horns that point backwards.
        horn = limb((side * 0.19, 1.66, -0.05, 0.085), (side * 0.255, 1.79, -0.11, 0.066), (side * 0.3, 1.89, -0.13, 0.042), (side * 0.32, 1.95, -0.12, 0.018))
        rings = lambda p: np.abs((p[:, 1] - 1.7) % 0.14 - 0.07) - 0.024
        one.add(horn, SOFT, "head", *box(side, 0.06, 0.42, 1.53, 2.0, -0.24, 0.08), grain=0.029, areas=[(rings, FIN)])
        # A frill of three soft points below them.
        flat = outline([(-0.05, 0.1), (0.05, 0.125), (0.155, 0.165), (0.12, 0.07), (0.185, 0.02), (0.115, -0.03), (0.125, -0.125), (0.04, -0.095), (-0.05, -0.08)], steps=5)
        ray = ball((0.045, 0.01, 0), (0.05, 0.06, 1))
        place = lambda p: np.stack([side * (0.355 + p[:, 0]), 1.42 + p[:, 1], -0.03 + p[:, 2] - 0.35 * np.maximum(p[:, 0], 0)], axis=1)
        one.add_plate(flat, 0.05, FIN, "head", (-0.11, -0.19), (0.25, 0.23), 0.038, [(ray, MAIN)], place)

    one.pair(sides)


def body(one):
    trunk = melted(0.14, ball((0, 0.77, 0), (0.365, 0.34, 0.33)), ball((0, 0.98, 0), (0.26, 0.17, 0.22)))
    belly = ball((0, 0.76, 0.37), (0.25, 0.3, 0.26))
    one.add(trunk, MAIN, "body", (-0.45, 0.35, -0.41), (0.45, 1.24, 0.41), grain=0.049, areas=[(belly, SOFT)])
    one.arms(MAIN, SOFT)
    one.legs(MAIN, SOFT, out=0.185, thick=0.108)

    def wing(side, name):
        root = (side * 0.1, 0.9, -0.27)
        one.bone(f"wing_{name}", "body", root)
        flat = outline([(-0.02, -0.03), (0.06, 0.13), (0.17, 0.25), (0.33, 0.29), (0.31, 0.17), (0.335, 0.07), (0.225, 0.05), (0.2, -0.05), (0.1, -0.02), (0.04, -0.085)], steps=5)
        inside = outline([(0.06, 0.03), (0.12, 0.14), (0.21, 0.21), (0.26, 0.21), (0.25, 0.11), (0.16, 0.05)], steps=5)
        place = lambda p: np.stack([root[0] + side * p[:, 0], root[1] + p[:, 1], root[2] + p[:, 2] - 0.4 * np.maximum(p[:, 0], 0)], axis=1)
        one.add_plate(flat, 0.045, FIN, f"wing_{name}", (-0.08, -0.15), (0.4, 0.36), 0.044, [(inside, SOFT)], place)

    one.pair(wing)

    one.bone("tail", "body", (0, 0.54, -0.28))
    stem = limb((0, 0.57, -0.22, 0.11), (0.03, 0.53, -0.4, 0.078), (0.09, 0.56, -0.52, 0.052), (0.13, 0.63, -0.56, 0.036))
    one.add(stem, MAIN, "tail", (-0.15, 0.4, -0.66), (0.22, 0.72, -0.06), grain=0.036)
    # The moon: thick in the middle of its curve, with two points.
    turn = np.linspace(-2.75, 0.55, 9)
    moon = np.stack([0.13 + 0.125 * np.cos(turn), 0.77 + 0.125 * np.sin(turn), np.full(9, -0.56), 0.008 + 0.047 * np.sin(np.linspace(0, np.pi, 9)) ** 0.8], axis=1)
    one.add(limb(*moon), GOLD, "tail", (-0.08, 0.56, -0.66), (0.34, 0.92, -0.46), grain=0.024)
