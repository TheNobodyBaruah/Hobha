#!/usr/bin/env bash
# Spike S3 on GitHub's Linux and macOS machines: does pinray capture one window there at all?
# They have no GPU, so the page skips the 3D. Recordings are checked here and not kept.
set -uo pipefail
cd "$(dirname "$0")"
work=$1
encoder=$([ "$(uname)" = Darwin ] && echo h264_videotoolbox || echo libx264)
npm ci --no-audit --no-fund && npm run build && cargo build --release --locked || exit 1
export S3_LIGHT=1
tools=$(dirname "$(command -v ffmpeg)")
failed=0
record() { # NAME SCENARIO SECONDS
  echo "== $1"
  target/release/s3-capture "$work/$1" pinray-restart "$encoder" "$tools/ffmpeg" "$2" "$3" || failed=1
  tail -n 30 "$work/$1/trace.txt" "$work/$1/ffmpeg.log"
  python3 analyse.py "$work/$1" "$tools" || failed=1
}
second() { # NAME
  echo "== $1"
  target/release/s3-capture "$work/$1" pinray-second "$encoder" "$tools/ffmpeg" "${2:-second}" 0 || failed=1
  cat "$work/$1/trace.txt"
  tail -n 5 "$work/$1/ffmpeg.log"
  python3 analyse2.py "$work/$1" "$tools" || failed=1
}
if [ "$(uname)" = Darwin ]; then
  # Stage Manager, as on the owner's Mac.
  defaults write com.apple.WindowManager GloballyEnabled -bool true
  killall WindowManager Dock || true
  sleep 5
  defaults read com.apple.WindowManager
  S3_STRIP_RAW=1 second raw strip
  second kept strip
  exit $failed
fi
if [ "$(uname)" = Linux ]; then
  # Normal desktops draw windows through a compositor. Does that keep a window on top out of the recording?
  picom --backend xrender &
  sleep 2
  second compositor
fi
exit $failed
