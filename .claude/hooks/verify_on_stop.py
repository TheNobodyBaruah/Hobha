"""Before Claude finishes: run the full checks if code changed since they last ran.

Exit code 2 sends Claude back to fix the problem. The same failure is only sent back once, so
Claude can still stop to ask the owner something; the owner then sees a warning instead.
"""

# The Python that comes with macOS is 3.9, which cannot read `str | None` without this.
from __future__ import annotations

import hashlib
import json
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(os.environ["CLAUDE_PROJECT_DIR"])
NOT_CODE = ("docs/", ".claude/")
TAIL = 4000  # characters of output to show for each failed check


def git(*args: str) -> str:
    return subprocess.run(
        ["git", "-C", str(ROOT), *args], capture_output=True, text=True, check=True
    ).stdout


def fingerprint() -> str:
    """Changes whenever a code file is added, removed or edited, committed or not."""
    digest = hashlib.sha256()
    names = git("ls-files", "-z", "--cached", "--others", "--exclude-standard").split("\0")
    for name in sorted(set(names)):
        if not name or name.startswith(NOT_CODE) or name.endswith(".md"):
            continue
        try:
            info = (ROOT / name).stat()
        except FileNotFoundError:
            continue
        digest.update(f"{name}\0{info.st_size}\0{info.st_mtime_ns}\n".encode())
    return digest.hexdigest()


def run(command: list[str]) -> str | None:
    """Returns None if the check passed, or a description of the failure."""
    title = " ".join(command)
    try:
        done = subprocess.run(
            command, cwd=ROOT, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT
        )
    except FileNotFoundError:
        return f"## {title}\n{command[0]} is not on PATH."
    if done.returncode == 0:
        return None
    return f"## {title} (exit code {done.returncode})\n{done.stdout[-TAIL:]}"


def edited_migrations() -> str | None:
    if subprocess.run(["git", "-C", str(ROOT), "rev-parse", "-q", "--verify", "HEAD"],
                      capture_output=True).returncode != 0:
        return None  # nothing committed yet
    changed = git("diff", "HEAD", "--name-only", "--no-renames", "--diff-filter=MD",
                  "--", ":(glob)**/migrations/**")
    if not changed:
        return None
    return f"## Committed migrations were changed\n{changed}Undo this and add a new migration."


def run_lane(commands: list[list[str]]) -> list[str]:
    return [failure for command in commands if (failure := run(command))]


def main() -> int:
    # Cargo commands wait for each other's build lock, so they share one lane.
    lanes = []
    if (ROOT / "Cargo.toml").exists():
        lanes.append([
            ["cargo", "fmt", "--check"],
            ["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"],
            ["cargo", "test", "--workspace"],
        ])
    if (ROOT / "ui/package.json").exists():
        lanes.append([["npm", "--prefix", "ui", "run", "check"]])
        lanes.append([["npm", "--prefix", "ui", "test"]])
    if not lanes:
        return 0

    state_file = Path(git("rev-parse", "--absolute-git-dir").strip()) / "hobha-checks.json"
    try:
        last = json.loads(state_file.read_text())
    except (FileNotFoundError, ValueError):
        last = {}

    before = fingerprint()
    if last.get("fingerprint") == before:
        if not last["passed"]:
            print(json.dumps({"systemMessage": "Hobha checks are still failing for this code."}))
        return 0

    with ThreadPoolExecutor() as pool:
        failures = [failure for lane in pool.map(run_lane, lanes) for failure in lane]
    if problem := edited_migrations():
        failures.insert(0, problem)

    # Taken again because a check may write files, for example ts-rs types or Cargo.lock.
    state_file.write_text(json.dumps({"fingerprint": fingerprint(), "passed": not failures}))
    if failures:
        print("Checks failed. Fix these, or tell the owner why you cannot:\n", file=sys.stderr)
        print("\n\n".join(failures), file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as error:  # Exit code 1 would count as success.
        print(f"verify_on_stop.py failed: {error!r}", file=sys.stderr)
        sys.exit(2)
