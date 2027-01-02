"""Clankcub with more detail, for the realistic look (M9.5, a trial): the same shape as in `clankcub.py`, with a visor of
glass, a steel frame, seams, rivets, and dirt where things meet. Made up for Hobha (STG-15).

    blender --background --python assets/blender/room/clankcub_fine.py -- FILE [PICTURE]"""

import sys
from pathlib import Path

import bpy
import numpy as np

here = Path(__file__).resolve().parent
sys.path[:0] = [str(here), str(here.parent)]
from clankcub import DARK, MAIN, METAL, SOFT, TRIM, ring, rounded  # noqa: E402
from figure import Figure  # noqa: E402
from sculpt import ball, bar, limb, melted, slope  # noqa: E402

BRASS, GLASS, RUBBER = 0xC9A25A, 0x0C1518, 0x23272A
KINDS = ("skin", "steel", "glass", "rubber", "glow", "eyes", "mouth")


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


class Fine(Figure):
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

    def rivets(self, shape, points, size, bone, colour=METAL):
        for at, n in zip(points, slope(shape, points)):
            self.dome(at, n, size, colour, bone)

    def save(self, path, picture=None):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        skeleton = self._skeleton()
        for kind in KINDS:
            pieces = [piece[1:] for piece in self.pieces if piece[0] == kind]
            if pieces:
                self._mesh(kind, pieces, skeleton)
        self._dirt()
        bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_yup=True, export_animations=False, export_vertex_color="NAME", export_vertex_color_name="Color", export_all_vertex_colors=False, export_image_format="NONE")
        print("triangles", sum(len(one.data.polygons) for one in bpy.data.objects if one.type == "MESH"))

    def _dirt(self):
        """Little light comes to where things meet, and dirt stays there."""
        scene = bpy.context.scene
        scene.render.engine, scene.cycles.samples = "CYCLES", 48
        scene.world = bpy.data.worlds.new("world")
        scene.world.light_settings.distance = 0.16
        scene.render.bake.target = "VERTEX_COLORS"
        for thing in [one for one in bpy.data.objects if one.name in ("skin", "steel", "rubber")]:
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
            clean = np.clip((light[corners] - 0.15) / 0.75, 0, 1)[:, None] ** 0.8
            colour[:, :3] = colour[:, :3] * (0.16 + 0.84 * clean) * np.array([1.0, 1 - 0.06, 1 - 0.14]) ** (1 - clean)
            layer.data.foreach_set("color", colour.ravel())
            data.color_attributes.remove(data.color_attributes["open"])
            data.color_attributes.active_color = data.color_attributes["Color"]
            print(thing.name, "open", np.round(np.percentile(light, [5, 50, 95]), 2))


