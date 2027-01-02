"""The skins of the finer characters (STG-16): wet skin, cracked rock and velvet. Everything is calculated from noise, so there
is no foreign picture in it. Red and green say in which direction a bump leans, and blue how high it is. Hobha lays each
picture around a character from three sides, so the models need no places on a picture of their own.

    blender --background --python assets/blender/fine/skins.py -- OUTPUT_FOLDER
"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "room"))
from surfaces import N, X, Y, layers, noise, relief, save, smooth  # noqa: E402


def skin(name, height, strength):
    picture = relief(height, strength)
    low, high = np.percentile(height, [0.5, 99.5])
    picture[..., 2] = np.clip((height - low) / (high - low), 0, 1)
    save(name, picture, 92)


def cells(seed, count, x, y):
    """Plates around random places: how far a point is from the nearest and the second nearest, and which one is nearest."""
    random = np.random.default_rng(seed)
    side = int(round(count**0.5))
    places = (np.stack(np.meshgrid(np.arange(side), np.arange(side)), -1).reshape(-1, 2) + random.uniform(0.08, 0.92, (side * side, 2))) / side
    first, second, which = np.full(x.shape, 9.0), np.full(x.shape, 9.0), np.zeros(x.shape, int)
    for i, (px, py) in enumerate(places):
        dx, dy = (x - px + 0.5) % 1 - 0.5, (y - py + 0.5) % 1 - 0.5
        far = np.hypot(dx, dy)
        nearer = far < first
        second = np.where(nearer, first, np.minimum(second, far))
        which = np.where(nearer, i, which)
        first = np.where(nearer, far, first)
    return first * side, second * side, which, places


def rock():
    """Plates with deep cracks between them, finer cracks in some plates, and a grain."""
    x, y = (X + 0.012 * layers(300, 9, 9, 3)) % 1, (Y + 0.012 * layers(310, 9, 9, 3)) % 1
    first, second, which, places = cells(320, 49, x, y)
    random = np.random.default_rng(321)
    level, lean = random.uniform(-0.5, 0.5, len(places)), random.uniform(-1, 1, (len(places), 2))
    dx, dy = (x - places[which, 0] + 0.5) % 1 - 0.5, (y - places[which, 1] + 0.5) % 1 - 0.5
    plate = 0.9 * level[which] + 5.0 * (lean[which, 0] * dx + lean[which, 1] * dy)
    edge = smooth(second - first, 0.0, 0.16 + 0.05 * layers(330, 6, 6, 2))
    one, two, small, _ = cells(340, 256, (x + 0.006 * noise(341, 30, 30)) % 1, (y + 0.006 * noise(342, 30, 30)) % 1)
    some = smooth(layers(350, 4, 4, 2), 0.0, 0.7)
    fine = (1 - smooth(two - one, 0.0, 0.10)) * some
    grain = 0.16 * layers(360, 60, 60, 3) + 0.14 * layers(370, 14, 14, 3)
    skin("rock", 1.0 * plate + 2.6 * (edge - 1) - 0.8 * fine + grain, 0.55)


def wet():
    """Smooth skin with soft folds, tiny pores, and drops of water on it."""
    folds = 0.55 * layers(400, 16, 6, 3) + 0.25 * layers(405, 46, 16, 2)
    pores = np.clip(noise(410, 110, 110) - 0.9, 0, 2)
    height = 0.55 * folds - 0.22 * pores
    random = np.random.default_rng(420)
    for _ in range(190):
        px, py = random.uniform(0, 1, 2)
        size = 0.003 + 0.0095 * random.random() ** 3.5
        high = size * random.uniform(1.0, 1.35)
        dx, dy = (X - px + 0.5) % 1 - 0.5, (Y - py + 0.5) % 1 - 0.5
        near = np.sqrt(np.clip(1 - (dx / size) ** 2 - (dy / high) ** 2, 0, 1))
        height = np.maximum(height, np.where(near > 0, height * 0.3 + near * size * 260, -9))
    skin("wet", height, 0.9)


def velvet():
    """Short, dense threads that were brushed downwards, in soft tufts."""
    bend = 0.010 * layers(500, 7, 7, 2)
    threads = noise(510, 210, 26) + 0.6 * noise(511, 120, 14)
    column = ((X + bend) * N).astype(int) % N
    threads = np.take_along_axis(threads, column, 1)
    tufts = layers(520, 26, 11, 3)
    skin("velvet", 0.34 * threads + 0.7 * tufts, 0.85)


if __name__ == "__main__":
    for make in [one for one in (wet, rock, velvet) if one.__name__ in sys.argv] or (wet, rock, velvet):
        make()
