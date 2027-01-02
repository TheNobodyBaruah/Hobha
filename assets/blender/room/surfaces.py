"""The surfaces of the realistic living room (M9.5): wood, brick, plaster, cloth and the carpet. Everything is calculated
here from noise, so there is no foreign picture in it. Each picture can be laid beside itself without a seam.

    blender --background --python assets/blender/room/surfaces.py -- OUTPUT_FOLDER
"""

import sys
from pathlib import Path

import bpy
import numpy as np

OUT = Path(sys.argv[sys.argv.index("--") + 1])
N = 1024
Y, X = np.mgrid[0:N, 0:N] / N


def noise(seed, wide, high, n=N):
    """Soft noise that repeats. `wide` and `high` say how many blobs there are across the picture."""
    random = np.random.default_rng(seed)
    fx, fy = np.fft.fftfreq(n) * n, np.fft.fftfreq(n) * n
    keep = np.exp(-((fx[None, :] / wide) ** 2 + (fy[:, None] / high) ** 2))
    field = np.fft.ifft2(np.fft.fft2(random.standard_normal((n, n))) * keep).real
    return field / field.std()


def layers(seed, wide, high, count=4):
    return sum(noise(seed + i, wide * 2**i, high * 2**i) * 0.5**i for i in range(count)) / 1.15


def mix(a, b, t):
    t = np.clip(t, 0, 1)[..., None]
    return np.asarray(a) * (1 - t) + np.asarray(b) * t


def smooth(x, low, high):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def relief(height, strength):
    """Light and shadow of small bumps, as a picture of directions."""
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * strength
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * strength
    n = np.stack([-dx, -dy, np.ones_like(dx)], -1)
    return n / np.linalg.norm(n, axis=-1, keepdims=True) * 0.5 + 0.5


