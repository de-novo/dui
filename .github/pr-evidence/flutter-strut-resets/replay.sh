#!/usr/bin/env bash
# Run from the repository root, on a render Mac with the Flutter SDK and fontTools.
set -euo pipefail
root=$PWD
e=.github/pr-evidence/flutter-strut-resets
g=adapters/render-gpui
out=$(mktemp -d "${TMPDIR:-/tmp}/strut-resets.XXXXXXXX")
echo "Results in $out"
export DUI_DRAW_FONTS="$out/fonts" DUI_STRUT_RESETS="$out"
export CARGO_BUILD_JOBS=4
python3 -B .github/pr-evidence/flutter-strut/faces.py "$DUI_DRAW_FONTS"
python3 -B "$e/faces.py" "$DUI_DRAW_FONTS"
if [[ ${MEASURE:-0} == 1 ]]; then
  cp -R scripts/platforms/flutter-host "$out/host"
  (
    cd "$out/host"
    flutter --version |tee "$out/version"
    grep -q 'Flutter 3.50.4 ' "$out/version"
    flutter pub get
    unset DUI_RESET_FIRST
    flutter test --no-pub --reporter expanded test/strut_resets_test.dart
    for first in cold absent; do
      DUI_RESET_FIRST="$first" flutter test --no-pub --reporter expanded test/strut_resets_test.dart
    done
  )
else
  for size in 390x844 1440x920; do
    mkdir "$out/$size"
    cp -R "$e/$size/native" "$out/$size/"
  done
fi
export CARGO_TARGET_DIR="$out/map"
npm run build:native-map
node --input-type=module -e "import {models} from './$g/scripts/strut-resets/models.mts'; models(process.env.DUI_STRUT_RESETS)"
target=${STRUT_GPUI_TARGET:-$root/$g/target}
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml" --target-dir "$target" --bin draw-models
DUI_DRAW_BOXES=1 "$target/debug/draw-models" "$out/jobs.tsv" 2>&1 | tee "$out/images.log"
if grep -iE 'panicked|was not taken' "$out/images.log"; then exit 1; fi
node "$g/scripts/strut-resets/verify.mts" "$out"
