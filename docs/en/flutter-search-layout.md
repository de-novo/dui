English | [简体中文](../zh-CN/flutter-search-layout.md) | [한국어](../ko/flutter-search-layout.md)

# Flutter project case · Search geometry and color

[Project inputs](flutter-search.md) · [Model comparison](flutter-search-model.md) · [Replay](flutter-search-scenarios.md)

These are source-derived predictions. Fix [Compass](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml#L24) at `a5bccd247`, Flutter at `3.50.4` and the standalone [Material package](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/filled_button.dart#L90) at `1.5.0` for this calculation only. Use Android or iOS, standard density, ordinary contrast, no bold override, LTR, English and a settled theme. Verify the actual app lock first. Keep all dimensions in logical pixels before rasterization.

## Where the button goes

Start with the [full form](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_screen.dart#L35) in a finite [body](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/scaffold.dart#L1139). For these rows the body width and [media width](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/dimens.dart#L39) both equal `W`. Its available height is `H` after any insets handled by the scaffold. `T` is the additional top space applied by the [header safe area](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/safe_area.dart#L124). Assume zero horizontal insets, a full width column and no extra inherited padding. Recompute if any of these inputs differ.

| Term | Derivation |
| --- | --- |
| `X` · `V` | Side and vertical screen padding are [100 and 64](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/dimens.dart#L62) only for `600 < W < 840`. Else use [20 and 24](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/dimens.dart#L11), even at the endpoints. The [submit top](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L54) stays 24. |
| `T + V + 64 + 24` | The [header](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_screen.dart#L39) includes a [search box](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/search_bar.dart#L33) and a [40 high control](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/home_button.dart#L21) in one row. Use the taller item. |
| `140 + 88 + 88` | [Continent](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L30) has fixed height through loading and failure. Both [date](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_date.dart#L39) and [guests](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_guests.dart#L32) contribute `24 + 64`. |
| `24 + 52 + V` | The [child](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L61) asks for height 52. With zero vertical button padding it exceeds the [40 minimum](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L89) and [48 minimum hit frame](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/constants.dart#L27). Verify the [visual constraints](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L479), [outer frame](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L702) and [hit behavior](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L742) independently. |
| `F = T + 480 + 2V` | Sum of fixed heights. The [spacer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1250) gets `max(0, H − F)`. The [overflow](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1329) is `max(0, F − H)`. A positive value loses the fully fitting case even if the button remains visible. |
| `(X, Y, B, 52)` | Submit frame relative to the body. [Stretch](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L873) gives `B = W − 2X`. Top `Y = max(H, F) − V − 52`. [Column](https://api.flutter.dev/flutter/widgets/Column-class.html) and [constraint rules](https://docs.flutter.dev/ui/layout/constraints) apply before pixel rounding. |

| W | H | T | X | V | B | F | Spacer | Overflow | Y |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 390 | 844 | 0 | 20 | 24 | 350 | 528 | 316 | 0 | 768 |
| 390 | 844 | 47 | 20 | 24 | 350 | 575 | 269 | 0 | 768 |
| 600 | 844 | 0 | 20 | 24 | 560 | 528 | 316 | 0 | 768 |
| 601 | 844 | 0 | 100 | 64 | 401 | 608 | 236 | 0 | 728 |
| 839 | 844 | 0 | 100 | 64 | 639 | 608 | 236 | 0 | 728 |
| 840 | 844 | 0 | 20 | 24 | 800 | 528 | 316 | 0 | 768 |
| 1200 | 800 | 0 | 20 | 24 | 1160 | 528 | 272 | 0 | 724 |
| 390 | 529 | 0 | 20 | 24 | 350 | 528 | 1 | 0 | 453 |
| 390 | 528 | 0 | 20 | 24 | 350 | 528 | 0 | 0 | 452 |
| 390 | 527 | 0 | 20 | 24 | 350 | 528 | 0 | 1 | 452 |
| 390 | 480 | 0 | 20 | 24 | 350 | 528 | 0 | 48 | 452 |
| 601 | 608 | 0 | 100 | 64 | 401 | 608 | 0 | 0 | 492 |
| 601 | 607 | 0 | 100 | 64 | 401 | 608 | 0 | 1 | 492 |

## Label scaling changes the available width

[Compass](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L27) sets `labelLarge` to 18 with weight 400. Check [merging](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L618) and [localized geometry](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L1867). The plain [button](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/filled_button.dart#L103) uses the [generated padding](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L84). For this [Material 3 default](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L492), let `s = textScaler.scale(18)` and `r = s / 14`. The [side padding](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/filled_button.dart#L492) is [interpolated](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L306) through 24, 12 and 6 at ratios 1, 2 and 3. Outside those knots it is constant. Vertical padding stays zero with [standard density](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L3376).

| `s` | `r` | Each side | Inside at `B = 350` |
| --- | --- | --- | --- |
| 12 | 6/7 | 24 | 302 |
| 14 | 1 | 24 | 302 |
| 18 | 9/7 | 144/7 | 2162/7 |
| 27 | 27/14 | 90/7 | 2270/7 |
| 28 | 2 | 12 | 326 |
| 36 | 18/7 | 60/7 | 2330/7 |
| 42 | 3 | 6 | 338 |
| 54 | 27/7 | 6 | 338 |

Each row is a scaler output at one font size. At identity scaling the side is `144/7`, approximately 20.57. [Text](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L753) consults the actual scaler separately. Record the original scaler, probes at 14 and 18, inherited font metrics, line boxes, baseline and clipping. The 52 high slot alone says nothing about glyph fit. Hold the app size fixed when changing DPR from 1 to 2.

## Color at rest and during input

The [system theme choice](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main.dart#L34) follows [brightness](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/app.dart#L1027). At the endpoints use [light](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/colors.dart#L19) and [dark](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/colors.dart#L31) separately. At a given state take the first non-null [resolved value](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L388) from widget style, inherited button style and default. Here there is no local button override. [Foreground](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L607) replaces the label color on the [inherited text style](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/material.dart#L471).

| State | `RRGGBBAA` | Light | Dark |
| --- | --- | --- | --- |
| [`enabled`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L31) | `primary` / `onPrimary` | `101010ff` / `fff7faff` | `fff7faff` / `101010ff` |
| [`disabled`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L28) | `onSurface` × 0.12 / [0.38](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L38) | `1010101f` / `10101061` | `ffffff1f` / `ffffff61` |
| [`pressed`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L46) | `onPrimary` × 0.10 | `fff7fa1a` | `1010101a` |
| [`hovered`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L49) | `onPrimary` × 0.08 | `fff7fa14` | `10101014` |
| [`focused`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L52) | `onPrimary` × 0.10 | `fff7fa1a` | `1010101a` |

The first two rows give background and foreground. The others give the overlay only, in resolver order. [Opacity](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L345) rounds the alpha byte. Keep pre-composition values separate from pixels. [Elevation](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L66) gives priority to disabled then pressed at 0, then hovered at 1, otherwise 0. The [shape](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L121) is a stadium. Source values do not predict transient ink pixels. Record [theme interpolation](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/app.dart#L1085), [ink factory](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L508), state, clip and sample time.
