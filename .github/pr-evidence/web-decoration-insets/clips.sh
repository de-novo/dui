#!/usr/bin/env bash
# Encode the three unmodified browser captures in order, without interpolation.
set -euo pipefail
cd "${1:?direct capture folder}"
for width in 390 1440; do
  cmp "$width-before.png" "$width-omitted.png"
  {
    for phase in before after omitted; do
      printf "file '%s-%s.png'\nduration 2\n" "$width" "$phase"
    done
    printf "file '%s-omitted.png'\n" "$width"
  } > "$width.frames"
  ffmpeg -nostdin -loglevel error -f concat -safe 1 -i "$width.frames" -vf fps=12 \
    -threads 1 -c:v libx264 -pix_fmt yuv420p -movflags +faststart -an -n "$width.mp4"
done
