#!/usr/bin/env bash
# From the repository root with draw-models and the Web adapter already built.
set -euo pipefail
out=${1:?fresh output folder}
tool=${2:?draw-models binary}
dir=.github/pr-evidence/web-css-links
export DUI_DRAW_BOXES=1
mkdir "$out"
git rev-parse HEAD
"$DUI_CHROME" --version
status=0
cargo test --locked -p dui-expand --test cascade -- logical_inputs:: --nocapture --test-threads=1 > "$out/scan.log" 2>&1 || { tail -16 "$out/scan.log" | cut -c1-200;status=1; }
node "$dir/capture.mjs" "$out"
for w in 390 1440;do
 h=844
 if [[ "$w" == 1440 ]];then h=920;fi
 node adapters/render-gpui/scripts/compare-chrome-pictures.mjs --tool "$tool" --dir "$out/models" --out "$out/gpui-$w" --width "$w" --height "$h" --line-height 24 --json "$out/$w.json.gpui"
 cp "$out/$w-removed.png" "$out/$w-omitted.png"
done
bash .github/pr-evidence/web-decoration-insets/clips.sh "$out"
node "$dir/audit.mjs" "$out"
for file in values.tsv winners.tsv effects.tsv gpui.tsv 390-after.png 1440-after.png;do
  if [[ -e "$dir/$file" ]]; then cmp "$dir/$file" "$out/$file";fi
done
exit "$status"
