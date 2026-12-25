# ViewStyle geometry in the shared layout engine

[View trees](../../../scripts/platforms/react-native-host/geometry.json) go through the native converter, v1 model reader and shared layout. The [Yoga measurements](../../../scripts/platforms/react-native-host/yoga-geometry.json) and [GPUI reports](gpui.json) give x, y, width and height in tree preorder, in logical points.

The host uses the Yoga distributed in React Native 0.89.1, Fabric's default compatibility settings (`YGErrataAll`) and point scale zero. Two separately built copies of the host returned the same coordinates at Yoga's float precision. The official package SHA-256 is `283050926c8393ae21ce2479df2bde828c9dc51071c2c2a5d4295557c21573bc`. The independent measurement executable SHA-256 was `3a255a95797bb672b87145939949d9ba11388693612cbe756126091d6e1eec44`.

## What changed

On `5d686272d`, 24 of the original 192 trees had different frames in both declaration orders. All had resolved inputs. Each case runs in both writing directions across row, column and both reversed flows.

| Case | Prior differences | Largest error in points | How the model expresses the choice |
| --- | ---: | ---: | --- |
| ratio-stretch | 8 | 157 | `flexRatioPriority` lets the final main size determine the cross size before stretching. |
| absolute-percent | 8 | 6.4 | `absoluteSizeBasis` uses content dimensions for percentage sizes. The padding edge still anchors the insets. |
| clamp | 4 | 1.667 | `flexBasisClamping` applies the limits before sharing the remaining space. |
| shifted | 4 | 14 | `relativeOffsetAxis` reverses the offset on the reversed main axis alone. |

The extra 88 directional cases check paired offsets, separate end offsets, automatic and percentage bases with a minimum, ratio sizing and nesting. Ten colored trees show both viewport sizes and one omitted source key at a time. The ordered and reversed runs count as one set of inputs.

All 290 new trees (1,064 boxes) matched the official record within 0.001 points in both key orders. The largest coordinate difference was below 0.000031 points. All 290 pairs of GPUI PNGs were byte-identical across key orders. Removing each new model choice separately changed only the corresponding row of the colored example at both viewport sizes.

The existing 80 small trees and 136 viewport trees also passed in both orders. The 136 GPUI geometry reports matched the prior recording byte for byte.

## Inspect the controls

| Input removed | Mobile 390 × 844 | Desktop 1440 × 920 |
| --- | --- | --- |
| Full input | [PNG](panels-390.png) | [PNG](panels-1440.png) |
| Horizontal padding | [Width 172.8 → 224](panels-390-without-paddingHorizontal.png) | [Width 844.8 → 896](panels-1440-without-paddingHorizontal.png) |
| Aspect ratio | [Height 64 → 128](panels-390-without-aspectRatio.png) | [Height 64 → 128](panels-1440-without-aspectRatio.png) |
| Minimum height of the second item | [First height 49.33 → 62.67](panels-390-without-minHeight.png) | [First height 49.33 → 62.67](panels-1440-without-minHeight.png) |
| Start inset of the first item | [x 226 → 258](panels-390-without-start.png) | [x 1276 → 1308](panels-1440-without-start.png) |

The [mobile clip](panels-390.mp4) and [desktop clip](panels-1440.mp4) show the four omissions in table order. Each one-second control alternates with the full GPUI capture. The boxes use the source colors. Yoga provides geometry only. These tests do not verify native pixels, text measurement, device pixel rounding, application execution or arbitrary combinations of nested constraints. The GPUI reports allow only the existing root font size and scheme notes. These inputs have neither text nor theme-dependent colors.

## Reproduce

Follow the [host instructions](../../../scripts/platforms/react-native-host/README.md) to build the pinned Yoga library, host executable, converter and draw tool. From the repository root with the same `scratch` and `host` variables, run

```sh
cargo run --locked --quiet -p dui-layout --example react_native_yoga -- --measure-geometry "$scratch/yoga" > "$scratch/geometry.json"
cmp "$scratch/geometry.json" "$host/yoga-geometry.json"
cargo test --locked -p dui-layout --example react_native_yoga
cargo test --locked -p dui-layout --lib flex_item_rules
out=$(mktemp -d)
cargo run --locked -p dui-layout --example react_native_yoga -- --draw adapters/render-gpui/target/debug/draw-models "$out"
cmp "$out/geometry/forward/gpui.json" "$out/geometry/reversed/gpui.json"
cmp "$out/geometry/forward/gpui.json" .github/pr-evidence/viewstyle-geometry/gpui.json
```
