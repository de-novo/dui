#!/bin/sh
# Score the frozen hosted-macOS PNGs at full frame. Does not open a window or use Boat.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
evidence=$here/../evidence
brand=$(sysctl -n machdep.cpu.brand_string)
arch=$(uname -m)
case "$brand" in
  *"Apple M1"*) ;;
  *) echo "needs Apple M1, got $brand" >&2; exit 1 ;;
esac
[ "$arch" = "arm64" ] || { echo "needs arm64, got $arch" >&2; exit 1; }
{
  echo "brand=$brand"
  echo "arch=$arch"
  sw_vers
  swiftc --version | head -1
  echo "role=score-frozen-png"
  echo "recapture=false"
  echo "boat=false"
  echo "screenCapture=false"
} > "$here/environment.txt"
swiftc -O "$here/score.swift" -o /tmp/macos-hosted-full-frame-score
/tmp/macos-hosted-full-frame-score "$evidence" "$here"
