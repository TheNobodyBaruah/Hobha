"""Prepares ONNX Runtime, the program part that runs the search model (PRD section 7.6).

    python3 scripts/get_onnxruntime.py FOLDER [--windows]

Makes FOLDER/onnxruntime, for this computer. Inside WSL, `--windows` makes the one for Windows. Hobha loads it
only when it searches by meaning, so without it everything else works.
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

VERSION = "1.31.0"
# The name of each download, the checksum it must have, and the file that Hobha loads.
TARGETS = {
    ("Linux", "x86_64"): (f"onnxruntime-linux-x64-{VERSION}.tgz",
        "cc5c72baf5ae5c8238a6841f0897227be2d02826b9cf98eaf02fdefaeeb03a57",
        f"libonnxruntime.so.{VERSION}", "libonnxruntime.so"),
    ("Windows", "AMD64"): (f"onnxruntime-win-x64-{VERSION}.zip",
        "3958d8a44984160692c1b4ffd0de3cb48f8c39f9d34bb31e433db06e30b82195",
        "onnxruntime.dll", "onnxruntime.dll"),
    ("Darwin", "arm64"): (f"onnxruntime-osx-arm64-{VERSION}.tgz",
        "1031b36dd3bdaa8d976a6130d9cf2a05e9be320b93ae804f8427b91dc3432afc",
        f"libonnxruntime.{VERSION}.dylib", "libonnxruntime.dylib"),
}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--windows", action="store_true", help="from WSL: make the one for Windows")
    arguments = parser.parse_args()
    folder = arguments.folder.resolve()
    folder.mkdir(parents=True, exist_ok=True)
    finished = folder / "onnxruntime"
    if finished.exists():
        sys.exit(f"{finished} exists already. Delete it first to make a new one.")

    computer = ("Windows", "AMD64") if arguments.windows else (platform.system(), platform.machine())
    if computer not in TARGETS:
        sys.exit(f"there is no ONNX Runtime for {computer} here yet")
    name, checksum, library, short = TARGETS[computer]
    work = folder / "onnxruntime.new"  # so that a broken download never looks finished
    delete(work)
    work.mkdir()
    archive = work / name
    url = f"https://github.com/microsoft/onnxruntime/releases/download/v{VERSION}/{name}"
    print("downloading", url, flush=True)
    retry(lambda: download(url, archive))
    actual = hashlib.sha256(archive.read_bytes()).hexdigest()
    if actual != checksum:
        sys.exit(f"{name}: the checksum is {actual}, not {checksum}")

    # Only the library and its licences. The rest is for people who write programs with it.
    ready = work / "ready"
    ready.mkdir()
    inside = name.removesuffix(".zip").removesuffix(".tgz")
    wanted = {f"{inside}/lib/{library}": short, f"{inside}/LICENSE": "LICENSE",
              f"{inside}/ThirdPartyNotices.txt": "ThirdPartyNotices.txt"}
    with zipfile.ZipFile(archive) if name.endswith(".zip") else tarfile.open(archive) as files:
        read = files.open if name.endswith(".zip") else files.extractfile
        for path, short in wanted.items():
            try:
                source = read(path)
            except KeyError:
                source = read(f"./{path}")
            with source, (ready / short).open("wb") as out:
                shutil.copyfileobj(source, out)
    ready.rename(finished)
    delete(work)
    print("made", finished)


if __name__ == "__main__":
    main()
