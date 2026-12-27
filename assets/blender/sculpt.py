"""Soft shapes that melt into each other, and the surface around them.

A shape is a function: it takes points and says how far each is from the surface, less than 0 inside. So two
shapes can be joined with a round seam, which simple balls and cones cannot do.

All measures are those of the stage: metres, +x is the creature's left side, +y is up, +z is where it looks.
"""

import numpy as np


def ball(at, size):
    at, size = np.array(at, float), np.broadcast_to(np.array(size, float), 3)

    def field(p):
        q = p - at
        near = np.linalg.norm(q / size, axis=1)
        slope = np.linalg.norm(q / size**2, axis=1)
        return np.where(slope > 1e-9, near * (near - 1) / np.maximum(slope, 1e-9), -size.min())

    return field


def smooth_line(points, steps=6, closed=False):
    """A curve through all the points. The rows may have more than three numbers, such as a thickness."""
    p = np.array(points, float)
    if closed:
        around = [np.roll(p, 1, 0), p, np.roll(p, -1, 0), np.roll(p, -2, 0)]
    else:
        p = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
        around = [p[:-3], p[1:-2], p[2:-1], p[3:]]
    a, b, c, d = (x[:, None] for x in around)
    t = np.linspace(0, 1, steps, endpoint=False)[None, :, None]
    curve = 0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3)
    curve = curve.reshape(-1, p.shape[1])
    return curve if closed else np.vstack([curve, p[-2]])


def limb(*points):
    """A round line whose thickness changes: horns, arms, tufts of hair. Each point is (x, y, z, thickness)."""
    line = smooth_line(points)

    def field(p):
        best = np.full(len(p), np.inf)
        for a, b in zip(line[:-1], line[1:]):
            along = b[:3] - a[:3]
            part = np.clip((p - a[:3]) @ along / max(along @ along, 1e-12), 0, 1)
            away = np.linalg.norm(p - a[:3] - part[:, None] * along, axis=1)
            best = np.minimum(best, away - a[3] - part * (b[3] - a[3]))
        return best

    return field


def ring(at, wide, thick):
    at = np.array(at, float)

    def field(p):
        q = p - at
        return np.hypot(np.hypot(q[:, 0], q[:, 1]) - wide, q[:, 2]) - thick

    return field


def outline(points, steps=6):
    """A flat shape in x and y, with a smooth edge through these points."""
    line = smooth_line(points, steps, closed=True)

    def field(p):
        x, y = p[:, 0], p[:, 1]
        best, inside = np.full(len(p), np.inf), np.zeros(len(p), bool)
        for a, b in zip(line, np.roll(line, -1, 0)):
            along = b - a
            part = np.clip(((x - a[0]) * along[0] + (y - a[1]) * along[1]) / max(along @ along, 1e-12), 0, 1)
            best = np.minimum(best, np.hypot(x - a[0] - part * along[0], y - a[1] - part * along[1]))
            crosses = (a[1] > y) != (b[1] > y)
            inside ^= crosses & (x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1] + 1e-12) + a[0])
        return np.where(inside, -best, best)

    return field


def moved(shape, at, turn=(0, 0, 0)):
    """The same shape at another place, turned around x, then y, then z."""
    at, turned = np.array(at, float), np.eye(3)
    for axis, angle in enumerate(turn):
        s, c, one = np.sin(angle), np.cos(angle), np.eye(3)
        i, j = (axis + 1) % 3, (axis + 2) % 3
        one[i, i] = one[j, j] = c
        one[j, i], one[i, j] = s, -s
        turned = one @ turned
    return lambda p: shape((p - at) @ turned)


def mirrored(shape):
    return lambda p: shape(p * np.array([-1.0, 1.0, 1.0]))


def flattened(shape, axis, middle, much):
    """Pressed flat in one direction. `much` is 1 for no change, and 0.5 for half as thick."""

    def field(p):
        q = p.copy()
        q[:, axis] = middle + (q[:, axis] - middle) / much
        return shape(q) * much

    return field


def both(*shapes):
    return lambda p: np.min([shape(p) for shape in shapes], axis=0)


