"""Spike S1: unpack Postgres and build pgvector into it.

Usage: prepare.py WORK_DIR [--archives DIR_WITH_DOWNLOADED_ARCHIVES]
Prints the finished Postgres folder as its last line.
"""

import argparse
import hashlib
import os
import platform
import shutil
import subprocess
import sys
import tarfile
import urllib.request
from pathlib import Path

PG = "18.7.0"
PGVECTOR_COMMIT = "f37c13f68b57d2c3472b2214fbcff699d6d34876"  # v0.8.7
TARGETS = {
    ("Linux", "x86_64"): ("x86_64-unknown-linux-gnu",
        "53ca01952cb581145e4fb16b6b3b675da345a82879f350707b9f65863a0642f4"),
    ("Windows", "AMD64"): ("x86_64-pc-windows-msvc",
        "6e054adb854dbed1f78f9933a1c65737d85a47d2446ce0e9b5f055fb3794fe5c"),
    ("Darwin", "arm64"): ("aarch64-apple-darwin",
        "86456c0ed99d2466524eaa074db6580cf7d748b91042e252c83eaca9a9d216e7"),
}


def run(*command, **options):
    print("+", *command, flush=True)
    subprocess.run([str(c) for c in command], check=True, **options)


def retry(action, attempts=5):
    """Runs a download again if the network drops or stalls."""
    for attempt in range(1, attempts + 1):
        try:
            return action()
        except (OSError, subprocess.SubprocessError) as error:
            if attempt == attempts:
                raise
            print(f"attempt {attempt} failed: {error}", flush=True)


def download(url: str, target: Path):
    with urllib.request.urlopen(url, timeout=15) as reply, target.open("wb") as out:
        shutil.copyfileobj(reply, out)


def size_mb(folder: Path) -> float:
    return sum(f.stat().st_size for f in folder.rglob("*") if f.is_file()) / 1e6


def build_unix(source: Path, pg: Path):
    config = pg / "bin/pg_config"
    for flag in ("--pkglibdir", "--sharedir"):
        found = Path(subprocess.check_output([config, flag], text=True).strip()).resolve()
        if not found.is_relative_to(pg.resolve()):
            sys.exit(f"pg_config {flag} points outside the unpacked folder: {found}")
    # OPTFLAGS= stops the build from using instructions only this computer's processor has.
    options = [f"PG_CONFIG={config}", "OPTFLAGS=", "with_llvm=no", "CC=cc"]
    if platform.system() == "Darwin":
        sdk = subprocess.check_output(["xcrun", "--show-sdk-path"], text=True).strip()
        options.append(f"PG_SYSROOT={sdk}")
    run("make", "-C", source, "-j4", *options)
    run("make", "-C", source, "install", *options)


def build_windows(source: Path, pg: Path):
    vswhere = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
    studio = subprocess.check_output(
        [str(vswhere), "-latest", "-products", "*", "-property", "installationPath"], text=True
    ).strip()
    script = source / "build_hobha.bat"
    script.write_text(
        f'call "{studio}\\VC\\Auxiliary\\Build\\vcvars64.bat" || exit /b 1\n'
        f'set "PGROOT={pg}"\n'
        "nmake /NOLOGO /F Makefile.win || exit /b 1\n"
        "nmake /NOLOGO /F Makefile.win install || exit /b 1\n"
    )
    run("cmd", "/d", "/c", script, cwd=source)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("work", type=Path)
    parser.add_argument("--archives", type=Path)
    args = parser.parse_args()
    work = args.work.resolve()
    work.mkdir(parents=True, exist_ok=True)

    target, expected = TARGETS[platform.system(), platform.machine()]
    name = f"postgresql-{PG}-{target}"
    pg = work / name
    if pg.exists():
        sys.exit(f"{pg} already exists. Use a new work folder.")

    archive = (args.archives or work) / f"{name}.tar.gz"
    if not archive.exists():
        url = f"https://github.com/theseus-rs/postgresql-binaries/releases/download/{PG}/{archive.name}"
        print("downloading", url, flush=True)
        retry(lambda: download(url, archive))
    actual = hashlib.sha256(archive.read_bytes()).hexdigest()
    if actual != expected:
        sys.exit(f"{archive.name}: checksum is {actual}, expected {expected}")
    with tarfile.open(archive) as tar:
        tar.extractall(work, filter="data")
    before = size_mb(pg)

    source = work / "pgvector"
    run("git", "init", "-q", source)
    retry(lambda: run("git", "-C", source, "fetch", "-q", "--depth", "1",
                      "https://github.com/pgvector/pgvector.git", PGVECTOR_COMMIT, timeout=20))
    run("git", "-C", source, "checkout", "-q", "FETCH_HEAD")
    (build_windows if platform.system() == "Windows" else build_unix)(source, pg)

    print(f"RESULT unpacked size: {before:.0f} MB, with pgvector: {size_mb(pg):.0f} MB, "
          f"archive: {archive.stat().st_size / 1e6:.0f} MB")
    print(pg)


if __name__ == "__main__":
    main()
