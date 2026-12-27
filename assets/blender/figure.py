"""One creature: its skeleton, its skin, its face, and the file that Hobha reads.

Every bone points straight up. So a bone that is not turned has no rotation at all in the file, and Hobha can
move a finished model with the same few angles as the simple shapes in `ui/src/stage/cast.ts`.
"""

import re

import bpy
import numpy as np

from sculpt import ball, box, cut, limb, plate, round_normals, slope, solid, surface, tube, unit

# The same places as in `ui/src/stage/creature.ts`.
STOOL = 0.46
NECK = STOOL + 0.62


def linear(colour):
    """A colour as the page writes it (0xe8503a), as amounts of light."""
    parts = np.array([colour >> 16, colour >> 8 & 255, colour & 255]) / 255
    return np.where(parts <= 0.04045, parts / 12.92, ((parts + 0.055) / 1.055) ** 2.4)


class Figure:
    def __init__(self, name, shoulder):
        self.name = name
        self.bones = {"feet": (None, (0, 0, 0)), "body": ("feet", (0, STOOL, 0)), "head": ("body", (0, NECK, 0))}
        for side, x in (("left", 1), ("right", -1)):
            self.bone(f"arm_{side}", "body", (x * shoulder[0], *shoulder[1:]))
        self.pieces = []

    def bone(self, name, parent, at):
        """A part that moves by itself."""
        assert re.fullmatch("[a-z_]+", name)
        self.bones[name] = (parent, at)

    def add(self, shape, colour, bone, low, high, grain=0.03, areas=(), kind="skin"):
        """`bone` is a name, or a function that says how much each point follows which bones. `areas` are parts
        of the surface with another colour. `kind` is the material: `skin`, or `glow` for what shines."""
        points, faces = surface(shape, low, high, grain)
        colours = np.full(len(faces), colour)
        for area, other in areas:
            points, faces, colours = cut(shape, points, faces, colours, area, other, np.max(grain))
        weights = {bone: np.ones(len(points))} if isinstance(bone, str) else bone(points)
        self.pieces.append((kind, points, unit(slope(shape, points)), faces, colours, weights, None))
        print(f"  {bone if isinstance(bone, str) else 'soft'}: {len(faces)} triangles")

    def add_plate(self, flat, thick, colour, bone, low, high, grain, areas, place):
        """A thin shape. It is made lying in x and y, and `place` puts its points where they belong."""
        points, faces, colours = plate(flat, thick, colour, areas, low, high, grain)
        # Putting it on the other side of the creature turns it inside out.
        step = np.eye(3) * 0.01
        moves = np.array([(place(one[None]) - place(np.zeros((1, 3))))[0] for one in step])
        if np.linalg.det(moves) < 0:
            faces = faces[:, ::-1]
        points = place(points)
        self.pieces.append(("skin", points, round_normals(points, faces), faces, colours, {bone: np.ones(len(points))}, None))
        print(f"  {bone}: {len(faces)} triangles")

    def add_solid(self, corners, colour, bone, edge=0.012, kind="skin"):
        """Stone, ice or metal with flat sides, around these corners."""
        points, faces = solid(corners, edge)
        self._add(kind, points, round_normals(points, faces), faces, colour, bone)

    def add_tube(self, line, thick, colour, bone, closed=False, around=8, steps=6, kind="skin"):
        """A wire through these points."""
        self._add(kind, *tube(line, thick, closed, around, steps), colour, bone)

    def _add(self, kind, points, normals, faces, colour, bone):
        self.pieces.append((kind, points, normals, faces, np.full(len(faces), colour), {bone: np.ones(len(points))}, None))
        print(f"  {bone}: {len(faces)} triangles")

    def star(self, at, size, colour, bone, wide=0.17, deep=0.14, lean=0.0):
        """A star with four rays that shines, made of two flat diamonds. `lean` tips it backwards."""
        s, c = np.sin(lean), np.cos(lean)
        for x, y in ((1, wide), (wide, 1)):
            corners = np.array([(x, 0, 0), (-x, 0, 0), (0, y, 0), (0, -y, 0), (0, 0, deep), (0, 0, -deep)]) * size
            self.add_solid(corners @ np.array([[1, 0, 0], [0, c, -s], [0, s, c]]) + at, colour, bone, edge=size * 0.02, kind="glow")

    def dot(self, at, size, colour, bone="head"):
        """A small ball, for what is too small to be painted on the skin."""
        at = np.array(at, float)
        self.add(ball(at, size), colour, bone, at - np.max(size) * 1.7, at + np.max(size) * 1.7, grain=np.max(size) * 0.62)

    def arms(self, colour, end, thick=0.08, grain=0.041):
        """Two short arms that hang from the shoulders. `end` is the colour of the paws."""

        def arm(side, name):
            x, y, z = self.bones[f"arm_{name}"][1]
            x = abs(x)
            shape = limb((side * (x - 0.02), y, z, thick * 0.92), (side * (x + 0.065), y - 0.12, z + 0.03, thick), (side * (x + 0.095), y - 0.25, z + 0.06, thick * 0.97))
            paw = lambda p: p[:, 1] - (y - 0.215) - 0.25 * (p[:, 2] - z - 0.05)
            self.add(shape, colour, f"arm_{name}", *box(side, x - 0.17, x + 0.25, y - 0.42, y + 0.15, z - 0.16, z + 0.22), grain=grain, areas=[(paw, end)])

        self.pair(arm)

    def legs(self, colour, end, out=0.18, thick=0.105, grain=0.042):
        """Two short legs on the stool that point forwards. `end` is the colour of the soles."""

        def leg(side, _):
            shape = limb((side * (out - 0.045), 0.55, 0.1, thick * 1.1), (side * (out - 0.01), 0.535, 0.28, thick), (side * out, 0.555, 0.42, thick * 0.95))
            sole = lambda p: 0.4 - p[:, 2]
            self.add(shape, colour, "feet", *box(side, out - 0.24, out + 0.18, 0.36, 0.74, -0.1, 0.6), grain=grain, areas=[(sole, end)])

        self.pair(leg)

    def pair(self, make):
        """Something on both sides: `make` gets 1 and "left", then -1 and "right"."""
        make(1, "left")
        make(-1, "right")

    def face(self, shape, eyes, mouth):
        """Flat pictures that lie on the finished head: (x, y, wide, high), with the eyes on both sides."""
        x, y, wide, high = eyes
        for side in (1, -1):
            self._sticker("eyes", shape, side * x, y, wide, high, mirror=side < 0)
        self._sticker("mouth", shape, *mouth)

    def _sticker(self, kind, shape, x, y, wide, high, mirror=False):
        parts = 7
        u, v = (one.ravel() for one in np.meshgrid(np.linspace(0, 1, parts + 1), np.linspace(0, 1, parts + 1)))
        points = np.stack([x + (u - 0.5) * wide, y + (v - 0.5) * high, np.full(len(u), 1.0)], axis=1)
        for _ in range(80):  # from the front, until it touches
            points[:, 2] -= np.clip(shape(points) * 0.7, -0.05, 0.05)
        assert np.abs(shape(points)).max() < 0.004, f"{kind} would hang over the edge of the head"
        normals = unit(slope(shape, points))
        first = (np.arange(parts)[:, None] * (parts + 1) + np.arange(parts)).ravel()
        faces = np.stack([first, first + 1, first + parts + 1, first + 1, first + parts + 2, first + parts + 1], axis=1)
        uv = np.stack([1 - u if mirror else u, 1 - v], axis=1)  # the file counts from the top, and Hobha from below
        self.pieces.append((kind, points + 0.007 * normals, normals, faces.reshape(-1, 3), None, {"head": np.ones(len(u))}, uv))

    def save(self, path, blend=None):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        skeleton = self._skeleton()
        for kind in ("skin", "glow", "eyes", "mouth"):
            pieces = [piece[1:] for piece in self.pieces if piece[0] == kind]
            if pieces:
                self._mesh(kind, pieces, skeleton)
        if blend:
            bpy.ops.wm.save_as_mainfile(filepath=blend)
        bpy.ops.export_scene.gltf(
            filepath=path,
            export_format="GLB",
            export_yup=True,
            export_animations=False,
            export_vertex_color="ACTIVE",
            export_all_vertex_colors=False,
            export_image_format="NONE",
        )

    def _skeleton(self):
        bpy.ops.object.armature_add()
        skeleton = bpy.context.object
        skeleton.name = skeleton.data.name = self.name
        bpy.ops.object.mode_set(mode="EDIT")
        bones = skeleton.data.edit_bones
        bones.remove(bones[0])
        for name, (parent, (x, y, z)) in self.bones.items():
            one = bones.new(name)
            one.head, one.tail, one.roll = (x, -z, y), (x, -z, y + 0.1), 0
            if parent:
                one.parent = bones[parent]
        bpy.ops.object.mode_set(mode="OBJECT")
        return skeleton

    def _mesh(self, kind, pieces, skeleton):
        starts = np.cumsum([0] + [len(piece[0]) for piece in pieces])
        points = np.vstack([piece[0] for piece in pieces])
        normals = np.vstack([piece[1] for piece in pieces])
        faces = np.vstack([piece[2] + start for piece, start in zip(pieces, starts)])
        turned = lambda v: np.stack([v[:, 0], -v[:, 2], v[:, 1]], axis=1)  # in Blender, +z is up

        mesh = bpy.data.meshes.new(kind)
        mesh.from_pydata(turned(points).tolist(), [], faces.tolist())
        mesh.polygons.foreach_set("use_smooth", np.ones(len(faces), bool))
        mesh.normals_split_custom_set_from_vertices(turned(normals).tolist())
        if pieces[0][3] is not None:
            colours = np.concatenate([piece[3] for piece in pieces])
            light = np.array([[*linear(int(colour)), 1] for colour in colours])
            layer = mesh.color_attributes.new("Color", "FLOAT_COLOR", "CORNER")
            layer.data.foreach_set("color", np.repeat(light, 3, axis=0).ravel())
        if pieces[0][5] is not None:
            uv = np.vstack([piece[5] for piece in pieces])
            mesh.uv_layers.new(name="UV").data.foreach_set("uv", uv[faces.ravel()].ravel())
        mesh.materials.append(bpy.data.materials.new(kind))
        assert not mesh.validate(), f"{self.name}: a broken triangle in {kind}"

        thing = bpy.data.objects.new(kind, mesh)
        bpy.context.collection.objects.link(thing)
        groups = {name: thing.vertex_groups.new(name=name) for name in self.bones}
        for (_, _, _, _, weights, _), start in zip(pieces, starts):
            for name, much in weights.items():
                for i in np.flatnonzero(much > 0.001):
                    groups[name].add([int(start + i)], float(much[i]), "REPLACE")
        thing.parent = skeleton
        thing.modifiers.new("skeleton", "ARMATURE").object = skeleton
        print(f"{self.name} {kind}: {len(faces)} triangles")


def follows(bone, parent, near, far):
    """For a soft joint: points nearer than `near` to the bone stay with the parent, and those farther than `far`
    go with the bone. Both take the points and give a distance along the part."""

    def weights(points):
        part = np.clip(near(points) / far, 0, 1)
        part = part * part * (3 - 2 * part)
        return {bone: part, parent: 1 - part}

    return weights
