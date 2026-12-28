English | [简体中文](../zh-CN/flutter-animated-icons.md) | [한국어](../ko/flutter-animated-icons.md)

# Flutter animated icon paths

[Icon audit](flutter-icons.md) · [Motion](flutter-motion.md) · [Scenarios](flutter-resource-scenarios.md)

Of the 28 endpoints, 4 have a path command gap. A separate RTL difference concerns 4 names. Intermediate frames need their own evidence even when the endpoints agree. These are source and table comparisons. No icon was rendered in this study.

## Frame inventory


Use the [`AnimatedIcon` contract](https://api.flutter.dev/flutter/material/AnimatedIcon-class.html) with the [pinned data](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons_data.dart#L27) and [dui endpoints](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json). Evaluating all 14 constants with the analyzer yielded identical sizes, paths, opacities and coordinate samples in the two [library sets](flutter-icons.md). There are 72 path tracks with 504 commands, 28,802 offset pairs and 1,772 opacity samples. Samples per track below refer to equally spaced inputs. They do not prescribe frame rate or duration.

| `AnimatedIcons` | Width × height | Paths | Samples per path | Visible at 0 | Visible at 1 | `matchTextDirection` |
| --- | --- | --- | --- | --- | --- | --- |
| [`add_event`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/add_event.g.dart#L9) | 48 × 48 | 5 | 22 | 2 | 1 | `false` |
| [`arrow_menu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/arrow_menu.g.dart#L9) | 48 × 48 | 3 | 21 | 3 | 3 | `true` |
| [`close_menu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/close_menu.g.dart#L9) | 48 × 48 | 3 | 21 | 3 | 3 | `false` |
| [`ellipsis_search`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/ellipsis_search.g.dart#L9) | 96 × 96 | 5 | 49 | 3 | 2 | `false` |
| [`event_add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/event_add.g.dart#L9) | 48 × 48 | 5 | 22 | 1 | 2 | `false` |
| [`home_menu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/home_menu.g.dart#L9) | 48 × 48 | 5 | 21 | 4 | 5 | `false` |
| [`list_view`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/list_view.g.dart#L9) | 48 × 48 | 12 | 20 | 6 | 6 | `true` |
| [`menu_arrow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/menu_arrow.g.dart#L9) | 48 × 48 | 3 | 21 | 3 | 3 | `true` |
| [`menu_close`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/menu_close.g.dart#L9) | 48 × 48 | 3 | 21 | 3 | 3 | `false` |
| [`menu_home`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/menu_home.g.dart#L9) | 48 × 48 | 5 | 21 | 5 | 4 | `false` |
| [`pause_play`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/pause_play.g.dart#L9) | 48 × 48 | 3 | 16 | 2 | 3 | `false` |
| [`play_pause`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/play_pause.g.dart#L9) | 48 × 48 | 3 | 16 | 3 | 2 | `false` |
| [`search_ellipsis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/search_ellipsis.g.dart#L9) | 96 × 96 | 5 | 49 | 2 | 3 | `false` |
| [`view_list`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/view_list.g.dart#L9) | 48 × 48 | 12 | 22 | 6 | 6 | `true` |

## Missing subpath commands


For each endpoint, keep paths with opacity above 0. All endpoint opacities here are 0 or 1. Compare 92 visible paths in order. The SDK supplies 624 visible path commands and the table has 618. The [SVG grammar](https://www.w3.org/TR/SVG2/paths.html#PathDataBNF) requires another command or the end after a close command. At these locations the SDK starts a subpath with `M` following `Z`. The table places numbers directly after `Z`.

| First affected SDK move | Progress | Table line | Missing `M` |
| --- | --- | --- | --- |
| [`add_event`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/add_event.g.dart#L357) | 1 | [92](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json#L92) | 2 |
| [`ellipsis_search`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/ellipsis_search.g.dart#L1045) | 1 | [171](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json#L171) | 1 |
| [`event_add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/event_add.g.dart#L357) | 0 | [185](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json#L185) | 2 |
| [`search_ellipsis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/search_ellipsis.g.dart#L1045) | 0 | [432](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json#L432) | 1 |

Compare the commands and numbers independently. After accounting for the 6 missing moves, all remaining operations align and all 2,764 numeric fields agree within 0.000501 in source units, allowing for [rounding to three decimals](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/icon-tables.mjs#L187). Inspect the [command grouping](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/icon-tables.mjs#L195) where a close with no points precedes another move. The [renderer](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/symbol.rs#L248) embeds the path in SVG and [parses it](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/vector_image.rs#L126). Check rejection, truncation and loss of an inner contour separately. A parse success alone cannot verify all contours.

## Progress and direction


- [Paint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons.dart#L153) clamps progress to `[0,1]`. The [interpolator](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons.dart#L291) uses adjacent samples at `progress × (count − 1)`. At 0.5 compare sample 10 for 21 samples and the midpoint of samples 10 and 11 for 22, starting at index 0. Compare opacity as well as control points. The [proof reader](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/icon-names.mjs#L55) only selects 0 or 1 and [defaults a missing progress to 0](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/icon-names.mjs#L99). Preserve missing progress as unknown unless separately justified.
- The SDK [direction test](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons.dart#L121) leads to [rotation and translation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons.dart#L156) in RTL for `arrow_menu`, `list_view`, `menu_arrow` and `view_list`. In a square of side 48 the point `(6, 10)` becomes `(42, 38)`. The [proof style](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/content-actions.mjs#L142) emits `contentMirroring`. In isolation the [symbol adjustment](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/shared/symbol_image.rs#L66) with [RTL](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/shared/image_content.rs#L125) performs a [horizontal flip](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/shared/image_content.rs#L214) to `(42, 10)`. This is an analytical point comparison. Compare asymmetric features at the same frame before concluding a visible difference.
