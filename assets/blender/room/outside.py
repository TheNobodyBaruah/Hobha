"""What is seen through the window of the realistic living room (M9.5): far mountains, hills with woods, a lake, and trees
near the house. The sky and the clouds are not here: the stage draws them, because they move.

    blender --background --python assets/blender/room/outside.py -- OUTPUT land|trees WIDTH SAMPLES [left|right|front]

Each picture has an empty sky, so that the stage can put one behind the other and move them by themselves. Made up for
Hobha (STG-15)."""

import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector, noise

ARGS = sys.argv[sys.argv.index("--") + 1 :]
OUT, DO, WIDE, SAMPLES = Path(ARGS[0]), ARGS[1], int(ARGS[2]), int(ARGS[3])
SIDE = ARGS[4] if len(ARGS) > 4 else "back"
dice = np.random.default_rng(8)

#: What is different behind each window. `moved`: another part of the same land. `ridge`: how high the mountains are. `sun`: where its
#: light goes, to the right, away from the window and up. It is one sun: it stands behind the left window, and a little in front of it.
#: `trees`: to the right, away, and a number.
VIEWS = {
    "back": dict(moved=(0, 0), ridge=1.0, lake=1, sun=(0.90, 0.30, -0.44), trees=((-9.4, 12.5, 4), (10.6, 16.0, 7), (-17.5, 19.0, 12))),
    "left": dict(moved=(2300, 700), ridge=0.42, lake=0, sun=(0.30, -0.90, -0.30), trees=((5.9, 14.5, 21), (-9.5, 17.0, 9))),
    "right": dict(moved=(-1900, 400), ridge=0.85, lake=0, sun=(-0.30, 0.90, -0.44), trees=((-6.4, 14.5, 16), (9.8, 18.0, 30))),
    "front": dict(moved=(700, -2600), ridge=0.55, lake=0, sun=(-0.90, -0.30, -0.44), trees=((7.2, 14.0, 25), (-8.6, 17.5, 13))),
}
VIEW = VIEWS[SIDE]

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def material(name, colour, rough=0.9, spread=0.0, scale=1.0, other=None, through=0.0):
    """`other` is a second colour, which comes and goes over the surface."""
    one = bpy.data.materials.new(name)
    one.use_nodes = True
    nodes, links = one.node_tree.nodes, one.node_tree.links
    main = nodes["Principled BSDF"]
    main.inputs["Roughness"].default_value = rough
    main.inputs["Base Color"].default_value = (*colour, 1)
    if other:
        spots, ramp, where = nodes.new("ShaderNodeTexNoise"), nodes.new("ShaderNodeMix"), nodes.new("ShaderNodeNewGeometry")
        spots.inputs["Scale"].default_value, spots.inputs["Detail"].default_value = scale, 14
        sharper = nodes.new("ShaderNodeMapRange")
        sharper.inputs["From Min"].default_value, sharper.inputs["From Max"].default_value = 0.38, 0.62
        ramp.data_type = "RGBA"
        spots.inputs["Roughness"].default_value = 0.72
        links.new(where.outputs["Position"], spots.inputs["Vector"])
        links.new(spots.outputs[0], sharper.inputs["Value"])
        links.new(sharper.outputs[0], ramp.inputs["Factor"])
        ramp.inputs["A"].default_value, ramp.inputs["B"].default_value = (*colour, 1), (*other, 1)
        links.new(ramp.outputs["Result"], main.inputs["Base Color"])
    if through:
        main.inputs["Transmission Weight"].default_value = 0
        main.inputs["Subsurface Weight"].default_value = 0
        light, both, out = nodes.new("ShaderNodeBsdfTranslucent"), nodes.new("ShaderNodeMixShader"), nodes["Material Output"]
        light.inputs[0].default_value = (colour[0] * 2.2, colour[1] * 2.0, colour[2] * 0.9, 1)
        both.inputs[0].default_value = through
        links.new(main.outputs[0], both.inputs[1])
        links.new(light.outputs[0], both.inputs[2])
        links.new(both.outputs[0], out.inputs[0])
    if DO == "land":  # far things are paler: the air between shines a little
        far, thin, air, both, out = (nodes.new(f"ShaderNode{kind}") for kind in ("CameraData", "MapRange", "Emission", "MixShader", "OutputMaterial"))
        nodes.remove(nodes["Material Output"])
        far_away = nodes.new("ShaderNodeMath")
        far_away.operation, far_away.inputs[1].default_value = "POWER", 0.75
        thin.inputs["From Max"].default_value, thin.inputs["To Max"].default_value = 3600**0.75, 0.62
        air.inputs[0].default_value = (0.50, 0.42, 0.47, 1)
        links.new(far.outputs["View Distance"], far_away.inputs[0])
        links.new(far_away.outputs[0], thin.inputs["Value"])
        links.new(thin.outputs[0], both.inputs[0])
        links.new(main.outputs[0], both.inputs[1])
        links.new(air.outputs[0], both.inputs[2])
        links.new(both.outputs[0], out.inputs[0])
    return one


