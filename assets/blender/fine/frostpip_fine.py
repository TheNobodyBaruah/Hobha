"""Frostpip with more detail, for the realistic look (STG-16): the shape of `frostpip.py` in soft velvet, with ears and a collar of
clear ice, a beak of horn, and frost on its tips. Made up for Hobha (STG-15).

    blender --background --python assets/blender/fine/frostpip_fine.py -- FILE"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fine import Fine, ball, eyeballs, grown, inside, limb, lumps, made, melted, painted, paw, soft  # noqa: E402
from sculpt import crystal, flattened  # noqa: E402

MAIN, DEEP, PALE, WHITE = 0x86CBE6, 0x3F93BC, 0xCDEBF6, 0xEAF6FC
BEAK, TIP, ICE, CLEAR, CLAW, MIST = 0xE08A2C, 0x8A4A18, 0xA9DDF3, 0xD4F0FB, 0x8FA9B8, 0xF4FDFF


def coat(*more):
    """Light blue, darker behind, with frost on top."""
    back = lambda p: soft(-p[:, 2] + 0.06 * lumps(p, 31, 0.12), -0.02, 0.36) * 0.75
    spots = lambda p: soft(lumps(p, 32, 0.06) + 0.4 * lumps(p, 33, 0.17), 0.7, 1.3) * 0.4
    return painted(MAIN, (back, DEEP), (spots, PALE), *more)


def head(one):
    skull = melted(0.13, ball((0, 1.42, 0), (0.355, 0.35, 0.345)), ball((0, 1.265, 0.02), (0.425, 0.2, 0.31)))
    plain = melted(0.07, skull, ball((0, 1.235, 0.26), (0.13, 0.085, 0.1)))
    face = eyeballs(plain, 0.148, 1.425, 0.17, 0.205, out=0.022)
    disc = melted(0.05, *[ball((side * 0.15, 1.42, 0.3), (0.165, 0.175, 0.3)) for side in (1, -1)], ball((0, 1.25, 0.3), (0.17, 0.13, 0.3)))
    around = lambda p: inside(grown(disc, 0.018), 0.02, 34, 0.012)(p) * 0.5
    crown = lambda p: soft(p[:, 1] + 0.04 * lumps(p, 35, 0.08), 1.64, 1.78) * 0.8
    one.add_skin("velvet", face, coat((crown, WHITE), (around, DEEP), (inside(disc, 0.028, 36, 0.014), WHITE)), "head", (-0.53, 1.0, -0.43), (0.53, 1.85, 0.47), 0.031)
    one.face(face, eyes=(0.148, 1.425, 0.22, 0.24), mouth=(0, 1.19, 0.135, 0.125))

    # The beak: two halves, with the upper one bent over the lower one.
    upper = flattened(limb((0, 1.352, 0.315, 0.032), (0, 1.338, 0.375, 0.036), (0, 1.3, 0.425, 0.021), (0, 1.262, 0.441, 0.006)), 0, 0, 1.25)
    lower = flattened(limb((0, 1.3, 0.33, 0.024), (0, 1.286, 0.375, 0.019), (0, 1.27, 0.405, 0.008)), 0, 0, 1.3)
    tone = painted(BEAK, (lambda p: soft(p[:, 2] - 0.7 * (p[:, 1] - 1.3), 0.43, 0.475) * 0.7, TIP), (lambda p: soft(p[:, 1], 1.345, 1.385) * 0.5, 0xF0B05E))
    one.add_skin("horn", upper, tone, "head", (-0.08, 1.23, 0.25), (0.08, 1.41, 0.47), 0.0115)
    one.add_skin("horn", lower, TIP, "head", (-0.07, 1.24, 0.28), (0.07, 1.35, 0.44), 0.0125)
    for side in (1, -1):
        one.dome((side * 0.026, 1.35, 0.4), (side * 0.7, 0.35, 0.6), 0.0055, 0x3A2010, "head", kind="horn", flat=0.2)

    def tuft(side, name):
        """Two large pieces of clear ice and some small ones around their foot."""
        bone = f"tuft_{name}"
        one.bone(bone, "head", (side * 0.23, 1.68, 0))
        foot, tip = np.array([side * 0.2, 1.62, 0]), np.array([side * 0.375, 2.03, -0.02])
        middle = np.array([side * 0.275, 1.81, 0])
        ring = [middle + np.array(c) for c in ((0.088, -0.02, 0), (0.03, 0, 0.06), (-0.03, 0, 0.06), (-0.088, 0.02, 0), (-0.03, 0, -0.06), (0.03, 0, -0.06))]
        one.add_solid([foot, tip, *ring], CLEAR, bone, edge=0.004, kind="ice")
        for a, b, wide in (((0.13, 1.68, 0.06), (0.15, 1.83, 0.1), 0.034), ((0.28, 1.63, 0.07), (0.36, 1.78, 0.1), 0.036), ((0.3, 1.6, -0.05), (0.43, 1.76, -0.08), 0.036), ((0.19, 1.68, -0.08), (0.22, 1.85, -0.15), 0.036), ((0.22, 1.68, 0.08), (0.25, 1.76, 0.14), 0.022)):
            one.add_solid(crystal((side * a[0], *a[1:]), (side * b[0], *b[1:]), wide, sides=5, shoulder=0.45), ICE, bone, edge=0.0025, kind="ice")

    one.pair(tuft)
    for x, high, wide in ((-0.075, 1.83, 0.04), (0.0, 1.88, 0.05), (0.08, 1.82, 0.04), (-0.03, 1.8, 0.024), (0.045, 1.81, 0.022)):
        one.add_solid(crystal((x * 0.8, 1.7, 0.04), (x * 1.5, high, 0.06), wide, sides=5, shoulder=0.35), ICE, "head", edge=0.003, kind="ice")

    mist = (0, 1.21, 0.43)
    one.bone("breath", "head", mist)
    cloud = melted(0.02, ball(mist, 0.038), ball((0.036, 1.2, 0.43), 0.027), ball((-0.034, 1.203, 0.425), 0.029), ball((0.008, 1.24, 0.43), 0.026))
    one.add(cloud, MIST, "breath", (-0.09, 1.14, 0.36), (0.09, 1.3, 0.5), grain=0.016, kind="mist")


def body(one):
    trunk = melted(0.14, ball((0, 0.77, 0), (0.39, 0.345, 0.35)), ball((0, 0.98, 0), (0.29, 0.18, 0.24)))
    belly = ball((0, 0.74, 0.38), (0.285, 0.3, 0.27))
    one.add_skin("velvet", trunk, coat((inside(belly, 0.045, 37, 0.02), WHITE)), "body", (-0.47, 0.35, -0.43), (0.47, 1.25, 0.43), 0.038)

    # The collar: three rows of ice that hang down and away, none of them quite like the next.
    random = np.random.default_rng(38)
    for row, (count, high, out) in enumerate(((14, 1.09, 0.0), (14, 1.075, 0.012), (11, 1.1, -0.01))):
        for i in range(count):
            angle = (i + 0.5 * row) / count * 2 * np.pi
            s, c = np.sin(angle), np.cos(angle) * 0.92
            long, wide = ((0.2, 0.072), (0.125, 0.046), (0.075, 0.034))[row]
            long, wide = long * random.uniform(0.85, 1.12), wide * random.uniform(0.85, 1.1)
            foot, tip = (0.19 * s, high, 0.19 * c), ((0.31 + out + 0.55 * long) * s, high - 0.03 - long, (0.31 + out + 0.55 * long) * c)
            one.add_solid(crystal(foot, tip, wide, sides=5, shoulder=0.42), CLEAR if row == 0 else ICE, "body", edge=0.0035, kind="ice")

    def flipper(side, name):
        """A wing with three rows of short feathers at its end."""
        line = limb((side * 0.29, 0.95, 0.03, 0.08), (side * 0.385, 0.82, 0.05, 0.1), (side * 0.425, 0.68, 0.08, 0.08), (side * 0.433, 0.625, 0.095, 0.045))
        tips = [limb((side * 0.42, 0.7, 0.03 + 0.045 * k, 0.045), (side * 0.433, 0.6 + 0.012 * abs(k - 1), 0.045 + 0.05 * k, 0.02)) for k in range(3)]
        shape = flattened(melted(0.02, line, *tips), 0, side * 0.38, 0.8)
        steps = lambda p: p[:, 1] + 0.012 * np.abs(np.sin(p[:, 2] * 62))
        frost = lambda p: soft(0.5 + 0.5 * np.sin(steps(p) * 95), 0.72, 0.95) * soft(-p[:, 1], -0.86, -0.76) * 0.5
        tip = lambda p: soft(-steps(p), -0.74, -0.65) * 0.85
        low = (min(side * 0.15, side * 0.55), 0.52, -0.14), (max(side * 0.15, side * 0.55), 1.09, 0.26)
        one.add_skin("velvet", shape, coat((tip, DEEP), (frost, WHITE)), f"arm_{name}", *low, 0.0225)

    one.pair(flipper)

    def leg(side, _):
        out = 0.185
        line = limb((side * (out - 0.045), 0.55, 0.1, 0.119), (side * (out - 0.01), 0.535, 0.28, 0.108), (side * out, 0.55, 0.4, 0.096))
        heel = np.array((side * out, 0.56, 0.42))
        tips = [heel + (side * a, b, c) for a, b, c in ((-0.065, 0.08, 0.05), (0.0, 0.1, 0.056), (0.065, 0.078, 0.046))]
        shape = melted(0.022, line, paw(heel, tips, 0.052, 0.034, 0.02))
        front = lambda p: soft(p[:, 2] + 0.02 * lumps(p, 39, 0.05), 0.36, 0.44)
        low = (min(side * -0.02, side * 0.39), 0.36, -0.1), (max(side * -0.02, side * 0.39), 0.76, 0.6)
        one.add_skin("velvet", shape, coat((front, WHITE)), "feet", *low, 0.022)
        for tip in tips:
            way = (tip - heel) / np.linalg.norm(tip - heel)
            one.add_solid(crystal(tip + way * 0.01, tip + way * 0.058, 0.0135, sides=6, shoulder=0.3), CLAW, "feet", edge=0.001, kind="horn")

    one.pair(leg)

    one.bone("tail", "body", (0, 0.53, -0.29))
    stem = limb((0, 0.57, -0.23, 0.12), (0, 0.53, -0.42, 0.075))
    flukes = [limb((0, 0.53, -0.4, 0.07), (side * 0.09, 0.53, -0.5, 0.075), (side * 0.17, 0.54, -0.6, 0.045)) for side in (1, -1)]
    tail = flattened(melted(0.05, stem, *flukes), 1, 0.53, 0.62)
    one.add_skin("velvet", tail, coat((lambda p: soft(-p[:, 2], 0.46, 0.56), DEEP), (lambda p: soft(-p[:, 2], 0.57, 0.63) * 0.7, WHITE)), "tail", (-0.28, 0.42, -0.72), (0.28, 0.66, -0.08), 0.03)


one = Fine("frostpip", shoulder=(0.31, 0.95, 0.03))
head(one)
body(one)
made(one)
