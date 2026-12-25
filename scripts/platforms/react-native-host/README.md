# React Native View geometry

This comparison for [#1490](https://github.com/de-novo/dui/issues/1490) starts
with resolved React Native `View` trees. Each fixture in [cases.json](cases.json)
names a style key to remove by JSON pointer. The [Rust driver](../../../crates/dui-layout/examples/react_native_yoga.rs)
sends the original and the omission to both paths at 192 × 120 and 255 × 173
logical points. Both paths must show a change for each omission.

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

The comparison covers only the combinations in this file. It provides no
evidence about JavaScript execution, native text measurement, device pixel
rounding, Android or iOS paint, or the number of fully supported style inputs.

## Replay the recorded comparison

From the repository root with the project Node and Rust toolchains, the
`wasm32-unknown-unknown` target and `shasum` available, run

```sh
npm ci --ignore-scripts
npm run build:native-map
cargo test --locked -p dui-layout --example react_native_yoga
cargo run --locked -p dui-layout --example react_native_yoga
```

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
```
