#!/bin/bash
# Both SDK hosts are detached. The separate historical leading experiment is not a proof.
set -euo pipefail
tool=${1:?path to draw-models}
here=.github/pr-evidence/apple-proof
earlier=.github/pr-evidence/apple-inheritance
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-controls.XXXXXXXX")
trap 'rm -rf "$out"' EXIT
mkdir "$out/old"
bash "$earlier/hosts.sh" "$out/old"
node "$earlier/check.mts" "$tool" "$out/old"
cmp "$earlier/scores.tsv" "$out/old/scores.tsv"
diff -qr "$earlier/captures" "$out/old/captures"
bash "$here/hosts.sh" "$out"
node "$here/check.mts" "$tool" "$out"
for table in blends forms diagnostics; do cmp "$here/$table.tsv" "$out/$table.tsv"; done
diff -qr "$here/captures" "$out/captures"
node --test --test-concurrency=1 "$earlier/scores.test.mts" "$here/proof.test.mts"
bash "$earlier/clips.sh"
bash "$here/clips.sh"
