"""Sproutkin with more detail, for the realistic look (STG-16): the shape of `sproutkin.py` in green velvet, with real leaves
that have veins, petals with dew on them, and paws. Made up for Hobha (STG-15).

    blender --background --python assets/blender/fine/sproutkin_fine.py -- FILE"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fine import Fine, ball, eyeballs, inside, limb, lumps, made, melted, onto, painted, soft  # noqa: E402

MAIN, DEEP, LIGHT, SAND = 0x55933A, 0x2C5A24, 0x93C058, 0xE2CDA0
LEAF, SHADE, VEIN, PETAL, ROOT, EDGE = 0x5FA838, 0x387A2A, 0x93C765, 0xF08FB4, 0xC44A7C, 0xFBC9DA
NOSE, CLAW = 0x9A6350, 0xB59A72


def coat(*more):
    """Green, darker behind, with lighter tufts."""
    back = lambda p: soft(-p[:, 2] + 0.06 * lumps(p, 61, 0.12), 0.0, 0.36) * 0.7
    tufts = lambda p: soft(lumps(p, 62, 0.045) + 0.4 * lumps(p, 63, 0.16), 0.5, 1.6) * 0.3
    return painted(MAIN, (back, DEEP), (tufts, LIGHT), *more)


def head(one):
    skull = melted(0.13, ball((0, 1.38, 0), (0.365, 0.315, 0.345)), ball((0, 1.27, 0.04), (0.33, 0.17, 0.26)), limb((0, 1.58, -0.01, 0.19), (0, 1.7, -0.02, 0.095), (0, 1.785, -0.02, 0.043)))
    plain = melted(0.07, skull, *[ball((side * 0.045, 1.235, 0.27), (0.1, 0.08, 0.095)) for side in (1, -1)])
    face = eyeballs(plain, 0.15, 1.405, 0.17, 0.205, out=0.021)
    muzzle = melted(0.05, ball((0, 1.21, 0.34), (0.185, 0.115, 0.3)), ball((0, 1.1, 0.2), (0.17, 0.1, 0.25)))
    # Pale marks around the bulb, like those of an onion, and a pale ring around each eye.
    around = lambda p: np.abs((np.arctan2(p[:, 0], p[:, 2] + 0.02) + np.pi / 7) % (np.pi / 3.5) - np.pi / 7) * np.hypot(p[:, 0], p[:, 2] + 0.02)
    marks = lambda p: soft(1 - np.hypot(around(p) / 0.036, (p[:, 1] - 1.61) / 0.1), 0.0, 0.5) * 0.8
    rings = lambda p: np.maximum.reduce([inside(ball((side * 0.15, 1.405, 0.3), (0.125, 0.145, 0.3)), 0.02)(p) for side in (1, -1)]) * 0.45
    one.add_skin("velvet", face, coat((marks, 0xBFDC86), (rings, LIGHT), (inside(muzzle, 0.03, 64, 0.014), SAND)), "head", (-0.45, 0.98, -0.43), (0.45, 1.89, 0.46), 0.032)
    one.face(face, eyes=(0.15, 1.405, 0.215, 0.24), mouth=(0, 1.2, 0.15, 0.13))
    nose = melted(0.018, *[ball((side * 0.014, 1.292, 0.366), (0.021, 0.014, 0.016)) for side in (1, -1)], ball((0, 1.28, 0.368), (0.011, 0.014, 0.012)))
    one.add_skin("horn", nose, NOSE, "head", (-0.06, 1.25, 0.32), (0.06, 1.325, 0.41), 0.0095)
    one.whiskers(face, ((0.1, 1.245, 0.2, 0.035), (0.12, 1.222, 0.22, 0.0), (0.105, 1.198, 0.19, -0.035)), 0xF1E8CF)
    for side in (1, -1):  # freckles like small seeds
        for x, y in ((0.235, 1.285), (0.275, 1.265), (0.245, 1.245)):
            at = onto(face, [(side * x, y, 0.5)], (0, 0, -1))[0]
            one.dome(at, (side * 0.6, 0, 0.8), 0.011, DEEP, "head", kind="horn", flat=0.45)
    one.pair(lambda side, name: leaf(one, side, name))


def leaf(one, side, name):
    """It stands up here, as when the creature listens. Hobha lets it hang to the side a little."""
    root = np.array((side * 0.02, 1.76, -0.02))
    bone = f"leaf_{name}"
    one.bone(bone, "head", tuple(root))
    long = 0.475
    line = lambda y: 0.075 + 0.09 * np.sin(np.clip((y - 0.1) / 0.36, 0, 1) * np.pi / 2) - 0.55 * np.maximum(0.13 - y, 0)
    wide = lambda t: 0.014 + 0.108 * np.sin(np.pi * np.clip(t, 0, 1) ** 0.85) ** 0.85 * (1 - 0.12 * t)

    def place(v, t, out=0.0):
        """The blade is bent along its middle, gets wavy at its edge, and its tip bends forwards."""
        y = long * t - 0.02
        edge = np.abs(v)
        x = line(y) + v * wide(t) + 0.03 * soft(t, 0.85, 1.0)
        z = -0.18 * y + 1.5 * np.maximum(y - 0.12, 0) ** 2 + 0.34 * wide(t) * edge**1.3 + 0.009 * edge**2 * np.sin(t * 21 + 2 * v) + out
        return np.stack([root[0] + side * x, root[1] + y - 0.25 * np.maximum(y - 0.3, 0), root[2] + z], axis=1)

    def tone(v, t):
        p = np.stack([v * wide(t), long * t, np.zeros(len(v)) + side], axis=1)
        between = lambda _: soft(np.cos((t * 1.0 - 0.16 * np.abs(v)) * 2 * np.pi * 8), -0.2, 1.0) * 0.5
        return painted(LEAF, (between, SHADE), (lambda _: soft(np.abs(v), 0.75, 1.0) * 0.55, 0xA9C94A), (lambda q: soft(lumps(q, 65, 0.07), 0.3, 1.2) * 0.35, SHADE), (lambda _: soft(0.16 - t, 0, 0.14), VEIN))(p)

    one.sheet("fin", place, tone, bone, parts=(28, 12), thick=0.011)
    for out in (0.0065, -0.0065):
        t = np.linspace(0.0, 0.97, 9)
        one.add_tube(place(0 * t, t, out * 0.9), 0.0058, VEIN, bone, around=5, steps=2, kind="fin")
        for k in range(6) if out > 0 else ():
            for way in (1, -1):
                v = np.array((0.0, 0.4, 0.86)) * way
                t = 0.14 + 0.115 * k + np.array((0.0, 0.045, 0.125))
                one.add_tube(place(v, t, out * 0.62), 0.0025, VEIN, bone, around=4, steps=2, kind="fin")


def body(one):
    trunk = melted(0.13, ball((0, 0.76, 0), (0.33, 0.325, 0.31)), ball((0, 0.97, 0), (0.22, 0.17, 0.2)))
    belly = ball((0, 0.75, 0.35), (0.225, 0.27, 0.25))
    one.add_skin("velvet", trunk, coat((inside(belly, 0.04, 66, 0.018), SAND)), "body", (-0.41, 0.35, -0.39), (0.41, 1.22, 0.39), 0.0395)
    feet = lambda p: soft(p[:, 2] + 0.02 * lumps(p, 67, 0.05), 0.36, 0.44)
    hands = lambda p: soft(-p[:, 1] + 0.015 * lumps(p, 68, 0.05), -0.735, -0.68)
    one.paws(coat((hands, SAND)), coat((feet, SAND)), CLAW, thick=0.076, out=0.175, grain=(0.025, 0.026), long=0.55)

    # Petals that lie on the shoulders, one over the edge of the other, and none quite like the next.
    random = np.random.default_rng(69)
    for i in range(9):
        angle = i / 9 * 2 * np.pi
        long, lift, turn = 0.235 * random.uniform(0.94, 1.06), random.uniform(-0.008, 0.01), random.uniform(-0.06, 0.06)

        def place(v, t, angle=angle + turn, long=long, lift=lift):
            t = 1 - (1 - t) ** 1.7  # more points near the round end
            x = v * (0.04 + 0.075 * np.sin(np.pi / 2 * np.clip(t / 0.75, 0, 1))) * np.sqrt(np.clip(1 - np.clip((t - 0.62) / 0.38, 0, 1) ** 2.6, 0.03, 1))
            y = long * t * (1 - 0.05 * v**2 * t)
            far = 0.1 + y * 0.95
            high = 1.085 + lift - 0.9 * y**1.4 - 1.6 * x**2 + 0.16 * x - 0.012 * np.exp(-((v / 0.3) ** 2)) * t + 0.022 * soft(t, 0.7, 1.0)
            s, c = np.sin(angle), np.cos(angle)
            return np.stack([far * s + x * c, high, (far * c - x * s) * 0.95], axis=1)

        lines = lambda v, t: soft(np.cos(v * np.pi * 5), 0.2, 1.0) * soft(0.95 - t, 0, 0.5) * 0.45
        tone = lambda v, t: painted(PETAL, (lambda _, v=v, t=t: soft(t, 0.72, 1.0) * 0.75, EDGE), (lambda _, v=v, t=t: lines(v, t), ROOT), (lambda _, t=t: soft(0.55 - t, 0, 0.4), ROOT))(np.zeros((len(v), 3)))
        one.sheet("fin", place, tone, "body", parts=(10, 11), thick=0.014)


one = Fine("sproutkin", shoulder=(0.25, 0.94, 0.04), velvet=(0.32, (0.92, 1.0, 0.84)))
head(one)
body(one)
made(one)
