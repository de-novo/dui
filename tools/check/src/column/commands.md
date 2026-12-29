```sh
# Build the tool that draws models without a window.
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target

# Compare every cell model with Chrome and record the verdicts.
node adapters/render-gpui/scripts/compare-chrome-pictures.mjs {options} --verdicts

# Compare some models again; the verdicts of the others are kept.
node adapters/render-gpui/scripts/compare-chrome-pictures.mjs {options} --verdicts --filter style.wrapShape

# Record what a platform host's pictures prove of the values Chrome cannot draw
# (a whole run in the host's own look; see compare-platform-pictures.mjs for each host).
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host gtk --proofs

# Replay the AppKit alignment and Core Animation copy controls at both sizes and scales.
npm run build:native-map
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host appkit-values --metric-lengths

# Optional offscreen Apple and Android publication, from the repository root.
# Use the native map and draw-models built above, with JDK 21 and macOS 26.5.
# Reuse a configured DUI_ANDROID_HOST or provision layoutlib in scratch.
if [ -z "$DUI_ANDROID_HOST" ]; then
  export DUI_ANDROID_HOST="$(mktemp -d)"
  sh scripts/platforms/android-host/setup.sh "$DUI_ANDROID_HOST"
fi
export DUI_DRAW_FONTS="$(mktemp -d)"
cp "$DUI_ANDROID_HOST/fonts/Roboto-Regular.ttf" adapters/render-gpui/fonts/DroidSansFallback.ttf adapters/render-gpui/fonts/RobotoMono.ttf "$DUI_DRAW_FONTS/"
cargo build --locked -p dui-core --example expand_controls --target-dir target
# Omit --record to replay without writing the platform ledger.
cargo run --locked --quiet -p dui-check -- shape-controls --record

# Regenerate and validate the GPUI column and these documents.
npm run generate:column
npm run docs:column
npm run support:matrix
npm run check:column
npm run docs:column -- --check
npm run support:matrix -- --check

# Build the standalone fixture crate and validate the models and viewer metadata.
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml
cargo run --locked -p dui-check --example gpui-fixtures

# Optional native windows for logical bounds at 390x844.
cargo run --locked -p dui-check --example gpui-fixtures -- --layout

# Capture the smoke fixture manually.
node adapters/render-gpui/scripts/capture.mjs \
  --input adapters/render-gpui/fixtures/basic.json \
  --width 390 --height 844 \
  --out adapters/render-gpui/target/basic-390x844.png
```
