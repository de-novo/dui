#!/bin/bash
# Supply the frozen and patched draw-models executables, built for this Mac.
set -euo pipefail
before=${1:?baseline draw-models}
after=${2:?patched draw-models}
p=.github/pr-evidence/apple-glyphs
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-glyphs.XXXXXXXX")
trap 'rm -rf "$out"' EXIT
bash "$p/host.sh" "$out"
node "$p/check.mts" "$before" "$after" "$out"
for name in frames scores; do cmp "$out/$name.tsv" "$p/$name.tsv"; done
diff -qr "$p/captures" "$out/captures"
bash "$p/clips.sh"
