"""The realistic living room (M9.5). What stands along the other three walls is in `walls.py`.

    blender --background --python assets/blender/room/living.py -- SURFACES OUTPUT look|bake|shape SIZE SAMPLES

`look` draws a picture from the first camera, or with one more word (`fire`, `sofa`, `left`, `right`, `front`) from elsewhere. `bake` calculates how much light falls on every spot, once from the evening
and the lamps and once from the fire alone, and writes the shape. `shape` writes only the shape. So the stage needs no lights of its own for the room,
and the light of the fire can still flicker. Everything was made up for Hobha (STG-15)."""

import sys
import time
from pathlib import Path

import bpy
import numpy as np

here = Path(__file__).resolve().parent
sys.path[:0] = [str(here), str(here.parent)]
from sculpt import ball, limb, melted, slope, surface  # noqa: E402
from shapes import Room, linear, turned, unit  # noqa: E402
from walls import Walls  # noqa: E402

ARGS = sys.argv[sys.argv.index("--") + 1 :]
SURFACES, OUT, DO = Path(ARGS[0]), Path(ARGS[1]), ARGS[2]
SIZE, SAMPLES = int(ARGS[3]), int(ARGS[4])

OAK, DARK, PAINT = 0xB98A5E, 0x6B4630, 0xF1EBDD
TEAL, TEAL_LIGHT, OCHRE, CURTAIN = 0x2C6468, 0x3A7C80, 0xC98F3E, 0xA8483E
BRASS, IRON = 0xC79A4B, 0x2B2A2C
WALL = 0xA9B394
WINDOW = (-3.2, 3.2, 1.0, 4.9)
FIRE = 6.6  # the middle of the fireplace
COVERS = (0x8E3B33, 0x2F6468, 0xB98336, 0x46557A, 0x6F4159, 0x5B7341, 0x3A3532)

#: The other walls: how each is turned, where its middle is, and its window, measured along the wall (as in `furniture.ts`).
SIDES = {
    "left": (np.pi / 2, (-14, 0, 0), 12, (-7.6, -4.0, 1.0, 4.9)),
    "right": (-np.pi / 2, (14, 0, 0), 12, (5.0, 8.6, 1.0, 4.9)),
    "front": (np.pi, (0, 0, 12), 14, (-9.2, -4.8, 1.0, 4.9)),
}
#: These stood here first, and have a picture of their light for themselves. So it stays as fine as it was.
BACK = ("room", "carpet", "table", "sofa", "lamp", "plant", "armchair")

room = Room()
walls = Walls(room)
#: The large, even faces of the other walls. They need less room in the picture of the light.
large = set()
dice = np.random.default_rng(11)


def shell():
    """Floor and back wall. They are large and even, so they get a light picture of their own."""
    room.begin("shell")
    w, d, h = 14, 12, 13
    room.sheet("planks", 0xFFFFFF, [(-w, 0, d), (w, 0, d), (w, 0, -d), (-w, 0, -d)])
    x0, x1, y0, y1 = WINDOW
    for a, b, c, e in ((-w, x0, 0, h), (x1, w, 0, h), (x0, x1, 0, y0), (x0, x1, y1, h)):
        room.sheet("plaster", WALL, [(a, c, -d), (b, c, -d), (b, e, -d), (a, e, -d)])
    room.random.random(6)  # so that everything after it stays as the owner has seen it


def side_wall(name):
    """One of the other walls, around its window. What follows is measured from the middle of its foot."""
    turn, at, half, (x0, x1, y0, y1) = SIDES[name]
    room.begin(name, at, turn)
    large.update(range(len(room.faces), len(room.faces) + 4))
    for a, b, c, e in ((-half, x0, 0, 13), (x1, half, 0, 13), (x0, x1, 0, y0), (x0, x1, y1, 13)):
        corners = [(a, c, 0), (b, c, 0), (b, e, 0), (a, e, 0)]
        room.sheet("plaster", WALL, corners, uv=np.array(corners)[:, :2] / 2.2 + at[:2])  # one pattern over all four parts
    window(SIDES[name][3], 0, 0.95, (4.5, 6, 46))


def panels(x0, x1, z=-12):
    """Painted wood along the lower part of a wall."""
    long, middle = x1 - x0, (x0 + x1) / 2
    room.box("plaster", PAINT, (middle, 0.14, z + 0.04), (long, 0.28, 0.08), grain=0)
    room.box("plaster", PAINT, (middle, 1.03, z + 0.05), (long, 0.07, 0.10), grain=0)
    room.box("plaster", PAINT, (middle, 0.93, z + 0.025), (long, 0.14, 0.05), grain=0)
    room.box("plaster", 0xDDD6C6, (middle, 0.6, z + 0.006), (long, 0.66, 0.012), grain=0)
    count = max(1, round(long / 0.95))
    for i in range(count + 1):
        x = x0 + 0.06 + (long - 0.12) * i / count
        room.box("plaster", PAINT, (x, 0.57, z + 0.024), (0.12, 0.6, 0.048))