def save(name, picture, quality=88):
    """The first row of the field is the lower edge of the picture."""
    high, wide = picture.shape[:2]
    image = bpy.data.images.new(name, wide, high)
    image.colorspace_settings.name = "Non-Color"  # the numbers go into the file as they are
    full = np.ones((high, wide, 4), np.float32)
    full[..., :3] = np.clip(picture, 0, 1)
    image.pixels.foreach_set(full.ravel())
    image.file_format = "JPEG"
    image.filepath_raw = str(OUT / f"{name}.jpg")
    image.save(quality=quality)
    print(name, (OUT / f"{name}.jpg").stat().st_size // 1024, "kB")


def grain(seed, long=3, fine=90):
    """Wood: lines along x, which bend a little."""
    bend = layers(seed, long * 0.6, 3, 2) * 0.35
    rings = np.sin(2 * np.pi * (Y * 9 + bend * 1.1)) * 0.5 + 0.5
    lines = layers(seed + 10, long, fine, 3)
    pores = np.clip(noise(seed + 20, 9, 260) - 1.15, 0, 1)
    return rings, lines, pores


def planks():
    """2.4 m by 2.4 m: twelve boards, each with two ends somewhere."""
    random = np.random.default_rng(5)
    rows = 12
    row = (Y * rows).astype(int)
    rings, lines, pores = grain(40)
    picture, height = np.zeros((N, N, 3)), np.zeros((N, N))
    dark, light = np.array([0.335, 0.195, 0.115]), np.array([0.60, 0.395, 0.245])
    for r in range(rows):
        here = row == r
        shift, start = random.integers(0, N, 2)
        ends = (X + start / N) % 1
        board = (ends > 0.47).astype(int)
        for b in (0, 1):
            one = here & (board == b)
            s = int(shift + b * 333)
            t = 0.45 + 0.16 * (np.roll(rings, s, (1)) - 0.5) + 0.13 * np.roll(lines, (s, s * 3), (0, 1)) + random.normal(0, 0.13)
            p = np.roll(pores, (s, s), (0, 1))
            picture[one] = (mix(dark, light, t) * (1 - 0.45 * p[..., None]))[one]
            height[one] = (-0.25 * p + 0.06 * np.roll(lines, (s, s * 3), (0, 1)))[one]
        side = np.abs((Y * rows) % 1 - 0.5) * 2
        end = np.minimum(np.abs(ends - 0.47), np.minimum(ends, 1 - ends)) * rows / 1.0
        gap = np.maximum(smooth(side, 0.955, 0.985), 1 - smooth(end, 0.02, 0.05))
        picture[here] *= (1 - 0.72 * gap[..., None])[here]
        height[here] -= (1.3 * gap)[here]
    save("planks", picture)
    save("planks-relief", relief(height, 1.6))


def oak():
    rings, lines, pores = grain(70, long=2)
    t = 0.5 + 0.3 * (rings - 0.5) + 0.16 * lines
    picture = mix([0.58, 0.43, 0.30], [0.88, 0.74, 0.58], t) * (1 - 0.4 * pores[..., None])
    save("oak", picture)
    save("oak-relief", relief(-0.3 * pores + 0.08 * lines, 1.4))


def plaster():
    big, small = layers(90, 3, 3), layers(95, 60, 60, 3)
    picture = np.repeat((0.90 + 0.018 * big + 0.012 * small)[..., None], 3, -1)
    save("plaster", picture, 80)


def stone():
    big, small = layers(110, 5, 5, 5), layers(120, 90, 90, 3)
    t = 0.5 + 0.2 * big + 0.1 * small
    picture = mix([0.55, 0.52, 0.49], [0.92, 0.89, 0.84], t)
    save("stone", picture, 84)
    save("stone-relief", relief(0.12 * big + 0.1 * small, 1.5), 84)


def weave():
    """Coarse cloth: threads over and under each other."""
    c = 64
    u, v = X * c, Y * c
    over = (np.floor(u) + np.floor(v)) % 2
    a = np.sin(np.pi * (u % 1)) ** 0.6
    b = np.sin(np.pi * (v % 1)) ** 0.6
    height = np.where(over > 0, a * (0.6 + 0.4 * b), b * (0.6 + 0.4 * a))
    rough = layers(130, 50, 50, 3)
    picture = np.repeat((0.62 + 0.26 * height + 0.05 * rough + 0.03 * layers(140, 4, 4, 3))[..., None], 3, -1)
    save("weave", picture, 84)
    save("weave-relief", relief(height * 0.9 + 0.1 * rough, 1.6), 84)


def carpet():
    """The whole carpet is one picture. Its pattern was made up for Hobha: a wide wreath of leaves between two stripes."""
    n = 2048
    y, x = (np.mgrid[0:n, 0:n] + 0.5) / n * 2 - 1
    far = np.hypot(x, y)
    turn = np.arctan2(y * 4.8, x * 6.6)
    large = lambda field: field.repeat(2, 0).repeat(2, 1)
    knots = noise(150, 420, 420, n) * 0.8 + 0.5 * large(layers(151, 120, 120, 2))
    wool = np.array([0.80, 0.72, 0.58])
    red, teal, gold, deep = (np.array(c) for c in ([0.55, 0.20, 0.16], [0.13, 0.33, 0.35], [0.74, 0.55, 0.27], [0.20, 0.13, 0.12]))
    picture = np.broadcast_to(wool, (n, n, 3)).copy()
    lay = lambda colour, much: picture.__setitem__(slice(None), mix(picture, colour, much))
    edge = far + 0.0035 * knots
    lay(red, smooth(edge, 0.900, 0.908))
    lay(gold, smooth(edge, 0.930, 0.936) * (1 - smooth(edge, 0.942, 0.948)))
    lay(teal, smooth(edge, 0.965, 0.972))
    lay(teal, smooth(edge, 0.640, 0.646) * (1 - smooth(edge, 0.660, 0.666)))
    # Leaves along a wave, between the stripes.
    t = turn / (2 * np.pi) * 44
    wave = 0.775 + 0.030 * np.sin(2 * np.pi * t / 2)
    lay(deep, 1 - smooth(np.abs(edge - wave), 0.004, 0.008))
    for side, colour in ((1, teal), (-1, red)):
        u = (t + 0.25 * side) % 1 - 0.5
        v = (edge - wave) * side
        leaf = (u - 0.9 * (v - 0.04) * 8 * 0.5) ** 2 / 0.05 + (v - 0.045) ** 2 / 0.0011
        lay(colour, 1 - smooth(leaf, 0.8, 1.0))
    # A quiet star in the middle, which the table mostly hides.
    lay(gold, 1 - smooth(np.abs(edge - 0.40 - 0.03 * np.cos(turn * 12)), 0.004, 0.008))
    picture *= (1 + 0.055 * knots + 0.05 * large(layers(160, 7, 7, 3)))[..., None]
    save("carpet", picture, 82)


def brick_dust():
    """Fired clay. The joints between the bricks are real gaps in the shape."""
    big, small = layers(170, 6, 6, 4), layers(180, 110, 110, 3)
    spots = np.clip(noise(190, 40, 40) - 1.3, 0, 1)
    picture = mix([0.60, 0.50, 0.46], [0.98, 0.88, 0.82], 0.5 + 0.2 * big + 0.12 * small) * (1 - 0.5 * spots[..., None])
    save("clay", picture, 86)
    save("clay-relief", relief(0.25 * small + 0.15 * big - 0.6 * spots, 1.6), 84)


if __name__ == "__main__":
    for make in (planks, oak, plaster, stone, weave, carpet, brick_dust):
        make()
