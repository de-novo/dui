#!/bin/bash
# No changes to global ledgers. Use an already built renderer and native-map WASM.
set -euo pipefail
tool=${1:?draw-models binary}
p=.github/pr-evidence/apple-treatments
out=$(mktemp -d "${TMPDIR:-/tmp}/apple-treatments.XXXXXXXX")
trap 'rm -rf "$out"' EXIT
bash "$p/rust.sh" "$out"
cargo clean --target-dir "$out/target"
bash "$p/hosts.sh" "$out"
node "$p/check.mts" "$tool" "$out"
for name in sources forms boxes; do cmp "$out/$name.tsv" "$p/$name.tsv"; done
diff -qr "$p/captures" "$out/captures"
node --test "$p/proof.test.mts"
bash "$p/clips.sh"
