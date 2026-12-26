#!/usr/bin/env bash
# From the root of the same checkout as draw-models and the Web adapter.
set -euo pipefail
out=${1:?fresh output directory}
tool=${2:?draw-models binary}
dir=.github/pr-evidence/web-css-composition
export DUI_DRAW_BOXES=1
mkdir "$out"
git rev-parse HEAD > "$out/head"
"${DUI_CHROME:?Chrome for Testing executable}" --version > "$out/chrome-version"
status=0
# Finish independent captures and overviews even when a comparison fails.
run() {
  local log="$out/$1.log"
  shift
  if ! "$@" > "$log" 2>&1; then
    tail -20 "$log" | cut -c1-240
    status=1
  fi
}
run scan cargo test --locked -p dui-expand --test cascade -- axis_inputs:: --nocapture --test-threads=1
run motion cargo test --locked -p dui-expand --test motion -- named_timelines:: --nocapture --test-threads=1
run timeline node "$dir/timeline.mjs" "$out"
run capture node "$dir/capture.mjs" "$out"
for w in 390 1440; do
  h=844
  if [[ "$w" == 1440 ]]; then h=920; fi
  run "gpui-$w" node adapters/render-gpui/scripts/compare-chrome-pictures.mjs \
    --tool "$tool" --dir "$out/models" --out "$out/gpui-$w" \
    --width "$w" --height "$h" --line-height 24 --json "$out/$w.json.gpui"
done
run compare node "$dir/compare.mjs" "$out"
run overview node "$dir/overview.mjs" "$out"
for w in 390 1440; do
  run "clip-$w" ffmpeg -nostdin -loglevel error -f concat -safe 1 -i "$out/$w.frames" \
    -vf fps=12 -threads 1 -c:v libx264 -pix_fmt yuv420p -movflags +faststart -an -n "$out/$w.mp4"
done
exit "$status"
