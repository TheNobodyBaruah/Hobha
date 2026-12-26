"""Builds finished creatures for Hobha (PRD section 7.8, "Asset pipeline"):

    blender --background --python assets/blender/build.py -- emberling petalmoth

The files go to `assets/models`. With `--blend DIRECTORY`, a Blender file of each creature is also saved, for
looking at it or polishing it by hand. Hobha itself does not need Blender.
"""

import importlib
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here))

names = sys.argv[sys.argv.index("--") + 1 :]
blend = None
if "--blend" in names:
    i = names.index("--blend")
    blend = Path(names[i + 1]).resolve()
    del names[i : i + 2]

for name in names:
    figure = importlib.import_module(name).figure()
    figure.save(str(here.parent / "models" / f"{name}.glb"), blend and str(blend / f"{name}.blend"))
    print(f"{name}: done")