def mesh(name, points, faces, surface, smooth=True):
    shape = bpy.data.meshes.new(name)
    shape.from_pydata(np.asarray(points).tolist(), [], np.asarray(faces).tolist())
    shape.polygons.foreach_set("use_smooth", np.full(len(faces), smooth))
    shape.materials.append(surface)
    return shape


def place(shape, matrix=None):
    one = bpy.data.objects.new(shape.name, shape)
    if matrix is not None:
        one.matrix_world = matrix
    bpy.context.collection.objects.link(one)
    return one


def height(x, y, view=VIEW):
    """The land, in metres. y goes away from the window."""
    here, (right, away) = x, view["moved"]
    x, far_away = x + right, y + away
    near = 6 * noise.noise((x * 0.012, far_away * 0.012, 1)) + 2.2 * noise.noise((x * 0.04, far_away * 0.04, 2))
    far = np.clip((y - 260) / 500, 0, 1)
    hills = far * (52 * (noise.noise((x * 0.0042 + 3, far_away * 0.0042, 5)) + 0.55) + 15 * noise.noise((x * 0.013, far_away * 0.013, 7)))
    sides = np.clip((abs(here + 20) - 90) / 260, 0, 1) ** 1.3 * 46 * np.clip((y - 60) / 200, 0, 1)
    ridge = view["ridge"] * np.clip((y - 1300) / 1500, 0, 1) ** 1.2 * (330 + 260 * noise.ridged_multi_fractal((x * 0.00105 + 9, far_away * 0.00105, 3), 1.0, 2.1, 6, 1.0, 2.0) - 150)
    lake = view["lake"] * np.exp(-(((here - 10) / 120) ** 2 + ((y - 215) / 95) ** 2) ** 1.4)
    return near + hills + sides + ridge - 13 * lake - 3


#: Before every window the meadow begins at the same height.
LIFT = height(0, 14, VIEWS["back"]) - height(0, 14)


