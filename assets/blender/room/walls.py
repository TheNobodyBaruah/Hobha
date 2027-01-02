"""What stands and hangs along the left, the right and the front wall of the realistic living room (M9.5).

`living.py` calls these. Along a wall, +x goes to the right when you look at it, +y up, and +z comes out of the wall. Nothing
here is deeper than 0.8 m, because the camera stays that far away from the walls. The camera never looks at these walls from
nearer than about 8 m, so small things are simple. Everything was made up for Hobha (STG-15)."""

import numpy as np
from shapes import TILE, linear, turned

WALNUT, OAK, DARK, CREAM, BRASS = 0x7E5236, 0xC08D5C, 0x6B4630, 0xE9DFC9, 0xC79A4B
COVERS = (0x8E3B33, 0x2F6468, 0xB98336, 0x46557A, 0x6F4159, 0x5B7341, 0x3A3532, 0xA9683F, 0xCDBB95)


def ball(size, steps=8):
    a = np.linspace(-np.pi / 2, np.pi / 2, steps + 1)
    return [(size * max(0.0, np.cos(t)), size * np.sin(t)) for t in a]


class Walls:
    def __init__(self, room, seed=23):
        self.room, self.dice = room, np.random.default_rng(seed)

    # Small parts

    def slab(self, surface, tint, at, size, turn=0.0):
        """A box of which only the front, the top and both sides are there. Eight triangles, for books and keys."""
        x, y, z = np.array(size, float) / 2
        r = turned(z=turn)
        points, normals, faces = [], [], []
        for n, corners in (
            ((0, 0, 1), ((-x, -y, z), (x, -y, z), (x, y, z), (-x, y, z))),
            ((0, 1, 0), ((-x, y, z), (x, y, z), (x, y, -z), (-x, y, -z))),
            ((1, 0, 0), ((x, -y, z), (x, -y, -z), (x, y, -z), (x, y, z))),
            ((-1, 0, 0), ((-x, -y, -z), (-x, -y, z), (-x, y, z), (-x, y, -z))),
        ):
            faces.append(tuple(range(len(points), len(points) + 4)))
            points += corners
            normals += [n] * 4
        self.room.add(np.array(points) @ r.T + np.array(at, float), np.array(normals, float) @ r.T, faces, surface, tint, grain=1)

    def patch(self, x, y, z, colour, outline):
        """A flat piece of paper on a picture."""
        p = np.array([(x + a, y + b, z) for a, b in outline])
        p = np.vstack([p, p.mean(0)])
        n = len(outline)
        self.room.add(p, np.tile([0, 0, 1.0], (n + 1, 1)), [(i, (i + 1) % n, n) for i in range(n)], "plaster", colour)

    def ground(self, x, y, z, colour, foot, line):
        """Land on a picture: everything below a line that goes from left to right."""
        points = np.array([(x + a, y + b, z) for a, top in line for b in (foot, top)])
        faces = [(2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1) for i in range(len(line) - 1)]
        self.room.add(points, np.tile([0, 0, 1.0], (len(points), 1)), faces, "plaster", colour)

    def frame(self, x, y, wide, high, tint=DARK, paper=0xF2EAD8):
        for side in (-1, 1):
            self.room.box("oak", tint, (x + side * (wide / 2 + 0.045), y, 0.045), (0.09, high + 0.18, 0.07))
            self.room.box("oak", tint, (x, y + side * (high / 2 + 0.045), 0.045), (wide, 0.09, 0.07))
        self.room.sheet("plaster", paper, [(x + a * wide / 2, y + b * high / 2, 0.025) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))])

    def vase(self, tint, at, size=1.0):
        profile = [(0, 0), (0.07, 0), (0.115, 0.07), (0.12, 0.13), (0.07, 0.21), (0.045, 0.26), (0.06, 0.29), (0.045, 0.29), (0.035, 0.24)]
        self.room.lathe("stone", tint, at, profile, 16, size=(size,) * 3)

    def row(self, x0, x1, y, z, most, deep=0.26):
        """Books beside each other. The last one leans."""
        x = x0
        while x < x1 - 0.1:
            wide, high = self.dice.uniform(0.038, 0.085), most * self.dice.uniform(0.66, 1.0)
            last = x + wide > x1 - 0.19
            tip = 0.17 if last else 0.0
            tint = linear(COVERS[self.dice.integers(len(COVERS))]) * self.dice.uniform(1.1, 1.6)
            back = self.dice.uniform(0, 0.035)  # nobody pushes them in equally far
            self.slab("weave", tint, (x + wide / 2 + tip * high / 2, y + high / 2, z - back), (wide, high, deep), turn=tip and -tip)
            if not last and self.dice.random() < 0.55:  # a band of gold on the back of the book
                at = z - back + deep / 2 + 0.002
                for part in (0.8, 0.74) if self.dice.random() < 0.5 else (0.2,):
                    b = y + high * part
                    self.room.sheet("plaster", 0xC9A25A, [(x + 0.004, b, at), (x + wide - 0.004, b, at), (x + wide - 0.004, b + 0.014, at), (x + 0.004, b + 0.014, at)])
            x += wide + 0.003

    def pile(self, x, y, z, count):
        for i in range(count):
            wide, high = self.dice.uniform(0.34, 0.46), self.dice.uniform(0.045, 0.075)
            tint = linear(COVERS[self.dice.integers(len(COVERS))]) * self.dice.uniform(0.8, 1.15)
            self.room.box("weave", tint, (x + self.dice.uniform(-0.02, 0.02), y + high / 2, z), (wide, high, 0.27), edge=0.006, turn=(0, self.dice.uniform(-0.12, 0.12), 0))
            y += high

    def twigs(self, x, y, z, count=7, tall=0.6, tint=0xC0894A):
        for _ in range(count):
            way = np.array([self.dice.normal(0, 0.16), tall * self.dice.uniform(0.7, 1.0), self.dice.normal(0, 0.05)])
            t = np.linspace(0, 1, 4)[:, None]
            line = np.array([x, y, z]) + way * t + np.array([way[0] * 0.5, 0, 0]) * t**2
            self.room.tube("bark", 0x8C6A48, line, np.linspace(0.006, 0.003, 4), 3)
            for k in (2, 3):
                self.room.lathe("leaf", tint, line[k], ball(0.024, 4), 5)

    # The left wall

    def bookshelf(self, x0=0.05, bays=3, each=2.15):
        """Cupboards below, and open boards up to the top."""
        room, deep, top = self.room, 0.44, 5.2
        x1 = x0 + bays * each
        middle, wide = (x0 + x1) / 2, x1 - x0
        room.sheet("oak", 0x94663F, [(x0, 0.1, 0.03), (x1, 0.1, 0.03), (x1, top, 0.03), (x0, top, 0.03)])
        room.box("oak", WALNUT, (middle, 0.07, 0.23), (wide + 0.02, 0.14, 0.44), grain=0)
        room.box("oak", OAK, (middle, 1.2, 0.27), (wide + 0.12, 0.07, 0.54), grain=0, edge=0.02)
        room.box("oak", OAK, (middle, top + 0.05, 0.25), (wide + 0.12, 0.1, 0.5), grain=0, edge=0.02)
        room.box("oak", OAK, (middle, top + 0.15, 0.28), (wide + 0.22, 0.1, 0.56), grain=0, edge=0.04)
        for i in range(bays + 1):
            room.box("oak", OAK, (x0 + i * each, top / 2 + 0.07, 0.24), (0.07, top - 0.14, deep), grain=1)
        boards = (1.235, 2.2, 3.15, 4.1)
        for i in range(bays):
            a, b = x0 + i * each + 0.035, x0 + (i + 1) * each - 0.035
            for y in boards[1:]:
                room.box("oak", OAK, ((a + b) / 2, y - 0.025, 0.235), (b - a, 0.05, deep - 0.03), grain=0, edge=0.006)
            for side in (-1, 1):  # two doors below
                x, half = (a + b) / 2 + side * (b - a) / 4, (b - a) / 2 - 0.02
                room.box("oak", 0xB98556, (x, 0.655, 0.45), (half, 0.98, 0.04), grain=1, edge=0.008)
                room.box("oak", 0xA87649, (x, 0.655, 0.473), (half - 0.24, 0.72, 0.016), grain=1, edge=0.006)
                room.lathe("metal", BRASS, (x - side * (half / 2 - 0.07), 0.7, 0.495), ball(0.028, 6), 8)
        cells = lambda bay, row: (x0 + bay * each + 0.05, x0 + (bay + 1) * each - 0.05, boards[row] + 0.002)
        z = 0.28
        for bay in range(bays):
            for row in range(4):
                a, b, y = cells(bay, row)
                if (bay, row) == (1, 1):  # the small globe has this place for itself and a few books
                    self.row(a, a + 0.72, y, z, 0.6)
                    self.globe(a + 1.3, y, 0.28)
                elif (bay, row) == (0, 2):
                    self.row(a + 0.75, b, y, z, 0.64)
                    self.vase(0x8C4F3C, (a + 0.35, y, z), 1.8)
                elif (bay, row) == (2, 2):
                    self.row(a, a + 1.25, y, z, 0.62)
                    self.pile(a + 1.68, y, z, 4)
                elif (bay, row) == (2, 0):
                    self.pile(a + 0.36, y, z, 5)
                    self.row(a + 0.75, b, y, z, 0.6)
                elif (bay, row) == (1, 3):
                    self.row(a, a + 0.95, y, z, 0.6)
                    self.vase(0x3A6F73, (a + 1.25, y, z), 1.5)
                    self.vase(0xD8C9A4, (a + 1.68, y, z), 2.1)
                else:
                    self.row(a, b, y, z, 0.66)

    def globe(self, x, y, z):
        """The sea is a ball, and the land lies on it."""
        room, size = self.room, 0.23
        middle = np.array([x, y + 0.42, z])
        room.lathe("oak", WALNUT, (x, y, z), [(0, 0), (0.15, 0), (0.155, 0.03), (0.05, 0.06), (0.03, 0.15), (0, 0.15)], 16)
        a = np.linspace(-2.05, 1.1, 13)
        tip = turned(z=-0.41)
        room.tube("metal", BRASS, (np.stack([np.cos(a), np.sin(a), 0 * a], 1) * (size + 0.03)) @ tip.T + middle, 0.011, 6)
        rows, columns = 12, 24
        u, v = np.meshgrid(np.linspace(0, 2 * np.pi, columns + 1), np.linspace(-np.pi / 2, np.pi / 2, rows + 1))
        way = np.stack([np.cos(v) * np.cos(u), np.sin(v), -np.cos(v) * np.sin(u)], 2)
        rough = np.sin(way[..., 0] * 3.1 + 1) * np.cos(way[..., 1] * 2.7) + np.sin(way[..., 2] * 3.7 + way[..., 1] * 2.2) * 0.9
        flat = way.reshape(-1, 3) @ tip.T
        faces = [(r * (columns + 1) + k, r * (columns + 1) + k + 1, (r + 1) * (columns + 1) + k + 1, (r + 1) * (columns + 1) + k) for r in range(rows) for k in range(columns)]
        land = [rough.ravel()[list(face)].mean() > 0.45 for face in faces]
        for want, tint in ((False, 0x62B0CC), (True, 0xE0C47A)):
            chosen = [face for face, one in zip(faces, land) if one == want]
            room.add(flat * size + middle, flat, chosen, "stone", tint)

    # The right wall

    def piano(self, x=0.0):
        """An upright piano. Its lid is open."""
        room, wide, high = self.room, 2.15, 1.72
        body, side_ = 0.4, wide / 2
        room.box("oak", WALNUT, (x, 0.5, 0.04 + body / 2 - 0.02), (wide - 0.1, 0.86, body - 0.06), grain=0, edge=0.01)  # below the keys
        room.box("oak", 0x6B432B, (x, 0.52, 0.425), (wide - 0.4, 0.6, 0.012), grain=0, edge=0.005)
        room.box("oak", WALNUT, (x, 1.33, 0.04 + body / 2 - 0.02), (wide - 0.1, 0.7, body - 0.04), grain=0, edge=0.01)  # above them
        for side in (-1, 1):
            at = x + side * side_ * 0.47
            room.box("oak", 0x6B432B, (at, 1.33, 0.408), (wide * 0.38, 0.44, 0.012), grain=0, edge=0.005)
        room.box("oak", WALNUT, (x, high, 0.25), (wide + 0.1, 0.05, 0.5), grain=0, edge=0.018)  # the top
        room.box("oak", WALNUT, (x, 0.05, 0.24), (wide, 0.1, 0.46), grain=0, edge=0.015)
        for side in (-1, 1):
            at = x + side * side_
            room.box("oak", WALNUT, (at, 0.86, 0.23), (0.07, 1.68, 0.44), grain=1, edge=0.015)
            room.box("oak", WALNUT, (at, 0.97, 0.56), (0.09, 0.2, 0.42), grain=2, edge=0.03)  # the arms beside the keys
            room.lathe("oak", WALNUT, (at, 0.06, 0.68), [(0, 0), (0.05, 0), (0.055, 0.05), (0.03, 0.1), (0.045, 0.3), (0.058, 0.55), (0.035, 0.68), (0.055, 0.74), (0.055, 0.8), (0, 0.8)], 14)
            room.box("oak", WALNUT, (at, 0.05, 0.56), (0.08, 0.08, 0.36), grain=2, edge=0.015)
        room.box("oak", WALNUT, (x, 0.885, 0.57), (wide - 0.06, 0.07, 0.36), grain=0, edge=0.015)
        # The keys: white ones beside each other, and black ones in groups of two and three.
        count, start, end = 42, x - side_ + 0.09, x + side_ - 0.09
        each = (end - start) / count
        for i in range(count):
            self.slab("stone", 0xEFE8D8, (start + (i + 0.5) * each, 0.94, 0.605), (each - 0.004, 0.045, 0.25))
            if i % 7 not in (2, 6) and i < count - 1:
                self.slab("stone", 0x17130F, (start + (i + 1) * each, 0.97, 0.56), (each * 0.5, 0.04, 0.16))
        room.box("weave", 0x7C2F2B, (x, 0.965, 0.475), (end - start, 0.03, 0.02), edge=0.004)
        room.box("oak", WALNUT, (x, 1.06, 0.455), (end - start, 0.2, 0.025), grain=0, edge=0.01, turn=(-0.2, 0, 0))
        # A song on the stand.
        room.box("oak", WALNUT, (x, 1.175, 0.47), (0.95, 0.025, 0.07), grain=0, edge=0.006)
        for side in (-1, 1):
            a, b = x + side * 0.005, x + side * 0.27
            low, far = sorted((a, b))
            room.sheet("plaster", 0xF3EDDD, [(low, 1.19, 0.485), (far, 1.19, 0.485), (far, 1.56, 0.425), (low, 1.56, 0.425)])
            for line in range(6):
                t = 0.12 + line * 0.14
                y, z = 1.19 + 0.37 * t, 0.487 - 0.06 * t
                room.sheet("plaster", 0x6A625A, [(low + 0.03, y, z), (far - 0.03, y, z), (far - 0.03, y + 0.014, z - 0.002), (low + 0.03, y + 0.014, z - 0.002)])
        for i in (-1, 0, 1):  # the pedals
            room.box("metal", BRASS, (x + i * 0.11, 0.1, 0.52), (0.045, 0.02, 0.16), edge=0.008)
        # On the top: a cloth, a vase, and somebody's picture.
        top = high + 0.026
        room.box("weave", 0xE2D6BC, (x - 0.1, top + 0.003, 0.25), (1.1, 0.008, 0.36), edge=0.002)
        self.vase(0x6E8E8B, (x - 0.35, top + 0.006, 0.25), 1.25)
        self.twigs(x - 0.35, top + 0.35, 0.25, 8, 0.62, 0xB5533F)
        room.box("metal", BRASS, (x + 0.35, top + 0.16, 0.24), (0.24, 0.31, 0.02), edge=0.008, turn=(-0.18, 0, 0))
        room.box("plaster", 0x8FA3A0, (x + 0.35, top + 0.162, 0.252), (0.18, 0.25, 0.012), edge=0.003, turn=(-0.18, 0, 0))
        self.pile(x + 0.78, top, 0.24, 3)

    def piano_stool(self):
        room = self.room
        room.lathe("oak", WALNUT, (0, 0.05, 0), [(0, 0), (0.05, 0), (0.06, 0.08), (0.035, 0.2), (0.05, 0.34), (0.1, 0.42), (0.26, 0.45), (0.27, 0.49), (0, 0.49)], 20)
        room.cushion("weave", 0x7C2F2B, (0, 0.58, 0), (0.54, 0.13, 0.54), square=0.75, fine=(7, 20))
        for i in range(3):
            a = i * 2 * np.pi / 3 + 0.4
            way = np.array([np.sin(a), 0, np.cos(a)])
            room.tube("oak", WALNUT, [way * 0.04 + [0, 0.16, 0], way * 0.16 + [0, 0.11, 0], way * 0.27 + [0, 0.03, 0]], (0.03, 0.028, 0.024), 7)

    def mountains(self, x, y, size=1.25):
        """Blue mountains under a moon."""
        self.frame(x, y, 2.1 * size, 1.35 * size, paper=0xB9CCC9)
        circle = [(0.15 * size * np.cos(a), 0.15 * size * np.sin(a)) for a in np.linspace(0, 2 * np.pi, 25)[:-1]]
        self.patch(x + 0.55 * size, y + 0.34 * size, 0.027, 0xFBF1D2, circle)
        for z, tint, line in (
            (0.028, 0x8397B0, [(-1.05, -0.1), (-0.72, 0.16), (-0.4, -0.02), (0.05, 0.36), (0.45, 0.0), (0.7, 0.2), (1.05, -0.05)]),
            (0.030, 0x52678A, [(-1.05, -0.18), (-0.8, -0.3), (-0.35, 0.02), (0.25, -0.3), (0.62, -0.08), (1.05, -0.28)]),
            (0.032, 0x2E4038, [(-1.05, -0.48), (-0.6, -0.4), (-0.1, -0.5), (0.5, -0.38), (1.05, -0.45)]),
        ):
            self.ground(x, y, z, tint, -0.675 * size, [(a * size, b * size) for a, b in line])

    def flowers(self, x, y):
        """Three yellow flowers in a round vase."""
        self.frame(x, y, 1.2, 1.55)
        oval = lambda r, s, n=22: [(r * np.cos(a), s * np.sin(a)) for a in np.linspace(0, 2 * np.pi, n + 1)[:-1]]
        self.patch(x, y - 0.62, 0.027, 0xC9B48B, [(-0.6, -0.155), (0.6, -0.155), (0.6, 0.155), (-0.6, 0.155)])
        for a, b in ((-0.24, 0.2), (0.03, 0.4), (0.27, 0.16)):
            self.patch(x, y, 0.028, 0x46683F, [(-0.02, -0.2), (0.02, -0.2), (a + 0.015, b), (a - 0.015, b)])
            self.patch(x + a, y + b, 0.030, 0xDB9F33, oval(0.17, 0.17))
            self.patch(x + a, y + b, 0.031, 0x7A4A2C, oval(0.06, 0.06, 14))
        self.patch(x, y - 0.37, 0.029, 0x7D4560, oval(0.27, 0.27))

    # The front wall

    def door(self, x=0.0):
        room, half, high, paint = self.room, 1.0, 4.05, 0xF1EBDD
        for side in (-1, 1):
            room.box("plaster", paint, (x + side * (half + 0.11), high / 2, 0.06), (0.22, high, 0.12), edge=0.015)
        room.box("plaster", paint, (x, high + 0.12, 0.06), (2 * half + 0.44, 0.24, 0.12), edge=0.015)
        room.box("plaster", paint, (x, high + 0.27, 0.09), (2 * half + 0.6, 0.07, 0.2), edge=0.02)
        room.box("oak", 0xB07A4D, (x, high / 2 + 0.01, 0.035), (2 * half, high - 0.02, 0.05), grain=1, edge=0.006)
        # Frames around six deep fields.
        for a in (-half + 0.11, 0.0, half - 0.11):
            room.box("oak", 0xC48C5A, (x + a, high / 2 + 0.01, 0.075), (0.2, high - 0.02, 0.04), grain=1, edge=0.01)
        for b, thick in ((0.2, 0.36), (1.45, 0.24), (2.75, 0.2), (high - 0.11, 0.2)):
            for side in (-1, 1):
                room.box("oak", 0xC48C5A, (x + side * half * 0.495, b, 0.075), (half - 0.31, thick, 0.04), grain=0, edge=0.01)
        for low, top in ((0.38, 1.33), (1.57, 2.65), (2.85, high - 0.21)):
            for side in (-1, 1):
                room.box("oak", 0xBC8453, (x + side * half * 0.495, (low + top) / 2, 0.066), (half - 0.44, top - low - 0.13, 0.03), grain=1, edge=0.02)
        room.box("metal", BRASS, (x + half - 0.12, 1.62, 0.1), (0.09, 0.34, 0.012), edge=0.005)
        room.tube("metal", BRASS, [(x + half - 0.12, 1.68, 0.1), (x + half - 0.12, 1.68, 0.17), (x + half - 0.16, 1.68, 0.18), (x + half - 0.34, 1.67, 0.175)], 0.018, 8)
        for y in (0.5, 2.0, 3.6):
            room.tube("metal", BRASS, [(x - half + 0.005, y - 0.09, 0.1), (x - half + 0.005, y + 0.09, 0.1)], 0.02, 7)
        room.box("weave", 0x6B5A45, (x, 0.012, 0.44), (1.7, 0.024, 0.6), edge=0.008)  # a mat, flat on the floor

    def cabinet(self, x=6.6):
        """A low cabinet with an old radio, a bowl and a plant on it. The plant comes from `living.py`."""
        room, wide, deep, low, high = self.room, 3.9, 0.56, 0.3, 1.22
        middle = (low + high) / 2
        room.box("oak", OAK, (x, middle, 0.04 + deep / 2), (wide, high - low, deep), grain=0, edge=0.015)
        room.box("oak", 0xC9965F, (x, high + 0.025, 0.05 + deep / 2), (wide + 0.1, 0.05, deep + 0.06), grain=0, edge=0.018)
        for side in (-1, 1):
            for z in (0.12, 0.52):
                room.lathe("oak", DARK, (x + side * (wide / 2 - 0.16), 0, z), [(0, 0), (0.028, 0), (0.05, 0.31), (0, 0.31)], 10)
        each = (wide - 0.16) / 4
        for i in range(4):
            at = x - wide / 2 + 0.08 + (i + 0.5) * each
            room.box("oak", 0xC38F5A, (at, middle, 0.612), (each - 0.025, high - low - 0.1, 0.03), grain=1, edge=0.008)
            room.lathe("metal", BRASS, (at + (each / 2 - 0.09) * (1 if i % 2 == 0 else -1), middle + 0.08, 0.645), ball(0.026, 6), 8)
        top, z = high + 0.051, 0.33
        self.radio(x - 0.25, top, z)
        room.lathe("stone", 0xB65C3C, (x - 1.25, top, z), [(0, 0), (0.09, 0), (0.1, 0.02), (0.21, 0.1), (0.245, 0.16), (0.23, 0.16), (0.19, 0.1), (0, 0.04)], 24)
        for a, b, tint in ((-0.08, 0.02, 0xB8402F), (0.07, 0.05, 0xC9A03A), (0.0, -0.08, 0x8FA046)):
            room.lathe("leaf", tint, (x - 1.25 + a, top + 0.13, z + b), ball(0.075, 8), 12)
        self.pile(x + 0.72, top, z, 2)

    def radio(self, x, y, z):
        room = self.room
        room.box("oak", WALNUT, (x, y + 0.235, z), (0.78, 0.44, 0.3), grain=0, edge=0.05)
        room.box("weave", 0xCDB68A, (x - 0.13, y + 0.25, z + 0.148), (0.42, 0.3, 0.012), edge=0.005)
        for i in range(4):
            room.box("oak", WALNUT, (x - 0.13, y + 0.14 + i * 0.07, z + 0.157), (0.42, 0.014, 0.012), grain=0, edge=0.004)
        room.box("plaster", 0xF0D79A, (x + 0.23, y + 0.33, z + 0.15), (0.2, 0.1, 0.01), edge=0.004)
        for a in (0.17, 0.29):
            room.lathe("metal", BRASS, (x + a, y + 0.15, z + 0.148), [(0, 0), (0.038, 0), (0.034, 0.03), (0, 0.032)], 12, turn=(np.pi / 2, 0, 0))

    def clock(self, x, y):
        room, flat = self.room, (np.pi / 2, 0, 0)
        room.lathe("oak", WALNUT, (x, y, 0.0), [(0.44, 0.0), (0.53, 0.0), (0.545, 0.05), (0.5, 0.09), (0.455, 0.085), (0.44, 0.045)], 40, turn=flat)
        room.lathe("plaster", 0xF4ECD8, (x, y, 0.0), [(0.445, 0.04), (0, 0.045)], 40, turn=flat)
        for i in range(12):
            a = i * np.pi / 6
            long = 0.09 if i % 3 == 0 else 0.05
            way = np.array([np.sin(a), np.cos(a), 0])
            room.box("plaster", 0x2A221D, np.array([x, y, 0.047]) + way * (0.4 - long / 2), (0.018, long, 0.004), edge=0.001, turn=(0, 0, -a))
        for a, long, wide in ((-1.02, 0.24, 0.026), (0.92, 0.35, 0.018)):  # ten past ten
            way = np.array([np.sin(a), np.cos(a), 0])
            room.box("plaster", 0x2A221D, np.array([x, y, 0.054]) + way * long * 0.42, (wide, long, 0.005), edge=0.002, turn=(0, 0, -a))
        room.lathe("metal", BRASS, (x, y, 0.05), [(0, 0), (0.025, 0), (0.02, 0.014), (0, 0.016)], 12, turn=flat)

    # Standing free

    def side_table(self):
        room = self.room
        room.lathe("oak", OAK, (0, 0, 0), [(0, 0.74), (0.42, 0.74), (0.44, 0.755), (0.44, 0.775), (0.42, 0.79), (0, 0.79)], 32, grain=0)
        room.lathe("oak", DARK, (0, 0.1, 0), [(0.035, 0), (0.05, 0.1), (0.03, 0.25), (0.045, 0.45), (0.03, 0.56), (0.07, 0.64)], 14)
        for i in range(3):
            a = i * 2 * np.pi / 3 + 0.3
            way = np.array([np.sin(a), 0, np.cos(a)])
            room.tube("oak", DARK, [way * 0.02 + [0, 0.2, 0], way * 0.17 + [0, 0.13, 0], way * 0.31 + [0, 0.025, 0]], (0.03, 0.027, 0.022), 7)
        self.pile(-0.14, 0.79, 0.02, 3)
        room.lathe("stone", CREAM, (0.2, 0.79, 0.1), [(0, 0), (0.085, 0), (0.1, 0.012), (0.045, 0.01), (0.05, 0.03), (0.068, 0.07), (0.072, 0.13), (0.064, 0.13), (0.058, 0.07), (0, 0.05)], 20)
        a = np.linspace(-1.3, 1.3, 7)
        room.tube("stone", CREAM, np.stack([0.268 + 0.035 * np.cos(a), 0.88 + 0.035 * np.sin(a), 0.1 + 0 * a], 1), 0.008, 6)


assert TILE["weave"]  # the surfaces above are those of `shapes.py`