def window(opening=WINDOW, wall=-12, curtain=1.36, folds=(6.5, 10, 84)):
    """`folds`: how many a curtain has, and how finely it is made."""
    x0, x1, y0, y1 = opening
    wide, high, x, y = x1 - x0, y1 - y0, (x0 + x1) / 2, (y0 + y1) / 2
    parts = 3 if wide > 4 else 2
    for a in (x0, x1):  # the deep sides of the opening
        room.box("plaster", PAINT, (a - 0.02 * np.sign(a - x), y, wall - 0.14), (0.04, high, 0.32))
    room.box("plaster", PAINT, (x, y1 - 0.02, wall - 0.14), (wide, 0.04, 0.32))
    for a in (x0 - 0.1, x1 + 0.1):
        room.box("plaster", PAINT, (a, y, wall + 0.04), (0.2, high + 0.4, 0.08))
    room.box("plaster", PAINT, (x, y1 + 0.1, wall + 0.04), (wide + 0.4, 0.2, 0.088))  # never in one plane with the others: that would be a black spot
    room.box("plaster", PAINT, (x, y1 + 0.235, wall + 0.08), (wide + 0.56, 0.07, 0.17))
    room.box("plaster", PAINT, (x, y0 - 0.035, wall + 0.1), (wide + 0.5, 0.07, 0.5), edge=0.02)
    for i in range(parts + 1):
        a = x0 + 0.07 + (wide - 0.14) * i / parts
        room.box("plaster", PAINT, (a, y, wall - 0.17), (0.13 if i in (0, parts) else 0.11, high, 0.09))
    for b, thick in ((y0 + 0.05, 0.12), (y1 - 0.06, 0.1), (y0 + high * 0.68, 0.09)):
        room.box("plaster", PAINT, (x, b, wall - 0.17), (wide, thick, 0.082))
    for i in range(parts):  # thin bars in the upper lights
        a = x0 + 0.07 + (wide - 0.14) * (i + 0.5) / parts
        room.box("plaster", PAINT, (a, y0 + high * 0.84, wall - 0.17), (0.045, high * 0.3, 0.05))
    # Curtains. Each fold is a little different.
    for side in (-1, 1):
        phase = (dice if wall else walls.dice).random(4) * 6

        def cloth(u, v, side=side, phase=phase):
            gather = 0.86 + 0.14 * np.sin(np.pi * np.clip(1 - v * 0.9, 0, 1)) + 0.05 * v
            across = x + side * (wide / 2 + 0.02 + curtain * (0.5 + (u - 0.5) * gather))
            fold = np.sin(2 * np.pi * folds[0] * u + 0.5 * np.sin(5 * v + phase[0]) + phase[1]) + 0.35 * np.sin(2 * np.pi * (2.3 * folds[0] + 0.05) * u + phase[2] + 2 * v)
            z = wall + 0.34 + (0.075 + 0.03 * (1 - v)) * fold
            return np.stack([across, 0.06 + 5.32 * v, z], 1)

        place = cloth if side > 0 else (lambda u, v, c=cloth: c(1 - u, v))
        room.grid("weave", CURTAIN, place, folds[1], folds[2], grain=1)
    room.tube("metal", BRASS, [(x - wide / 2 - curtain - 0.34, 5.46, wall + 0.34), (x + wide / 2 + curtain + 0.34, 5.46, wall + 0.34)], 0.035, 10)
    for side in (-1, 1):
        room.lathe("metal", BRASS, (x + side * (wide / 2 + curtain + 0.34), 5.46, wall + 0.34), ball_profile(0.085), 14)
    if not wall:
        return
    # On the sill: two pots and some books.
    plant(-2.55, 1.0, -11.84, 0.42, 9, pot=0xB7603F)
    plant(2.72, 1.0, -11.84, 0.34, 8, pot=0x5E7C86)
    books(1.55, 2.25, 1.0, -11.86, 0.26, 0.17)
    room.lathe("stone", 0x7F9AA0, (-1.75, 1.0, -11.86), [(0, 0), (0.07, 0), (0.115, 0.07), (0.12, 0.13), (0.07, 0.21), (0.045, 0.26), (0.06, 0.29)], 20)


def ball_profile(size):
    a = np.linspace(-np.pi / 2, np.pi / 2, 9)
    return [(size * max(0.0, np.cos(t)), size * np.sin(t)) for t in a]


def books(x0, x1, y, z, high, deep, lean=True):
    x = x0
    while x < x1 - 0.05:
        wide, up = dice.uniform(0.028, 0.062), high * dice.uniform(0.74, 1.0)
        tip = -0.2 if lean and x + wide * 3 > x1 else 0.0
        room.box("weave", COVERS[dice.integers(len(COVERS))], (x + wide / 2 - tip * up / 2, y + up / 2, z), (wide, up, deep), edge=0.006, turn=(0, 0, tip))
        x += wide + 0.003


def plant(x, y, z, size, leaves, pot=0xB7603F, droop=0.9):
    room.lathe("clay", pot, (x, y, z), [(0, 0), (0.2, 0), (0.27, 0.36), (0.31, 0.36), (0.315, 0.46), (0.27, 0.46), (0.26, 0.4), (0, 0.4)], 20, size=(size,) * 3)
    for i in range(leaves):
        turn, up = i * 2.399 + dice.uniform(-0.2, 0.2), dice.uniform(0.75, 1.25)
        out = dice.uniform(0.35, 0.8)
        way = np.array([np.sin(turn), 0, np.cos(turn)])
        side = np.array([np.cos(turn), 0, -np.sin(turn)])
        t = np.linspace(0, 1, 7)
        middle = way * (out * t)[:, None] + np.array([0, 1, 0]) * (0.4 + up * (1.5 * t - droop * t**2))[:, None]
        wide = 0.15 * np.sin(np.pi * np.clip(t * 0.93 + 0.07, 0, 1)) ** 0.8 * (0.75 + 0.5 * out)
        points, normals, faces = [], [], []
        for k in range(7):
            n = unit(np.cross(side, np.gradient(middle, axis=0)[k]))
            for s, lift in ((-1, 0.035), (0, 0), (1, 0.035)):
                points.append(middle[k] + side * s * wide[k] - n * lift * (wide[k] / 0.15) * -1)
                normals.append(n + side * s * -0.35)
        for k in range(6):
            for s in (0, 1):
                a = k * 3 + s
                faces.append((a, a + 1, a + 4, a + 3))
        green = linear((0x3F6B3A, 0x52803F, 0x2F5733)[i % 3]) * dice.uniform(0.85, 1.2)
        room.add(np.array(points) * size + (x, y, z), -np.array(normals), [f[::-1] for f in faces], "leaf", green)


