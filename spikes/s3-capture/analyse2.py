"""The second recording test on the Mac: check a recording. Usage: analyse2.py OUT_DIR FFMPEG_FOLDER

The marks were written down before the test (see MARKS below)."""

import json
import re
import subprocess
import sys
from array import array
from pathlib import Path

MARKS = """Marks, written before the test:
 1. covered, another Space: at least 90% new pictures
 2. no black picture in the whole recording, and never the pink helper window
 3. minimised: the last picture stays, readable in at least 95% of the pictures
 4. restored: a new picture after at most 2 s, and from then on at least 90% new ones
 5. the page draws at least 30 times a second while covered and on another Space
 6. picture and sound within 100 ms at the beginning ("normal")"""
WIDTH, FPS = 1920, 30

out, tools = Path(sys.argv[1]), Path(sys.argv[2])
missed = []


def ffmpeg(*args) -> bytes:
    done = subprocess.run([str(tools / "ffmpeg"), "-hide_banner", "-loglevel", "error", *args], capture_output=True, stdin=subprocess.DEVNULL)
    if done.returncode:
        print("ffmpeg:", done.stderr.decode(errors="replace")[-400:])
    return done.stdout


def mark(name: str, passed: bool, text: str) -> None:
    print(f"  {'PASS  ' if passed else 'MISSED'} {name}: {text}")
    if not passed:
        missed.append(name)


print(MARKS)
if (out / "trouble.txt").exists():
    print("TROUBLE:", (out / "trouble.txt").read_text()[:800])
if not (out / "result.json").exists():
    sys.exit("There is no result.json, so the recording did not finish.")
result = json.loads((out / "result.json").read_text())
steps = result.pop("steps")
print({k: round(v, 2) if isinstance(v, float) else v for k, v in result.items()})
for line in (out / "trace.txt").read_text().splitlines():
    if re.search("occlusion|minimised =|good picture|no picture|restarted|window id", line):
        print("  trace", line)

mkv, mp4 = str(out / "recording.mkv"), str(out / "recording.mp4")
ffmpeg("-y", "-i", mkv, "-c", "copy", "-movflags", "+faststart", mp4)
start = result["clock_at_start_ms"]


def read_clock(bits: list[int]) -> int | None:
    """The time in the 24 blocks, or None if they are not a clock."""
    good = bits[:2] == [1, 0] and bits[23] == 1 and sum(bits[2:22]) % 2 == bits[22]
    return int("".join(map(str, bits[2:22])), 2) if good else None


def full_time(clock: int, frame: int) -> float:
    """The clock only has 20 bits, so the rest comes from when the picture was written."""
    shown = (start - start % 2**20) + clock
    return shown + 2**20 * round((start + frame / FPS * 1000 - shown) / 2**20)


# Where is the clock? A title bar and a shadow move it down and inwards, and nobody knows how far. So every place is tried.
LINES, SECONDS = 200, 7
top = ffmpeg("-i", mp4, "-t", str(SECONDS), "-map", "0:v", "-vf", f"fps=1,crop={WIDTH}:{LINES}:0:0,format=gray", "-f", "rawvideo", "pipe:1")
count = len(top) // (WIDTH * LINES)
found = {}
for y in range(2, LINES, 3):
    for side in range(0, 200, 4):
        block = (WIDTH - 2 * side) / 24
        at = [int(side + block * (i + 0.5)) for i in range(24)]
        hits = 0
        for n in range(count):
            row = n * WIDTH * LINES + y * WIDTH
            clock = read_clock([int(top[row + x] > 127) for x in at])
            hits += clock is not None and abs(full_time(clock, n * FPS) - start - n * 1000) < 1500
        if hits >= max(2, count - 2):
            found.setdefault(side, []).append(y)
if not found:
    sys.exit("The clock was not found in the first seconds, so nothing can be measured. Look at the pictures in recording.mp4.")