def land():
    """The grid gets wider with the distance, because far things are small."""
    rows, columns = 420, 420
    points = []
    for r in range(rows):
        y = 12 * (3600 / 12) ** (r / (rows - 1))
        half = 40 + y * 0.95
        for c in range(columns):
            x = (c / (columns - 1) * 2 - 1) * half
            points.append((x, y, height(x, y) + LIFT))
    i = np.arange((rows - 1) * columns).reshape(rows - 1, columns)[:, :-1].ravel()
    faces = np.stack([i, i + 1, i + columns + 1, i + columns], 1)
    grass = material("grass", (0.085, 0.13, 0.03), other=(0.20, 0.18, 0.06), scale=0.03)
    rock = material("rock", (0.16, 0.16, 0.18), other=(0.30, 0.30, 0.34), scale=0.006)
    shape = mesh("land", points, faces, grass)
    shape.materials.append(rock)
    far = np.array([points[f[0]][1] + points[f[0]][2] * 2.5 for f in faces])
    shape.polygons.foreach_set("material_index", (far > 2450).astype(int))
    place(shape)
    water = material("water", (0.02, 0.05, 0.07), rough=0.06)
    if VIEW["lake"]:
        place(mesh("lake", [(-400, 90, -6.2), (400, 90, -6.2), (400, 400, -6.2), (-400, 400, -6.2)], [(0, 1, 2, 3)], water))
    # Woods: three kinds of trees, put down thousands of times.
    kinds = [far_tree(k) for k in range(5)]
    count = 0
    for _ in range(42000):
        y = 30 * (1500 / 30) ** dice.random()
        x = dice.uniform(-1, 1) * (25 + y * 0.85)
        z = height(x, y) + LIFT
        wood = noise.noise((x * 0.011 + 40, y * 0.011, 0)) + (0.34 if y > 330 else -0.12) + 0.25 * np.clip(abs(x) / 140 - 0.4, 0, 1)
        if z < -5.2 or wood < 0.08 or (y < 90 and abs(x) < 40):
            continue
        size = dice.uniform(0.75, 1.35) * (1 if y < 500 else 1.25)
        kind = kinds[dice.integers(3) if noise.noise((x * 0.02, y * 0.02, 9)) > 0 else 3 + dice.integers(2)]
        place(kind, Matrix.Translation((x, y, z - 0.3)) @ Matrix.Rotation(dice.uniform(0, 6.28), 4, "Z") @ Matrix.Diagonal((size, size, size * dice.uniform(0.9, 1.2), 1)))
        count += 1
    print("far trees", count)


GREEN = [(0.055, 0.095, 0.022), (0.085, 0.115, 0.02), (0.14, 0.12, 0.02), (0.022, 0.05, 0.022), (0.03, 0.06, 0.028)]


def far_tree(kind):
    """Small in the picture, so its leaves are only a rough surface."""
    points, faces = [], []
    if kind < 3:  # round crowns
        for _ in range(9):
            at = np.array([dice.normal(0, 1.5), dice.normal(0, 1.5), dice.uniform(3.6, 8.2)])
            size = dice.uniform(1.5, 2.5)
            a = len(points)
            for i in range(9):
                for j in range(12):
                    u, v = i / 8 * np.pi, j / 12 * 2 * np.pi
                    way = np.array([np.sin(u) * np.cos(v), np.sin(u) * np.sin(v), np.cos(u)])
                    points.append(at + way * size * dice.uniform(0.78, 1.16))
            faces += [(a + i * 12 + j, a + (i + 1) * 12 + j, a + (i + 1) * 12 + (j + 1) % 12, a + i * 12 + (j + 1) % 12) for i in range(8) for j in range(12)]
    else:  # pointed ones
        for i in range(11):
            low, size = 1.0 + i * 1.05, (11.5 - i) * 0.26
            a = len(points)
            points.append((0, 0, low + 2.3))
            for j in range(16):
                v = j / 16 * 2 * np.pi
                r = size * (1.15 if j % 2 else 0.6) * dice.uniform(0.85, 1.15)
                points.append((r * np.cos(v), r * np.sin(v), low + dice.uniform(-0.25, 0.25)))
            faces += [(a, a + 1 + j, a + 1 + (j + 1) % 16, a) for j in range(16)]
        faces = [f[:3] for f in faces]
    return mesh(f"far{kind}", points, faces, material(f"far{kind}", GREEN[kind], other=tuple(1.5 * c for c in GREEN[kind]), scale=0.4), smooth=False)