def fireplace():
    z, x = -12, FIRE
    half, top = 0.85, 1.36  # the opening
    # The chimney, from the floor to the ceiling.
    for side in (-1, 1):
        room.box("plaster", 0xE7DECB, (x + side * (half + 0.45), 6.5, z + 0.225), (0.9, 13, 0.45), edge=0.001)
    room.box("plaster", 0xE7DECB, (x, 7.25, z + 0.225), (2 * half, 11.5, 0.45), edge=0.001)
    # Inside it is black with soot, and the bricks can still be seen.
    soot = np.array([0.045, 0.037, 0.034])
    for row in range(18):
        y = 0.12 + row * 0.078
        for i in range(-4, 5):
            at = x + i * 0.225 + (0.11 if row % 2 else 0)
            if abs(at - x) < half + 0.05:
                room.box("clay", soot * dice.uniform(0.6, 1.5), (at, y + 0.036, z + 0.035 + dice.uniform(0, 0.006)), (0.213, 0.068, 0.05), edge=0.008)
        for side in (-1, 1):
            for k in (0, 1):
                room.box("clay", soot * dice.uniform(0.7, 1.7), (x + side * (half + 0.02), y + 0.036, z + 0.15 + k * 0.2 + (0.06 if row % 2 else 0)), (0.05, 0.068, 0.19), edge=0.008)
    room.sheet("clay", soot * 0.5, [(x - half, 0.1, z + 0.012), (x + half, 0.1, z + 0.012), (x + half, 1.5, z + 0.012), (x - half, 1.5, z + 0.012)])
    room.box("clay", soot, (x, top + 0.06, z + 0.24), (2 * half + 0.1, 0.06, 0.5))
    # Bricks around the opening, each one by itself.
    clay = (0xB4654A, 0xA2533B, 0xBC7355, 0x94483A, 0xAD5B45)

    def brick(at, size):
        colour = linear(clay[dice.integers(5)]) * dice.uniform(0.8, 1.15)
        room.box("clay", colour, np.array(at) + [0, 0, dice.uniform(-0.006, 0.006)], size, edge=0.011, turn=(0, 0, dice.uniform(-0.008, 0.008)), grain=0)

    for row in range(23):
        y = 0.12 + row * 0.079 + 0.0395
        for side in (-1, 1):
            start, wide = half, 0.47
            parts = ((0, 0.232), (0.24, 0.232)) if row % 2 else ((0, 0.112), (0.12, 0.232), (0.36, 0.112))
            for a, long in parts:
                brick((x + side * (start + a + long / 2), y, z + 0.51), (long, 0.069, 0.13))
    for i in range(21):  # the row that stands upright over the opening
        at = (i - 10) * 0.0805
        brick((x + at, top + 0.118, z + 0.515), (0.071, 0.225, 0.14))
    for row in (19, 20, 21, 22):
        y = 0.12 + row * 0.079 + 0.0395
        for i in range(8):
            at = (i - 3.5) * 0.24 + (0.06 if row % 2 else -0.06)
            if abs(at) < half - 0.08:
                brick((x + at, y, z + 0.51), (0.232, 0.069, 0.13))
    for side in (-1, 1):  # mortar
        room.box("stone", 0x9C9184, (x + side * (half + 0.235), 1.03, z + 0.49), (0.466, 1.82, 0.14), edge=0.004)
    room.box("stone", 0x9C9184, (x, 1.66, z + 0.49), (2 * half, 0.56, 0.14), edge=0.004)
    # The stone in front of the fire, and the beam above it.
    room.box("stone", 0x8A8580, (x, 0.06, z + 0.4), (3.5, 0.12, 0.79), edge=0.02)
    room.box("oak", 0x8F6238, (x, 2.05, z + 0.52), (3.5, 0.22, 0.54), edge=0.022)
    for side in (-1, 1):
        room.box("oak", 0x7F5632, (x + side * 1.16, 1.86, z + 0.62), (0.16, 0.2, 0.2), edge=0.03)
    # Two iron stands with three logs, and coals below them.
    for side in (-1, 1):
        a = x + side * 0.42
        room.tube("metal", IRON, [(a, 0.24, z + 0.1), (a, 0.24, z + 0.6), (a, 0.28, z + 0.66), (a, 0.5, z + 0.67)], 0.017, 6)
        room.lathe("metal", IRON, (a, 0.53, z + 0.67), ball_profile(0.035), 10)
        for b in (0.14, 0.6):
            room.tube("metal", IRON, [(a, 0.12, z + b), (a, 0.24, z + b)], 0.015, 6)
    for (ax, ay, az), (bx, by, bz), thick in (((-0.62, 0.33, 0.2), (0.6, 0.35, 0.26), 0.088), ((-0.55, 0.33, 0.47), (0.63, 0.32, 0.42), 0.08), ((-0.38, 0.47, 0.4), (0.5, 0.55, 0.27), 0.072)):
        t = np.linspace(0, 1, 12)[:, None]
        line = np.array([ax, ay, az]) * (1 - t) + np.array([bx, by, bz]) * t + dice.normal(0, 0.007, (12, 3))
        room.tube("bark", 0x3A2A22, line + (x, 0, z), thick * (1 + dice.normal(0, 0.05, 12)), 11, 0.07)
    for _ in range(46):
        a, b = dice.normal(0, 0.3), dice.uniform(0.12, 0.56)
        size = dice.uniform(0.03, 0.065)
        room.box("ember", 0xFFFFFF, (x + np.clip(a, -0.68, 0.68), 0.13 + size * 0.5 + 0.05 * np.exp(-((a / 0.3) ** 2)), z + b), (size * 1.4, size, size * 1.1), edge=size * 0.28, turn=tuple(dice.uniform(-0.6, 0.6, 3)))
    # On the beam.
    y = 2.16
    for at, high in ((-1.45, 0.34), (-1.22, 0.25)):
        candle(x + at, y, z + 0.5, high)
    room.lathe("stone", 0x55737A, (x + 1.28, y, z + 0.5), [(0, 0), (0.085, 0), (0.13, 0.09), (0.125, 0.2), (0.06, 0.33), (0.05, 0.4), (0.07, 0.43), (0.06, 0.43), (0.04, 0.38)], 24)
    for i in range(9):  # dry twigs
        way = np.array([dice.normal(0, 0.16), dice.uniform(0.42, 0.62), dice.normal(0.0, 0.05)])
        t = np.linspace(0, 1, 5)[:, None]
        line = np.array([x + 1.28, y + 0.36, z + 0.5]) + way * t + np.array([way[0] * 0.5, 0, 0]) * t**2
        room.tube("bark", 0x8C6A48, line, np.linspace(0.006, 0.002, 5), 4)
        for k in (2, 3, 4):
            room.lathe("leaf", 0xC0894A, line[k], ball_profile(0.018), 6)
    books(x - 0.95, x - 0.6, y, z + 0.47, 0.27, 0.19, lean=False)
    basket()


