#!/usr/bin/env bash
# Run from the repo root with a fresh directory and the layoutlib host fonts.
set -euo pipefail
: "${DUI_DRAW_FONTS:?point DUI_DRAW_FONTS at the Android Compose host fonts}"
export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export CARGO_TARGET_DIR="$PWD/target" DUI_DRAW_BOXES=1 DUI_DRAW_FONT_UNITS=1
here=.github/pr-evidence/compose-style-controls
out=${1:?provide an unused absolute output path}
[[ "$out" == /* && ! -e "$out" && "$DUI_DRAW_FONTS" == /* ]]
node "$here/native-check.mjs"
mkdir -p "$out/fonts"
ln -s "$DUI_DRAW_FONTS/Roboto-Regular.ttf" "$DUI_DRAW_FONTS/ComingSoon.ttf" \
  "$PWD/adapters/render-gpui/fonts/DroidSansFallback.ttf" "$out/fonts/"
export DUI_DRAW_FONTS="$out/fonts"
npm run build:native-map
cargo build --locked -p dui-core --example expand_controls
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml
node --test "$here/controls.test.mjs"
node "$here/compare.mjs" "$out" --tool "$PWD/target/debug/draw-models"
node "$here/replay.mjs" "$out" --tool "$PWD/target/debug/draw-models"
