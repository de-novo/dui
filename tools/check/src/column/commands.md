```sh
# Build the tool that draws models without a window.
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target

# Compare what dui draws for every cell with its reference page in Chrome. The run fails when
# a result differs from picture-check.json. After a change of that file, regenerate the web
# column (docs/en/render-web.md) and then this one.
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells

# Compare one cell.
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells --cell style.clipShape=clipShape:circle

# Record what a platform host's pictures prove of the values Chrome cannot draw
# (a whole run in the host's own look; see gpui-pictures platform for each host).
cargo run --locked --release --quiet -p dui-check --example gpui-pictures -- platform --host gtk --proofs

# Replay the AppKit alignment and Core Animation copy controls at both sizes and scales.
npm run build:native-map
cargo run --locked --release --quiet -p dui-check --example gpui-pictures -- platform --host appkit-values --metric-lengths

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
```