def candle(x, y, z, high):
    room.lathe("metal", BRASS, (x, y, z), [(0, 0), (0.06, 0), (0.06, 0.012), (0.018, 0.03), (0.014, 0.07), (0.035, 0.085), (0.035, 0.1), (0, 0.1)], 16)
    room.lathe("plaster", 0xF4E9CE, (x, y + 0.1, z), [(0.0215, 0), (0.0215, high - 0.01), (0.017, high), (0, high - 0.008)], 12)
    room.tube("bark", 0x1A1512, [(x, y + 0.09 + high, z), (x + 0.003, y + 0.125 + high, z)], 0.0025, 4)


def basket():
    x, z = FIRE + 2.15, -11.56
    room.lathe("weave", 0x9A6B3C, (x, 0, z), [(0, 0.01), (0.27, 0.01), (0.33, 0.2), (0.34, 0.4), (0.315, 0.4), (0.3, 0.2), (0, 0.06)], 24)
    for i in range(7):
        turn = i * 1.7
        a = np.array([x + 0.14 * np.cos(turn), 0.1, z + 0.12 * np.sin(turn)])
        b = a + [dice.normal(0, 0.05), dice.uniform(0.5, 0.68), dice.normal(0, 0.04)]
        room.tube("bark", 0x5A4232, [a, (a + b) / 2, b], 0.055, 9, 0.06)


def picture(x, y, wide, high, frame=DARK, paper=0xF2EAD8, out=0.0):
    """A frame with a paper. What is on it comes from the stage, or from `prints`."""
    for side in (-1, 1):
        room.box("oak", frame, (x + side * (wide / 2 + 0.04), y, -11.955 + out), (0.08, high + 0.16, 0.07))
        room.box("oak", frame, (x, y + side * (high / 2 + 0.04), -11.955 + out), (wide, 0.08, 0.07))
    room.sheet("plaster", paper, [(x + a * wide / 2, y + b * high / 2, -11.975 + out) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))])


def prints():
    """Three quiet prints over the sofa: a sun over hills, two leaves, and boats."""
    z = -11.97

    def patch(x, y, colour, outline):
        p = np.array([(x + a, y + b, z + dice.uniform(0, 0.002)) for a, b in outline])
        p = np.vstack([p, p.mean(0)])
        n = len(outline)
        room.add(p, np.tile([0, 0, 1.0], (n + 1, 1)), [(i, (i + 1) % n, n) for i in range(n)], "plaster", colour)

    circle = lambda r: [(r * np.cos(a), r * np.sin(a)) for a in np.linspace(0, 2 * np.pi, 29)[:-1]]
    picture(-9.0, 2.75, 0.95, 1.25)
    patch(-9.0, 2.98, 0xC8603F, circle(0.2))
    patch(-9.0, 2.72, 0x7C9A94, [(-0.475, -0.25), (0.475, -0.25), (0.475, 0.05), (0.1, -0.05), (-0.2, 0.08), (-0.475, -0.04)])
    patch(-9.0, 2.62, 0x2F5A5C, [(-0.475, -0.495), (0.475, -0.495), (0.475, 0.0), (0.2, 0.06), (-0.1, -0.08), (-0.475, 0.04)])
    picture(-7.55, 2.85, 1.25, 1.5)
    for side, colour in ((-1, 0x46683F), (1, 0xB98336)):
        leaf = [(0, -0.5), (side * 0.2, -0.25), (side * 0.3, 0.05), (side * 0.24, 0.3), (side * 0.05, 0.52), (side * 0.03, 0.1)]
        patch(-7.55, 2.85, colour, leaf if side > 0 else leaf[::-1])
    picture(-6.1, 2.72, 0.95, 1.2)
    patch(-6.1, 2.4, 0x46557A, [(-0.475, -0.28), (0.475, -0.28), (0.475, 0.1), (-0.475, 0.1)])
    for at, size in ((-0.12, 1.0), (0.24, 0.55)):
        patch(-6.1 + at, 2.55, 0xF7F1E2, [(-0.16 * size, 0), (0.17 * size, 0), (0.02 * size, 0.5 * size)])
        patch(-6.1 + at, 2.5, 0x7B3B30, [(-0.2 * size, 0.03), (-0.12 * size, -0.05 * size), (0.14 * size, -0.05 * size), (0.22 * size, 0.03)])


def sofa(wide, colour, seat, parts):
    """A sofa, or an armchair. It looks along +z."""
    room.box("weave", colour, (0, 0.42, 0), (wide, 0.34, 1.5), edge=0.05)
    room.box("weave", colour, (0, 0.95, -0.62), (wide, 1.15, 0.34), edge=0.13, turn=(-0.1, 0, 0))
    for side in (-1, 1):
        room.box("weave", colour, (side * (wide / 2 + 0.08), 0.68, 0.02), (0.36, 0.84, 1.56), edge=0.14)
        for z in (-0.6, 0.62):
            room.lathe("oak", DARK, (side * (wide / 2 - 0.02), 0, z), [(0, 0), (0.035, 0), (0.055, 0.26), (0, 0.26)], 12)
    each = (wide - 0.2) / parts
    for i in range(parts):
        x = (i + 0.5) * each - (wide - 0.2) / 2
        room.cushion("weave", seat, (x, 0.72, 0.14), (each - 0.01, 0.34, 1.34), square=0.22)
        room.cushion("weave", seat, (x, 1.16, -0.32), (each - 0.02, 0.36, 0.78), turn=(np.pi / 2 - 0.16, 0, 0), square=0.3)


def pillow(colour, at, size, turn):
    room.cushion("weave", colour, at, (size, size * 0.42, size), turn=turn, square=0.42, fine=(10, 18))


