#!/usr/bin/env bash
# Run at the repository root. This modifies only a temporary archive of the chosen revision.
set -euo pipefail
root=$PWD
e=$root/.github/pr-evidence/flutter-strut
rev=$(git rev-parse --verify "${1:-HEAD}^{commit}")
side=${2:-dui}
case "$side" in before|dui) ;; *) echo 'expected before or dui' >&2; exit 2 ;; esac
: "${FLUTTER:?Set FLUTTER to the absolute path to the Flutter 3.50.4 executable}"
test -x "$FLUTTER"
test -d "$root/node_modules"
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4}
mkdir -p "$root/target"
out=$(mktemp -d "$root/target/strut.XXXXXXXX")
work=$(mktemp -d "$root/target/strut-source.XXXXXXXX")
trap 'cd "$root"; rm -rf "$work"' EXIT
echo "$rev" | tee "$out/commit"
echo "Replay output in $out"
git archive "$rev" -- . ':(exclude).github/pr-evidence' | tar -x -C "$work"
cd "$work"
ln -s "$root/node_modules" node_modules
export DUI_STRUT_OUT="$out" DUI_DRAW_BOXES=1 DUI_DRAW_FONTS="$out/fonts"
export DUI_STRUT_FAMILY=DuiStrut
if [[ ${SPACED:-0} == 1 ]]; then
  export DUI_STRUT_FAMILY='Dui Strut'
  python3 "$e/faces.py" "$DUI_DRAW_FONTS" --space
else
  python3 "$e/faces.py" "$DUI_DRAW_FONTS"
fi
cp "$(dirname "$FLUTTER")/cache/artifacts/material_fonts/Roboto-Regular.ttf" "$DUI_DRAW_FONTS/"
if [[ ${MEASURE:-0} == 1 || ${SPACED:-0} == 1 ]]; then
  (
    cd scripts/platforms/flutter-host
    cp "$e/line_box_test.dart" test/
    "$FLUTTER" --version | tee "$out/version"
    grep -q 'Flutter 3.50.4 ' "$out/version"
    "$FLUTTER" pub get
    for turn in 0 1; do
      DUI_CHANGED=$turn "$FLUTTER" test --no-pub --reporter expanded test/line_box_test.dart
    done
  )
else
  for size in 390x844 1440x920; do
    mkdir -p "$out/$size"
    cp -R "$e/$size/native" "$out/$size/"
  done
fi
export CARGO_TARGET_DIR="$work/target"
npm run build:native-map
node "$e/models.mts"
g=adapters/render-gpui
# Expose the existing fragment baselines, which the normal box dump omits.
python3 - "$g/tools/draw-models/src/main.rs" <<'PY'
from pathlib import Path
import sys
p = Path(sys.argv[1])
text = p.read_text()
for original, replacement in [
    ('painted_texts(&card.layout.tree),', '(painted_texts(&card.layout.tree),json!(card.layout.tree.root)),'),
    ('report["texts"] = json!(texts);', 'report["texts"] = json!(texts.0); report["layoutRoot"] = texts.1;'),
]:
    if text.count(original) != 1:
        raise RuntimeError('draw-models report changed: ' + original)
    text = text.replace(original, replacement)
p.write_text(text)
PY
target=${STRUT_GPUI_TARGET:-$work/target/gpui}
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml" --target-dir "$target" --bin draw-models
shasum -a 256 target/wasm32-unknown-unknown/release/examples/native_map_tools.wasm \
  "$target/debug/draw-models" "$DUI_DRAW_FONTS"/*.ttf > "$out/binaries.txt"
"$target/debug/draw-models" "$out/jobs.tsv"
python3 "$e/verify.py" "$out" "$side"
