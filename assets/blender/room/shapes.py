"""Shapes for a room. All measures are those of the stage: metres, +x is right, +y is up, +z comes towards the viewer.

Every shape knows its surface (a material), its tint, and the piece of furniture it belongs to."""

import numpy as np


def linear(colour):
    """A colour as the page writes it (0xe8503a), as amounts of light."""
    parts = np.array([colour >> 16, colour >> 8 & 255, colour & 255]) / 255
    return np.where(parts <= 0.04045, parts / 12.92, ((parts + 0.055) / 1.055) ** 2.4)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def turned(x=0.0, y=0.0, z=0.0):
    """Turns around x first, then around z, then around y."""
    c, s = np.cos, np.sin
    rx = np.array([[1, 0, 0], [0, c(x), -s(x)], [0, s(x), c(x)]])
    ry = np.array([[c(y), 0, s(y)], [0, 1, 0], [-s(y), 0, c(y)]])
    rz = np.array([[c(z), -s(z), 0], [s(z), c(z), 0], [0, 0, 1]])
    return ry @ rz @ rx


TILE = {"planks": 2.4, "oak": 1.1, "plaster": 2.2, "stone": 1.1, "weave": 0.42, "clay": 0.9, "leaf": 1.0, "metal": 1.0, "bark": 0.5, "carpet": 1.0, "ember": 1.0, "glow": 1.0}