def cat():
    """Asleep on the sofa."""
    shape = melted(0.09, ball((0, 0.12, 0), (0.33, 0.145, 0.21)), ball((-0.22, 0.13, 0.13), (0.125, 0.105, 0.11)), limb((0.28, 0.06, 0.08, 0.05), (0.2, 0.05, 0.25, 0.045), (-0.02, 0.05, 0.27, 0.038), (-0.14, 0.05, 0.24, 0.028)))
    ears = [limb((-0.28, 0.21, 0.12, 0.035), (-0.3, 0.28, 0.12, 0.006)), limb((-0.17, 0.215, 0.12, 0.035), (-0.155, 0.285, 0.115, 0.006))]
    whole = melted(0.02, shape, *ears)
    points, faces = surface(whole, (-0.5, -0.15, -0.35), (0.5, 0.4, 0.45), 0.04)
    grey = linear(0x6E625A)
    room.add(points + (1.15, 0.88, 0.1), slope(whole, points), [tuple(f) for f in faces], "weave", grey)


def lamp(x, z, name="lamp"):
    room.begin(name, (x, 0, z))
    room.lathe("metal", BRASS, (0, 0, 0), [(0, 0), (0.2, 0), (0.2, 0.02), (0.05, 0.045), (0.016, 0.07), (0.016, 2.0), (0, 2.0)], 24)
    room.lathe("glow", 0xFFD9A0, (0, 1.72, 0), [(0.34, 0), (0.24, 0.44)], 28)
    for y, r in ((1.72, 0.342), (2.16, 0.242)):
        a = np.linspace(0, 2 * np.pi, 29)
        room.tube("metal", BRASS, np.stack([r * np.cos(a), np.full(29, y), r * np.sin(a)], 1), 0.007, 5)


def table():
    room.begin("table")
    size = (3.2, 1, 1.45)
    room.lathe("oak", 0xC08A57, (0, 0, 0), [(0, 0.72), (0.955, 0.72), (0.985, 0.742), (1.0, 0.775), (1.0, 0.8), (0.988, 0.832), (0.972, 0.84), (0, 0.84)], 72, size=size, grain=0)
    room.lathe("oak", 0x8E6038, (0, 0, 0), [(0, 0), (0.78, 0), (0.78, 0.05), (0.7, 0.09), (0.44, 0.15), (0.36, 0.3), (0.36, 0.5), (0.5, 0.66), (0.62, 0.72)], 40, size=(1.9, 1, 1))
    # Tea and biscuits.
    room.lathe("oak", 0x7B5232, (0, 0.84, 0), [(0, 0), (0.4, 0), (0.42, 0.012), (0.42, 0.028), (0.4, 0.03), (0.39, 0.016), (0, 0.016)], 36)
    glaze = 0x2F6B6E
    room.lathe("stone", glaze, (-0.1, 0.856, 0), [(0, 0), (0.09, 0), (0.15, 0.05), (0.168, 0.11), (0.15, 0.17), (0.09, 0.21), (0.07, 0.215), (0.075, 0.225), (0.05, 0.25), (0.015, 0.262), (0.014, 0.275), (0.026, 0.292), (0, 0.305)], 28)
    room.tube("stone", glaze, [(0.03, 0.93, 0), (0.1, 0.96, 0), (0.14, 1.02, 0), (0.175, 1.065, 0)], (0.036, 0.028, 0.02, 0.016), 10)
    a = np.linspace(-1.25, 1.25, 9)
    room.tube("stone", glaze, np.stack([-0.245 - 0.075 * np.cos(a), 0.97 + 0.07 * np.sin(a), 0 * a], 1), 0.013, 8)
    for x, z in ((0.2, -0.2), (0.27, 0.06)):
        room.lathe("stone", 0xE9DFC9, (x, 0.856, z), [(0, 0), (0.03, 0), (0.034, 0.01), (0.055, 0.05), (0.06, 0.085), (0.055, 0.085), (0.05, 0.05), (0, 0.045)], 20)
    room.lathe("stone", 0xE9DFC9, (0.08, 0.856, 0.23), [(0, 0), (0.06, 0), (0.115, 0.016), (0.118, 0.022), (0.06, 0.01), (0, 0.01)], 28)
    for x, z, y in ((0.05, 0.22, 0), (0.12, 0.25, 0), (0.08, 0.2, 0.016)):
        room.lathe("clay", 0xC58B4C, (x, 0.868 + y, z), [(0, 0), (0.035, 0), (0.038, 0.007), (0.034, 0.015), (0, 0.016)], 14)


def carpet():
    room.begin("carpet")
    place = lambda p: np.stack([(p[:, 0] / 6.6 + 1) / 2, (-p[:, 2] / 4.8 + 1) / 2], 1)
    room.lathe("carpet", 0xFFFFFF, (0, 0, 0), [(0.999, 0.0), (0.996, 0.018), (0.985, 0.022), (0, 0.022)], 96, size=(6.6, 1, 4.8), uv=place)


def furnish():
    shell()
    carpet()
    table()
    room.begin("room")
    panels(-14, -4.72)
    panels(FIRE + 1.78, 14)
    window()
    fireplace()
    prints()
    picture(FIRE, 3.42, 2.0 * 866 / 1200, 2.0, frame=0x8F6238, out=0.45)  # on the chimney
    room.random.random(6)  # as in `shell`
    room.begin("sofa", (-7.45, 0, -10.55), 0.06)
    sofa(4.2, TEAL, TEAL_LIGHT, 3)
    pillow(OCHRE, (-1.75, 1.13, 0.0), 0.62, (1.15, 0.35, 0.1))
    pillow(CURTAIN, (-1.3, 1.08, 0.14), 0.52, (1.1, -0.15, -0.12))
    cat()
    lamp(-10.35, -10.9)
    room.begin("plant", (-11.9, 0, -10.6))
    plant(0, 0, 0, 1.15, 15)
    room.begin("armchair", (10.9, 0, -9.3), -0.62)
    sofa(1.05, 0xB57B35, 0xC68C44, 1)
    # From here on everything is new, so nothing before it changes.
    side_wall("left")
    panels(-12, -8.75, 0)
    panels(-2.85, -0.03, 0)
    panels(6.58, 12, 0)
    walls.bookshelf()
    side_wall("right")
    panels(-12, 3.85, 0)
    panels(9.75, 12, 0)
    first = len(room.points)
    walls.piano()
    for i in range(first, len(room.points)):  # taller and wider, but not deeper: the camera stays only 0.8 m away
        room.points[i] = room.points[i] * (1, 1.18, 1.18)
    walls.mountains(0, 3.55)
    walls.flowers(-6, 2.75)
    side_wall("front")
    panels(-12.9, -10.35, 0)
    panels(-3.65, -1.23, 0)
    panels(1.23, 14, 0)
    walls.door()
    walls.cabinet()
    walls.clock(6.6, 3.45)
    plant(8.1, 1.27, 0.33, 0.55, 10, pot=0x5E7C86)
    room.begin("piano_stool", (12.72, 0, 0.1))
    walls.piano_stool()
    room.begin("side_table", (12.55, 0, -10.35), 0.4)
    walls.side_table()
    room.begin("plant_right", (12.75, 0, -6.9))
    plant(0, 0, 0, 1.1, 13, pot=0x6F7F6A)
    room.begin("plant_front", (-12.3, 0, 10.4))
    plant(0, 0, 0, 1.35, 16)
    room.begin("armchair_front", (10.6, 0, 8.4), -2.4)
    sofa(1.05, TEAL, TEAL_LIGHT, 1)
    pillow(OCHRE, (0, 1.12, 0.02), 0.46, (1.15, 0.1, 0.05))
    lamp(12.5, 10.3, "lamp_front")