def melted(soft, *shapes):
    """Joined with a round seam. `soft` is how wide the seam is; it can also be a function of the points."""

    def field(p):
        wide = np.maximum(soft(p) if callable(soft) else soft, 1e-6)
        result = shapes[0](p)
        for shape in shapes[1:]:
            other = shape(p)
            seam = np.maximum(wide - np.abs(result - other), 0) / wide
            result = np.minimum(result, other) - seam**3 * wide / 6
        return result

    return field


def without(shape, hole, soft=0.02):
    inside = melted(soft, lambda p: -shape(p), hole)
    return lambda p: -inside(p)


def slope(shape, p, step=1e-4):
    """The direction in which the distance grows. On the surface, that is straight away from it."""
    steps = np.eye(3) * step
    return np.stack([(shape(p + one) - shape(p - one)) / (2 * step) for one in steps], axis=1)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=1, keepdims=True), 1e-9)


def onto(shape, p, longest):
    """Moves points to the surface, but none of them far."""
    start = p
    for _ in range(4):
        way = slope(shape, p)
        p = p - (shape(p) / np.maximum((way**2).sum(1), 0.05))[:, None] * way
        move = p - start
        far = np.linalg.norm(move, axis=1, keepdims=True)
        p = start + move * np.minimum(1, longest / np.maximum(far, 1e-9))
    return p


def surface(shape, low, high, grain):
    """The surface of a shape as triangles: one point in each small box that the surface goes through."""
    low, grain = np.array(low, float), np.broadcast_to(np.array(grain, float), 3)
    count = np.ceil((np.array(high) - low) / grain).astype(int) + 1
    axes = [low[i] + grain[i] * np.arange(count[i]) for i in range(3)]
    values = shape(np.stack(np.meshgrid(*axes, indexing="ij"), axis=-1).reshape(-1, 3)).reshape(count)
    values = np.where(values == 0, 1e-9, values)
    for axis in range(3):
        for side in (0, -1):
            assert np.take(values, side, axis).min() > 0, f"the shape is cut off at axis {axis}, side {side}"

    cells = count - 1
    total, crossed = np.zeros((*cells, 3)), np.zeros(cells)
    corner = lambda at: values[tuple(slice(o, o + n) for o, n in zip(at, cells))]
    for axis in range(3):
        others = [i for i in range(3) if i != axis]
        for one in (0, 1):
            for two in (0, 1):
                at = [0, 0, 0]
                at[others[0]], at[others[1]] = one, two
                a = corner(at)
                b = corner([o + (i == axis) for i, o in enumerate(at)])
                hit = (a < 0) != (b < 0)
                part = np.where(hit, a / np.where(hit, a - b, 1), 0)
                point = np.broadcast_to(np.array(at, float), (*cells, 3)).copy()
                point[..., axis] += part
                total += point * hit[..., None]
                crossed += hit
    used = crossed > 0
    number = np.full(cells, -1)
    number[used] = np.arange(used.sum())
    corners = np.argwhere(used)
    points = low + (corners + total[used] / crossed[used][:, None]) * grain

    quads = []
    for axis in range(3):
        u, v = (axis + 1) % 3, (axis + 2) % 3
        before = np.take(values, range(0, count[axis] - 1), axis)
        after = np.take(values, range(1, count[axis]), axis)
        at = np.argwhere((before < 0) != (after < 0))
        inside = before[tuple(at.T)] < 0
        square = []
        for du, dv in ((1, 1), (0, 1), (0, 0), (1, 0)):
            cell = at.copy()
            cell[:, u] -= du
            cell[:, v] -= dv
            square.append(number[tuple(cell.T)])
        square = np.stack(square, axis=1)
        quads.append(np.where(inside[:, None], square, square[:, ::-1]))
    quads = np.vstack(quads)
    points = onto(shape, points, grain.mean() * 0.7)

    # Of the two ways to halve a square, the one along the shorter line follows the surface better.
    p = points[quads]
    first = np.linalg.norm(p[:, 0] - p[:, 2], axis=1) <= np.linalg.norm(p[:, 1] - p[:, 3], axis=1)
    one, two = quads[first], quads[~first]
    return points, np.vstack([one[:, [0, 1, 2]], one[:, [0, 2, 3]], two[:, [0, 1, 3]], two[:, [1, 2, 3]]])