def near_tree(x, y, high, seed):
    """Every branch and every leaf is there."""
    random = np.random.default_rng(seed)
    wood_points, wood_faces, leaves = [], [], []

    def branch(at, way, long, thick, depth):
        steps, sides = 5, 7 if depth < 2 else 4
        first = len(wood_points)
        for i in range(steps + 1):
            t = i / steps
            side = np.cross(way, [0.3, 0.2, 1.0]); side /= np.linalg.norm(side)
            other = np.cross(way, side)
            r = thick * (1 - 0.45 * t)
            for k in range(sides):
                a = k / sides * 2 * np.pi
                wood_points.append(at + (side * np.cos(a) + other * np.sin(a)) * r)
            if i < steps:
                at = at + way * long / steps
                way = way + random.normal(0, 0.10 + 0.03 * depth, 3) + np.array([0, 0, 0.035 if depth else 0])
                way /= np.linalg.norm(way)
                if depth >= 1 and i >= 1 and depth < 5 and random.random() < 0.62:
                    grow(at, way, long, thick * (1 - 0.45 * t), depth)
                if depth >= 3:
                    for _ in range(7):
                        leaves.append((at + random.normal(0, 0.16, 3), way + random.normal(0, 0.7, 3)))
        for i in range(steps):
            for k in range(sides):
                wood_faces.append((first + i * sides + k, first + i * sides + (k + 1) % sides, first + (i + 1) * sides + (k + 1) % sides, first + (i + 1) * sides + k))
        if depth < 5:
            for _ in range(3 if depth < 3 else 2):
                grow(at, way, long, thick * 0.6, depth)

    def grow(at, way, long, thick, depth):
        out = random.normal(0, 1, 3)
        out -= way * (out @ way)
        out /= np.linalg.norm(out)
        new = way * random.uniform(0.55, 0.9) + out * random.uniform(0.5, 0.8) + np.array([0, 0, 0.16])
        branch(at, new / np.linalg.norm(new), long * random.uniform(0.62, 0.84), thick * random.uniform(0.6, 0.78), depth + 1)

    branch(np.array([x, y, height(x, y) + LIFT - 0.2]), np.array([0.02, 0, 1.0]), high * 0.34, high * 0.021, 0)
    bark = material("bark", (0.06, 0.042, 0.03))
    place(mesh("wood", wood_points, wood_faces, bark))
    points, faces = [], []
    for at, way in leaves:
        way = way / np.linalg.norm(way)
        side = np.cross(way, random.normal(0, 1, 3)); side /= np.linalg.norm(side)
        long = random.uniform(0.085, 0.15)
        a = len(points)
        points += [at, at + way * long * 0.5 + side * long * 0.3, at + way * long, at + way * long * 0.5 - side * long * 0.3]
        faces.append((a, a + 1, a + 2, a + 3))
    leaf = material("leaf", ((0.07, 0.12, 0.025), (0.12, 0.13, 0.025))[seed % 2], rough=0.5, through=0.45)
    place(mesh("leaves", points, faces, leaf, smooth=False))
    print("near tree", len(wood_faces), "pieces of wood", len(faces), "leaves")


# The evening sun stands low. From the back window it is at the left, outside of the picture.
sun = bpy.data.lights.new("sun", "SUN")
sun.energy, sun.color, sun.angle = 9.5, (1.0, 0.62, 0.34), 0.02
one = bpy.data.objects.new("sun", sun)
one.rotation_euler = Vector(VIEW["sun"]).to_track_quat("-Z", "Y").to_euler()
bpy.context.collection.objects.link(one)
air = bpy.data.worlds.new("air")
air.use_nodes = True
air.node_tree.nodes["Background"].inputs[0].default_value = (0.42, 0.52, 0.78, 1)
air.node_tree.nodes["Background"].inputs[1].default_value = 0.8
scene.world = air

camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
bpy.context.collection.objects.link(camera)
scene.camera = camera
camera.data.clip_end = 20000
camera.location = (0, 0, 3.2)
camera.rotation_euler = (np.pi / 2, 0, 0)  # straight to the horizon
camera.data.sensor_fit, camera.data.angle = "HORIZONTAL", np.radians(78)

scene.render.engine = "CYCLES"
scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.max_bounces = SAMPLES, True, 4
scene.render.film_transparent = True
# Higher than the first version, so that the sky over the trees reaches the upper edge of the window.
scene.render.resolution_x, scene.render.resolution_y = WIDE, WIDE * 3 // 4
camera.data.shift_y = 0.125  # the horizon is at a third of the height
scene.view_settings.view_transform = "Standard"
scene.render.image_settings.file_format, scene.render.image_settings.color_mode = "PNG", "RGBA"
scene.render.filepath = str(OUT / (f"{DO}.png" if SIDE == "back" else f"{DO}-{SIDE}.png"))
if DO == "land":
    land()
else:
    for right, away, number in VIEW["trees"]:
        near_tree(right, away, 12.0, number)

bpy.ops.render.render(write_still=True)
