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

# Regenerate and validate the GPUI column and these documents.
npm run generate:column
npm run check:column
npm run docs:column -- --check

# Build the standalone fixture crate and validate the models and viewer metadata.
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml
node adapters/render-gpui/scripts/check-fixtures.mjs

# Capture the smoke fixture manually.
node adapters/render-gpui/scripts/capture.mjs \
  --input adapters/render-gpui/fixtures/basic.json \
  --width 390 --height 844 \
  --out adapters/render-gpui/target/basic-390x844.png
```
