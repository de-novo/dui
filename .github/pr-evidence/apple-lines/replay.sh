#!/bin/bash
# Run at the repository root with the matching native-map WebAssembly and GPUI tools.
set -euo pipefail
tool=${1:?draw-models binary}
p=.github/pr-evidence/apple-lines
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-lines.XXXXXXXX")
trap 'rm -rf "$out"' EXIT
bash "$p/hosts.sh" "$out"
node "$p/check.mts" "$tool" "$out"
for name in sources scores; do cmp "$out/$name.tsv" "$p/$name.tsv"; done
diff -qr "$p/captures" "$out/captures"
bash "$p/clips.sh"
