#!/bin/bash
set -euo pipefail
tool=${1:?path to draw-models}
here=.github/pr-evidence/apple-safe
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-safe.XXXXXXXX")
trap 'rm -rf "$out"' EXIT
bash "$here/hosts.sh" "$out"
node "$here/check.mts" "$tool" "$out" --current
node "$here/ticks.mts" > "$out/ticks.tsv"
for table in effects metrics ticks; do cmp "$here/$table.tsv" "$out/$table.tsv"; done
# Only the old failed draws are replaced. All SDK inputs and all successful
# measurements must still match the frozen parent byte for byte.
awk -F '\t' 'NR == 1 || $3 == 0' "$here/sources.tsv" | cmp - "$out/sources.tsv"
diff -qr -x '*-rtl-safe-start-gpui.png' -x '*-rtl-safe-end-gpui.png' "$here/captures" "$out/captures"
direction() {
  node "$here/direction.mts" "$1" "$out" "$2"
  cmp "$here/$2.tsv" "$out/$2.tsv"
  for png in "$here/$2"/*.png; do cmp "$png" "$out/$2/${png##*/}"; done
}
direction "$tool" after
if [[ -n ${DUI_BEFORE_DRAW_MODELS:-} ]]; then direction "$DUI_BEFORE_DRAW_MODELS" before; fi
node --test "$here/proof.test.mts"
bash "$here/clips.sh"
bash "$here/clips.sh" --edges