def to_border(shape, area, p, longest):
    """Moves points along the surface to the border of an area."""
    for _ in range(4):
        way, away = slope(area, p), unit(slope(shape, p))
        way = way - (way * away).sum(1, keepdims=True) * away
        step = -(area(p) / np.maximum((way**2).sum(1), 0.05))[:, None] * way
        p = p + step * np.minimum(1, longest / np.maximum(np.linalg.norm(step, axis=1, keepdims=True), 1e-9))
        p = onto(shape, p, longest)
    return p


def cut(shape, points, faces, colours, area, colour, grain):
    """Gives a colour to the part of the surface inside `area`. Triangles are cut along its border, so that the
    border is a clean line and not a row of teeth."""
    side = area(points)
    way = slope(area, points)
    side = side / np.maximum(np.linalg.norm(way, axis=1), 0.2)
    near = np.abs(side) < grain * 0.2
    side[near] = 0
    if near.any():
        points = points.copy()
        points[near] = to_border(shape, area, points[near], grain * 0.25)
    middle, new = {}, []

    def between(a, b):
        key = (min(a, b), max(a, b))
        if key not in middle:
            part = side[a] / (side[a] - side[b])
            middle[key] = len(points) + len(new)
            new.append(points[a] + part * (points[b] - points[a]))
        return middle[key]

    result, painted = [], []
    for face, old in zip(faces.tolist(), colours.tolist()):
        s = side[face]
        if (s <= 0).all() or (s >= 0).all():
            result.append(face)
            painted.append(colour if s.min() < 0 else old)
            continue
        # Turn it until the corner that is alone on its side comes first.
        while not (s[0] * s[1] <= 0 and s[0] * s[2] <= 0 and s[0] != 0 and (s[1] * s[2] > 0 or s[1] == 0)):
            face, s = face[1:] + face[:1], np.roll(s, -1)
        a, b, c = face
        alone, rest = (colour, old) if s[0] < 0 else (old, colour)
        if s[1] == 0:  # the border goes through this corner
            ac = between(a, c)
            result += [[a, b, ac], [b, c, ac]]
            painted += [alone, rest]
        else:
            ab, ac = between(a, b), between(a, c)
            result += [[a, ab, ac], [ab, b, c], [ab, c, ac]]
            painted += [alone, rest, rest]
    if new:
        points = np.vstack([points, to_border(shape, area, np.array(new), grain * 0.25)])
    return rounder(shape, points, result, painted, area, grain)


def rounder(shape, points, faces, colours, area, grain):
    """Puts one more point into every piece of the border, so that a curve does not look like a chain of lines."""
    on = np.abs(area(points)) / np.maximum(np.linalg.norm(slope(area, points), axis=1), 0.2) < grain * 0.13
    sides = {}
    for i, face in enumerate(faces):
        for a, b in zip(face, face[1:] + face[:1]):
            if on[a] and on[b]:
                sides.setdefault((min(a, b), max(a, b)), []).append(i)
    border = [edge for edge, both in sides.items() if len(both) == 2 and colours[both[0]] != colours[both[1]]]
    if not border:
        return points, np.array(faces), np.array(colours)
    middle = to_border(shape, area, points[np.array(border)].mean(axis=1), grain * 0.35)
    halves = {}
    for number, edge in enumerate(border, len(points)):
        for i in sides[edge]:
            # The triangle may have been halved already, on another side.
            for j in [i, *halves.get(i, [])]:
                face = faces[j]
                if edge[0] in face and edge[1] in face:
                    while {face[0], face[1]} != set(edge):
                        face = face[1:] + face[:1]
                    faces[j] = [face[0], number, face[2]]
                    faces.append([number, face[1], face[2]])
                    colours.append(colours[j])
                    halves.setdefault(i, []).append(len(faces) - 1)
                    break
    return np.vstack([points, middle]), np.array(faces), np.array(colours)