def meshes():
    points = np.vstack(room.points)
    normals = np.vstack(room.normals)
    stage = lambda v: np.stack([v[:, 0], -v[:, 2], v[:, 1]], 1)  # in Blender, +z is up
    points, normals = stage(points), stage(normals)
    kinds = sorted(set(room.surface))
    materials = {kind: bpy.data.materials.new(kind) for kind in kinds}

    def make(name, want):
        ids = [i for i, (piece, kind) in enumerate(zip(room.piece, room.surface)) if want(piece, kind)]
        used = np.unique(np.concatenate([room.faces[i] for i in ids]))
        place = np.full(len(points), -1)
        place[used] = np.arange(len(used))
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(points[used].tolist(), [], [place[room.faces[i]].tolist() for i in ids])
        mesh.polygons.foreach_set("use_smooth", np.ones(len(ids), bool))
        mesh.polygons.foreach_set("material_index", np.array([kinds.index(room.surface[i]) for i in ids]))
        for kind in kinds:
            mesh.materials.append(materials[kind])
        mesh.uv_layers.new(name="surface").data.foreach_set("uv", np.vstack([room.uv[i] for i in ids]).ravel())
        sizes = [len(room.faces[i]) for i in ids]
        tint = np.repeat(np.array([[*room.tint[i], 1] for i in ids]), sizes, 0)
        mesh.color_attributes.new("Color", "FLOAT_COLOR", "CORNER").data.foreach_set("color", tint.astype(np.float32).ravel())
        names = sorted({room.piece[i] for i in ids})
        mesh.attributes.new("piece", "INT", "FACE").data.foreach_set("value", np.array([names.index(room.piece[i]) for i in ids]))
        mesh.normals_split_custom_set_from_vertices(normals[used].tolist())
        thing = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(thing)
        return thing, names

    dark = ("ember", "glow")
    shell, _ = make("shell", lambda piece, kind: piece == "shell")
    parts = {}
    for name, own in (("things", True), ("sides", False)):
        chosen = lambda piece, kind: piece != "shell" and kind not in dark and (piece in BACK) == own
        ids = [i for i, (piece, kind) in enumerate(zip(room.piece, room.surface)) if chosen(piece, kind)]
        parts[name] = (*make(name, chosen), ids)
    shine, more = make("shine", lambda piece, kind: kind in dark)
    shine.visible_shadow = shine.visible_diffuse = False
    return materials, shell, parts, (shine, more)


METAL = {"metal": 1.0}
ROUGH = {"planks": 0.42, "oak": 0.45, "metal": 0.35, "stone": 0.5, "leaf": 0.5}


def paint(materials):
    """The same surfaces as on the stage, so that the light which they throw back has the right colour."""
    for kind, material in materials.items():
        material.use_nodes = True
        nodes, links = material.node_tree.nodes, material.node_tree.links
        nodes.clear()
        out, main = nodes.new("ShaderNodeOutputMaterial"), nodes.new("ShaderNodeBsdfPrincipled")
        links.new(main.outputs[0], out.inputs[0])
        main.inputs["Roughness"].default_value = ROUGH.get(kind, 0.85)
        main.inputs["Metallic"].default_value = METAL.get(kind, 0.0)
        tint = nodes.new("ShaderNodeVertexColor")
        tint.layer_name = "Color"
        colour = tint.outputs["Color"]
        file = SURFACES / f"{'oak' if kind == 'bark' else kind}.jpg"
        if file.exists():
            uv, image, mixed = nodes.new("ShaderNodeUVMap"), nodes.new("ShaderNodeTexImage"), nodes.new("ShaderNodeVectorMath")
            uv.uv_map, image.image, mixed.operation = "surface", bpy.data.images.load(str(file), check_existing=True), "MULTIPLY"
            links.new(uv.outputs[0], image.inputs[0])
            links.new(image.outputs[0], mixed.inputs[0])
            links.new(colour, mixed.inputs[1])
            colour = mixed.outputs[0]
        links.new(colour, main.inputs["Base Color"])
        if kind in ("ember", "glow"):
            main.inputs["Emission Color"].default_value = (1, 0.3, 0.05, 1) if kind == "ember" else (1, 0.72, 0.42, 1)
            main.inputs["Emission Strength"].default_value = 3.0


def light(kind, name, at, energy, colour, **more):
    data = bpy.data.lights.new("light " + name, kind)
    data.energy, data.color = energy, colour
    for key, value in more.items():
        setattr(data, key, value)
    one = bpy.data.objects.new("light " + name, data)
    x, y, z = at
    one.location = (x, -z, y)
    bpy.context.collection.objects.link(one)
    return one