def head(one):
    skull = melted(0.1, ball((0, 1.46, 0), (0.365, 0.335, 0.35)), ball((0, 1.32, 0), (0.365, 0.29, 0.35)))
    face = melted(0.05, skull, ball((0, 1.21, 0.27), (0.15, 0.085, 0.09)))
    visor, frame = rounded(0, 1.44, 0.312, 0.142), rounded(0, 1.44, 0.342, 0.172)
    grille, rim = rounded(0, 1.2, 0.165, 0.085), rounded(0, 1.2, 0.183, 0.103)
    space = (-0.45, 0.94, -0.45), (0.45, 1.88, 0.47)
    one.add(face, MAIN, "head", *space, grain=0.03)
    front = (-0.42, 1.2, -0.02), (0.42, 1.68, 0.47)
    glass = cut_out(grown(face, 0.017), grown(visor, 0.014), lambda p: -grown(face, -0.03)(p))
    one.add(glass, GLASS, "head", *front, grain=0.026, kind="glass")
    one.add(cut_out(grown(face, 0.032), frame, lambda p: -visor(p), lambda p: -grown(face, -0.02)(p)), METAL, "head", *front, grain=0.013, kind="steel")
    low = (-0.26, 1.06, 0.1), (0.26, 1.34, 0.47)
    one.add(cut_out(grown(face, 0.014), grown(grille, 0.009), lambda p: -grown(face, -0.02)(p)), SOFT, "head", *low, grain=0.022)
    one.add(cut_out(grown(face, 0.026), rim, lambda p: -grille(p), lambda p: -grown(face, -0.02)(p)), BRASS, "head", *low, grain=0.011, kind="steel")
    one.face(lambda p: np.where(p[:, 1] > 1.3, grown(face, 0.017)(p), grown(face, 0.014)(p)), eyes=(0.145, 1.44, 0.185, 0.2), mouth=(0, 1.2, 0.155, 0.125))

    # Screws in the frame, and the seam between both halves of the head.
    turn = np.arange(12) / 12 * 2 * np.pi + 0.26
    c, s = np.cos(turn), np.sin(turn)
    at = np.stack([0.327 * np.sign(c) * np.abs(c) ** 0.5, 1.44 + 0.157 * np.sign(s) * np.abs(s) ** 0.5, np.full(12, 0.6)], 1)
    at = at[np.abs(at[:, 0]) < 0.3]
    one.rivets(grown(face, 0.031), onto(grown(face, 0.031), at, (0, 0, -1)), 0.011, "head", BRASS)
    arc = np.linspace(-0.22, np.pi + 0.22, 23)
    seam = np.stack([np.cos(arc), np.sin(arc), np.full(23, -0.16)], 1) + [0, 1.42, 0]
    line = onto(face, seam, (0, 0, 0) - np.stack([np.cos(arc), np.sin(arc), 0 * arc], 1))
    one.add_tube(line, 0.009, METAL, "head", around=6, steps=2, kind="steel")
    for z in (-0.125, -0.195):
        at = np.stack([np.cos(arc), np.sin(arc), np.full(23, z)], 1)[1::2] + [0, 1.42, 0]
        one.rivets(face, onto(face, at, -np.stack([np.cos(arc), np.sin(arc), 0 * arc], 1)[1::2]), 0.0085, "head")

    # A bar over the visor that goes up while it thinks.
    one.bone("brow", "head", (0, 1.58, 0.02))
    turn = np.linspace(-1.25, 1.25, 9)
    one.add_tube(np.stack([0.357 * np.sin(turn), 1.615 + 0.012 * np.cos(turn), 0.366 * np.cos(turn)], axis=1), 0.026, TRIM, "brow", around=12, steps=4)
    for side in (1, -1):
        one.add_solid(bar((side * 0.335, 1.6, 0.115), (side * 0.385, 1.6, 0.13), 0.036, 12), METAL, "brow", edge=0.006, kind="steel")

    def ear(side, _):
        at = np.array([side * 0.285, 1.745, 0])
        one.add_solid(bar(at - [0, 0, 0.055], at + [0, 0, 0.055], 0.125, 24), TRIM, "head", edge=0.014)
        one.add_tube(ring(at + [0, 0, 0.056], 0.098, 0.098, count=14), 0.009, METAL, "head", closed=True, around=6, steps=2, kind="steel")
        one.add_solid(bar(at + [0, 0, 0.04], at + [0, 0, 0.082], 0.066, 20), MAIN, "head", edge=0.01)
        one.add_solid(bar(at + [0, 0, 0.07], at + [0, 0, 0.094], 0.04, 6), METAL, "head", edge=0.006, kind="steel")
        one.add_solid(bar(at + [-0.03, 0, 0.0945], at + [0.03, 0, 0.0945], 0.006, 4), RUBBER, "head", edge=0.001, kind="rubber")
        for k in range(6):
            a = k / 6 * 2 * np.pi
            one.dome(at + [0.081 * np.cos(a), 0.081 * np.sin(a), 0.055], (0, 0, 1), 0.008, BRASS, "head")

    one.pair(ear)
    for side in (1, -1):  # where the head turns
        one.add_solid(bar((side * 0.34, 1.36, 0), (side * 0.388, 1.36, 0), 0.07, 20), METAL, "head", edge=0.01, kind="steel")
        one.add_solid(bar((side * 0.38, 1.36, 0), (side * 0.404, 1.36, 0), 0.036, 6), BRASS, "head", edge=0.006, kind="steel")


