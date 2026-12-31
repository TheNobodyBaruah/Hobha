"""Prepares ffmpeg, which writes the recordings (PRD section 4.2).

    python3 scripts/get_ffmpeg.py FOLDER [--windows]

Makes FOLDER/ffmpeg, for this computer. Inside WSL, `--windows` gets the one for Windows.

It is a separate program under the LGPL, without the parts that are under the GPL (x264 and x265 are such parts). Never
take a build with "gpl" in its name. The builds of one day disappear after two weeks, but the last one of a month
stays for two years.

There is none for the Mac there. Until Hobha has a build of its own, HOBHA_FFMPEG_DIR says where another one is, for
example `$(brew --prefix ffmpeg)`. That one may be under the GPL, so it must never go into a release.
"""

import argparse
import hashlib
import platform
import shutil
import sys
import tarfile
import zipfile
from pathlib import Path

from get_postgres import delete, download, retry

RELEASE = "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45"
VERSION = "n9.1-7-gb19b76de55"
# The name of each download, and the checksum it must have.
TARGETS = {
    ("Linux", "x86_64"): (f"ffmpeg-{VERSION}-linux64-lgpl-shared-9.1", ".tar.xz",
        "aa4a7da5ba80ffa819dd4eed785a40a5b3e28b513d72e48670208ec8f2afbbfc"),
    ("Windows", "AMD64"): (f"ffmpeg-{VERSION}-win64-lgpl-shared-9.1", ".zip",
        "6a8af335105d39a89a4314b03d913e5e2d37a54301ba3c88e9d4a02b04fdced7"),
}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--windows", action="store_true", help="from WSL: get the one for Windows")
    arguments = parser.parse_args()
    folder = arguments.folder.resolve()
    folder.mkdir(parents=True, exist_ok=True)
    finished = folder / "ffmpeg"
    if finished.exists():
        sys.exit(f"{finished} exists already. Delete it first to make a new one.")

    computer = ("Windows", "AMD64") if arguments.windows else (platform.system(), platform.machine())
    if computer not in TARGETS:
        sys.exit(f"there is no ffmpeg for {computer} here yet. Set HOBHA_FFMPEG_DIR to one that you have.")
    name, ending, checksum = TARGETS[computer]
    work = folder / "ffmpeg.new"  # so that a broken download never looks finished
    delete(work)
    work.mkdir()
    archive = work / f"{name}{ending}"
    print("downloading", f"{RELEASE}/{archive.name}", flush=True)
    retry(lambda: download(f"{RELEASE}/{archive.name}", archive))
    actual = hashlib.sha256(archive.read_bytes()).hexdigest()
    if actual != checksum:
        sys.exit(f"{archive.name}: the checksum is {actual}, not {checksum}")
    if ending == ".zip":
        with zipfile.ZipFile(archive) as files:
            files.extractall(work)
    else:
        with tarfile.open(archive) as files:
            files.extractall(work, filter="data")

    # Only the program, its libraries and the licence. Hobha needs neither the player nor the files for developers.
    made, ready = work / name, work / "ready"
    (ready / "bin").mkdir(parents=True)
    shutil.copy(made / "LICENSE.txt", ready)
    for file in made.glob("bin/*"):
        if file.stem not in ("ffplay", "ffprobe"):
            shutil.copy(file, ready / "bin")
    if computer[0] == "Linux":
        (ready / "lib").mkdir()
        for file in made.glob("lib/*.so.*"):
            shutil.copy(file, ready / "lib", follow_symlinks=False)
    ready.rename(finished)
    delete(work)
    print("made", finished)


if __name__ == "__main__":
    main()
