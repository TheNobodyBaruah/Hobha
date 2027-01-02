"""Dewdrop with more detail, for the realistic look (STG-16): the shape of `dewdrop.py`, with wet skin that gets pale at the
belly, webbed hands and feet, rays in its fins, whiskers, and a drop of real water on its brow. Made up for Hobha (STG-15).

    blender --background --python assets/blender/fine/dewdrop_fine.py -- FILE"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fine import Fine, ball, eyeballs, inside, limb, lumps, made, melted, onto, painted, paw, soft  # noqa: E402
from sculpt import both, flattened, outline  # noqa: E402

BACK, MAIN, LIGHT, BELLY = 0x1F4F8C, 0x3580D2, 0x6FB0E4, 0xCFE6E4
FIN, RAY, WEB, NOSE, CLAW = 0x8FC4DA, 0x2A62A8, 0x9CC9DE, 0x1B2F4E, 0xD5DEE6


def skin_of(belly):
    """Dark on the back, and soft spots everywhere."""
    dark = lambda p: soft(-p[:, 2] + 0.35 * (p[:, 1] - 1.0) + 0.05 * lumps(p, 3, 0.16), -0.12, 0.34) * 0.85
    spots = lambda p: soft(lumps(p, 5, 0.045) + 0.5 * lumps(p, 6, 0.13), 0.55, 1.1) * 0.5
    pale = lambda p: soft(lumps(p, 8, 0.07), 0.5, 1.2) * 0.35
    return painted(MAIN, (dark, BACK), (pale, LIGHT), (spots, BACK), (belly, BELLY))


def head(one):
    skull = melted(0.13, ball((0, 1.41, 0), (0.37, 0.315, 0.345)), ball((0, 1.27, 0.04), (0.385, 0.185, 0.285)))
    pads = [ball((side * 0.075, 1.235, 0.31), (0.1, 0.08, 0.085)) for side in (1, -1)]
    chin = ball((0, 1.13, 0.24), (0.15, 0.06, 0.1))
    plain = melted(0.06, skull, *pads, chin)
    face = eyeballs(plain, 0.155, 1.43, 0.165, 0.2, out=0.022)
    muzzle = melted(0.05, ball((0, 1.19, 0.36), (0.235, 0.12, 0.3)), ball((0, 1.08, 0.2), (0.24, 0.13, 0.28)))
    one.add_skin("wet", face, skin_of(inside(muzzle, 0.035, 11, 0.012)), "head", (-0.48, 1.0, -0.43), (0.48, 1.8, 0.5), 0.0315)
    nose = melted(0.02, ball((0, 1.315, 0.372), (0.056, 0.03, 0.032)), ball((0, 1.29, 0.385), (0.026, 0.03, 0.022)))
    one.add_skin("horn", nose, NOSE, "head", (-0.1, 1.23, 0.3), (0.1, 1.38, 0.45), 0.0125)
    one.face(face, eyes=(0.155, 1.43, 0.215, 0.235), mouth=(0, 1.208, 0.16, 0.135))

    # Whiskers, and the small dots that they grow from.
    for side in (1, -1):
        for k, (x, y, out, up) in enumerate(((0.11, 1.262, 0.25, 0.05), (0.145, 1.235, 0.29, 0.005), (0.12, 1.208, 0.25, -0.045))):
            root = onto(face, [(side * x, y, 0.7)], (0, 0, -1))[0]
            one.dome(root, (side * 0.5, 0, 1), 0.0085, BACK, "head", kind="wet")
            tip = root + [side * out, up, 0.02 - 0.05 * k % 0.07]
            middle = root + [side * out * 0.5, up * 0.5 + 0.018, 0.045]
            one.add_tube([root, middle, tip], 0.0022, CLAW, "head", around=4, steps=5, kind="horn")

    one.bone("crest", "head", (0, 1.7, 0.07))
    drop = melted(0.06, ball((0, 1.79, 0.08), (0.112, 0.105, 0.112)), limb((0, 1.84, 0.075, 0.078), (0, 1.935, 0.055, 0.036), (0, 2.01, 0.03, 0.013)))
    one.add_skin("water", drop, 0xBDEBFA, "crest", (-0.17, 1.63, -0.1), (0.17, 2.06, 0.26), 0.02)

    def fin(side, name):
        """Round like a shell, as in `dewdrop.py`: thin skin between five rays, with a small point where a ray ends."""
        root = np.array((side * 0.32, 1.45, -0.02))
        one.bone(f"fin_{name}", "head", tuple(root))
        flat = outline([(-0.05, -0.07), (0.04, -0.125), (0.118, -0.168), (0.145, -0.135), (0.198, -0.1), (0.187, -0.03), (0.222, 0.035), (0.198, 0.085), (0.193, 0.142), (0.14, 0.153), (0.1, 0.178), (0.03, 0.12), (-0.05, 0.06)])
        bent = lambda x: -0.5 * np.maximum(x, 0) ** 1.5
        place = lambda p: np.stack([root[0] + side * p[:, 0], root[1] + p[:, 1], root[2] + p[:, 2] + bent(p[:, 0])], axis=1)  # noqa: E731
        one.add_plate(flat, 0.012, FIN, f"fin_{name}", (-0.11, -0.25), (0.3, 0.27), 0.022, [], place)
        kind, points, normals, faces, _, weights, uv = one.pieces[-1]
        far = np.hypot(points[:, 0] - root[0], points[:, 1] - root[1])
        tone = painted(WEB, (lambda p: 1 - soft(far, 0.03, 0.13), MAIN), (lambda p: soft(far, 0.16, 0.25) * 0.55, 0xC9B6E0))
        one.pieces[-1] = ("fin", points, normals, faces, tone(points), weights, uv)
        for x, y in ((0.114, -0.16), (0.19, -0.095), (0.214, 0.034), (0.186, 0.135), (0.096, 0.17)):
            line = [(-0.03, 0.12 * y, 0), *((t * x, t * y + 0.03 * t * (1 - t), 0) for t in (0.3, 0.55, 0.8, 1.0))]
            line = place(np.array(line, float))
            shape = limb(*[(*q, r) for q, r in zip(line, (0.021, 0.0165, 0.0135, 0.0115, 0.008))])
            low, high = line.min(0) - 0.045, line.max(0) + 0.045
            one.add_skin("wet", shape, painted(RAY, (lambda p: soft(np.hypot(p[:, 0] - root[0], p[:, 1] - root[1]), 0.05, 0.2) * 0.6, LIGHT)), f"fin_{name}", low, high, 0.0145)

    one.pair(fin)


def body(one):
    trunk = melted(0.14, ball((0, 0.77, 0), (0.37, 0.34, 0.335)), ball((0, 0.99, 0), (0.27, 0.18, 0.225)))
    belly = melted(0.1, ball((0, 0.75, 0.38), (0.26, 0.29, 0.26)), ball((0, 1.03, 0.28), (0.16, 0.2, 0.2)))
    # Two soft folds of skin under the chest.
    fold = lambda p: trunk(p) + 0.006 * np.cos((p[:, 1] - 0.9 + 0.35 * p[:, 0] ** 2) * 52) * soft(p[:, 2], 0.05, 0.25) * np.exp(-(((p[:, 1] - 0.93) / 0.11) ** 2))
    one.add_skin("wet", fold, skin_of(inside(belly, 0.045, 12, 0.015)), "body", (-0.45, 0.35, -0.42), (0.45, 1.25, 0.42), 0.04)

    def arm(side, name):
        x, y, z = 0.3, 0.95, 0.04
        line = limb((side * (x - 0.02), y, z, 0.075), (side * (x + 0.065), y - 0.12, z + 0.03, 0.079), (side * (x + 0.092), y - 0.235, z + 0.055, 0.056))
        wrist = np.array((side * (x + 0.094), y - 0.245, z + 0.06))
        tips = [wrist + (side * a, -b, c) for a, b, c in ((-0.05, 0.062, 0.055), (-0.006, 0.09, 0.062), (0.04, 0.088, 0.04), (0.068, 0.055, 0.0))]
        web = flattened(ball(wrist + (side * 0.012, -0.045, 0.03), (0.06, 0.05, 0.05)), 2, wrist[2] + 0.035, 0.5)
        shape = melted(0.03, line, paw(wrist, tips, 0.03, 0.0125, web=web))
        pale = lambda p: soft(-p[:, 1], -(y - 0.24), -(y - 0.33)) * 0.55
        low = (min(side * 0.12, side * 0.53), 0.53, -0.1), (max(side * 0.12, side * 0.53), 1.1, 0.22)
        one.add_skin("wet", shape, painted(MAIN, (lambda p: soft(-p[:, 2] + 0.05 * lumps(p, 3, 0.1), -0.06, 0.1) * 0.7, BACK), (pale, WEB)), f"arm_{name}", *low, 0.022)
        for tip in tips:
            one.add_solid([*(tip + 0.008 * np.array(c) for c in ((1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1))), tip + 1.9 * 0.013 * (tip - wrist) / np.linalg.norm(tip - wrist)], CLAW, f"arm_{name}", edge=0.001, kind="horn")

    one.pair(arm)

    def leg(side, _):
        """It points forwards, and the foot stands up, so that its web is seen from the front."""
        out = 0.185
        line = limb((side * (out - 0.045), 0.55, 0.1, 0.12), (side * (out - 0.01), 0.535, 0.28, 0.108), (side * out, 0.545, 0.41, 0.085))
        heel = np.array((side * out, 0.545, 0.44))
        tips = [heel + (side * a, b, c) for a, b, c in ((-0.095, 0.105, 0.05), (-0.035, 0.15, 0.06), (0.035, 0.152, 0.06), (0.1, 0.11, 0.045))]
        web = flattened(ball(heel + (0.0, 0.065, 0.03), (0.095, 0.085, 0.07)), 2, heel[2] + 0.032, 0.34)
        shape = melted(0.035, line, paw(heel, tips, 0.04, 0.0145, web=web))
        sole = lambda p: soft(p[:, 2] + 0.15 * (p[:, 1] - 0.55), 0.455, 0.505) * 0.75
        low = (min(side * -0.01, side * 0.38), 0.38, -0.08), (max(side * -0.01, side * 0.38), 0.76, 0.58)
        one.add_skin("wet", shape, painted(MAIN, (lambda p: soft(lumps(p, 5, 0.05), 0.5, 1.1) * 0.5, BACK), (sole, WEB)), "feet", *low, 0.0245)
        for tip in tips:
            one.add_solid([*(tip + 0.0095 * np.array(c) for c in ((1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1))), tip + 0.03 * (tip - heel) / np.linalg.norm(tip - heel)], CLAW, "feet", edge=0.001, kind="horn")

    one.pair(leg)

    one.bone("tail", "body", (0, 0.56, -0.28))
    tail = limb((0, 0.58, -0.22, 0.13), (0.02, 0.53, -0.42, 0.115), (0.06, 0.55, -0.58, 0.095), (0.1, 0.62, -0.7, 0.05))
    one.add_skin("wet", flattened(tail, 1, 0.55, 0.8), skin_of(lambda p: soft(-p[:, 1], -0.56, -0.47) * 0.7), "tail", (-0.18, 0.38, -0.8), (0.24, 0.76, -0.05), 0.041)


one = Fine("dewdrop", shoulder=(0.3, 0.95, 0.04))
head(one)
body(one)
made(one)
