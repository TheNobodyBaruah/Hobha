"""Spike S3: check a recording. Usage: analyse.py OUT_DIR FFMPEG_FOLDER"""

import json
import re
import subprocess
import sys
from array import array
from collections import Counter
from pathlib import Path

out, tools = Path(sys.argv[1]), Path(sys.argv[2])
exe = ".exe" if (tools / "ffmpeg.exe").exists() else ""


def tool_path(path: Path) -> str:
    """ffmpeg.exe started from WSL needs a Windows path."""
    return subprocess.check_output(["wslpath", "-w", str(path)], text=True).strip() if exe else str(path)


def ffmpeg(*args) -> bytes:
    done = subprocess.run([str(tools / f"ffmpeg{exe}"), "-hide_banner", "-loglevel", "error", *args], capture_output=True, stdin=subprocess.DEVNULL)
    if done.returncode:
        print("ffmpeg:", done.stderr.decode(errors="replace")[-400:])
    return done.stdout


if (out / "trouble.txt").exists():
    print("TROUBLE:", (out / "trouble.txt").read_text()[:800])
result = json.loads((out / "result.json").read_text())
steps = result.pop("steps")
print({k: round(v, 2) if isinstance(v, float) else v for k, v in result.items()})
log = (out / "ffmpeg.log").read_text(errors="replace")
print("ffmpeg cpu:", re.findall(r"utime=\S+ stime=\S+ rtime=\S+", log), "| warnings:", [l for l in log.splitlines() if re.search("error|warn|fail|deprecat", l, re.I)][:3])

mkv, mp4 = out / "recording.mkv", out / "recording.mp4"
ffmpeg("-y", "-i", tool_path(mkv), "-c", "copy", "-movflags", "+faststart", tool_path(mp4))
print("sizes MB: mkv %.1f mp4 %.1f" % (mkv.stat().st_size / 1e6, mp4.stat().st_size / 1e6))
probe = subprocess.check_output([str(tools / f"ffprobe{exe}"), "-v", "error", "-show_entries", "stream=codec_name,profile,width,height,avg_frame_rate,duration,color_space,color_range", "-of", "json", tool_path(mp4)])
for stream in json.loads(probe)["streams"]:
    print("  mp4", {k: v for k, v in stream.items() if k not in ("disposition", "tags")})

# The clock drawn on the page: one row of 24 blocks across the top of each frame.
rows = ffmpeg("-i", tool_path(mp4), "-map", "0:v", "-vf", "crop=iw:12:0:6,scale=24:1:flags=area,format=gray", "-f", "rawvideo", "pipe:1")
clock = []  # one entry per video frame: milliseconds, or None if it cannot be read
for i in range(0, len(rows) - 23, 24):
    bits = [int(v > 127) for v in rows[i:i + 24]]
    value = int("".join(map(str, bits[2:22])), 2)
    clock.append(value if bits[:2] == [1, 0] and bits[23] == 1 and sum(bits[2:22]) % 2 == bits[22] else None)

# The beeps: the first loud sample after a quiet stretch.
samples = array("h", ffmpeg("-i", tool_path(mp4), "-map", "0:a", "-ac", "1", "-ar", "48000", "-f", "s16le", "pipe:1"))
beeps, quiet = [], 48000
for n, value in enumerate(samples):
    if abs(value) > 5000:
        if quiet > 24000:
            beeps.append(n / 48000)
        quiet = 0
    else:
        quiet += 1

start = result["clock_at_start_ms"]
offsets = []  # (video time, how late the picture is compared with the sound, in ms)
for beep in beeps:
    second = round((start + beep * 1000) / 1000) * 1000
    sound_late = start + beep * 1000 - second
    n = round(beep * 30)
    if n < len(clock) and clock[n] is not None:
        shown = (start - start % 2**20) + clock[n]
        shown += 2**20 * round((start + n / 30 * 1000 - shown) / 2**20)
        offsets.append((beep, start + n / 30 * 1000 - shown - sound_late))
readable = [c for c in clock if c is not None]
changes = sum(1 for a, b in zip(clock, clock[1:]) if b is not None and a != b)
print(f"frames {len(clock)}, clock readable in {len(readable)}, new picture in {changes} ({100 * changes / max(1, len(clock) - 1):.1f}%)")
if offsets:
    edge = lambda part: f"{sum(o for _, o in part) / len(part):.0f} ms"
    values = [o for _, o in offsets]
    print(f"picture behind sound: first 5 beeps {edge(offsets[:5])}, last 5 {edge(offsets[-5:])}, range {min(values):.0f} to {max(values):.0f} ms, {len(beeps)} beeps")

colour = ffmpeg("-ss", "2", "-i", tool_path(mp4), "-frames:v", "1", "-vf", "crop=60:60:15:1000,scale=1:1:flags=area,format=rgb24", "-f", "rawvideo", "pipe:1")
print("red patch reads as", tuple(colour))
if (out / "page.json").exists():
    times = sorted(json.loads((out / "page.json").read_text()))
    if times:
        pick = lambda share: times[min(len(times) - 1, int(len(times) * share))]
        print(f"page: {1000 * len(times) / sum(times):.1f} fps, ms median {pick(0.5)} p99 {pick(0.99)} max {times[-1]}, over 34 ms: {sum(t > 34 for t in times)} of {len(times)}")

def colours(small: bytes, frame: int) -> str:
    """The most common colours in one frame of a 16x9 version, rounded."""
    size = 16 * 9 * 3
    data = small[frame * size:(frame + 1) * size]
    cells = Counter(tuple(round(v / 51) * 51 for v in data[p:p + 3]) for p in range(0, len(data), 3))
    return ", ".join(f"{c} x{n}" for c, n in cells.most_common(3))


if not steps:
    small = ffmpeg("-i", tool_path(mp4), "-map", "0:v", "-vf", "scale=16:9:flags=area,format=rgb24", "-f", "rawvideo", "pipe:1")
    print("colours in the middle:", colours(small, len(clock) // 2))
    top = ffmpeg("-ss", "3", "-i", tool_path(mp4), "-frames:v", "1", "-vf", "crop=iw:60:0:0,scale=96:15:flags=area,format=gray", "-f", "rawvideo", "pipe:1")
    for y in range(15):  # the top 60 lines, to see where the clock is
        print("  |" + "".join(" .:-=+*#%@"[v * 9 // 255] for v in top[y * 96:(y + 1) * 96]))
if steps:
    magenta = ffmpeg("-i", tool_path(mp4), "-map", "0:v", "-vf", "scale=16:9:flags=area,format=rgb24", "-f", "rawvideo", "pipe:1")
    size = 16 * 9 * 3
    for i, step in enumerate(steps):
        a = int(step["at"] * 30) + 15  # skip half a second for the change to settle
        b = int(steps[i + 1]["at"] * 30) if i + 1 < len(steps) else len(clock)
        part = clock[a:b]
        new = sum(1 for x, y in zip(part, part[1:]) if y is not None and x != y)
        pink = sum(1 for f in range(a, min(b, len(magenta) // size)) if any(magenta[p] > 200 and magenta[p + 1] < 60 and magenta[p + 2] > 200 for p in range(f * size, (f + 1) * size, 3)))
        print(f'  {step["name"]:17} frames {len(part):3} readable {sum(c is not None for c in part):3} new {new:3} magenta {pink} | {colours(magenta, (a + b) // 2)}')
        ffmpeg("-y", "-ss", str((a + b) / 60), "-i", tool_path(mp4), "-frames:v", "1", "-vf", "scale=640:-1", tool_path(out / f"step{i}.png"))