side = max(found, key=lambda s: len(found[s]))
good_sides = [s for s in found if len(found[s]) == len(found[side])]
side = good_sides[len(good_sides) // 2]
line = found[side][len(found[side]) // 2]
print(f"the clock is {line} lines from the top and {side} pixels from the side (title bar and shadow)")

rows = ffmpeg("-i", mp4, "-map", "0:v", "-vf", f"crop={WIDTH - 2 * side}:2:{side}:{line},scale=24:1:flags=area,format=gray", "-f", "rawvideo", "pipe:1")
clock = [read_clock([int(v > 127) for v in rows[i:i + 24]]) for i in range(0, len(rows) - 23, 24)]

SMALL = 16 * 9 * 3
small = ffmpeg("-i", mp4, "-map", "0:v", "-vf", "scale=16:9:flags=area,format=rgb24", "-f", "rawvideo", "pipe:1")
pictures = [small[i:i + SMALL] for i in range(0, len(small) - SMALL + 1, SMALL)]
black = [n for n, p in enumerate(pictures) if max(p) < 24]
pink = [n for n, p in enumerate(pictures) if any(p[i] > 200 and p[i + 1] < 60 and p[i + 2] > 200 for i in range(0, SMALL, 3))]

# When did the page draw? The times between two pictures were collected from the beginning of the recording.
drawn, now = [], 0.0
if (out / "page.json").exists():
    for gap in json.loads((out / "page.json").read_text()):
        now += gap / 1000
        drawn.append(now)


def new_share(a: int, b: int) -> float:
    part = clock[a:b]
    new = sum(1 for x, y in zip(part, part[1:]) if y is not None and x != y)
    return 100 * new / max(1, len(part) - 1)


print("step by step:")
spans = {}
for i, step in enumerate(steps):
    begins = step["at"]
    ends = steps[i + 1]["at"] if i + 1 < len(steps) else len(clock) / FPS
    a, b = round(begins * FPS), min(round(ends * FPS), len(clock))
    readable = 100 * sum(c is not None for c in clock[a:b]) / max(1, b - a)
    draws = sum(begins <= t < ends for t in drawn) / max(0.1, ends - begins)
    spans[step["name"]] = (a, b, readable, draws)
    dark = sum(a <= n < b for n in black)
    print(f'  {step["name"]:24} {begins:6.1f} s  new {new_share(a, b):5.1f}%  readable {readable:5.1f}%  black {dark:3}  pink {sum(a <= n < b for n in pink):3}  page {draws:4.1f} per second')
    ffmpeg("-y", "-ss", str((a + b) / 2 / FPS), "-i", mp4, "-frames:v", "1", "-vf", "scale=960:-1", str(out / f"step{i:02}.png"))
    if step["name"].startswith("minimised"):  # what the change itself looks like
        for n, late in enumerate([0.1, 0.3, 0.6]):
            ffmpeg("-y", "-ss", str(begins + late), "-i", mp4, "-frames:v", "1", "-vf", "scale=960:-1", str(out / f"step{i:02}-{n}.png"))

if "covered" not in spans:  # the scenario "strip" has no marks, it only looks
    edges = ffmpeg("-i", mp4, "-map", "0:v", "-vf", "fps=2,scale=48:27:flags=area,format=gray", "-f", "rawvideo", "pipe:1")
    dark = [round(100 * sum(v < 6 for v in edges[i:i + 1296]) / 1296) for i in range(0, len(edges) - 1295, 1296)]
    print("how much of the picture is black, in percent, twice a second:", dark)
    sys.exit()
print("marks:")
for name in ["covered", "another Space"]:
    a, b, _, draws = spans[name]
    share = new_share(a + 15, b)
    mark(f"1 {name}", share >= 90, f"{share:.1f}% new pictures")
    mark(f"5 {name}", draws >= 30, f"the page drew {draws:.1f} times a second")
mark("2 black", not black, f"{len(black)} black pictures, at {[round(n / FPS, 1) for n in black[:6]]} s")
mark("2 pink", not pink, f"{len(pink)} pictures with the helper window, at {[round(n / FPS, 1) for n in pink[:6]]} s")
for name in ["minimised for 4 s", "minimised for 20 s"]:
    mark(f"3 {name}", spans[name][2] >= 95, f"readable in {spans[name][2]:.1f}%")
for name in ["restored", "restored again"]:
    a, b, _, _ = spans[name]
    old = {c for c in clock[max(0, a - 60):a]}
    first = next((n for n in range(a, b) if clock[n] is not None and clock[n] not in old), None)
    late = None if first is None else (first - a) / FPS
    share = 0 if first is None else new_share(first, b)
    mark(f"4 {name}", late is not None and late <= 2 and share >= 90, f"first new picture after {late if late is None else round(late, 2)} s, then {share:.1f}% new")

samples = array("h", ffmpeg("-i", mp4, "-map", "0:a", "-ac", "1", "-ar", "48000", "-f", "s16le", "pipe:1"))
beeps, quiet = [], 48000
for n, value in enumerate(samples):
    if abs(value) > 5000:
        if quiet > 24000:
            beeps.append(n / 48000)
        quiet = 0
    else:
        quiet += 1


def offsets(name: str) -> list[float]:
    """How late the picture is compared with the sound, in milliseconds."""
    a, b = spans[name][:2]
    late = []
    for beep in beeps:
        n = round(beep * FPS)
        if a <= n < b and n < len(clock) and clock[n] is not None:
            second = round((start + beep * 1000) / 1000) * 1000
            late.append((start + n / FPS * 1000 - full_time(clock[n], n)) - (start + beep * 1000 - second))
    return late


for name in ["normal", "covered", "another Space", "restored again"]:
    late = offsets(name)
    text = f"{min(late):.0f} to {max(late):.0f} ms, {len(late)} beeps" if late else "no beep could be compared"
    if name == "normal":
        mark("6 picture behind sound", bool(late) and max(map(abs, late)) <= 100, text)
    else:
        print(f"         picture behind sound, {name}: {text}")
print("RESULT:", "all marks passed" if not missed else f"missed: {', '.join(missed)}")
