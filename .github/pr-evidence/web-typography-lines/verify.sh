#!/usr/bin/env bash
# Run at the repository root with the locked Web adapter and draw-models built.
set -euo pipefail
out=${1:?fresh evidence directory}
tool=${2:?draw-models}
e=.github/pr-evidence/web-typography-lines
caps=.github/pr-evidence/web-type-controls
g=adapters/render-gpui
export DUI_CHROME="${DUI_CHROME:-$HOME/Library/Caches/ms-playwright/chromium_headless_shell-1260/chrome-headless-shell-mac-arm64/chrome-headless-shell}"
export DUI_DRAW_BOXES=1
mkdir "$out"
git rev-parse HEAD
"$DUI_CHROME" --version
cargo test --locked -p dui-expand --test cascade -- typography::typography_picture_winners --nocapture > "$out/cascade.log"
node "$e/capture.mjs" "$out"
bash "$caps/replay.sh" "$out/caps" "$tool"
node "$caps/rgb.mjs" "$out/caps"
node "$e/mixed.mjs" "$out/caps/variants-390" "$out/mixed"
mkdir "$out/clips"
for w in 390 1440; do
  h=844
  if [[ "$w" == 1440 ]]; then h=920; fi
  cmp "$out/caps/ledger-$w.json" "$g/fixtures/picture-verdicts.json"
  draw=(node "$g/scripts/compare-chrome-pictures.mjs" --tool "$tool"
        --width "$w" --height "$h" --line-height 24)
  for group in lines mixed pictures; do
    args=(--dir "$out/models")
    if [[ "$group" == mixed ]]; then args=(--dir "$out/mixed"); fi
    if [[ "$group" == pictures ]]; then
      args=(--dir adapters/render-web/fixtures/pictures --filter style.textSpacingTrim,style.hyphenation,style.lineBreakStrictness,style.textAutospace,style.wordSpacing,style.letterSpacing,style.lineBreakStrategy,style.wordBreak,style.overflowWrap,style.whiteSpace)
    fi
    "${draw[@]}" "${args[@]}" --out "$out/$group-$w" --json "$out/$group-$w.json"
  done
  for phase in before after omitted; do
    cp "$out/source-$w/signed-$phase.png" "$out/clips/$w-$phase.png"
  done
done
bash .github/pr-evidence/web-decoration-insets/clips.sh "$out/clips"
node "$e/audit.mjs" "$out"
