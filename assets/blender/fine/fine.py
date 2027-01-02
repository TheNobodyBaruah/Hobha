"""What the finer characters of the realistic look share (STG-16): more kinds of surfaces, colours that go softly into each
other, dirt where things meet, round eyes, paws, and rivets. The bones are those of the drawn characters (`figure.py`), so
Hobha moves both in the same way."""

import sys
from pathlib import Path

import bpy
import numpy as np

here = Path(__file__).resolve().parent
sys.path[:0] = [str(here), str(here.parent)]
from figure import Figure, linear  # noqa: E402
from sculpt import ball, crystal, flattened, limb, melted, moved, plate, round_normals, slope, smooth_line, surface  # noqa: E402

# The kinds of surfaces. Hobha has a recipe for each of them in `ui/src/stage/real/skins.ts`.
KINDS = ("skin", "steel", "glass", "rubber", "wet", "fin", "water", "rock", "crystal", "velvet", "ice", "horn", "hide", "hair", "cloth", "wing", "mist", "glow", "eyes", "mouth")
# How dark the deepest corners are, and their tint.
WORN = (0.16, (1.0, 0.94, 0.86))
DIRT = {
    "skin": WORN, "steel": WORN, "rubber": WORN, "horn": WORN,
    "wet": (0.34, (0.86, 0.94, 1.0)), "fin": (0.6, (0.9, 0.96, 1.0)),
    "rock": (0.2, (1.0, 0.92, 0.84)), "velvet": (0.42, (0.9, 0.95, 1.0)),
    "hide": (0.5, (1.0, 0.82, 0.72)), "hair": (0.3, WORN[1]), "cloth": (0.3, (0.94, 0.96, 1.0)), "wing": (0.6, (1.0, 0.9, 0.92)),
}  # fmt: skip


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def grown(shape, much):
    return lambda p: shape(p) - much


def cut_out(shape, *fields):
    """What is in all of them, with slightly round edges."""
    return lambda p: -melted(0.012, *[(lambda q, f=f: -f(q)) for f in (shape, *fields)])(p)


def onto(shape, start, way):
    """Goes along `way` until it touches the shape."""
    p, way = np.array(start, float), unit(np.array(way, float))
    p = np.broadcast_to(p, (len(np.atleast_2d(p)), 3)).copy()
    for _ in range(120):
        p += way * np.clip(shape(p) * 0.7, -0.05, 0.05)[:, None]
    return p


def lumps(p, seed, size):
    """Soft noise in space, about from -1 to 1. `size` is how large one lump is."""
    random = np.random.default_rng(seed)
    total = np.zeros(len(p))
    for _ in range(14):
        way = unit(random.standard_normal(3)) * random.uniform(0.6, 1.4) * np.pi / size
        total += np.sin(p @ way + random.uniform(0, 2 * np.pi))
    return total / 3.6


def soft(x, low, high):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def painted(base, *layers):
    """Colours for points: `base`, and over it each layer `(how much, colour)`. `how much` takes points and gives 0 to 1."""

    def colours(p):
        result = np.broadcast_to(linear(base), (len(p), 3)).copy()
        for much, colour in layers:
            part = np.clip(much(p), 0, 1)[:, None]
            result = result * (1 - part) + linear(colour) * part
        return result

    return colours


def inside(shape, wide, seed=None, rough=0.0, size=0.05):
    """A layer for what is inside of a shape, with a soft border that is `wide`, and not quite even."""
    return lambda p: 1 - soft(shape(p) + (rough * lumps(p, seed, size) if seed is not None else 0), -wide, wide)


