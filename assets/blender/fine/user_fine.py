"""The user with more detail, for the realistic look (STG-16): the toy figure of `user.py` with strands of hair, a jacket of
cloth over a pullover, hands with fingers, and shoes. It is the same toy as before, and no picture of a person (STG-15).

    blender --background --python assets/blender/fine/user_fine.py -- FILE"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fine import Fine, ball, cut_out, eyeballs, grown, inside, limb, lumps, made, melted, onto, painted, paw, soft  # noqa: E402
from sculpt import both, box, without  # noqa: E402

SKIN, WARM, HAIR, LIGHTER, BEARD = 0xE2B08C, 0xD98A72, 0x1E1B20, 0x3A3236, 0x2C2422
GLASSES, JACKET, FADED, EDGE = 0x4C7660, 0x80868C, 0x9CA1A6, 0x5E646A
PULLOVER, RIB, TROUSERS, SOLE, SHOE, ZIP, GROOVE = 0x3A4168, 0x2D3354, 0x3D3A44, 0xE9E3D8, 0x6C4A38, 0xB9B4A8, 0x8C857A


def wound(p, seed, size, flat=0.3):
    """Noise that is longer from above to below: strands, and folds that hang."""
    return lumps(p * np.array([1.0, flat, 1.0]), seed, size)


def head(one):
    skull = melted(0.12, ball((0, 1.42, 0), (0.35, 0.34, 0.335)), ball((0, 1.27, 0.035), (0.29, 0.2, 0.28)))
    nose = melted(0.03, ball((0, 1.325, 0.335), (0.04, 0.036, 0.045)), limb((0, 1.41, 0.315, 0.017), (0, 1.34, 0.34, 0.025)), *[ball((side * 0.03, 1.314, 0.325), (0.02, 0.018, 0.024)) for side in (1, -1)])
    face = eyeballs(skull, 0.137, 1.41, 0.15, 0.18, out=0.01, seam=0.022)
    warm = lambda p: np.maximum.reduce([inside(ball((side * 0.235, 1.268, 0.26), (0.07, 0.05, 0.14)), 0.05)(p) for side in (1, -1)]) * 0.55
    tip = lambda p: inside(ball((0, 1.325, 0.385), (0.05, 0.04, 0.05)), 0.025)(p) * 0.35
    shade = lambda p: soft(lumps(p, 91, 0.1), 0.2, 1.4) * 0.14
    tone = painted(SKIN, (shade, WARM), (warm, WARM), (tip, WARM))
    one.add_skin("hide", melted(0.022, face, nose), tone, "head", (-0.43, 0.99, -0.42), (0.43, 1.84, 0.46), 0.0355)
    one.face(face, eyes=(0.137, 1.41, 0.19, 0.22), mouth=(0, 1.205, 0.16, 0.135))

    def ear(side, _):
        at = np.array((side * 0.36, 1.375, -0.01))
        shape = without(ball(at, (0.046, 0.082, 0.056)), ball(at + (side * 0.035, 0.008, 0.022), (0.03, 0.05, 0.032)), 0.016)
        one.add_skin("hide", shape, painted(SKIN, (lambda p: inside(ball(at + (side * 0.03, 0.005, 0.02), (0.04, 0.055, 0.035)), 0.02)(p) * 0.5, WARM)), "head", *box(side, 0.28, 0.43, 1.27, 1.48, -0.09, 0.07), 0.0215)

    one.pair(ear)
    hair(one, face)
    glasses(one)


def hair(one, face):
    """Full hair in locks that begin at the crown. Some fall over one side of the forehead. The face stays free."""
    cap = melted(0.1, ball((0, 1.51, -0.07), (0.375, 0.35, 0.325)), ball((0, 1.32, -0.15), (0.28, 0.22, 0.19)), ball((0.02, 1.76, 0.05), (0.26, 0.115, 0.21)))
    free = melted(0.05, ball((0, 1.37, 0.4), (0.33, 0.27, 0.36)), ball((0, 1.2, 0.2), (0.5, 0.2, 0.26)))
    random = np.random.default_rng(92)
    locks = [
        ((0.17, 1.8, 0.1, 0.085), (0.0, 1.79, 0.24, 0.075), (-0.13, 1.69, 0.31, 0.05), (-0.19, 1.585, 0.335, 0.012)),
        ((0.02, 1.82, 0.08, 0.085), (-0.17, 1.76, 0.17, 0.078), (-0.285, 1.63, 0.215, 0.05), (-0.315, 1.5, 0.2, 0.012)),
        ((0.22, 1.79, 0.09, 0.075), (0.12, 1.775, 0.245, 0.066), (0.01, 1.69, 0.325, 0.042), (-0.07, 1.59, 0.355, 0.011)),
        ((0.13, 1.81, 0.05, 0.085), (0.25, 1.74, 0.16, 0.07), (0.315, 1.63, 0.18, 0.042), (0.335, 1.51, 0.165, 0.012)),
        ((0.1, 1.83, 0.02, 0.06), (0.0, 1.86, 0.12, 0.05), (-0.1, 1.83, 0.2, 0.03), (-0.17, 1.77, 0.26, 0.01)),
    ]
    for turn in np.linspace(0.42 * np.pi, 1.58 * np.pi, 11):  # from one ear around the back to the other
        turn += random.uniform(-0.05, 0.05)
        line = []
        for k, down in enumerate((0.25, 0.9, 1.5, 2.05)):
            bent = turn + 0.16 * k * np.sin(turn * 3 + 1)
            way = np.array((np.sin(down) * np.sin(bent), np.cos(down), np.sin(down) * np.cos(bent)))
            at = onto(cap, [np.array((0.0, 1.5, -0.08)) + 0.75 * way], -way)[0]
            line.append((*(at - 0.018 * way), (0.05, 0.062, 0.05, 0.012)[k] * random.uniform(0.9, 1.1)))
        locks.append(tuple(line))
    full = melted(0.014, without(cap, free, 0.04), *[limb(*lock) for lock in locks])
    strands = lambda p: full(p) + 0.0035 * wound(p, 93, 0.028, 0.25)
    tone = painted(HAIR, (lambda p: soft(wound(p, 94, 0.03, 0.2), 0.3, 1.3) * 0.5, LIGHTER))
    one.add_skin("hair", strands, tone, "head", (-0.48, 1.0, -0.52), (0.48, 1.99, 0.43), 0.0375)

    def small(side, _):
        brow = limb((side * 0.07, 1.553, 0.335, 0.011), (side * 0.14, 1.575, 0.325, 0.019), (side * 0.215, 1.55, 0.285, 0.008))
        one.add_skin("hair", brow, HAIR, "head", *box(side, 0.04, 0.24, 1.51, 1.61, 0.25, 0.37), 0.0135)
        moustache = melted(0.008, limb((side * 0.003, 1.278, 0.337, 0.014), (side * 0.055, 1.279, 0.334, 0.02), (side * 0.12, 1.252, 0.312, 0.006)), limb((side * 0.01, 1.285, 0.335, 0.01), (side * 0.07, 1.265, 0.334, 0.012), (side * 0.105, 1.242, 0.318, 0.004)))
        one.add_skin("hair", moustache, BEARD, "head", *box(side, -0.02, 0.145, 1.22, 1.32, 0.27, 0.38), 0.0125)

    one.pair(small)
    chin = ball((0, 1.095, 0.24), (0.1, 0.045, 0.16))
    beard = cut_out(grown(lambda p: face(p) + 0.003 * wound(p, 95, 0.02), 0.012), chin)
    one.add_skin("hair", beard, BEARD, "head", (-0.14, 1.02, 0.05), (0.14, 1.17, 0.42), 0.0205)


def glasses(one):
    """Big glasses without a pane, so that all of the face is seen."""
    forward = 0.012

    def half(side, _):
        turn = np.arange(16) / 16 * 2 * np.pi
        x, y = (np.sign(f) * np.abs(f) ** 0.5 for f in (np.cos(turn), np.sin(turn)))
        s, c = np.sin(0.24), np.cos(0.24)
        frame = np.stack([side * (0.139 + 0.111 * x * c), 1.412 + 0.107 * y, 0.352 + forward - 0.111 * x * s], axis=1)
        one.add_tube(frame, 0.0155, GLASSES, "head", closed=True, around=8, steps=2, kind="horn")
        bow = [(side * 0.25, 1.46, 0.325 + forward), (side * 0.335, 1.458, 0.19), (side * 0.385, 1.45, 0.03), (side * 0.39, 1.42, -0.05)]
        one.add_tube(bow, 0.0125, GLASSES, "head", around=7, steps=3, kind="horn")
        for k in (0, 1):  # the screws of the hinge
            one.dome((side * 0.243, 1.452 + 0.018 * k, 0.341 + forward), (side * 0.25, 0, 1), 0.0055, ZIP, "head", flat=0.5)

    one.pair(half)
    one.add_tube([(-0.036, 1.435, 0.372 + forward), (0, 1.448, 0.38 + forward), (0.036, 1.435, 0.372 + forward)], 0.0125, GLASSES, "head", around=7, steps=3, kind="horn")


def body(one):
    trunk = melted(0.13, ball((0, 0.77, 0), (0.335, 0.33, 0.305)), ball((0, 0.98, 0), (0.25, 0.155, 0.205)))
    knit = lambda p: soft(np.cos(p[:, 0] * 2 * np.pi / 0.034), 0.1, 1.0) * 0.55
    one.add_skin("cloth", cut_out(trunk, lambda p: 0.12 - p[:, 2], lambda p: np.abs(p[:, 0]) - 0.26), painted(PULLOVER, (knit, RIB)), "body", (-0.31, 0.38, 0.06), (0.31, 1.2, 0.38), 0.041)
    turn = np.linspace(0, 2 * np.pi, 12, endpoint=False)
    for high, wide, thick in ((1.1, 0.155, 0.024), (1.128, 0.148, 0.018)):
        one.add_tube(np.stack([wide * np.sin(turn), high + 0 * turn, 0.02 + 0.95 * wide * np.cos(turn)], axis=1), thick, RIB, "body", closed=True, around=6, steps=2, kind="cloth")

    # The jacket is open. It has a thickness, and soft folds.
    half = lambda y: 0.1 + 0.16 * np.clip(1.02 - y, 0, 0.5)
    front = lambda p: np.maximum(np.abs(p[:, 0]) - half(p[:, 1]), -p[:, 2])
    folds = lambda p: 0.007 * wound(p, 96, 0.1, 0.6) + 0.006 * np.sin(p[:, 1] * 46 + 2 * lumps(p, 97, 0.2)) * soft(np.abs(p[:, 0]), 0.16, 0.3) * soft(0.72 - p[:, 1], 0, 0.15)
    coat = without(lambda p: grown(trunk, 0.03)(p) + folds(p) * soft(front(p), 0.02, 0.08), front, 0.018)
    worn = painted(JACKET, (lambda p: soft(lumps(p, 98, 0.09), 0.2, 1.4) * 0.4, FADED), (lambda p: soft(0.03 - np.abs(front(p) - 0.03), 0, 0.012) * 0.55, EDGE))
    one.add_skin("cloth", coat, worn, "body", (-0.44, 0.35, -0.41), (0.44, 1.23, 0.41), 0.0445)
    for side in (1, -1):
        rows = np.linspace(1.05, 0.55, 10)
        line = onto(grown(trunk, 0.022), [(side * (half(y) + 0.006), y, 0.6) for y in rows], (0, 0, -1))
        one.add_tube(line[::2], 0.0175, EDGE, "body", around=6, steps=2, kind="cloth")
        for at in line:  # the teeth of the zip
            one.dome(at + (side * -0.014, 0, 0.008), (side * -0.7, 0, 0.7), 0.0085, ZIP, "body", flat=0.7)
        pocket = onto(grown(trunk, 0.032), [(side * x, y, 0.6) for x, y in ((0.225, 0.78), (0.25, 0.72), (0.27, 0.655))], (0, 0, -1))
        one.add_tube(pocket, 0.0095, EDGE, "body", around=6, steps=3, kind="cloth")

    def collar(v, t):
        """It goes around the neck from one edge to the other, and is folded to the outside."""
        angle = 0.52 + t * (2 * np.pi - 1.04)
        fold = (v + 1) / 2
        corner = soft(np.minimum(t, 1 - t), 0.0, 0.07)
        far = 0.178 + 0.12 * fold**1.2 * (0.72 + 0.28 * corner)
        high = 1.105 + 0.045 * np.sin(np.pi * (0.3 + 0.7 * fold)) - 0.035 * fold - 0.018 * np.cos(angle)
        return np.stack([far * np.sin(angle), high, 0.005 + 0.92 * far * np.cos(angle)], axis=1)

    one.sheet("cloth", collar, lambda v, t: painted(JACKET, (lambda _: soft(np.abs(v), 0.8, 0.95) * 0.6, EDGE))(np.zeros((len(v), 3))), "body", parts=(26, 6), thick=0.026)
    one.pair(lambda side, name: arm(one, side, name))
    one.pair(lambda side, name: leg(one, side))


def arm(one, side, name):
    x, y, z, thick = 0.28, 0.96, 0.03, 0.082
    sleeve = limb((side * (x - 0.02), y, z, thick * 0.94), (side * (x + 0.065), y - 0.12, z + 0.03, thick), (side * (x + 0.09), y - 0.205, z + 0.05, thick * 0.9))
    creased = lambda p: sleeve(p) + 0.006 * np.sin((p[:, 1] - 0.4 * side * p[:, 0]) * 85 + 1.5 * lumps(p, 99, 0.1)) * soft(0.93 - p[:, 1], 0, 0.06) + 0.004 * lumps(p, 100, 0.07)
    bone = f"arm_{name}"
    low, high = box(side, 0.13, 0.48, 0.64, 1.1, -0.1, 0.2)
    one.add_skin("cloth", creased, painted(JACKET, (lambda p: soft(lumps(p, 98, 0.09), 0.2, 1.4) * 0.4, FADED)), bone, low, high, 0.0305)
    turn = np.arange(12) / 12 * 2 * np.pi
    for k in range(2):  # cuffs
        cuff = np.stack([side * (0.368 + 0.003 * k) + 0.066 * np.cos(turn), 0.747 - 0.021 * k + 0.014 * np.sin(turn), 0.083 + 0.005 * k + 0.066 * np.sin(turn)], axis=1)
        one.add_tube(cuff, 0.0155, EDGE, bone, closed=True, around=6, steps=1, kind="cloth")
    wrist = np.array((side * 0.373, 0.7, 0.095))
    tips = [wrist + (side * a, -b, c) for a, b, c in ((-0.032, 0.088, 0.03), (0.004, 0.1, 0.022), (0.038, 0.09, 0.006))]
    fingers = paw(wrist, tips, 0.036, 0.02, 0.009)
    thumb = limb((side * 0.352, 0.7, 0.115, 0.026), (side * 0.325, 0.672, 0.14, 0.021), (side * 0.316, 0.645, 0.15, 0.017))
    hand = melted(0.016, limb((side * 0.37, 0.745, 0.085, 0.05), (*wrist, 0.05)), ball(wrist + (0, -0.02, 0.008), (0.056, 0.05, 0.042)), fingers, thumb)
    one.add_skin("hide", hand, painted(SKIN, (lambda p: soft(0.655 - p[:, 1], 0, 0.05) * 0.35, WARM)), bone, *box(side, 0.26, 0.47, 0.54, 0.83, -0.02, 0.21), 0.0195)


def leg(one, side):
    """It points forwards, so one sees the soles of the shoes."""
    out = 0.18
    line = limb((side * (out - 0.045), 0.55, 0.1, 0.119), (side * (out - 0.01), 0.535, 0.28, 0.108), (side * out, 0.548, 0.37, 0.098))
    creased = lambda p: line(p) + 0.005 * np.sin(p[:, 2] * 70 + 2 * lumps(p, 101, 0.1)) * soft(p[:, 2], 0.18, 0.3)
    one.add_skin("cloth", creased, painted(TROUSERS, (lambda p: soft(lumps(p, 102, 0.08), 0.3, 1.4) * 0.3, 0x5C5864)), "feet", *box(side, -0.02, 0.32, 0.39, 0.7, -0.08, 0.5), 0.038)
    shoe = melted(0.05, ball((side * out, 0.525, 0.415), (0.083, 0.08, 0.062)), ball((side * (out + 0.006), 0.615, 0.425), (0.08, 0.085, 0.05)))
    one.add_skin("hide", shoe, painted(SHOE, (lambda p: soft(lumps(p, 103, 0.05), 0.2, 1.4) * 0.35, 0x8A6148)), "feet", *box(side, 0.06, 0.31, 0.42, 0.73, 0.32, 0.53), 0.03)
    flat = lambda p: melted(0.05, ball((side * out, 0.525, 0), (0.088, 0.086, 1)), ball((side * (out + 0.006), 0.618, 0), (0.086, 0.092, 1)))(p * np.array([1, 1, 0.0]))
    face = lambda p: p[:, 2] - 0.5 + 0.35 * (p[:, 1] - 0.57) ** 2
    tread = painted(SOLE, (lambda p: soft(np.sin(p[:, 1] * 150 + 9 * np.abs(p[:, 0] - side * out)), 0.1, 0.5) * soft(-flat(p), 0.016, 0.024) * soft(p[:, 2], 0.48, 0.488) * 0.4, GROOVE))
    one.add_skin("rubber", cut_out(flat, face, lambda p: 0.462 - p[:, 2]), tread, "feet", *box(side, 0.07, 0.3, 0.42, 0.73, 0.44, 0.52), 0.0205)


one = Fine("user", shoulder=(0.28, 0.96, 0.03))
head(one)
body(one)
made(one)