class Room:
    def __init__(self, seed=3):
        self.random = np.random.default_rng(seed)
        self.points, self.normals, self.faces = [], [], []
        self.surface, self.tint, self.piece, self.uv, self.chart = [], [], [], [], []
        self.count = 0
        self.at, self.turn, self.now = np.zeros(3), np.eye(3), "room"

    def begin(self, piece, at=(0, 0, 0), turn=0.0):
        """What follows belongs to this piece, and is measured from there."""
        self.now, self.at, self.turn = piece, np.array(at, float), turned(y=turn)

    def add(self, points, normals, faces, surface, tint, grain=0, uv=None, chart=None):
        """`faces` have three or four corners. `grain` is the direction in which wood was cut: 0, 1 or 2 for x, y, z. `chart` lays a
        curved shape out flat, in metres, so that its light is one piece without seams."""
        points, normals = np.asarray(points, float), unit(np.asarray(normals, float))
        colour = linear(tint) if isinstance(tint, int) else np.asarray(tint, float)
        shift = self.random.random(2)
        for face in faces:
            p = points[list(face)]
            across = np.cross(p[1] - p[0], p[2] - p[0])
            if len(face) == 4:
                across = across + np.cross(p[2] - p[0], p[3] - p[0])
            if uv is None:
                away = int(np.argmax(np.abs(across)))
                first = grain if grain != away else (away + 1) % 3
                second = 3 - away - first
                place = p[:, [first, second]] / TILE[surface] + (shift if surface != "planks" else 0)
            else:
                place = np.asarray(uv)[list(face)]
            self.uv.append(place)
            flat = chart is not None and not np.isnan(np.asarray(chart)[list(face)]).any()
            self.chart.append(np.asarray(chart)[list(face)] if flat else None)
            self.faces.append([i + self.count for i in face])
            self.surface.append(surface)
            self.tint.append(colour)
            self.piece.append(self.now)
        self.points.append(points @ self.turn.T + self.at)
        self.normals.append(normals @ self.turn.T)
        self.count += len(points)

    def box(self, surface, tint, at, size, edge=0.012, turn=(0, 0, 0), grain=None):
        """A box whose edges are broken a little, so that they catch the light."""
        half = np.array(size, float) / 2
        edge = min(edge, half.min() * 0.8)
        points, normals, corner = [], [], {}
        for axis in range(3):
            for side in (-1, 1):
                for a in (-1, 1):
                    for b in (-1, 1):
                        p, n, signs = np.zeros(3), np.zeros(3), [0, 0, 0]
                        u, v = (axis + 1) % 3, (axis + 2) % 3
                        p[axis], p[u], p[v], n[axis] = side * half[axis], a * (half[u] - edge), b * (half[v] - edge), side
                        signs[axis], signs[u], signs[v] = side, a, b
                        corner[axis, tuple(signs)] = len(points)
                        points.append(p)
                        normals.append(n)
        faces = []

        def face(*ids):
            p = np.array([points[i] for i in ids])
            if np.dot(np.cross(p[1] - p[0], p[2] - p[0]), p.mean(0)) < 0:
                ids = ids[::-1]
            faces.append(ids)

        for axis in range(3):
            u, v = (axis + 1) % 3, (axis + 2) % 3
            for side in (-1, 1):
                ids = []
                for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                    s = [0, 0, 0]
                    s[axis], s[u], s[v] = side, a, b
                    ids.append(corner[axis, tuple(s)])
                face(*ids)
            for a in (-1, 1):  # the strips along this axis
                for b in (-1, 1):
                    ends = []
                    for c in (-1, 1):
                        s = [0, 0, 0]
                        s[axis], s[u], s[v] = c, a, b
                        ends.append((corner[u, tuple(s)], corner[v, tuple(s)]))
                    face(ends[0][0], ends[1][0], ends[1][1], ends[0][1])
        for a in (-1, 1):
            for b in (-1, 1):
                for c in (-1, 1):
                    face(*(corner[axis, (a, b, c)] for axis in range(3)))
        r = turned(*turn)
        grain = int(np.argmax(half)) if grain is None else grain
        # The pattern of the surface goes with the box, also when it is tipped.
        self._turned(points, normals, faces, surface, tint, grain, r, at)

    def _turned(self, points, normals, faces, surface, tint, grain, r, at, chart=None):
        before = len(self.points)
        self.add(points, normals, faces, surface, tint, grain, chart=chart)
        local = np.asarray(points, float) @ r.T + np.array(at, float)
        self.points[before] = local @ self.turn.T + self.at
        self.normals[before] = unit(np.asarray(normals, float)) @ r.T @ self.turn.T

    def sheet(self, surface, tint, corners, uv=None, grain=0):
        """A flat square, seen from the side from which its corners go against the clock."""
        c = np.array(corners, float)
        n = np.cross(c[1] - c[0], c[2] - c[0])
        self.add(c, np.repeat(n[None], 4, 0), [(0, 1, 2, 3)], surface, tint, grain, uv)

    def lathe(self, surface, tint, at, profile, sides=24, size=(1, 1, 1), turn=(0, 0, 0), grain=1, uv=None):
        """Turned around the y axis. `profile` is a list of (radius, height) from below. Sharp corners stay sharp."""
        profile = np.array(profile, float)
        steps = np.diff(profile, axis=0)
        across = unit(np.stack([steps[:, 1], -steps[:, 0]], 1))
        size = np.array(size, float)
        angle = np.arange(sides + 1) / sides * 2 * np.pi
        circle = np.stack([np.sin(angle), np.cos(angle)], 1)
        points, normals, faces, chart = [], [], [], []
        for i in range(len(steps)):
            wide, long = profile[i : i + 2, 0].max(), np.linalg.norm(steps[i])
            steep = abs(steps[i][1]) * max(size) > 0.4 * abs(steps[i][0])  # a flat ring is laid out by Blender
            for end in (0, 1):
                n = across[i]
                other = i + (1 if end else -1)
                if 0 <= other < len(steps) and across[i] @ across[other] > 0.75:
                    n = unit(across[i] + across[other])
                r, y = profile[i + end]
                points.append(np.stack([circle[:, 0] * r, np.full(sides + 1, y), circle[:, 1] * r], 1))
                normals.append(np.stack([circle[:, 0] * n[0], np.full(sides + 1, n[1]), circle[:, 1] * n[0]], 1))
                chart.append(np.stack([angle * wide, np.full(sides + 1, end * long)], 1) if steep else np.full((sides + 1, 2), np.nan))
            a, b = 2 * i * (sides + 1), (2 * i + 1) * (sides + 1)
            for k in range(sides):
                low, high = profile[i, 0] < 1e-6, profile[i + 1, 0] < 1e-6
                if low:
                    faces.append((a, b + k + 1, b + k))  # one middle for all, so that the light gets one piece
                elif high:
                    faces.append((a + k, a + k + 1, b))
                else:
                    faces.append((a + k, a + k + 1, b + k + 1, b + k))
        points, normals = np.vstack(points) * size, np.vstack(normals) / size
        if uv is not None:
            uv = uv(points)
            self.add(points @ turned(*turn).T + np.array(at, float), normals @ turned(*turn).T, faces, surface, tint, grain, uv, np.vstack(chart))
        else:
            self._turned(points, normals, faces, surface, tint, grain, turned(*turn), at, np.vstack(chart))

    def tube(self, surface, tint, line, thick, sides=8, bumps=0.0):
        """A round line. `thick` is one number, or one for each point."""
        line = np.array(line, float)
        thick = np.broadcast_to(np.array(thick, float), len(line))
        along = unit(np.gradient(line, axis=0))
        first = unit(np.cross(along[0], [0.3, 1, 0.2]))
        points, normals = [], []
        angle = np.arange(sides + 1) / sides * 2 * np.pi
        rough = 1 + bumps * self.random.standard_normal((len(line), sides))
        rough = np.hstack([rough, rough[:, :1]])
        for i, (p, t) in enumerate(zip(line, along)):
            first = unit(first - t * (first @ t))
            second = np.cross(t, first)
            way = np.cos(angle)[:, None] * first + np.sin(angle)[:, None] * second
            points.append(p + way * (thick[i] * rough[i])[:, None])
            normals.append(way)
        n = sides + 1
        faces = [(i * n + k, i * n + k + 1, (i + 1) * n + k + 1, (i + 1) * n + k) for i in range(len(line) - 1) for k in range(sides)]
        length = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
        uv = np.array([(length[i] / TILE[surface], k / sides * 2 * np.pi * thick.max() / TILE[surface]) for i in range(len(line)) for k in range(n)])
        chart = np.array([(k / sides * 2 * np.pi * thick.max(), length[i]) for i in range(len(line)) for k in range(n)])
        points, normals = np.vstack(points), np.vstack(normals)
        # Both ends are closed.
        for end, t in ((0, -along[0]), (len(line) - 1, along[-1])):
            ring = points[end * n : end * n + sides]
            base = len(points)
            points = np.vstack([points, ring, line[end]])
            normals = np.vstack([normals, np.repeat(t[None], sides + 1, 0)])
            flat = np.stack([np.cos(angle[:-1]), np.sin(angle[:-1])], 1) * 0.06
            uv = np.vstack([uv, flat, [[0, 0]]])
            chart = np.vstack([chart, np.full((sides + 1, 2), np.nan)])
            for k in range(sides):
                one = (base + k, base + (k + 1) % sides, base + sides)
                faces.append(one if end else one[::-1])
        self.add(points, normals, faces, surface, tint, uv=uv, chart=chart)

    def grid(self, surface, tint, place, rows, columns, grain=0, closed=False):
        """A soft surface: `place(u, v)` says where each point is, with u and v from 0 to 1."""
        u, v = np.meshgrid(np.linspace(0, 1, columns + 1), np.linspace(0, 1, rows + 1))
        e = 1e-3
        p = place(u.ravel(), v.ravel())
        du = place(u.ravel() + e, v.ravel()) - place(u.ravel() - e, v.ravel())
        dv = place(u.ravel(), v.ravel() + e) - place(u.ravel(), v.ravel() - e)
        n = np.cross(du, dv)
        c = columns + 1
        for row, beside in ((0, 1), (rows, rows - 1)):  # where a round shape closes, all points are one
            flat = np.linalg.norm(n[row * c : row * c + c], axis=1) < 1e-12
            n[row * c : row * c + c][flat] = unit(n[beside * c : beside * c + c]).mean(0)
        n = unit(n)
        faces = [(r * c + k, r * c + k + 1, (r + 1) * c + k + 1, (r + 1) * c + k) for r in range(rows) for k in range(columns)]
        net = p.reshape(rows + 1, c, 3)
        across = np.linalg.norm(np.diff(net, axis=1), axis=2).max(0)
        along = np.linalg.norm(np.diff(net, axis=0), axis=2).mean(1)
        x, y = np.concatenate([[0], np.cumsum(across)]), np.concatenate([[0], np.cumsum(along)])
        chart = np.stack([np.tile(x, rows + 1), np.repeat(y, c)], 1)
        self.add(p, n, faces, surface, tint, grain, chart=chart)

    def cushion(self, surface, tint, at, size, turn=(0, 0, 0), square=0.35, fine=(10, 20)):
        """Soft and full, between a ball and a box."""
        half = np.array(size, float) / 2
        r = turned(*turn)
        power = lambda x: np.sign(x) * np.abs(x) ** square

        def place(u, v):
            a, b = u * 2 * np.pi, np.clip(v, 0, 1) * np.pi - np.pi / 2
            flat = np.stack([power(np.maximum(np.cos(b), 0)) * power(np.cos(a)), power(np.sin(b)), -power(np.maximum(np.cos(b), 0)) * power(np.sin(a))], 1)
            # Fuller in the middle than at the edges.
            full = 0.72 + 0.28 * (1 - flat[:, 0] ** 2) * (1 - flat[:, 2] ** 2)
            flat[:, 1] *= full
            return (flat * half) @ r.T + np.array(at, float)

        self.grid(surface, tint, place, *fine)
