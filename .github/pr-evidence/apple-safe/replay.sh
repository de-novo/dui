#!/bin/bash
set -euo pipefail
tool=${1:?path to draw-models}
here=.github/pr-evidence/apple-safe
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-safe.XXXXXXXX")
trap 'rm -rf "$out"' EXIT
node "$here/baseline.mts"
bash "$here/hosts.sh" "$out"
node "$here/check.mts" "$tool" "$out"
node "$here/ticks.mts" > "$out/ticks.tsv"
for table in sources effects metrics ticks; do cmp "$here/$table.tsv" "$out/$table.tsv"; done
diff -qr "$here/captures" "$out/captures"
node --test "$here/proof.test.mts"
bash "$here/clips.sh"