def body(one):
    trunk = melted(0.1, ball((0, 0.83, 0), (0.35, 0.29, 0.325)), ball((0, 0.7, 0), (0.355, 0.27, 0.33)))
    plate, edge = rounded(0, 0.77, 0.2, 0.185), rounded(0, 0.77, 0.226, 0.211)
    one.add(trunk, MAIN, "body", (-0.43, 0.34, -0.41), (0.43, 1.2, 0.41), grain=0.034)
    front = (-0.3, 0.5, 0.05), (0.3, 1.04, 0.44)
    one.add(cut_out(grown(trunk, 0.016), grown(plate, 0.01), lambda p: -grown(trunk, -0.02)(p)), SOFT, "body", *front, grain=0.026)
    one.add(cut_out(grown(trunk, 0.03), edge, lambda p: -plate(p), lambda p: -grown(trunk, -0.02)(p)), METAL, "body", *front, grain=0.013, kind="steel")
    turn = np.arange(12) / 12 * 2 * np.pi + np.pi / 12
    c, s = np.cos(turn), np.sin(turn)
    at = np.stack([0.213 * np.sign(c) * np.abs(c) ** 0.5, 0.77 + 0.198 * np.sign(s) * np.abs(s) ** 0.5, np.full(12, 0.6)], 1)
    one.rivets(grown(trunk, 0.029), onto(grown(trunk, 0.029), at, (0, 0, -1)), 0.01, "body", BRASS)
    # The neck is made of rings, so that it can bend.
    for i, (y, wide) in enumerate(((1.035, 0.205), (1.062, 0.19), (1.088, 0.178), (1.112, 0.17))):
        one.add_tube(ring((0, y, 0), wide, wide * 0.95, flat=True, count=14), 0.019, METAL if i == 0 else RUBBER, "body", closed=True, around=8, steps=2, kind="steel" if i == 0 else "rubber")
    # A seam around the belly.
    a = np.arange(28) / 28 * 2 * np.pi
    way = np.stack([np.sin(a), 0 * a, np.cos(a)], 1)
    back = np.abs(a - np.pi) < 2.15
    line = onto(trunk, (way * 0.6 + [0, 0.8, 0])[back], -way[back])
    one.add_tube(line, 0.008, METAL, "body", around=6, steps=2, kind="steel")
    line = onto(trunk, (way * 0.6 + [0, 0.765, 0])[back], -way[back])
    one.rivets(trunk, line[1::2], 0.0085, "body")

    # A round gauge in the middle, under glass.
    at = onto(trunk, [(0, 0.8, 0.6)], (0, 0, -1))[0] + [0, 0, 0.018]
    one.add_tube(ring(at + [0, 0, 0.008], 0.07, 0.07, count=14), 0.012, BRASS, "body", closed=True, around=8, steps=2, kind="steel")
    one.add_solid(bar(at - [0, 0, 0.02], at + [0, 0, 0.004], 0.068, 24), 0xF0E8D2, "body", edge=0.002)
    for k in range(9):
        a = -0.9 + k / 8 * (np.pi + 1.8)
        d = np.array([np.cos(a), np.sin(a), 0])
        one.add_solid(bar(at + d * 0.047 + [0, 0, 0.005], at + d * 0.058 + [0, 0, 0.005], 0.0025 if k < 6 else 0.0035, 4), RUBBER if k > 2 else 0xB8402F, "body", edge=0.0005, kind="rubber")
    one.add_solid(bar(at + [-0.012, -0.012, 0.008], at + [0.030, 0.034, 0.008], 0.0035, 4), 0xB8402F, "body", edge=0.001, kind="rubber")
    one.dome(at + [0, 0, 0.008], (0, 0, 1), 0.008, BRASS, "body")
    for k, colour in enumerate((0xE8503A, 0xE7B84A, 0x66E0B8)):  # three small lamps
        spot = onto(trunk, [(-0.06 + 0.06 * k, 0.665, 0.6)], (0, 0, -1))[0] + [0, 0, 0.018]
        one.add_tube(ring(spot + [0, 0, 0.002], 0.0165, 0.0165, count=8), 0.0045, METAL, "body", closed=True, around=5, steps=1, kind="steel")
        one.dome(spot, (0, 0, 1), 0.0145, colour, "body", kind="glow", flat=0.7)

    # Arms and legs out of parts: a sleeve, a joint of rubber, and a hand.
    def arm(side, name):
        x, y, z = (0.31, 0.95, 0.04)
        bone = f"arm_{name}"
        space = lambda low, high: ((min(side * (x - 0.17), side * (x + 0.25)), low, z - 0.16), (max(side * (x - 0.17), side * (x + 0.25)), high, z + 0.22))
        upper = limb((side * (x - 0.02), y, z, 0.083), (side * (x + 0.05), y - 0.085, z + 0.02, 0.082))
        joint = limb((side * (x + 0.045), y - 0.08, z + 0.02, 0.068), (side * (x + 0.08), y - 0.19, z + 0.04, 0.066))
        hand = limb((side * (x + 0.082), y - 0.205, z + 0.045, 0.082), (side * (x + 0.095), y - 0.25, z + 0.06, 0.084))
        one.add(upper, MAIN, bone, *space(y - 0.42, y + 0.15), grain=0.026)
        one.add(joint, RUBBER, bone, *space(y - 0.42, y + 0.15), grain=0.03, kind="rubber")
        one.add(hand, TRIM, bone, *space(y - 0.42, y + 0.15), grain=0.027)
        for k in range(3):  # folds in the rubber
            t = 0.25 + 0.25 * k
            at = np.array([side * (x + 0.05 + 0.03 * t), y - 0.1 - 0.08 * t, z + 0.02 + 0.02 * t])
            one.add_tube(ring(at, 0.071, 0.071, flat=True, count=10), 0.0095, RUBBER, bone, closed=True, around=6, steps=2, kind="rubber")
        one.add_solid(bar((side * 0.31, 0.95, 0.04), (side * 0.404, 0.945, 0.045), 0.053, 20), METAL, bone, edge=0.008, kind="steel")
        one.add_solid(bar((side * 0.395, 0.945, 0.045), (side * 0.418, 0.944, 0.045), 0.03, 6), BRASS, bone, edge=0.005, kind="steel")

    one.pair(arm)

    def leg(side, _):
        out, thick = 0.18, 0.11
        space = (min(side * (out - 0.24), side * (out + 0.18)), 0.34, -0.1), (max(side * (out - 0.24), side * (out + 0.18)), 0.76, 0.64)
        thigh = limb((side * (out - 0.045), 0.55, 0.1, thick * 1.08), (side * (out - 0.01), 0.535, 0.25, thick))
        joint = limb((side * (out - 0.01), 0.535, 0.24, thick * 0.84), (side * out, 0.55, 0.36, thick * 0.84))
        boot = limb((side * out, 0.548, 0.37, thick * 1.0), (side * out, 0.556, 0.42, thick * 1.02))
        one.add(thigh, MAIN, "feet", *space, grain=0.031)
        one.add(joint, RUBBER, "feet", *space, grain=0.036, kind="rubber")
        one.add(boot, TRIM, "feet", *space, grain=0.03)
        for k in range(2):
            z = 0.283 + 0.034 * k
            one.add_tube(ring((side * out, 0.541 + 0.05 * (z - 0.28), z), 0.096, 0.096, count=10), 0.011, RUBBER, "feet", closed=True, around=6, steps=2, kind="rubber")
        # A sole with a pattern.
        one.add_solid(bar((side * out, 0.557, 0.49), (side * out, 0.558, 0.535), 0.088, 20), RUBBER, "feet", edge=0.01, kind="rubber")
        for k in (-1, 0, 1):
            one.add_solid(bar((side * out - 0.055, 0.558 + 0.04 * k, 0.535), (side * out + 0.055, 0.558 + 0.04 * k, 0.535), 0.011, 4), RUBBER, "feet", edge=0.002, kind="rubber")

    one.pair(leg)

    # The key turns around its own shaft.
    one.bone("key", "body", (0, 0.82, -0.32))
    one.add_solid(bar((0, 0.82, -0.27), (0, 0.82, -0.33), 0.078, 20), METAL, "body", edge=0.01, kind="steel")
    for k in range(6):
        a = k / 6 * 2 * np.pi
        one.dome((0.06 * np.cos(a), 0.82 + 0.06 * np.sin(a), -0.33), (0, 0, -1), 0.008, BRASS, "body")
    one.add_solid(bar((0, 0.82, -0.3), (0, 0.82, -0.5), 0.026, 14), BRASS, "key", edge=0.005, kind="steel")
    for side in (1, -1):
        one.add_tube(ring((side * 0.1, 0.82, -0.49), 0.08, 0.07), 0.021, BRASS, "key", closed=True, around=10, steps=3, kind="steel")


file = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
one = Fine("clankcub", shoulder=(0.31, 0.95, 0.04))
head(one)
body(one)
one.save(str(file))
print(file.name, file.stat().st_size // 1024, "kB")
