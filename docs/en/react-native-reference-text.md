English | [简体中文](../zh-CN/react-native-reference-text.md) | [한국어](../ko/react-native-reference-text.md)

# React Native text width under a line break

[Stored files and coordinates](react-native-reference.md#read) · [Measured regions](../evidence/react-native/0.89.1/reference/text.tsv) · [Layout evidence](react-native-layout-evidence.md)

<a id="rn97"></a>

## RN97 · Measure the visible change

[The example](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Text/TextWidthModeExample.js#L23) places identical label sequences in separate horizontal scroll views. The upper requests `auto`, the lower `longest-line`. [Styles](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Text/TextWidthModeExample.js#L68) specify item maximum width `120`, gap `16`, flexible shrink, text size `12` and background `#ff8a80`. Those numbers are declared inputs. The table below uses stored physical pixels.

| Crop and row | First visible width | Second horizontal interval | Second visible width | Third visible width | Gap |
| --- | --- | --- | --- | --- | --- |
| [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/text-width-mode-ios.png) `auto` | 323 | [371, 731) | 360 | 181 | 48 |
| iOS `longest-line` | 323 | [371, 674) | 303 | 238 | 48 |
| [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/text-width-mode-android.png) `auto` | 103 | [119, 238) | 119 | — | 16 |
| Android `longest-line` | 103 | [119, 213) | 94 | 9 | 16 |

- Select exact opaque background samples. Find contiguous occupied rows, then occupied columns within each band and each item's own occupied rows. Keep the sample count separate from rectangle area because glyphs cover part of the fill. The projections isolate `11` regions. A missing third region in the upper Android row records no visible sample. It gives no size for that item.
- The second background narrows by `57` visible pixels on iOS. The third starts `57` pixels earlier. On Android the difference in visible second widths is `25`. The upper interval touches the right crop boundary. The lower second item touches the bottom on both systems. Do not infer full widths, descent, glyph metrics, density or app clipping from a cropped edge.

<a id="rn98"></a>

## RN98 · Check the native decision

[Paragraph conversion](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/attributedstring/conversions.h#L1145) consumes `experimental_textWidthMode`. The [initial value](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/attributedstring/ParagraphAttributes.h#L52) is `Auto`. [Invalid values](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/attributedstring/conversions.h#L214) have a diagnostic path with an expectation and an automatic fallback if execution continues. Preserve the invalid input and error independently.

- [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/textlayoutmanager/platform/ios/react/renderer/textlayoutmanager/RCTTextLayoutManager.mm#L560) distinguishes a soft wrap with remaining text from an explicit newline. It uses the measured bounds and [takes the container width](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/textlayoutmanager/platform/ios/react/renderer/textlayoutmanager/RCTTextLayoutManager.mm#L592) for wrapped automatic text. Inspect any line cap and trailing empty line separately.
- [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1338) tries a tighter layout for `AT_MOST` and `longest-line`. It [caps the counted lines and treats newline endings specially](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1779). Round the longest measured width up, with a lower bound of `1` pixel. The candidate must be smaller. [Acceptance](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1363) compares the counted line totals. Matching counts alone do not establish identical breaks.

Compare omitted and explicit defaults, exact versus bounded constraints, hard and soft breaks, finite lines, ellipsis, direction reversal, custom font loading and a text scale change. Pin offsets in both scroll views. Demand line ranges, baseline, advances, content bounds and a full-width control on the same OS.

<a id="rn99"></a>

## RN99 · Trace the shared model

1. [A registered write](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/rules/input/native.v1.json#L22738) maps `auto` to `available` and retains `longest-line` for [`textWidthBasis`](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-core/src/source_model/simple.rs#L597). Keep source presence and the resolved winning value. Confirm that the selected state actually yields this write.
2. Check [automatic leaf sizing](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/tree_build/leaf.rs#L422), [line extents](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/hugging_text.rs#L63), [row, growth and explicit width guards](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/hugging_text.rs#L94) and [the extra layout pass](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/native_sizes.rs#L231). Repeat with explicit width and with growth. [The existing test](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/tests/text_rules_layout.rs#L1002) exercises the shared rule. The Android line-count condition needs independent comparison.
3. [GPUI](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/adapters/render-gpui/src/shared/layout_placed.rs#L184) classifies the property under placed geometry. Compare the same versioned model on both viewers. Inspect the next item's origin and scroll range as well as the text. The [stored Yoga boxes](react-native-layout-evidence.md) cannot prove the text result. Model output, viewer frames and native agreement for this case remain `unverified`.