class Fine(Figure):
    def __init__(self, name, shoulder, **dirt):
        """`dirt` is for a kind of surface whose deep corners look different here, such as `velvet=(0.3, (1, 0.9, 0.8))`."""
        super().__init__(name, shoulder)
        self.dirt = {**DIRT, **dirt}

    def add_skin(self, kind, shape, colours, bone, low, high, grain):
        """A soft shape. `colours` is one colour, or a function that gives every point its own. `bone` is a name, or a function
        that says how much each point follows which bones."""
        points, faces = surface(shape, low, high, grain)
        own = colours(points) if callable(colours) else np.broadcast_to(linear(colours), (len(points), 3))
        weights = {bone: np.ones(len(points))} if isinstance(bone, str) else bone(points)
        self.pieces.append((kind, points, unit(slope(shape, points)), faces, own, weights, None))
        print(f"  {bone if isinstance(bone, str) else 'soft'} {kind}: {len(faces)} triangles")

    def add_flat(self, kind, flat, thick, colours, bone, low, high, grain, place, borders=()):
        """A thin shape as in `add_plate`, of any kind. `colours` is a function of the points while they still lie in x and y.
        It gets points along the `borders`, so that a colour can end there in a clean line."""
        points, faces, _ = plate(flat, thick, 1, [(border, 2) for border in borders], low, high, grain)
        own, put = colours(points), place(points)
        normals = round_normals(put, faces)
        if (place(points + [0, 0, 1e-3]) - put)[np.argmax(points[:, 2])] @ normals[np.argmax(points[:, 2])] < 0:  # on the other side
            faces, normals = faces[:, ::-1], -normals
        self.pieces.append((kind, put, normals, faces, own, {bone: np.ones(len(points))}, None))
        print(f"  {bone} {kind}: {len(faces)} triangles")

    def add_ray(self, line, thick, thin, colour, bone, around=7, steps=3, kind="velvet"):
        """A tube that gets thinner to its end."""
        self.add_tube(line, 1.0, colour, bone, around=around, steps=steps, kind=kind)
        piece = list(self.pieces[-1])
        middle = smooth_line(line, steps)
        at = np.concatenate([[0, 0], np.arange(len(middle)), [len(middle) - 1] * 2])  # each end is closed by two rings more
        size = (thick + (thin - thick) * at / (len(middle) - 1))[:, None, None]
        piece[1] = (middle[at][:, None] + (piece[1].reshape(len(at), around, 3) - middle[at][:, None]) * size).reshape(-1, 3)
        self.pieces[-1] = tuple(piece)

    def recolour(self, colours):
        """Gives the newest piece other colours."""
        kind, points, normals, faces, _, weights, uv = self.pieces[-1]
        self.pieces[-1] = (kind, points, normals, faces, colours(points), weights, uv)

    def _sticker(self, kind, shape, x, y, wide, high, mirror=False, parts=12):
        """As in `figure.py`, with more points, because light shines on these. An eye is laid on from where it looks, and not
        from the front, so that its picture is not stretched at the side of the head."""
        if self.name == "clankcub":
            return super()._sticker(kind, shape, x, y, wide, high, mirror)
        u, v = (one.ravel() for one in np.meshgrid(np.linspace(0, 1, parts + 1), np.linspace(0, 1, parts + 1)))
        middle = onto(shape, [(x, y, 1.0)], (0, 0, -1))
        way = unit(unit(slope(shape, middle))[0] * (1, 0.5, 1) + (0, 0, 0.35)) if kind == "eyes" else np.array((0.0, 0, 1))
        across = unit(np.cross((0, 1.0, 0), way))
        points = middle + 0.5 * way + ((u - 0.5) * wide)[:, None] * across + ((v - 0.5) * high)[:, None] * np.cross(way, across)
        points = onto(shape, points, -way)
        assert np.abs(shape(points)).max() < 0.004, f"{kind} would hang over the edge of the head"
        normals = unit(slope(shape, points))
        first = (np.arange(parts)[:, None] * (parts + 1) + np.arange(parts)).ravel()
        faces = np.stack([first, first + 1, first + parts + 1, first + 1, first + parts + 2, first + parts + 1], axis=1)
        uv = np.stack([1 - u if mirror else u, 1 - v], axis=1)
        self.pieces.append((kind, points + 0.006 * normals, normals, faces.reshape(-1, 3), None, {"head": np.ones(len(u))}, uv))

    def dome(self, at, normal, size, colour, bone, kind="steel", flat=0.6):
        """The head of a rivet."""
        n = unit(np.array(normal, float))
        side = unit(np.cross(n, [0.31, 0.9, 0.3]))
        other = np.cross(n, side)
        points, normals, faces = [], [], []
        around = 9
        for a in (0.0, 0.55, 1.05):
            for k in range(around):
                t = k / around * 2 * np.pi
                out = np.cos(t) * side + np.sin(t) * other
                points.append(np.array(at) + (out * np.cos(a) + n * np.sin(a) * flat) * size)
                normals.append(out * np.cos(a) * flat + n * np.sin(a))
        points.append(np.array(at) + n * size * flat)
        normals.append(n)
        for r in (0, 1):
            for k in range(around):
                m = (k + 1) % around
                faces += [[r * around + k, r * around + m, (r + 1) * around + m], [r * around + k, (r + 1) * around + m, (r + 1) * around + k]]
        faces += [[2 * around + k, 2 * around + (k + 1) % around, 3 * around] for k in range(around)]
        points, faces = np.array(points), np.array(faces)
        p = points[faces[0]]
        if np.cross(p[1] - p[0], p[2] - p[0]) @ (p.mean(0) - np.array(at)) < 0:
            faces = faces[:, ::-1]
        self.pieces.append((kind, points, unit(np.array(normals)), faces, np.full(len(faces), colour), {bone: np.ones(len(points))}, None))

    def specks(self, shape, places, sizes, colour, bone):
        """Tiny stars that shine: flat diamonds just above the surface, with six triangles each."""
        for at, n, size in zip(places, unit(slope(shape, places)), sizes):
            side = unit(np.cross(n, [0.31, 0.9, 0.3]))
            ring = [at + n * 0.002 + size * (np.cos(a) * side + np.sin(a) * np.cross(n, side)) for a in np.arange(6) * np.pi / 3]
            faces = np.array([[6, k, (k + 1) % 6] for k in range(6)])
            self.pieces.append(("glow", np.array([*ring, at + n * (0.002 + 0.5 * size)]), np.tile(n, (7, 1)), faces, np.full(6, colour), {bone: np.ones(7)}, None))

    def rivets(self, shape, points, size, bone, colour):
        for at, n in zip(points, slope(shape, points)):
            self.dome(at, n, size, colour, bone)

    def claw(self, foot, tip, colour, bone, long=0.05, wide=0.013):
        """A small claw at the end of a toe that goes from `foot` to `tip`."""
        way = unit(np.array(tip) - foot)
        self.add_solid(crystal(tip + way * 0.01, tip + way * (0.01 + long), wide, sides=6, shoulder=0.3), colour, bone, edge=0.001, kind="horn")

    def paws(self, arms, legs, claw, thick=0.079, out=0.185, grain=(0.0235, 0.0235), long=1.0):
        """Soft arms and legs with fingers and toes, in the places of those in `figure.py`. `arms` and `legs` are their colours.
        Without a colour for the claws there are none."""

        def arm(side, name):
            x, y, z = self.bones[f"arm_{name}"][1]
            x = abs(x)
            line = limb((side * (x - 0.02), y, z, thick * 0.94), (side * (x + 0.065), y - 0.12, z + 0.03, thick), (side * (x + 0.092), y - 0.225, z + 0.055, thick * 0.86))
            wrist = np.array((side * (x + 0.094), y - 0.235, z + 0.062))
            tips = [wrist + (side * a, -b, c) for a, b, c in ((-0.046, 0.05, 0.045), (0.0, 0.068, 0.05), (0.046, 0.055, 0.024))]
            shape = melted(0.02, line, paw(wrist, tips, 0.042, 0.027, 0.018))
            low = (min(side * (x - 0.19), side * (x + 0.24)), y - 0.42, z - 0.15), (max(side * (x - 0.19), side * (x + 0.24)), y + 0.15, z + 0.22)
            self.add_skin("velvet", shape, arms, f"arm_{name}", *low, grain[0])
            for tip in tips if claw else ():
                self.claw(wrist, tip + unit(tip - wrist) * 0.012, claw, f"arm_{name}", 0.034 * long, 0.0105)

        def leg(side, _):
            line = limb((side * (out - 0.045), 0.55, 0.1, 0.119), (side * (out - 0.01), 0.535, 0.28, 0.11), (side * out, 0.55, 0.4, 0.098))
            heel = np.array((side * out, 0.56, 0.42))
            tips = [heel + (side * a, b, c) for a, b, c in ((-0.065, 0.075, 0.05), (0.0, 0.096, 0.056), (0.065, 0.073, 0.046))]
            shape = melted(0.02, line, paw(heel, tips, 0.052, 0.036, 0.018))
            low = (min(side * (out - 0.21), side * (out + 0.21)), 0.36, -0.1), (max(side * (out - 0.21), side * (out + 0.21)), 0.77, 0.6)
            self.add_skin("velvet", shape, legs, "feet", *low, grain[1])
            for tip in tips if claw else ():
                self.claw(heel, tip + unit(tip - heel) * 0.014, claw, "feet", 0.05 * long)

        self.pair(arm)
        self.pair(leg)

    def whiskers(self, face, roots, colour, dots=None):
        """Thin hairs on both sides. Each root is (x, y, how far out, how far up)."""
        for side in (1, -1):
            for x, y, out, up in roots:
                root = onto(face, [(side * x, y, 0.7)], (0, 0, -1))[0]
                if dots is not None:
                    self.dome(root, (side * 0.5, 0, 1), 0.007, dots, "head", kind="horn", flat=0.35)
                line = [root, root + [side * out * 0.5, up * 0.5 + 0.016, 0.04], root + [side * out, up, 0.0]]
                self.add_tube(line, 0.002, colour, "head", around=4, steps=5, kind="horn")

    def sheet(self, kind, place, colours, bone, parts=(24, 12), thick=0.012):
        """Something thin with a soft edge, such as a leaf. Its points are counted across (-1 to 1) and along (0 to 1): `place`
        says where each is in space, and `colours` which colour it has."""
        along, across = parts
        v, t = (one.ravel() for one in np.meshgrid(np.linspace(-1, 1, across + 1), np.linspace(0, 1, along + 1)))
        first = (np.arange(along)[:, None] * (across + 1) + np.arange(across)).ravel()
        faces = np.stack([first, first + 1, first + across + 2, first, first + across + 2, first + across + 1], axis=1).reshape(-1, 3)
        middle = place(v, t)
        normals = round_normals(middle, faces)
        deep = 0.5 * thick * np.sqrt(np.clip(np.minimum(1 - np.abs(v), np.minimum(t, 1 - t) * 2) * 3, 0, 1))[:, None]
        points = np.vstack([middle + normals * deep, middle - normals * deep])
        faces = np.vstack([faces, faces[:, ::-1] + len(middle)])
        own = np.vstack([colours(v, t)] * 2)
        self.pieces.append((kind, points, np.vstack([normals, -normals]), faces, own, {bone: np.ones(len(points))}, None))
        print(f"  {bone} {kind}: {len(faces)} triangles")

    def save(self, path):
        assert not (lost := {piece[0] for piece in self.pieces} - set(KINDS)), f"no such surface: {lost}"
        bpy.ops.wm.read_factory_settings(use_empty=True)
        skeleton = self._skeleton()
        for kind in KINDS:
            pieces = [piece[1:] for piece in self.pieces if piece[0] == kind]
            if pieces:
                self._mesh(kind, pieces, skeleton)
        self._dirt()
        bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_yup=True, export_animations=False, export_vertex_color="NAME", export_vertex_color_name="Color", export_all_vertex_colors=False, export_image_format="NONE")
        print("triangles", sum(len(one.data.polygons) for one in bpy.data.objects if one.type == "MESH"))
        print(Path(path).name, Path(path).stat().st_size // 1024, "kB")

    def _mesh(self, kind, pieces, skeleton):
        """Pieces whose points have colours of their own get them after the mesh is made."""
        plain = [(*one[:3], np.zeros(len(one[2]), int) if one[3] is not None and one[3].ndim == 2 else one[3], *one[4:]) for one in pieces]
        super()._mesh(kind, plain, skeleton)
        if not any(one[3] is not None and one[3].ndim == 2 for one in pieces):
            return
        corners = [one[3][one[2].ravel()] if one[3].ndim == 2 else np.repeat([linear(int(c)) for c in one[3]], 3, axis=0) for one in pieces]
        light = np.vstack(corners)
        layer = bpy.data.objects[kind].data.color_attributes["Color"]
        layer.data.foreach_set("color", np.hstack([light, np.ones((len(light), 1))]).astype(np.float32).ravel())

    def _dirt(self):
        """Little light comes to where things meet, and dirt stays there."""
        scene = bpy.context.scene
        scene.render.engine, scene.cycles.samples = "CYCLES", 48
        scene.world = bpy.data.worlds.new("world")
        scene.world.light_settings.distance = 0.16
        scene.render.bake.target = "VERTEX_COLORS"
        for thing in bpy.data.objects:
            thing.hide_render = thing.name in ("eyes", "mouth", "mist", "glow")  # a picture on the skin takes no light away
        for thing in [one for one in bpy.data.objects if one.name in self.dirt]:
            data = thing.data
            for material in data.materials:
                material.use_nodes = True
            open_ = data.color_attributes.new("open", "FLOAT_COLOR", "POINT")
            data.color_attributes.active_color = open_
            bpy.ops.object.select_all(action="DESELECT")
            thing.select_set(True)
            bpy.context.view_layer.objects.active = thing
            bpy.ops.object.bake(type="AO")
            light = np.empty(len(data.vertices) * 4, np.float32)
            data.color_attributes["open"].data.foreach_get("color", light)
            light = light.reshape(-1, 4)[:, 0]
            corners = np.empty(len(data.loops), np.int32)
            data.loops.foreach_get("vertex_index", corners)
            layer = data.color_attributes["Color"]
            colour = np.empty(len(data.loops) * 4, np.float32)
            layer.data.foreach_get("color", colour)
            colour = colour.reshape(-1, 4)
            deep, tint = self.dirt[thing.name]
            clean = np.clip((light[corners] - 0.15) / 0.75, 0, 1)[:, None] ** 0.8
            colour[:, :3] = colour[:, :3] * (deep + (1 - deep) * clean) * np.array(tint) ** (1 - clean)
            layer.data.foreach_set("color", colour.ravel())
            data.color_attributes.remove(data.color_attributes["open"])
            data.color_attributes.active_color = data.color_attributes["Color"]
            print(thing.name, "open", np.round(np.percentile(light, [5, 50, 95]), 2))


def eyeballs(face, x, y, wide, high, out=0.02, seam=0.03):
    """The head with two round eyes under its skin, so that the flat pictures of the eyes lie on something round, and a
    closed eye looks like a lid. `out` is how far they stand out. A soft fold goes around each."""
    both_eyes = []
    for side in (1, -1):
        at = onto(face, [(side * x, y, 0.8)], (0, 0, -1))
        way, deep = unit(slope(face, at))[0] * (1, 0.4, 1), 0.075
        both_eyes.append(ball(at[0] - (deep - out) * unit(way), (wide * 0.66, high * 0.6, deep)))
    return melted(seam, face, *both_eyes)


def paw(at, tips, thick, thin, seam=0.03, web=None):
    """Toes or fingers that come out of one place. Each tip is a point; `web` is a shape between them."""
    at = np.array(at, float)
    parts = []
    for tip in tips:
        tip = np.array(tip, float)
        middle = at + 0.55 * (tip - at)
        parts.append(limb((*(at + 0.15 * (tip - at)), thick), (*middle, (thick + thin) * 0.52), (*tip, thin)))
    return melted(seam, *parts, *([web] if web else []))


def made(one):
    """Writes the file that stands behind `--` on the command line."""
    one.save(str(Path(sys.argv[sys.argv.index("--") + 1]).resolve()))


__all__ = ["Fine", "ball", "cut_out", "eyeballs", "flattened", "grown", "inside", "limb", "lumps", "made", "melted", "moved", "onto", "painted", "paw", "soft", "unit"]
