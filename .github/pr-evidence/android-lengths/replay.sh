#!/usr/bin/env bash
# Regenerate both host contributions in a private ledger and audit this publication.
set -euo pipefail
work=${1:?absolute path to a fresh replay}
[[ "$work" == /* && ! -e "$work" ]]
mkdir "$work"
e=.github/pr-evidence
g=adapters/render-gpui
s="$g/scripts"
ledger="$g/fixtures/platform-verdicts.json"
tool="$g/target/debug/draw-models"
cp "$ledger" "$work/ledger"
node "$s/compare-platform-pictures.mjs" --host compose-styles --metric-lengths \
  --out "$work/compose" --tool "$tool" --proofs "$work/ledger"
for w in 390 1440; do
  for scale in 1 2; do
    for name in bullets_default bullets_fixture_default text_background_word_border; do
      cmp "$e/compose-style-controls/registration/$w-$scale-$name.png" \
        "$work"/compose/proof-*/"$w-$scale/dui/style.$name-light.png"
    done
  done
done
node "$s/android-lengths/check.mts" --out "$work/android" --tool "$tool" --proofs "$work/ledger"
for f in "$e"/android-lengths/dui/*/*/*.png; do
  cmp "$f" "$work"/android/proof-*/"${f#*/dui/}"
done
cmp "$work/ledger" "$ledger"
node "$s/android-lengths/registration.mts"
