"""After an edit: format the Rust file that changed. Exit code 2 shows the problem to Claude."""

import json
import subprocess
import sys
from pathlib import Path


def main() -> int:
    path = Path(json.load(sys.stdin)["tool_input"]["file_path"])
    if path.suffix != ".rs":
        return 0

    # The code goes in through stdin because rustfmt, given a path, also formats every module that
    # file declares, and fails if one has not been written yet.
    before = path.read_bytes()
    try:
        done = subprocess.run(
            ["rustfmt", "--edition", "2024"], input=before, capture_output=True, cwd=path.parent
        )
    except FileNotFoundError:
        print("rustfmt is not on PATH, so the file was not formatted.", file=sys.stderr)
        return 2
    if done.returncode != 0:
        print(f"{path}:\n{done.stderr.decode()[-4000:]}", file=sys.stderr)
        return 2
    if done.stdout != before:
        path.write_bytes(done.stdout)
    return 0


if __name__ == "__main__":
    sys.exit(main())
