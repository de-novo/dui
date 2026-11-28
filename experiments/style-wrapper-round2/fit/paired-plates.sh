#!/bin/sh
set -eu
cd "$(dirname "$0")"

for width in 390 1440; do
  montage -background white -fill '#242424' -font DejaVu-Sans -pointsize 24 \
    -label "Chrome reference · ${width}px" "plate-chrome-${width}.png" \
    -label "Archive replay · ${width}px" "plate-archive-${width}.png" \
    -tile 2x1 -geometry '+6+6' -strip "plate-paired-${width}.png"
done