def evening():
    """The sky behind the window, the lamp over the table, and the floor lamp."""
    x0, x1, y0, y1 = WINDOW
    more = [light("POINT", "lamp_front", (12.5, 1.95, 10.3), 130, (1.0, 0.72, 0.42), shadow_soft_size=0.14)]
    sky = light("AREA", "window", (0, (y0 + y1) / 2, -12.05), 620, (1.0, 0.70, 0.52), shape="RECTANGLE", size=x1 - x0, size_y=y1 - y0)
    sky.rotation_euler = (-np.pi / 2 + 0.25, 0, 0)  # into the room, and a little down
    for name, energy, colour in (("left", 170, (1.0, 0.62, 0.40)), ("right", 80, (0.78, 0.72, 0.92)), ("front", 120, (1.0, 0.72, 0.58))):
        turn, at, _, (a0, a1, b0, b1) = SIDES[name]
        where = turned(y=turn) @ np.array([(a0 + a1) / 2, (b0 + b1) / 2, -0.05]) + at
        more.append(light("AREA", name, where, energy, colour, shape="RECTANGLE", size=a1 - a0, size_y=b1 - b0))
        more[-1].rotation_euler = (-np.pi / 2 + 0.25, 0, turn)
    over = light("AREA", "table", (1.5, 9.0, 5.0), 1500, (1.0, 0.90, 0.78), shape="DISK", size=3.5)
    over.rotation_euler = (np.arctan2(-5.0, 9.0) * -1, np.arctan2(1.5, 9.0), 0)
    a = light("POINT", "lamp", (-10.35, 1.95, -10.9), 130, (1.0, 0.72, 0.42), shadow_soft_size=0.14)
    b = [light("POINT", f"candle{i}", (FIRE + x, 2.33 + high, -11.5), 2.2, (1.0, 0.62, 0.28), shadow_soft_size=0.02) for i, (x, high) in enumerate(((-1.45, 0.34), (-1.22, 0.25)))]
    return [sky, over, a, *b, *more]


def flames():
    return [light("POINT", f"fire{i}", (FIRE + x, y, -11.7 + z), e, (1.0, 1.0, 1.0), shadow_soft_size=0.11) for i, (x, y, z, e) in enumerate(((-0.25, 0.55, 0.03, 70), (0.22, 0.6, 0.0, 80), (0, 0.9, 0.02, 60)))]


def world(strength):
    one = bpy.data.worlds.new("world")
    one.use_nodes = True
    one.node_tree.nodes["Background"].inputs[0].default_value = (0.86, 0.9, 1.0, 1)
    one.node_tree.nodes["Background"].inputs[1].default_value = strength
    bpy.context.scene.world = one
    return one


def select(*things):
    bpy.ops.object.select_all(action="DESELECT")
    for one in things:
        one.select_set(True)
    bpy.context.view_layer.objects.active = things[0]


def unwrap_shell(shell):
    """A place of its own for every spot, in the picture of the light."""
    layer = shell.data.uv_layers.new(name="light")
    # The lower part of the back wall is seen best, so it gets the most room. Each: from, to, in the picture.
    places = [(0.005, 0.005, 0.995, 0.50)] + [(0.005, 0.51, 0.33, 0.83), (0.67, 0.51, 0.995, 0.83), (0.335, 0.51, 0.665, 0.60), (0.335, 0.61, 0.665, 0.83)]
    for face, (a, b, c, d) in zip(shell.data.polygons, places, strict=True):
        for loop, uv in zip(face.loop_indices, ((a, b), (c, b), (c, d), (a, d))):
            layer.data[loop].uv = uv
    shell.data.uv_layers.active = layer


def unwrap(things, ids):
    """The same for everything that is not a large, even wall. `ids` are its faces, in its order."""
    things.data.uv_layers.active = things.data.uv_layers.new(name="light")
    select(things)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=np.radians(60), island_margin=0.0012, area_weight=0.0, scale_to_bounds=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    uv = np.empty(len(things.data.loops) * 2)
    layer = things.data.uv_layers["light"].data
    layer.foreach_get("uv", uv)
    uv = uv.reshape(-1, 2)
    at = 0
    for i in ids:
        count = len(room.faces[i])
        if room.chart[i] is not None:
            uv[at : at + count] = room.chart[i] * 0.05 + [3, 0]  # somewhere else, until all are packed
        at += count
    layer.foreach_set("uv", uv.ravel())
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")
    # The carpet and the walls are large and their light is even, so they need less room than the small things.
    layer = things.data.uv_layers["light"].data
    layer.foreach_get("uv", uv := uv.ravel())
    size = np.repeat([0.45 if room.piece[i] == "carpet" else 0.3 if i in large else 1.0 for i in ids], [2 * len(room.faces[i]) for i in ids])
    layer.foreach_set("uv", uv * size)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", margin_method="FRACTION", margin=0.0014, shape_method="CONVEX")
    bpy.ops.object.mode_set(mode="OBJECT")


def target(materials, image):
    for material in materials.values():
        nodes = material.node_tree.nodes
        node = nodes.get("target") or nodes.new("ShaderNodeTexImage")
        node.name, node.image = "target", image
        nodes.active = node


def bake(materials, thing, name, size):
    image = bpy.data.images.new(name, size, size, float_buffer=True)
    target(materials, image)
    select(thing)
    began = time.time()
    bpy.ops.object.bake(type="DIFFUSE", pass_filter={"DIRECT", "INDIRECT"}, margin=6, use_clear=True)
    full = np.empty(size * size * 4, np.float32)
    image.pixels.foreach_get(full)
    light = full.reshape(size, size, 4)[..., :3]
    print(name, "took", round(time.time() - began), "s; middle", np.round(np.median(light), 3), "most", np.round(np.percentile(light, 99.5), 2), flush=True)
    return light


