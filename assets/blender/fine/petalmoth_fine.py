"""Petalmoth with more detail, for the realistic look (STG-16): the shape of `petalmoth.py` in pink velvet, with a thick
collar, antennae like feathers, and dry wings with veins. Made up for Hobha (STG-15).

    blender --background --python assets/blender/fine/petalmoth_fine.py -- FILE"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fine import Fine, ball, eyeballs, inside, limb, lumps, made, melted, painted, soft, unit  # noqa: E402
from sculpt import box, outline  # noqa: E402

MAIN, DEEP, LIGHT, CREAM = 0xEC85AA, 0xB0486F, 0xF9BBD0, 0xFFF7EC
STALK, CHEEK, NOSE = 0xA8446C, 0xF0648F, 0x9A3F5F
WING, EDGE, VEIN, SHADE, WARM = 0xF9CFDD, 0xD9648F, 0xC0557E, 0xE7BFB4, 0xFFE2DC


def coat(*more):
    """Pink, darker behind, with lighter tufts."""
    back = lambda p: soft(-p[:, 2] + 0.06 * lumps(p, 121, 0.12), 0.05, 0.36) * 0.5
    tufts = lambda p: soft(lumps(p, 122, 0.05) + 0.4 * lumps(p, 123, 0.16), 0.3, 1.4) * 0.5
    return painted(MAIN, (back, DEEP), (tufts, LIGHT), *more)


def head(one):
    skull = melted(0.1, ball((0, 1.41, 0), (0.355, 0.33, 0.33)), ball((0, 1.27, 0.06), (0.32, 0.17, 0.24)))
    plain = melted(0.06, skull, *[ball((side * 0.04, 1.237, 0.26), (0.095, 0.076, 0.1)) for side in (1, -1)])
    face = eyeballs(plain, 0.145, 1.415, 0.18, 0.22, out=0.021)
    # Soft cheeks like small clouds. They end behind the eyes, which lie on a smooth face.
    lobes = [((0.35, 1.385, -0.02), 0.068), ((0.392, 1.29, 0.0), 0.076), ((0.335, 1.2, 0.02), 0.073)]
    fluff = [ball((side * x, y, z), size) for side in (1, -1) for (x, y, z), size in lobes]
    muzzle = melted(0.04, ball((0, 1.22, 0.35), (0.165, 0.11, 0.3)), ball((0, 1.1, 0.2), (0.16, 0.1, 0.25)), limb((0, 1.3, 0.34, 0.05), (0, 1.42, 0.36, 0.034), (0, 1.56, 0.33, 0.012)))
    blush = lambda p: np.maximum.reduce([inside(ball((side * 0.262, 1.268, 0.24), (0.06, 0.042, 0.1)), 0.035)(p) for side in (1, -1)]) * 0.75
    pale = lambda p: np.maximum.reduce([inside(ball((side * 0.4, 1.29, 0.0), (0.075, 0.13, 0.12)), 0.05)(p) for side in (1, -1)]) * 0.3
    one.add_skin("velvet", melted(0.035, face, *fluff), coat((pale, CREAM), (blush, CHEEK), (inside(muzzle, 0.028, 124, 0.013), WARM)), "head", (-0.51, 1.0, -0.4), (0.51, 1.81, 0.47), 0.0385)
    one.face(face, eyes=(0.145, 1.415, 0.23, 0.255), mouth=(0, 1.207, 0.145, 0.13))
    nose = melted(0.018, *[ball((side * 0.013, 1.296, 0.353), (0.02, 0.013, 0.016)) for side in (1, -1)], ball((0, 1.284, 0.356), (0.011, 0.014, 0.012)))
    one.add_skin("horn", nose, NOSE, "head", (-0.06, 1.25, 0.31), (0.06, 1.33, 0.4), 0.0098)
    one.whiskers(face, ((0.098, 1.246, 0.19, 0.035), (0.118, 1.224, 0.21, 0.0), (0.1, 1.2, 0.18, -0.035)), 0xFFF3F0)

    # Soft hair between the antennae, in locks that fall forwards.
    hair = melted(
        0.03,
        limb((0, 1.67, 0.0, 0.095), (0.0, 1.76, 0.08, 0.085), (0.02, 1.755, 0.19, 0.06), (0.05, 1.69, 0.27, 0.014)),
        limb((0.06, 1.66, 0.0, 0.085), (0.11, 1.73, 0.08, 0.068), (0.165, 1.7, 0.17, 0.045), (0.2, 1.64, 0.215, 0.012)),
        limb((-0.06, 1.66, 0.0, 0.085), (-0.1, 1.735, 0.08, 0.068), (-0.14, 1.71, 0.18, 0.046), (-0.155, 1.645, 0.245, 0.012)),
    )
    one.add_skin("velvet", lambda p: hair(p) + 0.003 * lumps(p * np.array([1, 1, 0.4]), 134, 0.03), painted(CREAM, (lambda p: soft(1.74 - p[:, 1], 0, 0.1) * 0.3, LIGHT)), "head", (-0.28, 1.53, -0.14), (0.28, 1.9, 0.34), 0.0295)

    def antenna(side, name):
        """A stalk with fine hairs on both sides, like a feather, and a soft ball at its end."""
        bone = f"antenna_{name}"
        one.bone(bone, "head", (side * 0.11, 1.68, 0.02))
        line = np.array([(side * 0.11, 1.66, 0.02), (side * 0.13, 1.83, 0.03), (side * 0.22, 1.96, 0.06), (side * 0.31, 1.99, 0.08)])
        one.add_tube(line, 0.0165, STALK, bone, around=7, steps=4, kind="velvet")
        for t in np.linspace(0.32, 2.35, 9):
            k = int(t)
            at, way = line[k] * (1 - t + k) + line[k + 1] * (t - k), unit(line[k + 1] - line[k])
            out = unit(np.cross(way, (0, 0, 1.0)))
            long = 0.075 * np.sin(np.pi * (0.2 + 0.7 * (t - 0.3) / 2.1))
            for s in (1, -1):
                one.add_tube([at, at + long * (0.62 * s * out + 0.35 * way), at + long * (s * out + 0.85 * way)], 0.0042, EDGE, bone, around=3, steps=1, kind="velvet")
        middle = np.array((side * 0.33, 1.985, 0.085))
        fluffy = lambda p: ball(middle, 0.097)(p) - 0.0025 * lumps(p, 125, 0.05)
        band = lambda p: inside(lambda q: np.abs((q[:, 0] * side - 0.33) * 0.9 + (q[:, 1] - 1.985) * 0.3) - 0.02, 0.014, 126, 0.006)(p) * 0.85
        one.add_skin("velvet", fluffy, painted(CREAM, (band, MAIN)), bone, *box(side, 0.19, 0.47, 1.85, 2.13, -0.06, 0.23), 0.029)

    one.pair(antenna)


def body(one):
    trunk = melted(0.12, ball((0, 0.77, 0), (0.315, 0.33, 0.3)), ball((0, 0.98, 0), (0.22, 0.16, 0.2)))
    belly = ball((0, 0.74, 0.35), (0.235, 0.28, 0.25))
    stripe = lambda y: lambda p: inside(lambda q: np.abs(q[:, 1] - y - 0.4 * q[:, 0] ** 2) - 0.03, 0.014, 127, 0.007)(p) * inside(belly, 0.03)(p) * 0.6
    one.add_skin("velvet", trunk, coat((inside(belly, 0.04, 128, 0.018), WARM), (stripe(0.76), LIGHT), (stripe(0.615), LIGHT)), "body", (-0.41, 0.35, -0.39), (0.41, 1.22, 0.39), 0.0425)

    # The collar: a soft roll, and on it two rows of locks that end in a point, each above the gaps of the row below it.
    turn = np.linspace(0, 2 * np.pi, 13)
    roll = limb(*np.stack([0.185 * np.sin(turn), np.full(13, 1.025), 0.175 * np.cos(turn), np.full(13, 0.088)], axis=1))
    one.add_skin("velvet", roll, CREAM, "body", (-0.36, 0.88, -0.36), (0.36, 1.17, 0.36), 0.045)
    random = np.random.default_rng(129)
    for count, turned, high, far, long in ((21, 0, 1.035, 0.235, 0.185), (19, 0.5, 1.08, 0.2, 0.15)):
        for i in range(count):
            angle = (i + turned) / count * 2 * np.pi + random.uniform(-0.05, 0.05)
            size, lean = long * random.uniform(0.82, 1.16), random.uniform(-0.16, 0.16)

            def place(v, t, angle=angle, size=size, lean=lean, high=high, far=far):
                """A lock: round and wide at its foot, hollow below, with a tip that bends outwards."""
                x = v * 0.056 * np.sqrt(np.clip(1 - t**2.6, 0.0, 1)) + lean * size * t**1.5
                out = far + size * (0.62 * t - 0.12 * t**2) - 0.3 * np.abs(v) ** 2 * 0.056
                down = high - size * (0.1 * t + 0.78 * t**1.8) + 0.012 * (1 - v**2)
                s, c = np.sin(angle), np.cos(angle)
                return np.stack([out * s + x * c, down, 0.95 * (out * c - x * s)], axis=1)

            tone = lambda v, t: painted(CREAM, (lambda _: soft(np.abs(v), 0.55, 1.0) * (1 - t) * 0.35, SHADE), (lambda _: soft(0.3 - t, 0, 0.3) * 0.3, SHADE))(np.zeros((len(v), 3)))
            one.sheet("velvet", place, tone, "body", parts=(4, 3), thick=0.03)

    feet = lambda p: soft(p[:, 2] + 0.02 * lumps(p, 131, 0.05), 0.35, 0.43)
    hands = lambda p: soft(-p[:, 1] + 0.015 * lumps(p, 132, 0.05), -0.755, -0.69)
    one.paws(coat((hands, CREAM)), coat((feet, CREAM)), None, thick=0.074, out=0.175, grain=(0.0285, 0.031))
    one.pair(lambda side, name: wing(one, side, name))


def wing(one, side, name):
    """Two parts, like petals, thin and slightly bent backwards, with veins and a round spot."""
    root = (side * 0.05, 0.88, -0.27)
    bone = f"wing_{name}"
    one.bone(bone, "body", root)
    upper = [(0, -0.05), (0.16, -0.02), (0.33, 0.07), (0.44, 0.24), (0.455, 0.42), (0.37, 0.52), (0.29, 0.5), (0.2, 0.42), (0.1, 0.28), (0.02, 0.12)]
    lower = [(0, 0.05), (0.18, 0.04), (0.34, -0.02), (0.41, -0.14), (0.36, -0.27), (0.26, -0.31), (0.2, -0.39), (0.1, -0.34), (0.03, -0.16)]
    veins = {
        "upper": [[(0.02, 0.0), (0.12, 0.22), (0.27, 0.46)], [(0.02, 0.0), (0.18, 0.22), (0.37, 0.48)], [(0.02, 0.0), (0.24, 0.18), (0.43, 0.4)], [(0.02, 0.0), (0.24, 0.1), (0.41, 0.24)], [(0.02, 0.0), (0.18, 0.03), (0.32, 0.1)]],
        "lower": [[(0.02, 0.0), (0.18, 0.0), (0.35, -0.07)], [(0.02, 0.0), (0.18, -0.07), (0.35, -0.23)], [(0.02, 0.0), (0.13, -0.14), (0.24, -0.29)], [(0.02, 0.0), (0.07, -0.16), (0.11, -0.31)]],
    }
    spots = {"upper": (0.34, 0.34, 0.072, 0.09), "lower": (0.25, -0.16, 0.06, 0.065)}
    for kind, line, deep, grain in (("upper", upper, 0.0, 0.056), ("lower", lower, -0.035, 0.056)):
        flat = outline(line)
        x, y, wide, high = spots[kind]
        near = lambda p, x=x, y=y, wide=wide, high=high: np.hypot((p[:, 0] - x) / wide, (p[:, 1] - y) / high)
        layers = [
            (lambda p: soft(0.3 - np.hypot(p[:, 0], p[:, 1]), 0, 0.3) * 0.7, MAIN),
            (lambda p, flat=flat: soft(flat(p) + 0.003 * lumps(p, 133, 0.05), -0.05, -0.034), EDGE),
        ]
        place = lambda p, deep=deep: np.stack([root[0] + side * p[:, 0], root[1] + p[:, 1], root[2] + deep + p[:, 2] - 0.35 * p[:, 0] ** 2 + 0.006 * np.sin(p[:, 0] * 21 + p[:, 1] * 9)], axis=1)
        one.add_flat("wing", flat, 0.016, painted(WING if kind == "upper" else LIGHT, *layers), bone, (-0.06, -0.46), (0.52, 0.58), grain, place, [lambda p, flat=flat: flat(p) + 0.05, lambda p, flat=flat: flat(p) + 0.034])
        # A round spot on both sides.
        turn = np.arange(18) / 18 * 2 * np.pi
        for size, colour, out in ((1.0, CREAM, 0.0095), (0.5, CHEEK if kind == "upper" else VEIN, 0.0115)):
            for way in (1, -1):
                ring = np.stack([x + size * wide * np.cos(turn), y + size * high * np.sin(turn), np.full(18, way * out)], axis=1)
                put = place(np.vstack([ring, [[x, y, way * out]]]))
                faces = np.array([[18, k, (k + 1) % 18][:: way * side] for k in range(18)])
                one.pieces.append(("wing", put, np.tile((0.0, 0, way), (19, 1)), faces, np.full(18, colour), {bone: np.ones(19)}, None))
        for points in veins[kind]:
            for out in (0.0085, -0.0085):
                one.add_tube(place(np.array([(*q, out) for q in points], float)), 0.0042, VEIN, bone, around=3, steps=1, kind="wing")


one = Fine("petalmoth", shoulder=(0.25, 0.95, 0.05), velvet=(0.66, (1.0, 0.9, 0.9)))
head(one)
body(one)
made(one)
