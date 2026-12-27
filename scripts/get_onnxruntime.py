"""Prepares ONNX Runtime for Windows. It runs the search model (PRD section 7.6).

    python3 scripts/get_onnxruntime.py FOLDER

Makes FOLDER/onnxruntime, on Windows or inside WSL. It needs Visual Studio with C++. Hobha loads these files only
when it searches by meaning, so without them everything else works.

Linux and macOS do not need this. Never use Microsoft's files for those two: they report to Microsoft how they are
used. This one for Windows has no such part, which was checked. Check that again before changing the version.
"""

import argparse
import hashlib
import shutil
import sys
import zipfile
from pathlib import Path

from get_postgres import copy_cpp_runtime, delete, download, retry

NAME = "onnxruntime-win-x64-1.31.0"
CHECKSUM = "3958d8a44984160692c1b4ffd0de3cb48f8c39f9d34bb31e433db06e30b82195"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    folder = parser.parse_args().folder.resolve()
    folder.mkdir(parents=True, exist_ok=True)
    finished = folder / "onnxruntime"
    if finished.exists():
        sys.exit(f"{finished} exists already. Delete it first to make a new one.")

    work = folder / "onnxruntime.new"  # so that a broken download never looks finished
    delete(work)
    work.mkdir()
    archive = work / f"{NAME}.zip"
    url = f"https://github.com/microsoft/onnxruntime/releases/download/v{NAME.rsplit('-', 1)[1]}/{archive.name}"
    print("downloading", url, flush=True)
    retry(lambda: download(url, archive))
    actual = hashlib.sha256(archive.read_bytes()).hexdigest()
    if actual != CHECKSUM:
        sys.exit(f"{archive.name}: the checksum is {actual}, not {CHECKSUM}")

    # Only the library and its licences. The rest is for people who write programs with it.
    ready = work / "ready"
    ready.mkdir()
    with zipfile.ZipFile(archive) as files:
        for path in ("lib/onnxruntime.dll", "LICENSE", "ThirdPartyNotices.txt"):
            with files.open(f"{NAME}/{path}") as source, (ready / Path(path).name).open("wb") as out:
                shutil.copyfileobj(source, out)
    copy_cpp_runtime(ready, "vcruntime140", "vcruntime140_1", "msvcp140", "msvcp140_1")
    ready.rename(finished)
    delete(work)
    print("made", finished)


if __name__ == "__main__":
    main()
