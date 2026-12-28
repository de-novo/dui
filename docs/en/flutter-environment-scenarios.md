English | [简体中文](../zh-CN/flutter-environment-scenarios.md) | [한국어](../ko/flutter-environment-scenarios.md)

# Flutter environment comparison scenarios

For [#2038](https://github.com/de-novo/dui/issues/2038) and [#2048](https://github.com/de-novo/dui/issues/2048), keep stable node, part, owner and content IDs. Begin with an enabled button, a selected control, a field, wrapping text and a scrollable edge in the same scene. Add a targeted child only when required. Record the initial frame, action or environment update, next frame, specified transition samples, settled state and reset. Keep the same fonts, content, clock and logical viewport except for the tested dimension.

These cases are predictions grounded in the linked source reviews. All executions remain unverified. Compare [independent host evidence](flutter-host-scenarios.md) with [conversion and rendering](flutter-traces.md). Capture effective values and origins, geometry, text lines, relevant colors, focus, semantic bounds and actions. Missing evidence or nondeterminism cannot pass.

## Material and Cupertino

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| E01 | [`MaterialApp`](flutter-themes.md) · `3 × 2 × 2 × 16` | Assign distinct theme markers. Check all 192 selections and repeat system mode with null. Record actual brightness, selection and cursor separately. <a id="case-e01"></a> |
| E02 | `system` · `light → dark → light` | Keep selection and scroll offset. Remove dark variants and re-enable contrast. Compare fallback order and focus retention after every update. <a id="case-e02"></a> |
| E03 | `disabled` × `selected` × `dark` | Disable a selected control before changing theme. Compare active semantics, selection, part colors and zero accepted taps. Re-enable after reset. <a id="case-e03"></a> |
| E04 | `ThemeData.lerp` · `0, 0.49, 0.5, 0.51, 1` | Use transformed progress. Compare discrete platform and scheme brightness with interpolated colors and density. Repeat with animation disabled. Preserve unsettled samples. <a id="case-e04"></a> |
| E05 | `ThemeData.copyWith` · `brightness` | Compare a copied light theme changed to dark with a freshly constructed dark theme and a dark scheme without explicit brightness. Compare legacy surface, overlay flag, scheme and drawn tint. <a id="case-e05"></a> |
| E06 | [`ColorScheme.fromSeed`](flutter-palette.md) · `9 × 2 × 3` | Use fixed seed and all 54 baseline combinations. Override primary alone, then tint. Compare generated, direct and getter values. A seed with an explicit primary at the theme factory is a separate negative case. <a id="case-e06"></a> |
| E07 | [`grey`](flutter-swatches.md) · `350, 850` | Compare both keys to red, and compare accent 500 to accent 200. Keep absent keys null and verify source swatch identity. <a id="case-e07"></a> |
| E08 | `CupertinoDynamicColor` · `2 × 2 × 2` | Use eight distinct markers, then all equal, then system background and label. Verify selected variant and observe dependencies even if the resolved value repeats. <a id="case-e08"></a> |
| E09 | `MaterialBasedCupertinoThemeData` · `CupertinoBasedMaterialThemeData` | Swap nesting order. Leave brightness unset in dark media. Compare the selected inherited scope, seed, primary, contrasting color and selection handle. <a id="case-e09"></a> |
| E10 | `Switch.adaptive` · `CupertinoSwitch.applyTheme` | Hold the requested value and colors constant across Android and iOS. Replace the adaptation, then vary theme opt-in and explicit active track independently. Capture size and painting separately. <a id="case-e10"></a> |

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| E11 | `ThemeExtension` · `Adaptation` | Supply two same-key entries in reverse orders. Compare lookup and application with shared, missing and new keys during interpolation. Preserve custom results as unknown until observed. <a id="case-e11"></a> |
| E12 | `InheritedTheme.capture` · `useSystemColors` | Freeze an overlay under a local theme. Change the ancestor, then recapture. Compare live and captured consumers. Toggle the system color request without changing engine capability. <a id="case-e12"></a> |

## Screen, insets and accessibility

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| E13 | [`MediaQueryData.fromView`](flutter-environment.md) · `1170 × 2532`, `DPR = 3` | Expect logical size 390 × 844. Repeat with 780 × 1688 and ratio 2. Compare logical constraints, image variant and raster outcome separately. <a id="case-e13"></a> |
| E14 | `widthOf` · `heightOf` · `orientationOf` | Keep width 400 and change height from 401 through 400 to 399. Only the last is landscape. Verify width-only and whole-data subscribers with fixed child identity. <a id="case-e14"></a> |
| E15 | `SafeArea` · `maintainBottomViewPadding` | Use safe bottom 24 and keyboard insets 0, 12 and 300. Expect ordinary padding 24, 12 and 0. With preservation enabled and minimum 8, compare the bottom contribution of 24 to descendant data. <a id="case-e15"></a> |
| E16 | `removePadding` · `removeViewInsets` · `removeViewPadding` | Start with `(P,V,I) = (12,24,12)`. Apply each separately. Expect `(0,12,12)`, `(12,12,0)` and `(0,0,12)`. Repeat on a different edge and check unchanged edges. <a id="case-e16"></a> |
| E17 | `DisplayFeatureSubScreen` · `800 × 600` | Split with a full-height hinge between x 390 and 410. Expect two candidate widths of 390 with parent media width 800. Compare left, right, missing and equidistant anchors. At equal distance the [first candidate](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/display_feature_sub_screen.dart#L142) wins. <a id="case-e17"></a> |
| E18 | `displayFeatures` · `displayCornerRadii` | Replace a half-open zero-width fold with a flat one. Compare list identity, contents and child constraints. At ratio 3 use a physical radius of 30 for a logical radius of 10. Compare an absent radius to zero. <a id="case-e18"></a> |
| E19 | `gestureSettings` · `systemGestureInsets` | Use a physical touch slop of 36 at ratio 3, then omit it. Compare logical 12, derived pan slop 24, null and consumer fallback. Keep system edge interception unverified without an independent target. <a id="case-e19"></a> |
| E20 | `disableAnimations` · `reduceMotion` · `accessibleNavigation` | Vary the three flags independently, then together. Record control timing, persistence of transient content, focus traversal and whether each consumer actually reads a flag. <a id="case-e20"></a> |
| E21 | `onOffSwitchLabels` · `supportsAnnounce` · `invertColors` | Compare switch labels, semantic value, announcement request and image inversion separately. Preserve unavailable native announcement or system compositing as unverified. <a id="case-e21"></a> |
| E22 | `alwaysUse24HourFormat` · `navigationMode` · `supportsShowingSystemContextMenu` | Freeze locale and time. Toggle clock format, directional navigation and menu capability one at a time. Compare actual chosen formatter, focus order and fallback menu. Record platform surface gaps. <a id="case-e22"></a> |

## Scaling, typography and propagation

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| E23 | [`MediaQueryData`](flutter-scaling.md) · `textScaler` × `textScaleFactor` | Provide an explicit scaler and legacy factor 1, then 1.1. Compare constructor and copy assertions. Confirm the effective object after an omitted factor. <a id="case-e23"></a> |
| E24 | `TextScaler.linear` · `12, 16, 24, 40` | At 2 expect 24, 32, 48 and 80 before shaping. Compare line count, overflow, baseline, touch bounds and semantics after relayout. Repeat with a local scaler inside a no-scaling scope. <a id="case-e24"></a> |
| E25 | `PlatformDispatcher.scaleFontSize` · `15.25` | For an illustrative lookup with size 15 mapping to 26 and size 16 to 27, expect 26.25. If either endpoint is unavailable and factor is 2, expect 30.5. These are synthetic inputs, independent of any claimed Android curve. <a id="case-e25"></a> |
| E26 | `clamp` · `size = 20`, `min = 1.1`, `max = 1.5` | Use raw results of 20, 25 and 36. Expect 22, 25 and 30. Then apply a nonoverlapping clamp from 2 to 3. Expect a linear factor of 2. Check reversed bounds and NaN as assertion cases. <a id="case-e26"></a> |
| E27 | `MediaQuery.updateShouldNotify` · `textScalerOf` | Use two distinct scalers with the same reported factor and different measured sizes. Keep all other fields fixed, then also change brightness. Record equality, notification and child rebuild separately. <a id="case-e27"></a> |
| E28 | `boldText` · `inherit = false` · `TextSpan` | Change bold text with explicit parent weight and a distinct nested span weight. Compare resolved styles and measured font selection. Confirm actual text runs before claiming a weight change. <a id="case-e28"></a> |
| E29 | `applyTextStyleOverrides` · `StrutStyle` | Change height, letter and word spacing independently. Compare exact text spans with a subclass and embedded widgets. Repeat with and without an existing strut and clear each override explicitly. <a id="case-e29"></a> |
| E30 | `paragraphSpacingOverride` · `null → 12 → null` | Compare an ordinary text subtree with an app that explicitly consumes the value. The first must not gain a spacing effect solely from the registry mapping. Require a consumer trace in the second. <a id="case-e30"></a> |
| E31 | [`Typography`](flutter-palette.md) · `en, ko, zh, th` | Hold content and theme constant while switching supported locales. Compare the selected script geometry, font fallback and baselines. Repeat with changed content, then with a missing font as an independent failure. <a id="case-e31"></a> |
| E32 | `reload` · `reset` | Run the same sequence twice. Return to initial data and verify owner IDs, node order, restored inputs, controller values, stale color or scale cache and missing evidence. An unresolved update must not inherit the previous successful result. <a id="case-e32"></a> |
