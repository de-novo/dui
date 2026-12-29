#!/bin/sh
# From the repository root, with layoutlib installed by android-host/setup.sh.
set -eu
: "${DUI_ANDROID_HOST:?Set DUI_ANDROID_HOST to the layoutlib directory}"
g=adapters/render-gpui
r=$g/scripts/android-placement
a=.github/pr-evidence/android-placement
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export DUI_DRAW_FONT_UNITS=1 DUI_DRAW_BOXES=1
export CARGO_TARGET_DIR="$work/map"
export DUI_DRAW_FONTS="$work/fonts"
mkdir "$DUI_DRAW_FONTS"
cp "$DUI_ANDROID_HOST/fonts/Roboto-Regular.ttf" "$g"/fonts/*.ttf "$DUI_DRAW_FONTS/"
npm run build:native-map
cargo build --locked -p dui-core --example expand_controls --target-dir "$PWD/target"
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml" --target-dir "$g/target" --bin draw-models
node --test --test-concurrency=2 "$r"/*.test.mts
cargo test --locked -p dui-native-map --example native-map-tools -- \
  android_proofs::layouts modules::values::selection modules::values::rules \
  modules::values::surrounded
node "$r/host.mts" "$work/fresh" > "$work/geometry.txt"
cmp "$work/geometry.txt" "$a/geometry.txt"
node "$r/compare.mts" "$work/fresh"
node "$r/audit.mts" "$work/fresh"
cmp "$work/fresh/results.json" "$a/results.json"
for pic in "$a"/sdk/*/*/*.png "$a"/dui/*/*/*.png; do
  cmp "$pic" "$work/fresh/${pic#"$a"/}"
done
node "$r/regression.mts" "$a"