def filled(light, least):
    """Takes single bright dots away, and gives the empty places the light beside them. Without this, a dark line is
    seen wherever two pieces meet."""
    there = light.max(2) > least
    around = np.stack([np.roll(light, (a, b), (0, 1)) for a in (-1, 0, 1) for b in (-1, 0, 1)])
    known = np.stack([np.roll(there, (a, b), (0, 1)) for a in (-1, 0, 1) for b in (-1, 0, 1)])
    middle = np.nanmedian(np.where(known[..., None], around, np.nan), 0) if there.any() else light
    light = np.where((there & (known.sum(0) > 5))[..., None], middle, light)
    steps = [(np.where(there[..., None], light, 0), there.astype(np.float32))]
    while len(steps[-1][1]) > 1:
        half = lambda x: (x[::2, ::2] + x[1::2, ::2] + x[::2, 1::2] + x[1::2, 1::2])
        colour, weight = half(steps[-1][0]), half(steps[-1][1])
        steps.append((colour / np.maximum(weight, 1)[..., None], np.minimum(weight, 1)))
    now = steps[-1][0]
    for colour, weight in reversed(steps[:-1]):
        now = now.repeat(2, 0).repeat(2, 1)
        now = np.where((weight > 0)[..., None], colour, now)
    return now.astype(np.float32)


def keep(name, light, most):
    """Written as the root of its strength, so that dark places keep their steps."""
    size = len(light)
    picture = np.ones((size, size, 4), np.float32)
    picture[..., :3] = np.sqrt(np.clip(light / most, 0, 1))
    image = bpy.data.images.new(name + "-file", size, size)
    image.colorspace_settings.name = "Non-Color"
    image.pixels.foreach_set(picture.ravel())
    image.file_format, image.filepath_raw = "JPEG", str(OUT / f"{name}.jpg")
    image.save(quality=90)
    print(name, (OUT / f"{name}.jpg").stat().st_size // 1024, "kB", flush=True)


bpy.ops.wm.read_factory_settings(use_empty=True)
furnish()
materials, shell_mesh, parts, (shine, shining) = meshes()
paint(materials)
count = sum(len(f) - 2 for f in room.faces)
print("triangles", count, {k: sum(len(f) - 2 for f, s in zip(room.faces, room.piece) if s == k) for k in sorted(set(room.piece))})
scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.samples = SAMPLES
scene.cycles.use_denoising = True
scene.cycles.max_bounces = 5
scene.cycles.sample_clamp_indirect = 4
air = world(0.28)
warm, hot = evening(), flames()

if DO == "look":
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    bpy.context.collection.objects.link(camera)
    eye, to, fov = ((0, 4.7, 8.2), (0, 0.9, 0), 42)
    if len(ARGS) > 5:
        eye, to, fov = {
            "fire": ((FIRE - 1.2, 1.9, -7.2), (FIRE - 0.3, 1.5, -12), 46),
            "sofa": ((-5.2, 2.3, -5.4), (-6.2, 1.5, -12), 50),
            "corner": ((9.0, 4.6, 6.0), (14, 4.7, 8.4), 30),
            "left": ((1.5, 3.2, 0.5), (-14, 2.2, 0.5), 50),
            "right": ((-1.5, 3.2, 0.5), (14, 2.2, 0.5), 50),
            "front": ((0, 3.4, -4.5), (0, 2.2, 12), 50),
        }[ARGS[5]]
    eye, to = (np.array((x, -z, y), float) for x, y, z in (eye, to))
    from mathutils import Vector

    camera.location = eye
    camera.rotation_euler = Vector(to - eye).to_track_quat("-Z", "Y").to_euler()
    camera.data.sensor_fit, camera.data.angle = "VERTICAL", np.radians(fov)
    for one in hot:
        one.data.color = (1.0, 0.42, 0.13)
    scene.camera, scene.render.resolution_x, scene.render.resolution_y = camera, SIZE, SIZE * 10 // 16
    scene.view_settings.view_transform = "AgX"
    scene.render.image_settings.file_format, scene.render.filepath = "JPEG", str(OUT)
    bpy.ops.render.render(write_still=True)
else:
    OUT.mkdir(parents=True, exist_ok=True)
    unwrap_shell(shell_mesh)
    for thing, _, ids in parts.values():
        unwrap(thing, ids)
    for material in materials.values():  # metal throws light back only as a mirror, and would stay black here
        material.node_tree.nodes["Principled BSDF"].inputs["Metallic"].default_value = 0
    light_of = {}
    for kind, off, on in (("evening", hot, warm), ("fire", warm, hot)) if DO == "bake" else ():
        for one in off:
            one.hide_render = True
        for one in on:
            one.hide_render = False
        if kind == "fire":
            air.node_tree.nodes["Background"].inputs[1].default_value = 0
        for thing in (shell_mesh, *(thing for thing, _, _ in parts.values())):
            light_of[thing.name, kind] = bake(materials, thing, f"{thing.name}-{kind}", SIZE)
    MOST = {"evening": 2.0, "fire": 4.0}
    for (thing, kind), light_ in light_of.items():
        keep(f"{thing}-{kind}", filled(light_, 0.008 if kind == "evening" else 1e-5), MOST[kind])
    # Each piece becomes a thing of its own, so that the stage can hide what is in the way.
    for thing, all_names in (*((thing, names) for thing, names, _ in parts.values()), (shine, shining)):
        values = np.empty(len(thing.data.polygons), np.int32)
        thing.data.attributes["piece"].data.foreach_get("value", values)
        for i, name in enumerate(all_names):
            one = thing.copy()
            one.data = thing.data.copy()
            one.name = f"{name}_shine" if thing is shine else name
            bpy.context.collection.objects.link(one)
            import bmesh

            shape = bmesh.new()
            shape.from_mesh(one.data)
            shape.faces.ensure_lookup_table()
            bmesh.ops.delete(shape, geom=[f for f in shape.faces if values[f.index] != i], context="FACES")
            shape.to_mesh(one.data)
            shape.free()
        bpy.data.objects.remove(thing)
    for one in list(bpy.data.objects):
        if one.type == "LIGHT":
            bpy.data.objects.remove(one)
        else:
            one.data.attributes.remove(one.data.attributes["piece"])
    bpy.ops.export_scene.gltf(filepath=str(OUT / "living.glb"), export_format="GLB", export_yup=True, export_animations=False, export_vertex_color="NAME", export_vertex_color_name="Color", export_all_vertex_colors=False, export_image_format="NONE", export_materials="EXPORT")
    print("living.glb", (OUT / "living.glb").stat().st_size // 1024, "kB")