def plate(flat, thick, colour, areas, low, high, grain):
    """A flat shape made solid, with a round edge: wings, leaves and the like. `surface` would need far more triangles
    for a clean outline. `areas` are parts of `flat` with another colour. Gives points, triangles and colours."""
    x, y = (np.arange(a, b + grain, grain) for a, b in zip(low, high))
    columns, rows = len(x), len(y)
    points = np.stack([*(one.ravel() for one in np.meshgrid(x, y)), np.zeros(columns * rows)], axis=1)
    first = (np.arange(rows - 1)[:, None] * columns + np.arange(columns - 1)).ravel()
    odd = (np.arange(rows - 1)[:, None] + np.arange(columns - 1)).ravel() % 2 == 1  # halves the squares in both ways
    a, b, c, d = first, first + 1, first + columns + 1, first + columns
    faces = np.vstack([np.where(odd[:, None], np.stack([a, b, d], 1), np.stack([a, b, c], 1)), np.where(odd[:, None], np.stack([b, c, d], 1), np.stack([a, c, d], 1))])
    outside, ground = -1, lambda p: p[:, 2]
    colours = np.full(len(faces), outside)
    half = thick / 2
    # The second line is where the edge begins to be round.
    for area, other in [(flat, colour), (lambda p: flat(p) + half, colour), *areas]:
        points, faces, colours = cut(ground, points, faces, colours, area, other, grain)
    faces, colours = faces[colours != outside], colours[colours != outside]
    used, faces = np.unique(faces, return_inverse=True)
    points, faces = points[used], faces.reshape(-1, 3)

    edges = np.sort(np.vstack([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), axis=1)
    pairs, times = np.unique(edges, axis=0, return_counts=True)
    rim = np.zeros(len(points), bool)
    rim[pairs[times == 1].ravel()] = True
    deep = np.clip(-flat(points) / half, 0, 1)
    high = np.where(rim, 0, half * np.maximum(np.sqrt(1 - (1 - deep) ** 2), 0.3))
    # The back is the front once more, and both share the points of the rim.
    back = np.where(rim, np.arange(len(points)), len(points) + np.cumsum(~rim) - 1)
    front = points + np.stack([0 * high, 0 * high, high], axis=1)
    behind = (points - np.stack([0 * high, 0 * high, high], axis=1))[~rim]
    return np.vstack([front, behind]), np.vstack([faces, back[faces][:, ::-1]]), np.concatenate([colours, colours])


def solid(corners, edge=0.012):
    """Stone, ice and bolts: the flat sides around these corners, each a little smaller, with narrow strips between
    them. So the sides look flat and the edges sharp, but the surface has no gaps. Gives points and triangles."""
    points, faces = hull(np.array(corners, float))
    p = points[faces]
    away = unit(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]))
    sides = []
    for one in away:
        if not any(one @ other > 0.9999 for other in sides):
            sides.append(one)
    smaller = []
    for one in sides:
        flat = points[np.unique(faces[away @ one > 0.9999])]
        middle = flat.mean(axis=0)
        order = np.argsort(np.arctan2((flat - middle) @ np.cross(one, flat[0] - middle), (flat - middle) @ (flat[0] - middle)))
        flat = flat[order]
        along = np.roll(flat, -1, 0) - flat
        near = np.linalg.norm(np.cross(middle - flat, along), axis=1) / np.linalg.norm(along, axis=1)
        smaller.append(middle + (flat - middle) * (1 - min(edge / near.min(), 0.5)))
    return hull(np.vstack(smaller))


def hull(points):
    """The smallest shape without dents around some points."""
    import bmesh

    mesh = bmesh.new()
    for one in points:
        mesh.verts.new(one)
    found = bmesh.ops.convex_hull(mesh, input=mesh.verts)
    unused = {one for one in found["geom_interior"] + found["geom_unused"] if isinstance(one, bmesh.types.BMVert)}
    for one in unused:
        mesh.verts.remove(one)
    bmesh.ops.triangulate(mesh, faces=mesh.faces)
    mesh.verts.index_update()
    points = np.array([one.co[:] for one in mesh.verts])
    faces = np.array([[one.index for one in face.verts] for face in mesh.faces])
    mesh.free()
    p = points[faces]
    outwards = (np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]) * (p.mean(axis=1) - points.mean(axis=0))).sum(axis=1)
    return points, np.where(outwards[:, None] > 0, faces, faces[:, ::-1])


