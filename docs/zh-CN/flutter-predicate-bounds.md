[English](../en/flutter-predicate-bounds.md) | 简体中文 | [한국어](../ko/flutter-predicate-bounds.md)

# Flutter 界限及有限性

[符号及方法](flutter-predicates.md) · [输入类型](flutter-input-paths.md) · [异常](flutter-throws.md)

[dui `5a20e454c`](https://github.com/de-novo/dui/tree/5a20e454c22275e0b3a0af574a71961f485670fc) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

按顺序读取输入。`P` 为非空值，`Ø` 为空值，`T` 与 `F` 为布尔值。`∅` 表示该检查的相应结果无对照值。每行只隔离一个条件。组合前先核对全部[位置](../evidence/flutter/3.50.4/constructor-sites.tsv)及[参数路径](../evidence/flutter/3.50.4/constructor-links.tsv)。此处未作运行观测。

方括号包含端点，圆括号排除端点。字重合看 `FC022` 和 `FC023`。`FontWeight` 接收整数，`FontVariation.weight` 接收双精度数。仅后者测试区间内小数。`FC022` 还适用于上限不同的字符变体和样式集。

数值有序比较中两种带符号零相等。顺序边界拒绝 NaN。`FC352` 与 `FC549` 分别体现自等性及不等比较。单边检查不能一律视为有限性检查。`FC604` 保留舍入并限制范围后的透明度字节。非有限中间值可能在相等检查前的舍入阶段失败。

## `bound` · FC022 – FC343

| ID | 首处 | 位置数 | 输入 | 局部条件 | 通过 | 拒绝 | 解读 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| <a id="fc022"></a>FC022 | [`dart:ui.FontWeight.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L66) | 4 | `value` | `x ≥ 1` | `1` | `0` | `local` |
| <a id="fc023"></a>FC023 | [`dart:ui.FontWeight.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L67) | 2 | `value` | `x ≤ 1000` | `1000` | `1001` | `local` |
| <a id="fc026"></a>FC026 | [`dart:ui.FontFeature.characterVariant`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L385) | 1 | `value` | `x ≤ 99` | `99` | `100` | `local` |
| <a id="fc027"></a>FC027 | [`dart:ui.FontFeature.stylisticSet`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L819) | 1 | `value` | `x ≤ 20` | `20` | `21` | `local` |
| <a id="fc029"></a>FC029 | [`dart:ui.FontVariation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1041) | 1 | `value` | `x ∈ [−32768, 32768)` | `−32768 / 32767` | `−32769 / 32768` | `local` |
| <a id="fc031"></a>FC031 | [`dart:ui.FontVariation.italic`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1068) | 2 | `value` | `x ≤ 1` | `1` | `2` | `local` |
| <a id="fc033"></a>FC033 | [`dart:ui.FontVariation.slant`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1114) | 1 | `value` | `x > −90` | `−89` | `−90` | `local` |
| <a id="fc034"></a>FC034 | [`dart:ui.FontVariation.slant`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1115) | 1 | `value` | `x < 90` | `89` | `90` | `local` |
| <a id="fc036"></a>FC036 | [`dart:ui.TextRange.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2655) | 1 | `start` | `x ≥ −1` | `−1` | `−2` | `local` |
| <a id="fc037"></a>FC037 | [`dart:ui.TextRange.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2656) | 1 | `end` | `x ≥ −1` | `−1` | `−2` | `local` |
| <a id="fc038"></a>FC038 | [`dart:ui.TextRange.collapsed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2661) | 1 | `offset` | `x ≥ −1` | `−1` | `−2` | `local` |
| <a id="fc045"></a>FC045 | [`animation.CatmullRomSpline.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L747) | 2 | `tension` | `x ≤ 1` | `1` | `2` | `local` |
| <a id="fc054"></a>FC054 | [`cupertino.CupertinoActivityIndicator.partiallyRevealed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L57) | 1 | `progress` | `x ≤ 1` | `1` | `2` | `local` |
| <a id="fc056"></a>FC056 | [`cupertino.CupertinoLinearActivityIndicator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L222) | 1 | `progress` | `x ∈ [0, 1]` | `0 / 1` | `−1 / 2` | `local` |
| <a id="fc061"></a>FC061 | [`cupertino.CupertinoButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L97) | 2 | `pressedOpacity` | `x = null ∨ x ∈ [0, 1]` | `null / 0 / 1` | `−1 / 2` | `local` |
| <a id="fc104"></a>FC104 | [`cupertino.CupertinoSheetRoute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/sheet.dart#L647) | 1 | `topGap` | `x = null ∨ x ∈ [0, 0.9]` | `null / 0 / 0.9` | `−1 / 1` | `local` |
| <a id="fc125"></a>FC125 | [`foundation.BitField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L13) | 2 | `_length` | `x ≤ 62` | `62` | `63` | `source` |
| <a id="fc150"></a>FC150 | [`gestures.PrimaryPointerGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L622) | 1 | `preAcceptSlopTolerance` | `x ∈ {null, −1} ∨ x ≥ 0` | `null / −1 / 0` | `−0.5 / −2` | `source` |
| <a id="fc151"></a>FC151 | [`gestures.PrimaryPointerGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L628) | 1 | `postAcceptSlopTolerance` | `x ∈ {null, −1} ∨ x ≥ 0` | `null / −1 / 0` | `−0.5 / −2` | `source` |
| <a id="fc210"></a>FC210 | [`material.DropdownButton.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1035) | 2 | `itemHeight` | `x = null ∨ x ≥ 48` | `null / 48` | `47` | `source` |
| <a id="fc217"></a>FC217 | [`material.FlexibleSpaceBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/flexible_space_bar.dart#L92) | 1 | `expandedTitleScale` | `x ≥ 1` | `1` | `0` | `local` |
| <a id="fc280"></a>FC280 | [`material.SnackBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/snack_bar.dart#L298) | 2 | `actionOverflowThreshold` | `x = null ∨ x ∈ [0, 1]` | `null / 0 / 1` | `−1 / 2` | `local` |
| <a id="fc285"></a>FC285 | [`material.Stepper.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L233) | 1 | `stepIconHeight` | `x = null ∨ x ∈ [24, 80]` | `null / 24 / 80` | `23 / 81` | `source` |
| <a id="fc286"></a>FC286 | [`material.Stepper.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L238) | 1 | `stepIconWidth` | `x = null ∨ x ∈ [24, 80]` | `null / 24 / 80` | `23 / 81` | `source` |
| <a id="fc296"></a>FC296 | [`material.TextField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L346) | 2 | `maxLength` | `x ∈ {null, −1} ∨ x > 0` | `null / −1 / 1` | `0 / −2` | `source` |
| <a id="fc302"></a>FC302 | [`material.VisualDensity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3189) | 1 | `vertical` | `x ≤ 4` | `4` | `5` | `source` |
| <a id="fc303"></a>FC303 | [`material.VisualDensity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3190) | 1 | `vertical` | `x ≥ −4` | `−4` | `−5` | `source` |
| <a id="fc304"></a>FC304 | [`material.VisualDensity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3191) | 1 | `horizontal` | `x ≤ 4` | `4` | `5` | `source` |
| <a id="fc305"></a>FC305 | [`material.VisualDensity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3192) | 1 | `horizontal` | `x ≥ −4` | `−4` | `−5` | `source` |
| <a id="fc310"></a>FC310 | [`painting.TextAlignVertical.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/alignment.dart#L744) | 1 | `y` | `x ∈ [−1, 1]` | `−1 / 1` | `−2 / 2` | `local` |
| <a id="fc315"></a>FC315 | [`painting.CircleBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/circle_border.dart#L44) | 1 | `eccentricity` | `x ≤ 1` | `1` | `2` | `local` |
| <a id="fc317"></a>FC317 | [`painting.HSVColor.fromAHSV`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/colors.dart#L85) | 2 | `alpha` | `x ≤ 1` | `1` | `2` | `local` |
| <a id="fc319"></a>FC319 | [`painting.HSVColor.fromAHSV`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/colors.dart#L87) | 2 | `hue` | `x ≤ 360` | `360` | `361` | `local` |
| <a id="fc321"></a>FC321 | [`painting.HSVColor.fromAHSV`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/colors.dart#L89) | 2 | `saturation` | `x ≤ 1` | `1` | `2` | `local` |
| <a id="fc323"></a>FC323 | [`painting.HSLColor.fromAHSL`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/colors.dart#L259) | 1 | `lightness` | `x ≤ 1` | `1` | `2` | `local` |
| <a id="fc329"></a>FC329 | [`painting.LinearBorderEdge.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/linear_border.dart#L39) | 1 | `size` | `x ∈ [0, 1]` | `0 / 1` | `−1 / 2` | `local` |
| <a id="fc334"></a>FC334 | [`painting.StarBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/star_border.dart#L58) | 2 | `squash` | `x ≤ 1` | `1` | `2` | `local` |
| <a id="fc336"></a>FC336 | [`painting.StarBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/star_border.dart#L60) | 2 | `pointRounding` | `x ≤ 1` | `1` | `2` | `local` |
| <a id="fc338"></a>FC338 | [`painting.StarBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/star_border.dart#L62) | 1 | `valleyRounding` | `x ≤ 1` | `1` | `2` | `local` |
| <a id="fc341"></a>FC341 | [`painting.StarBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/star_border.dart#L69) | 1 | `innerRadiusRatio` | `x ≤ 1` | `1` | `2` | `local` |
| <a id="fc342"></a>FC342 | [`painting.StarBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/star_border.dart#L70) | 1 | `points` | `x ≥ 2` | `2` | `1` | `local` |
| <a id="fc343"></a>FC343 | [`painting.StarBorder.polygon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/star_border.dart#L85) | 1 | `sides` | `x ≥ 2` | `2` | `1` | `local` |

## `bound` · FC371 – FC610

| ID | 首处 | 位置数 | 输入 | 局部条件 | 通过 | 拒绝 | 解读 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| <a id="fc371"></a>FC371 | [`rendering.RenderListWheelViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/list_wheel_viewport.dart#L169) | 4 | `perspective` | `x ≤ 0.01` | `0.01` | `0.02` | `local` |
| <a id="fc372"></a>FC372 | [`rendering.RenderListWheelViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/list_wheel_viewport.dart#L171) | 4 | `overAndUnderCenterOpacity` | `x ∈ [0, 1]` | `0 / 1` | `−1 / 2` | `local` |
| <a id="fc378"></a>FC378 | [`rendering.PlatformViewRenderBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L719) | 1 | `controller.viewId` | `x > −1` | `0` | `−1` | `derived` |
| <a id="fc386"></a>FC386 | [`rendering.RenderOpacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L891) | 6 | `opacity` | `x ∈ [0, 1]` | `0 / 1` | `−1 / 2` | `local` |
| <a id="fc397"></a>FC397 | [`rendering.SliverGeometry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L661) | 1 | `scrollOffsetCorrection` | `x ≠ 0` | `null / −1 / NaN` | `±0` | `local` |
| <a id="fc416"></a>FC416 | [`rendering.RenderViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L1574) | 2 | `anchor` | `x ∈ [0, 1]` | `0 / 1` | `−1 / 2` | `local` |
| <a id="fc431"></a>FC431 | [`semantics.SemanticsData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1165) | 1 | `headingLevel` | `x ∈ [0, 6]` | `0 / 6` | `−1 / 7` | `local` |
| <a id="fc440"></a>FC440 | [`semantics.SemanticsProperties.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1825) | 1 | `headingLevel` | `x = null ∨ x ∈ (0, 6]` | `null / 1 / 6` | `0 / 7` | `local` |
| <a id="fc448"></a>FC448 | [`services.RawKeyEventDataLinux.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_linux.dart#L46) | 1 | `unicodeScalarValues` | `x ∈ [0, 0xFFFFFFFF] ∩ ℤ` | `0 / 0xFFFFFFFF` | `−1 / 0x100000000` | `source` |
| <a id="fc459"></a>FC459 | [`services.LengthLimitingTextInputFormatter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L454) | 1 | `maxLength` | `x ∈ {null, −1} ∨ x > 0` | `null / −1 / 1` | `0 / −2` | `source` |
| <a id="fc502"></a>FC502 | [`widgets.DraggableScrollableSheet.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart#L319) | 1 | `maxChildSize` | `x ≤ 1` | `1` | `2` | `local` |
| <a id="fc507"></a>FC507 | [`widgets.DraggableScrollableNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart#L450) | 1 | `maxExtent` | `x ≤ 1` | `1` | `2` | `local` |
| <a id="fc528"></a>FC528 | [`widgets.Icon.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L91) | 2 | `fill` | `x = null ∨ x ∈ [0, 1]` | `null / 0 / 1` | `−1 / 2` | `local` |
| <a id="fc549"></a>FC549 | [`widgets.RawMagnifier.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/magnifier.dart#L467) | 1 | `magnificationScale` | `x ≠ 0` | `−1 / 1 / NaN` | `±0` | `local` |
| <a id="fc568"></a>FC568 | [`widgets.TwoDimensionalChildBuilderDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L1003) | 1 | `maxYIndex` | `x = null ∨ x ≥ −1` | `null / −1` | `−2` | `local` |
| <a id="fc569"></a>FC569 | [`widgets.TwoDimensionalChildBuilderDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L1004) | 1 | `maxXIndex` | `x = null ∨ x ≥ −1` | `null / −1` | `−2` | `local` |
| <a id="fc571"></a>FC571 | [`widgets.OverscrollNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification.dart#L236) | 1 | `overscroll` | `x ≠ 0` | `−1 / 1 / NaN` | `±0` | `local` |
| <a id="fc593"></a>FC593 | [`widgets.SliverCrossAxisExpanded.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1706) | 1 | `flex` | `0 < x < ∞` | `1` | `0 / −1` | `local` |
| <a id="fc595"></a>FC595 | [`widgets.StretchEffect.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/stretch_effect.dart#L34) | 1 | `stretchStrength` | `x ∈ [−1, 1]` | `−1 / 1` | `−2 / 2` | `local` |
| <a id="fc604"></a>FC604 | [`widgets.Title.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/title.dart#L19) | 1 | `color.a` | `finite(255x) ∧ round(255x) ≥ 255` | `1 / 0.999` | `0.99` | `derived` |
| <a id="fc609"></a>FC609 | [`widgets.ChildVicinity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L1839) | 1 | `xIndex` | `x ≥ −1` | `−1` | `−2` | `local` |
| <a id="fc610"></a>FC610 | [`widgets.ChildVicinity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L1840) | 1 | `yIndex` | `x ≥ −1` | `−1` | `−2` | `local` |

## `finite` · FC098 – FC574

| ID | 首处 | 位置数 | 输入 | 局部条件 | 通过 | 拒绝 | 解读 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| <a id="fc098"></a>FC098 | [`cupertino.CupertinoScrollbar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/scrollbar.dart#L88) | 1 | `thickness` | `x < ∞` | `0 / −∞` | `∞ / NaN` | `local` |
| <a id="fc099"></a>FC099 | [`cupertino.CupertinoScrollbar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/scrollbar.dart#L89) | 1 | `thicknessWhileDragging` | `x < ∞` | `0 / −∞` | `∞ / NaN` | `local` |
| <a id="fc352"></a>FC352 | [`painting.TextStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L514) | 1 | `height` | `x = null ∨ ¬NaN(x)` | `null / 0 / −∞ / ∞` | `NaN` | `local` |
| <a id="fc383"></a>FC383 | [`rendering.RenderAspectRatio.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L470) | 1 | `aspectRatio` | `finite(x)` | `1` | `±∞ / NaN` | `local` |
| <a id="fc443"></a>FC443 | [`semantics.OrdinalSortKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L7310) | 1 | `order` | `x > −∞` | `0 / ∞` | `−∞ / NaN` | `local` |
| <a id="fc444"></a>FC444 | [`semantics.OrdinalSortKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L7311) | 1 | `order` | `x < ∞` | `0 / −∞` | `∞ / NaN` | `local` |
| <a id="fc543"></a>FC543 | [`widgets.InteractiveViewer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L92) | 2 | `minScale` | `finite(x)` | `1` | `±∞ / NaN` | `local` |
| <a id="fc545"></a>FC545 | [`widgets.InteractiveViewer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L94) | 2 | `maxScale` | `¬NaN(x)` | `±∞ / 1` | `NaN` | `local` |
| <a id="fc547"></a>FC547 | [`widgets.InteractiveViewer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L98) | 2 | `boundaryMargin (L,T,R,B)` | `(infinite(L+R) ∧ infinite(T+B)) ∨ allFinite` | `(0,0,0,0) / (∞,0,0,∞)` | `(∞,0,0,0) / (∞,∞,−∞,0)` | `derived` |
| <a id="fc570"></a>FC570 | [`widgets.OverscrollNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification.dart#L235) | 1 | `overscroll` | `finite(x)` | `1` | `±∞ / NaN` | `local` |
| <a id="fc574"></a>FC574 | [`widgets.BouncingScrollSimulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_simulation.dart#L65) | 2 | `_springTime` | `finite(x)` | `1` | `±∞ / NaN` | `derived` |

## 边界来源

| ID | 输入 | 来源 |
| --- | --- | --- |
| FC125 | `62` | [`_smiBits`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L23) |
| FC150 · FC151 | `−1` | [`_unsetTouchSlop`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L601) · [`preAcceptSlopTolerance`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L651) · [`postAcceptSlopTolerance`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L662) |
| FC210 | `48` | [`kMinInteractiveDimension`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/constants.dart#L27) |
| FC285 · FC286 | `[24,80]` | [`_kStepSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L122) · [`_kMaxStepSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L125) |
| FC296 | `−1` | [`noMaxLength`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L542) |
| FC302 · FC303 · FC304 · FC305 | `[−4,4]` | [`minimumDensity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3195) · [`maximumDensity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3198) |
| FC448 | `0xFFFFFFFF` | [`valueMask`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart#L278) |
| FC574 | `finite` | [`_springTime`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_simulation.dart#L59) |
| FC604 | `255` | [`round`](https://api.dart.dev/dart-core/double/round.html) |
