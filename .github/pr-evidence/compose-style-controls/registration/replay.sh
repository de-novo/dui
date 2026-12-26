#!/usr/bin/env bash
# Use a new, private output directory. Never publish into the checkout.
set -euo pipefail
work=${1:?absolute path to a fresh replay}
[[ "$work" == /* && ! -e "$work" ]]
mkdir "$work"
root=.github/pr-evidence
here="$root/compose-style-controls/registration"
gpui=adapters/render-gpui
ledger="$gpui/fixtures/platform-verdicts.json"
tool="$PWD/target/debug/draw-models"
cp "$ledger" "$work/ledger"
node "$gpui/scripts/compare-platform-pictures.mjs" --host compose-styles --metric-lengths \
  --out "$work/compose" --tool "$tool" --proofs "$work/ledger"
for w in 390 1440; do
  for scale in 1 2; do
    for caseName in bullets_default bullets_fixture_default text_background_word_border; do
      cmp "$here/$w-$scale-$caseName.png" "$work"/compose/proof-*/"$w-$scale/dui/style.$caseName-light.png"
    done
  done
done
node "$gpui/scripts/android-lengths/check.mts" --out "$work/android-lengths" \
  --tool "$tool" --proofs "$work/ledger"
for f in "$root"/android-lengths/dui/*/*/*.png; do
  cmp "$f" "$work"/android-lengths/proof-*/"${f#*/dui/}"
done
cmp "$work/ledger" "$ledger"
node "$here/check.mjs"
