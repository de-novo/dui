English | [简体中文](../zh-CN/flutter-replay-geometry.md) | [한국어](../ko/flutter-replay-geometry.md)

# Flutter · Compass · locate the next target

[First replay](flutter-screen-replay.md) · [Order](flutter-replay-order.md) · [Actions](flutter-replay-actions.md) · [Data](flutter-replay-results.md) · [Code saves](flutter-replay-saves.md) · [Verification](flutter-replay-evidence.md)

[dui `bfec6f747`](https://github.com/de-novo/dui/tree/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e) · [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) · [Flutter `3.50.4`](flutter-builds.md) · [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml) · [`go_router 16.3.0`](https://github.com/flutter/packages/blob/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router/pubspec.yaml)

All numbers are conditional logical pixels, calculated before rasterization. Use the [form derivation](flutter-search-layout.md) with equal media and body width `W`, available body height `H`, top safe space `T`, 0 other insets and LTR. Measure actual constraints and offsets again at each transition. Sample entries [`FR03–19`](flutter-replay-order.md#fr03).

## Form and header

[Screen padding](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/dimens.dart#L38) gives side `X` and vertical `V`. [Body](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_screen.dart#L36) width inside is `B = W − 2X`. Header bottom `Z = T + V + 64 + 24` also starts the carousel or the [completed results grid](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L87) at rest. [Minimum height](flutter-search-layout.md) `F = T + 480 + 2V` leaves a spacer when `H > F`. The table reports positive excess `max(0, F − H)` separately from the predicted top `Y` of submit.

| ID | W | H | T | X | V | B | Z | F | Excess | Y |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L01 | 390 | 844 | 0 | 20 | 24 | 350 | 112 | 528 | 0 | 768 |
| L02 | 1440 | 920 | 0 | 20 | 24 | 1400 | 112 | 528 | 0 | 844 |
| L03 | 600 | 844 | 0 | 20 | 24 | 560 | 112 | 528 | 0 | 768 |
| L04 | 601 | 844 | 0 | 100 | 64 | 401 | 152 | 608 | 0 | 728 |
| L05 | 839 | 844 | 0 | 100 | 64 | 639 | 152 | 608 | 0 | 728 |
| L06 | 840 | 844 | 0 | 20 | 24 | 800 | 112 | 528 | 0 | 768 |
| L07 | 390 | 844 | 47 | 20 | 24 | 350 | 159 | 575 | 0 | 768 |
| L08 | 390 | 528 | 0 | 20 | 24 | 350 | 112 | 528 | 0 | 452 |
| L09 | 390 | 527 | 0 | 20 | 24 | 350 | 112 | 528 | 1 | 452 |
| L10 | 601 | 608 | 0 | 100 | 64 | 401 | 152 | 608 | 0 | 492 |
| L11 | 601 | 607 | 0 | 100 | 64 | 401 | 152 | 608 | 1 | 492 |
| L12 | 390 | 574 | 47 | 20 | 24 | 350 | 159 | 575 | 1 | 499 |

[`bounds`](../evidence/flutter/3.50.4/replay/bounds.tsv)

[Date](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_date.dart#L25) and [guests](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_guests.dart#L27) start at `Z + 164` and `Z + 252`. The [carousel](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L51) starts item `i` at `X + 148i` with width 140 and initial offset 0. At `L01` the first two are complete. The third begins at 316 and intersects the viewport for 74. Check the actual clip at the viewport and any covering layer. Horizontal list padding does not create a permanent gutter over the right edge.

The [query](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/search_bar.dart#L28) shares a row with a gap of 10 and a [home control](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/home_button.dart#L20) of 40. Its outer width on the form and ready results is `B − 50`, versus `W − 50` in the [busy or error branch](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L59). Subtract the [inner padding and border](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/search_bar.dart#L35) again before measuring text. Check the hint icon and the full query separately. A wrap may change ink and hit coverage inside the fixed height 64.

## Scroll and clip

The [grid](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L150) fixes 2 columns. At cross gap `g = 8` and main gap 8, [tile size](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L392) is `w = (B − g) / 2` by `h = 222w / 182` for these profiles. [Item](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L158) `i` has column `c = i mod 2` and row `r = floor(i / 2)`. [Position](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L247) is `x = X + c(w + g)` and `y = Z + r(h + 8) − offset`. The header scrolls with the grid. Use `n = ceil(items / 2)` and [grid extent](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L257) `E = n(h + 8) − 8` for nonempty data. Ideal bottom offset is `max(0, Z + E − H)`. Compare the host's provisional estimate and final extent separately.

| ID | Region | w | h | Offset limit | Full | Partial | Last touched |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L01 | Europe | 171 | 208.582418 | 3591.648352 | 6 | 2 | D029 |
| L01 | Australia | 171 | 208.582418 | 0 | 2 | 0 | D133 |
| L02 | Europe | 696 | 848.967033 | 16323.340659 | 0 | 2 | D009 |
| L02 | Australia | 696 | 848.967033 | 40.967033 | 0 | 2 | D133 |
| L04 | Europe | 196.5 | 239.686813 | 4253.736264 | 4 | 2 | D024 |
| L04 | Australia | 196.5 | 239.686813 | 0 | 2 | 0 | D133 |

[`grid`](../evidence/flutter/3.50.4/replay/grid.tsv)

At rest, count an item with `y < H` and `y + h > 0` as intersecting, and only a contained rectangle as full. At an exact contact there is no area. Test both sides of each line and the final odd row. Compare painted fragments, lazy cache, semantics and pointer hits separately. At `L02` in Europe the first row extends below the viewport. Target the visible interior after clipping and verify the hit. An offscreen label or a cached descendant cannot prove visibility.

## Paint, selection and touch

| ID | Surface | Probe |
| --- | --- | --- |
| <a id="rg01"></a> [`RG01`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L21) | [Image](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L26), radius 10, fit by height. | Compare absent bytes, controlled decode failure and available bytes independently. Capture fit, alignment, foreground, ink, clip and error symbol. Check the [covering tap layer](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L54) over the image and label. |
| <a id="rg02"></a> [`RG02`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L32) | Card content. | Reserve 12 on both sides and below, then measure title, gap 6 and [wrapping tags](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L42) with both spacings 4. Compare cropped text and tap access separately. A successful card tap can coexist with missing pixels. |
| <a id="rg03"></a> [`RG03`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L26) | Activity rows. | Within `B` use height 80, thumbnail 80, gaps 20 each and check area 24. Text gets `B − 144`. Compare [2 lines and ellipsis](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L52) plus the time label. [Between rows](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L39) add 20 except after the last. Measure title and padding independently. |
| <a id="rg04"></a> [`RG04`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/custom_checkbox.dart#L21) | Custom check. | With the declared 24 × 24 slot starting at `W − X − 24`, test center, just inside and just outside. Ink radius 24 and [mark size](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/custom_checkbox.dart#L41) 14 are separate. Measure hit region, [toggle](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L44), role, label, checked state, focus, keyboard and accessibility action individually. |
| <a id="rg05"></a> [`RG05`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_screen.dart#L155) | Confirmation row outside the scrolling area. | Left inset is `X` and right inset is `V`. At `L01` use 20 and 24. At `L04` use 100 and 64. The intended right boundary `W − V` assumes a fitting row. Verify bottom safe area and elevation independently. Repeat with larger text and RTL. |