def crystal(foot, tip, wide, sides=6, shoulder=0.7, deep=1.0):
    """The corners of a stone that ends in a point. `shoulder` is where the point begins, and `deep` presses it flat."""
    foot, tip = np.array(foot, float), np.array(tip, float)
    up = unit((tip - foot)[None])[0]
    side = unit(np.cross(up, [0, 0, 1.0])[None])[0]
    front = np.cross(side, up)
    around = [(np.cos(a) * side + np.sin(a) * front * deep) * wide for a in (np.arange(sides) + 0.5) / sides * 2 * np.pi]
    low = [foot + 0.75 * one for one in around]
    return low + [foot + shoulder * (tip - foot) + one for one in around] + [tip]


def bar(back, front, wide, sides=6):
    """The corners of a bolt or a coin."""
    back, front = np.array(back, float), np.array(front, float)
    way = unit((front - back)[None])[0]
    side = unit(np.cross(way, [0, 1.0, 0] if abs(way[1]) < 0.9 else [0, 0, 1.0])[None])[0]
    other = np.cross(way, side)
    around = [(np.cos(a) * side + np.sin(a) * other) * wide for a in np.arange(sides) / sides * 2 * np.pi]
    return [end + one for end in (back, front) for one in around]


def tube(points, thick, closed=False, around=8, steps=6):
    """A wire. `surface` would need far more triangles for one so thin. Gives points, directions and triangles."""
    line = smooth_line(points, steps, closed)
    way = unit(np.roll(line, -1, 0) - np.roll(line, 1, 0) if closed else np.gradient(line, axis=0))
    side = np.cross(way[0], [0.0, 0, 1] if abs(way[0][2]) < 0.9 else [0, 1.0, 0])
    sides = []
    for one in way:  # carried along, so that the wire is not twisted
        side = side - (side @ one) * one
        side = side / np.linalg.norm(side)
        sides.append(side)
    sides = np.array(sides)
    if closed:  # what is missing for a full turn is spread over the whole line
        last = sides[-1] - (sides[-1] @ way[0]) * way[0]
        missing = np.arctan2(np.cross(last, sides[0]) @ way[0], last @ sides[0])
        turn = (np.arange(len(line)) / len(line) * missing)[:, None]
        sides = np.cos(turn) * sides + np.sin(turn) * np.cross(way, sides)
    # Each ring: its place on the line, how far it moved towards an end, and how wide it is.
    rings = [(i, 0.0, 1.0) for i in range(len(line))]
    if not closed:  # round ends
        cap = [(np.sin(a), np.cos(a)) for a in (1.35, 0.75)]
        rings = [(0, -up, much) for up, much in cap] + rings + [(len(line) - 1, up, much) for up, much in cap[::-1]]
    angle = np.arange(around) / around * 2 * np.pi
    result, normals = [], []
    for i, up, much in rings:
        out = np.cos(angle)[:, None] * sides[i] + np.sin(angle)[:, None] * np.cross(way[i], sides[i])
        result.append(line[i] + (out * much + way[i] * up) * thick)
        normals.append(out * much + way[i] * up)
    count = len(rings)
    faces = []
    for i in range(count if closed else count - 1):
        j = (i + 1) % count
        for k in range(around):
            m = (k + 1) % around
            a, b, c, d = i * around + k, i * around + m, j * around + m, j * around + k
            faces += [[a, b, c], [a, c, d]]
    if not closed:
        end = (count - 1) * around
        faces += [[0, k + 1, k] for k in range(1, around - 1)] + [[end, end + k, end + k + 1] for k in range(1, around - 1)]
    return np.vstack(result), unit(np.vstack(normals)), np.array(faces)


def round_normals(points, faces):
    """For each point, the middle of the directions of its triangles."""
    p = points[faces]
    away = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    normals = np.zeros_like(points)
    for corner in range(3):
        np.add.at(normals, faces[:, corner], away)
    return unit(normals)


def box(side, near, far, bottom, top, back, front):
    """The space around something on one side of the creature."""
    left, right = sorted((side * near, side * far))
    return (left, bottom, back), (right, top, front)
