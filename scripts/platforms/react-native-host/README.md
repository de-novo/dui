# React Native View geometry

This comparison for [#1490](https://github.com/de-novo/dui/issues/1490) starts
with resolved React Native `View` trees. Each fixture in [cases.json](cases.json)
names a style key to remove by JSON pointer. The [Rust driver](../../../crates/dui-layout/examples/react_native_yoga.rs)
sends the original and the omission to both paths at 192 × 120 and 255 × 173
logical points. The [viewport run](viewports.json) exercises the same inputs
plus four additional trees at 390 × 844 and 1440 × 920. It keeps a 192 × 120
container inside the viewport for the five cases whose wrapping or shrinking
requires a narrow box. Each omission starts from the full tree. Every path
must show a geometry change. The [viewport measurements](yoga-viewports.json)
are independent of the original small runs.

* [measure.mm](measure.mm) sets the styles directly on the Yoga nodes from
  `react-native@0.89.1`. It uses the [non-web defaults](https://github.com/facebook/react-native/blob/v0.89.1/packages/react-native/ReactCommon/yoga/yoga/style/Style.h)
  and [Fabric's default compatibility settings](https://github.com/facebook/react-native/blob/v0.89.1/packages/react-native/ReactCommon/react/renderer/components/view/YogaLayoutableShadowNode.cpp).
  The point scale is zero to retain fractional positions before rasterization.
  [yoga.json](yoga.json) records absolute x, y, width and height in tree preorder.
* The driver supplies resolved `ViewStyle` facts with inherited writing direction,
  logical lengths in dp, percentages and unitless factors. It runs the repository's
  [converter](../convert.mjs), validates the resulting v1 model with
  `SourceModel::from_document`, then calls `dui_layout::layout_model` as used by
  GPUI. It repeats the conversion with the keys in reverse order to catch
  shorthand precedence errors. Every box must match within 0.001 logical
  points on each coordinate in both orders.

The comparison covers only these combinations. It provides no
evidence about JavaScript execution, native text measurement, device pixel
rounding, Android or iOS paint, or the number of fully supported style inputs.

## Replay the recorded comparison

From the repository root with the project Node and Rust toolchains, the
`wasm32-unknown-unknown` target and `shasum` available, run

```sh
npm ci --ignore-scripts
npm run build:native-map
cargo test --locked -p dui-layout --example react_native_yoga
cargo test --locked -p dui-layout --test react_native_yoga
```

The example test runs fresh conversion and layout against both Yoga records
in both key orders. The ordinary workspace test replays the captured v1 models
for the RTL edge controls without needing Node or a WebAssembly build.

## Draw the viewport cases on macOS

From the same folder after the converter build, use a fresh output directory.
The driver checks every reported GPUI box, including the controls, against
Yoga and writes both sets of reports and unmodified PNGs. It draws the same
validated v1 documents it used for the layout check.

```sh
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
out=$(mktemp -d)
cargo run --locked -p dui-layout --example react_native_yoga -- --draw adapters/render-gpui/target/debug/draw-models "$out"
cmp "$out/forward/gpui.json" "$out/reversed/gpui.json"
cmp "$out/forward/gpui.json" .github/pr-evidence/react-native-layout/gpui.json
```

See the [GPUI captures and coordinates](../../../.github/pr-evidence/react-native-layout/README.md).

## Remeasure with the official package

On macOS with the command line developer tools, build in a temporary directory.
The Objective-C++ host needs Foundation for JSON. No app or simulator runs.

```sh
set -eu
scratch=$(mktemp -d)
host=scripts/platforms/react-native-host
(
  cd "$scratch"
  npm pack --ignore-scripts --silent react-native@0.89.1
  echo '283050926c8393ae21ce2479df2bde828c9dc51071c2c2a5d4295557c21573bc  react-native-0.89.1.tgz' | shasum -a 256 -c -
  tar -xzf react-native-0.89.1.tgz package/ReactCommon/yoga package/LICENSE
  cd package/ReactCommon/yoga
  clang++ -std=c++20 -I . -fPIC -dynamiclib yoga/*.cpp yoga/*/*.cpp -o "$scratch/libyoga.dylib"
)
clang++ -std=c++20 -Wall -Wextra -Werror -fobjc-arc -framework Foundation \
  -I "$scratch/package/ReactCommon/yoga" "$host/measure.mm" "$scratch/libyoga.dylib" -o "$scratch/yoga"
cargo run --locked --quiet -p dui-layout --example react_native_yoga -- --measure "$scratch/yoga" > "$scratch/yoga.json"
cmp "$scratch/yoga.json" "$host/yoga.json"
cargo run --locked --quiet -p dui-layout --example react_native_yoga -- --measure-viewports "$scratch/yoga" > "$scratch/yoga-viewports.json"
cmp "$scratch/yoga-viewports.json" "$host/yoga-viewports.json"
```
