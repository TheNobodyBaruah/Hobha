"""The user: a smiling person in the style of the creatures, with thick hair, big glasses and an open jacket. The
colours are those of `ui/src/stage/cast.ts`."""

import numpy as np

from figure import Figure
from sculpt import ball, both, box, limb, melted, without

SKIN, HAIR, BEARD, CHEEK = 0xE3AE80, 0x25232B, 0x3A302E, 0xE5977A
GLASSES, JACKET, PULLOVER = 0x5F8570, 0x8B9096, 0x434A72
TROUSERS, SOLE, EDGE = 0x4A4650, 0xF1ECE4, 0x767B81


def figure():
    one = Figure("user", shoulder=(0.28, 0.96, 0.03))
    head(one)
    body(one)
    return one


def head(one):
    face = melted(0.12, ball((0, 1.42, 0), (0.35, 0.34, 0.335)), ball((0, 1.27, 0.035), (0.29, 0.2, 0.28)))
    cheeks = both(*[ball((side * 0.235, 1.265, 0.26), (0.055, 0.036, 0.12)) for side in (1, -1)])
    chin = ball((0, 1.1, 0.26), (0.11, 0.05, 0.2))
    one.add(face, SKIN, "head", (-0.43, 0.99, -0.42), (0.43, 1.84, 0.42), grain=0.043, areas=[(cheeks, CHEEK), (chin, BEARD)])
    one.face(face, eyes=(0.137, 1.41, 0.18, 0.21), mouth=(0, 1.205, 0.16, 0.135))
    nose = melted(0.03, ball((0, 1.325, 0.335), (0.042, 0.038, 0.045)), limb((0, 1.4, 0.32, 0.018), (0, 1.34, 0.34, 0.026)))
    one.add(nose, SKIN, "head", (-0.08, 1.26, 0.26), (0.08, 1.45, 0.42), grain=0.022)

    # Full hair that falls over one side of the forehead. It leaves the face free.
    cap = melted(0.1, ball((0, 1.51, -0.07), (0.385, 0.36, 0.335)), ball((0, 1.32, -0.15), (0.29, 0.23, 0.2)), ball((0.02, 1.76, 0.05), (0.27, 0.125, 0.22)))
    free = melted(0.05, ball((0, 1.37, 0.4), (0.33, 0.27, 0.36)), ball((0, 1.2, 0.2), (0.5, 0.2, 0.26)))
    one.add(without(cap, free, 0.05), HAIR, "head", (-0.48, 1.0, -0.5), (0.48, 1.98, 0.36), grain=0.049)
    locks = [
        ((0.17, 1.8, 0.1, 0.09), (0.0, 1.79, 0.24, 0.085), (-0.13, 1.69, 0.31, 0.055), (-0.19, 1.585, 0.325, 0.016)),
        ((0.02, 1.82, 0.08, 0.09), (-0.17, 1.76, 0.17, 0.085), (-0.285, 1.63, 0.215, 0.054), (-0.315, 1.51, 0.2, 0.016)),
        ((0.22, 1.79, 0.09, 0.08), (0.12, 1.775, 0.245, 0.074), (0.01, 1.69, 0.325, 0.046), (-0.06, 1.6, 0.345, 0.014)),
        ((0.13, 1.81, 0.05, 0.09), (0.25, 1.74, 0.16, 0.075), (0.315, 1.63, 0.18, 0.045), (0.335, 1.52, 0.165, 0.016)),
    ]
    one.add(melted(0.02, *[limb(*lock) for lock in locks]), HAIR, "head", (-0.42, 1.44, -0.08), (0.42, 1.97, 0.42), grain=0.039)

    def side_of_face(side, _):
        ear = ball((side * 0.36, 1.375, -0.01), (0.048, 0.082, 0.055))
        one.add(ear, SKIN, "head", *box(side, 0.26, 0.46, 1.25, 1.5, -0.11, 0.09), grain=0.03)
        one.add_tube([(side * 0.075, 1.552, 0.325), (side * 0.14, 1.57, 0.315), (side * 0.21, 1.55, 0.28)], 0.0165, HAIR, "head", around=6, steps=3)
        moustache = limb((side * 0.004, 1.278, 0.335, 0.015), (side * 0.055, 1.281, 0.332, 0.021), (side * 0.115, 1.258, 0.312, 0.009))
        one.add(moustache, BEARD, "head", *box(side, -0.04, 0.16, 1.2, 1.33, 0.26, 0.39), grain=0.0165)

        # Big glasses: a frame with round corners, turned a little to the side, and a bow to the ear.
        turn = np.arange(16) / 16 * 2 * np.pi
        x, y = (np.sign(f) * np.abs(f) ** 0.5 for f in (np.cos(turn), np.sin(turn)))
        s, c = np.sin(0.24), np.cos(0.24)
        frame = np.stack([side * (0.139 + 0.111 * x * c), 1.412 + 0.107 * y, 0.352 - 0.111 * x * s], axis=1)
        one.add_tube(frame, 0.0165, GLASSES, "head", closed=True, around=8, steps=2)
        bow = [(side * 0.25, 1.46, 0.325), (side * 0.33, 1.458, 0.19), (side * 0.372, 1.445, 0.03), (side * 0.375, 1.42, -0.04)]
        one.add_tube(bow, 0.0145, GLASSES, "head", around=6, steps=3)

    one.pair(side_of_face)
    one.add_tube([(-0.035, 1.435, 0.372), (0, 1.447, 0.377), (0.035, 1.435, 0.372)], 0.014, GLASSES, "head", around=6, steps=3)


def body(one):
    trunk = melted(0.13, ball((0, 0.77, 0), (0.35, 0.34, 0.32)), ball((0, 0.98, 0), (0.265, 0.165, 0.22)))
    # The jacket is open. Its edges are rolls that lie where the two colours meet.
    half = lambda y: 0.1 + 0.16 * np.clip(1.02 - y, 0, 0.5)
    front = lambda p: np.maximum(np.abs(p[:, 0]) - half(p[:, 1]), -p[:, 2])
    one.add(trunk, JACKET, "body", (-0.43, 0.35, -0.4), (0.43, 1.23, 0.4), grain=0.049, areas=[(front, PULLOVER)])
    for side in (1, -1):
        edge = np.array([(side * half(y), y, 0.6) for y in np.linspace(1.085, 0.5, 9)])
        for _ in range(80):
            edge[:, 2] -= np.clip(trunk(edge) * 0.7, -0.05, 0.05)
        one.add_tube(edge, 0.021, EDGE, "body", around=8, steps=2)
    turn = np.linspace(0.55, 2 * np.pi - 0.55, 9)  # from one edge around the neck to the other
    collar = np.stack([0.2 * np.sin(turn), 1.085 + 0.015 * np.cos(turn), 0.17 * np.cos(turn)], axis=1)
    one.add_tube(collar, 0.035, EDGE, "body", steps=2)

    one.arms(JACKET, SKIN, thick=0.082)
    for side, name in ((1, "left"), (-1, "right")):  # cuffs
        turn = np.arange(10) / 10 * 2 * np.pi
        cuff = np.stack([side * 0.367 + 0.076 * np.cos(turn), 0.755 + 0.018 * np.sin(turn), 0.082 + 0.076 * np.sin(turn)], axis=1)
        one.add_tube(cuff, 0.018, EDGE, f"arm_{name}", closed=True, around=6, steps=2)
    one.legs(TROUSERS, SOLE, out=0.18, thick=0.108)
