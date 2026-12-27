"""Prepares the Postgres that Hobha starts itself, with pgvector (PRD section 4.3).

    python3 scripts/get_postgres.py FOLDER [--windows]

Makes FOLDER/postgres, for this computer. Inside WSL, `--windows` makes the one for Windows; FOLDER must
then be on a Windows drive. It needs git and a C compiler: on Windows, Visual Studio with C++.
"""

import argparse
import hashlib
import platform
import shutil
import subprocess
import sys
import tarfile
import urllib.request
from pathlib import Path

POSTGRES = "18.7.0"
PGVECTOR = "f37c13f68b57d2c3472b2214fbcff699d6d34876"  # v0.8.7
# The name of each download, and the checksum it must have.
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
    subprocess.run([str(part) for part in command], check=True, **options)


def output(*command) -> str:
    return subprocess.check_output([str(part) for part in command], text=True).strip()


def retry(action, attempts=5):
    """Downloads again if the network drops or stalls."""
    for attempt in range(1, attempts + 1):
        try:
            return action()
        except (OSError, subprocess.SubprocessError) as error:
            if attempt == attempts:
                raise
            print(f"attempt {attempt} failed: {error}", flush=True)


def download(url: str, file: Path):
    with urllib.request.urlopen(url, timeout=15) as reply, file.open("wb") as out:
        shutil.copyfileobj(reply, out)


def delete(folder: Path):
    for path in folder.rglob("*"):
        if not path.is_symlink():
            path.chmod(0o700)  # Windows does not delete git's files while they are read-only
    shutil.rmtree(folder, ignore_errors=True)


def build_unix(source: Path, postgres: Path):
    config = postgres / "bin/pg_config"
    for flag in ("--pkglibdir", "--sharedir"):
        if not Path(output(config, flag)).resolve().is_relative_to(postgres.resolve()):
            sys.exit(f"pg_config {flag} points outside {postgres}")
    # OPTFLAGS= keeps out instructions that only this computer's processor has.
    options = [f"PG_CONFIG={config}", "OPTFLAGS=", "with_llvm=no", "CC=cc"]
    if platform.system() == "Darwin":
        options.append(f"PG_SYSROOT={output('xcrun', '--show-sdk-path')}")
    run("make", "-C", source, "-j4", *options)
    run("make", "-C", source, "install", *options)


def find_studio() -> str:
    """The folder of Visual Studio, as Windows writes it."""
    drive = "/mnt/c" if platform.system() == "Linux" else "C:"
    vswhere = f"{drive}/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe"
    return output(vswhere, "-latest", "-products", "*", "-property", "installationPath")


def copy_cpp_runtime(folder: Path, *names):
    """Microsoft's C++ runtime. Many computers have it from another program, but not all. Microsoft allows apps
    to bring these files along."""
    studio = find_studio()
    studio = Path(output("wslpath", "-u", studio) if platform.system() == "Linux" else studio)
    runtimes = sorted(studio.glob("VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT"))
    if not runtimes:
        sys.exit(f"Microsoft's C++ runtime is not in {studio}")
    for name in names:
        shutil.copy(runtimes[-1] / f"{name}.dll", folder)


def build_windows(source: Path, postgres: Path):
    inside_wsl = platform.system() == "Linux"
    def name(path: Path):  # as Windows writes it
        return output("wslpath", "-w", path) if inside_wsl else path

    studio = find_studio()
    (source / "build_hobha.bat").write_text(
        f'call "{studio}\\VC\\Auxiliary\\Build\\vcvars64.bat" || exit /b 1\n'
        f'set "PGROOT={name(postgres)}"\n'
        "nmake /NOLOGO /F Makefile.win || exit /b 1\n"
        "nmake /NOLOGO /F Makefile.win install || exit /b 1\n",
        newline="\r\n",
    )
    # Not with its path on Windows: cmd would take the "/c" in "C:/Windows/System32/cmd.exe" for an option.
    cmd = "/mnt/c/Windows/System32/cmd.exe" if inside_wsl else "cmd"
    run(cmd, "/d", "/c", ".\\build_hobha.bat", cwd=source)

    # Without these, Postgres ends without a message.
    copy_cpp_runtime(postgres / "bin", "vcruntime140", "vcruntime140_1", "msvcp140")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--windows", action="store_true", help="from WSL: make the one for Windows")
    arguments = parser.parse_args()
    folder = arguments.folder.resolve()
    folder.mkdir(parents=True, exist_ok=True)
    finished = folder / "postgres"
    if finished.exists():
        sys.exit(f"{finished} exists already. Delete it first to make a new one.")

    computer = ("Windows", "AMD64") if arguments.windows else (platform.system(), platform.machine())
    if computer not in TARGETS:
        sys.exit(f"there is no Postgres for {computer} here yet")
    target, checksum = TARGETS[computer]
    # The work happens next to the result, so that a broken build never looks finished. It is a normal
    # folder: on Windows, Python makes its temporary ones unreadable for programs with fewer rights, and
    # Postgres gives up its rights when an administrator starts it.
    work = folder / "postgres.new"
    delete(work)
    work.mkdir()
    archive = work / f"postgresql-{POSTGRES}-{target}.tar.gz"
    url = f"https://github.com/theseus-rs/postgresql-binaries/releases/download/{POSTGRES}/{archive.name}"
    print("downloading", url, flush=True)
    retry(lambda: download(url, archive))
    actual = hashlib.sha256(archive.read_bytes()).hexdigest()
    if actual != checksum:
        sys.exit(f"{archive.name}: the checksum is {actual}, not {checksum}")
    with tarfile.open(archive) as tar:
        tar.extractall(work, filter="data")
    postgres = work / f"postgresql-{POSTGRES}-{target}"

    source = work / "pgvector"
    run("git", "init", "-q", source)
    retry(lambda: run("git", "-C", source, "fetch", "-q", "--depth", "1",
                      "https://github.com/pgvector/pgvector.git", PGVECTOR, timeout=20))
    run("git", "-C", source, "checkout", "-q", "FETCH_HEAD")
    (build_windows if computer[0] == "Windows" else build_unix)(source, postgres)
    shutil.copy(source / "LICENSE", postgres / "LICENSE-pgvector")
    postgres.rename(finished)
    delete(work)
    print("made", finished)


if __name__ == "__main__":
    main()
