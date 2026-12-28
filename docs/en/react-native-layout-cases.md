English | [简体中文](../zh-CN/react-native-layout-cases.md) | [한국어](../ko/react-native-layout-cases.md)

# Four React Native layout combinations to verify next

[Stored comparisons](react-native-layout-evidence.md#counts) · [Ratio](#ratio) · [Containing block](#absolute) · [Reverse](#reverse) · [Minimum](#minimum)

The [inventory](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/docs/en/platform-inventory.md#L186) leaves these four interactions open. Begin with the named archived case at `390 × 844`. Keep its measured values as controls. Repeat at `1440 × 920`. Each new combination is `unverified`. For each step save the resolved input, actual host configuration, absolute preorder frames, converted writes, shared layout and both viewer results separately. Restore the starting case after each edit.

<a id="ratio"></a>

## RN45 · Stretch an item with an aspect ratio

[`ratio-390`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L58) uses `alignItems=flex-start`, padding `6` on both sides, a width of `60%` and `aspectRatio=2.5`. The available width is `378`. The stored child is approximately `226.8 × 90.72`. The control removes the ratio. Stretch has yet to be isolated.

Compare the four combinations of `flex-start` or `stretch` with width present or omitted. Hold height unspecified. Check [Yoga's cross-axis size and ratio branch](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/algorithm/CalculateLayout.cpp#L396), then try `maxHeight=80`. Compare the following sibling's y as well as the first child's height. A stored definite width can conceal a missing stretch rule.

<a id="absolute"></a>

## RN46 · Percentage inside a padded block

[`insets-390`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L48) places the RTL absolute child at `x=346.75` from `390 − 19.25 − 24`. It removes `start`. [`anchored`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/viewports.json#L68) also sizes its absolute child in points. The percentage in that family belongs to a sibling.

Use the [`80` and `100` conditional predictions](react-native-collection-cases.md#rules) with the same measured width. Move the percentage from the sibling to the absolute child, then vary padding, border and [containing block](https://www.yogalayout.dev/docs/advanced/containing-block) independently. Record both resolved size and offset. Preserve the mode and percentage basis through conversion. A point value alone loses the response to resizing.


<a id="reverse"></a>

## RN47 · Offset one child on a reversed axis

[`relative-390`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L53) puts the second child at `y=22.5` with `top=-5.5` and `y=28` after removal. [`reverse-390`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L78) tests `row-reverse` by removing `justifyContent`. It does not apply that relative offset.

Keep the same key and siblings. Switch the column to `column-reverse` and measure the signed offset from that reversed baseline. Then repeat on `row-reverse` with `start` and `end` individually in both writing directions. Include zero, a negative fraction and an omitted value. Compare the [resolved edges](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/node/Node.cpp#L299), order, sibling positions, paint and hit target. A node's own relative displacement should be checked separately from a change in flow order.

<a id="minimum"></a>

## RN48 · Which item stops shrinking first

The [`minimum` case](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L101) keeps a `192` wide row even in the large viewport. One fixed sibling takes `125`. With `flexShrink=1` the first child takes `67`, with its own descendant still `155` wide. Omitting the shrink input restores the child's width to `170`. Compare the actual overflow with the [saved coordinates](react-native-layout-evidence.md#counts).

Set `minWidth` on the shrinking child to `66`, `67` and `68`. Check the first clamped size and residual overflow. Then give both children positive shrink factors and constrain only one. Compare the [minimum-size rule](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/algorithm/CalculateLayout.cpp#L997) and [first distribution pass](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/algorithm/CalculateLayout.cpp#L1332) under the recorded compatibility mode and a separately identified strict run. Repeat with intrinsic text only when a host supplies actual font metrics. Record clipping, overflow and line count independently.

If a mismatch appears, locate the first different stage in the [evidence chain](react-native-ui.md#layers). Inspect source resolution, the [units and direction supplied by the driver](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/examples/react_native_yoga.rs#L146), model writes, layout, rounding and paint in order. A successful saved comparison cannot certify the current converter or native platform.
