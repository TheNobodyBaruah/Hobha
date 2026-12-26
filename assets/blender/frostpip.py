"""Frostpip (Ice): half owl and half seal: a plump body, a pale face like an owl's, two diamonds for ears, a collar of
frost, and flippers. Made up for Hobha (STG-15). The colours are those of `ui/src/stage/cast.ts`."""

import numpy as np

from figure import Figure
from sculpt import ball, box, crystal, flattened, limb, melted

MAIN, SOFT, BEAK = 0x7AD7F0, 0xFFFFFF, 0xF2A541
PALE, DEEP, ICE, MIST = 0xE3F6FD, 0x4FB3D6, 0xC4ECFA, 0xF4FDFF


def figure():
    one = Figure("frostpip", shoulder=(0.31, 0.95, 0.03))
    head(one)
    body(one)
    return one


def head(one):
    skull = melted(0.13, ball((0, 1.42, 0), (0.355, 0.35, 0.345)), ball((0, 1.265, 0.02), (0.425, 0.2, 0.31)))
    face = melted(0.07, skull, ball((0, 1.235, 0.26), (0.13, 0.085, 0.1)))
    # The face of an owl: a round, pale field around each eye, and one below them.
    disc = melted(0.05, *[ball((side * 0.15, 1.42, 0.3), (0.165, 0.175, 0.3)) for side in (1, -1)], ball((0, 1.25, 0.3), (0.17, 0.13, 0.3)))
    one.add(face, MAIN, "head", (-0.53, 1.0, -0.43), (0.53, 1.85, 0.45), grain=0.0435, areas=[(disc, PALE)])
    one.face(face, eyes=(0.148, 1.425, 0.22, 0.24), mouth=(0, 1.19, 0.135, 0.125))
    one.add_solid(crystal((0, 1.355, 0.31), (0, 1.265, 0.42), 0.045, sides=4, shoulder=0.35), BEAK, "head", edge=0.005)

    def tuft(side, name):
        one.bone(f"tuft_{name}", "head", (side * 0.23, 1.68, 0))
        foot, middle, tip = np.array([side * 0.2, 1.62, 0]), np.array([side * 0.275, 1.81, 0]), np.array([side * 0.375, 2.03, -0.02])
        ring = [middle + np.array(one) for one in ((0.088, -0.02, 0), (0.03, 0, 0.06), (-0.03, 0, 0.06), (-0.088, 0.02, 0), (-0.03, 0, -0.06), (0.03, 0, -0.06))]
        one.add_solid([foot, tip, *ring], SOFT, f"tuft_{name}", edge=0.007)

    one.pair(tuft)
    # Three small spikes of frost between them.
    for x, high, wide in ((-0.075, 1.83, 0.04), (0.0, 1.88, 0.05), (0.08, 1.82, 0.04)):
        one.add_solid(crystal((x * 0.8, 1.7, 0.04), (x * 1.5, high, 0.06), wide, sides=5, shoulder=0.35), ICE, "head", edge=0.005)

    # A small cloud of breath. Hobha shows it now and then, and lets it grow from this point.
    mist = (0, 1.21, 0.43)
    one.bone("breath", "head", mist)
    cloud = melted(0.02, ball(mist, 0.038), ball((0.036, 1.2, 0.43), 0.027), ball((-0.034, 1.203, 0.425), 0.029), ball((0.008, 1.24, 0.43), 0.026))
    one.add(cloud, MIST, "breath", (-0.09, 1.14, 0.36), (0.09, 1.3, 0.5), grain=0.016, kind="glow")


def body(one):
    trunk = melted(0.14, ball((0, 0.77, 0), (0.39, 0.345, 0.35)), ball((0, 0.98, 0), (0.29, 0.18, 0.24)))
    belly = ball((0, 0.74, 0.38), (0.285, 0.3, 0.27))
    one.add(trunk, MAIN, "body", (-0.47, 0.35, -0.43), (0.47, 1.25, 0.43), grain=0.05, areas=[(belly, SOFT)])

    # The collar: long and short teeth of ice, that point down and away.
    for i in range(14):
        angle = i / 14 * 2 * np.pi
        s, c = np.sin(angle), np.cos(angle) * 0.92
        long, wide = (0.2, 0.085) if i % 2 == 0 else (0.13, 0.066)
        foot, tip = (0.19 * s, 1.09, 0.19 * c), ((0.31 + 0.55 * long) * s, 1.06 - long, (0.31 + 0.55 * long) * c)
        one.add_solid(crystal(foot, tip, wide, sides=5, shoulder=0.42), SOFT if i % 2 == 0 else ICE, "body", edge=0.006)

    def flipper(side, name):
        line = limb((side * 0.29, 0.95, 0.03, 0.08), (side * 0.385, 0.82, 0.05, 0.1), (side * 0.425, 0.68, 0.08, 0.08), (side * 0.435, 0.6, 0.1, 0.035))
        tip = lambda p: p[:, 1] - 0.7
        one.add(flattened(line, 0, side * 0.38, 0.8), MAIN, f"arm_{name}", *box(side, 0.15, 0.55, 0.5, 1.09, -0.12, 0.24), grain=0.039, areas=[(tip, DEEP)])

    one.pair(flipper)
    one.legs(MAIN, SOFT, out=0.185, thick=0.108)

    one.bone("tail", "body", (0, 0.53, -0.29))
    stem = limb((0, 0.57, -0.23, 0.12), (0, 0.53, -0.42, 0.075))
    flukes = [limb((0, 0.53, -0.4, 0.07), (side * 0.09, 0.53, -0.5, 0.075), (side * 0.17, 0.54, -0.6, 0.045)) for side in (1, -1)]
    tail = flattened(melted(0.05, stem, *flukes), 1, 0.53, 0.62)
    one.add(tail, MAIN, "tail", (-0.28, 0.42, -0.72), (0.28, 0.66, -0.08), grain=0.038, areas=[(lambda p: p[:, 2] + 0.52, DEEP)])
