"""Dewdrop (Water): a round otter pup with soft fins for ears, a pale throat, and a drop of water that wobbles on its
brow. Made up for Hobha (STG-15). The colours are those of `ui/src/stage/cast.ts`."""

import numpy as np

from figure import Figure
from sculpt import ball, box, flattened, limb, melted, outline

MAIN, SOFT, FIN = 0x3B8EEA, 0xC9F2FB, 0x6FE3E1
PALE, NOSE, SHINE = 0xD9FAF6, 0x1F4270, 0xFFFFFF


def figure():
    one = Figure("dewdrop", shoulder=(0.3, 0.95, 0.04))
    head(one)
    body(one)
    return one


def head(one):
    # Broad and low, with full cheeks, as an otter has them.
    skull = melted(0.13, ball((0, 1.41, 0), (0.37, 0.315, 0.345)), ball((0, 1.27, 0.04), (0.385, 0.185, 0.285)))
    pads = [ball((side * 0.075, 1.235, 0.31), (0.1, 0.08, 0.085)) for side in (1, -1)]
    face = melted(0.06, skull, *pads)
    muzzle = melted(0.05, ball((0, 1.2, 0.36), (0.235, 0.125, 0.3)), ball((0, 1.1, 0.2), (0.2, 0.12, 0.25)))
    one.add(face, MAIN, "head", (-0.48, 1.0, -0.43), (0.48, 1.8, 0.48), grain=0.043, areas=[(muzzle, SOFT)])
    one.add(ball((0, 1.312, 0.365), (0.052, 0.03, 0.03)), NOSE, "head", (-0.09, 1.26, 0.3), (0.09, 1.36, 0.43), grain=0.016)
    one.face(face, eyes=(0.155, 1.43, 0.215, 0.235), mouth=(0, 1.208, 0.16, 0.135))
    for side in (1, -1):  # where the whiskers would be
        for x, y in ((0.115, 1.262), (0.155, 1.232), (0.12, 1.212)):
            near = np.array([[side * x, y, 0.5]])
            for _ in range(60):
                near[:, 2] -= np.clip(face(near) * 0.7, -0.05, 0.05)
            one.dot(near[0], 0.0105, MAIN)

    # The drop hangs over the forehead and gets thinner towards the back.
    one.bone("crest", "head", (0, 1.7, 0.07))
    drop = melted(0.06, ball((0, 1.79, 0.08), (0.112, 0.105, 0.112)), limb((0, 1.84, 0.075, 0.078), (0, 1.935, 0.055, 0.036), (0, 2.01, 0.03, 0.013)))
    shine = ball((0.045, 1.83, 0.19), (0.026, 0.038, 0.05))
    low = lambda p: p[:, 1] - 1.745 - 0.25 * p[:, 0]  # darker below, as if light fell through it
    one.add(drop, SOFT, "crest", (-0.17, 1.63, -0.1), (0.17, 2.06, 0.26), grain=0.028, areas=[(low, FIN), (shine, SHINE)])

    def fin(side, name):
        """Round like a shell, with two soft waves in its edge."""
        root = (side * 0.32, 1.45, -0.02)
        one.bone(f"fin_{name}", "head", root)
        flat = outline([(-0.05, -0.07), (0.04, -0.13), (0.13, -0.155), (0.19, -0.1), (0.185, -0.03), (0.215, 0.04), (0.2, 0.125), (0.12, 0.17), (0.03, 0.12), (-0.05, 0.06)])
        rays = [ball((0.115, -0.075, 0), (0.05, 0.036, 1)), ball((0.13, 0.055, 0), (0.055, 0.05, 1))]
        place = lambda p: np.stack([root[0] + side * p[:, 0], root[1] + p[:, 1], root[2] + p[:, 2] - 0.5 * np.maximum(p[:, 0], 0) ** 1.5], axis=1)
        one.add_plate(flat, 0.06, FIN, f"fin_{name}", (-0.11, -0.23), (0.28, 0.24), 0.04, [(ray, PALE) for ray in rays], place)

    one.pair(fin)


def body(one):
    trunk = melted(0.14, ball((0, 0.77, 0), (0.37, 0.34, 0.335)), ball((0, 0.99, 0), (0.27, 0.18, 0.225)))
    belly = melted(0.1, ball((0, 0.75, 0.38), (0.26, 0.29, 0.26)), ball((0, 1.03, 0.28), (0.16, 0.2, 0.2)))
    one.add(trunk, MAIN, "body", (-0.45, 0.35, -0.42), (0.45, 1.25, 0.42), grain=0.049, areas=[(belly, SOFT)])
    one.arms(MAIN, SOFT)
    one.legs(MAIN, FIN, out=0.185, thick=0.11)

    # A thick tail that gets flat at its end, like that of an otter.
    one.bone("tail", "body", (0, 0.56, -0.28))
    tail = limb((0, 0.58, -0.22, 0.13), (0.02, 0.53, -0.42, 0.115), (0.06, 0.55, -0.58, 0.095), (0.1, 0.62, -0.7, 0.05))
    one.add(flattened(tail, 1, 0.55, 0.8), MAIN, "tail", (-0.18, 0.38, -0.8), (0.24, 0.76, -0.05), grain=0.042)
