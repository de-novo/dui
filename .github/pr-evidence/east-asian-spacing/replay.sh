#!/usr/bin/env bash
# Run from a clean checkout with the repository dependencies installed.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
proof=.github/pr-evidence/east-asian-spacing
gpui=adapters/render-gpui
base=81a7e122f0ffbdb122bc4456c4e793bc84b16dcd
head=$(git rev-parse HEAD)
git diff --exit-code "$head" -- crates adapters scripts rules schemas Cargo.toml Cargo.lock
export DUI_CHROME="${DUI_CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
export DUI_CHROMIUM="$DUI_CHROME" DUI_DRAW_BOXES=1
export CARGO_BUILD_JOBS=3 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
out=$(mktemp -d "${TMPDIR:-/tmp}/dui-east.XXXXXXXX")
out=$(cd "$out" && pwd)
echo "Evidence directory $out"
echo "$head" > "$out/head"
"$DUI_CHROME" --version | tee "$out/version"
work=$(mktemp -d "$out/build.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
export CARGO_TARGET_DIR="$work/target"
mkdir "$out/syntax"
node "$proof/probe.mjs" "$out/syntax"
node "$proof/controls.mjs" "$out"
cargo build --locked -p dui
node "$proof/cases.mjs" "$out" "$CARGO_TARGET_DIR/debug/dui"

# Hold the rest of the candidate constant, including any integration repairs.
before="$work/reference"
mkdir "$before"
git archive "$head" Cargo.toml Cargo.lock crates tools/live-check tools/check \
  "$gpui/Cargo.toml" "$gpui/Cargo.lock" "$gpui/build.rs" "$gpui/src" "$gpui/tools/draw-models" |
  tar -xf - -C "$before"
for file in rules fixtures schemas "$gpui/fonts" "$gpui/fixtures"; do
  ln -s "$PWD/$file" "$before/$file"
done
source_file=crates/dui-layout/src/engine/glyph_space.rs
git show "$base:$source_file" > "$before/$source_file"
for stage in before after; do
  if [ "$stage" = after ]; then
    cp "$source_file" "$before/$source_file"
    diff -qr crates/dui-layout/src "$before/crates/dui-layout/src"
  fi
  cargo build --locked --manifest-path "$before/$gpui/tools/draw-models/Cargo.toml"
  "$CARGO_TARGET_DIR/debug/draw-models" "$out/$stage.tsv"
done
node "$proof/compare.mjs" "$out"
echo "Raw comparisons at $out/screens.tsv and $out/effects.tsv"
