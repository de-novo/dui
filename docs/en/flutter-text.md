English | [简体中文](../zh-CN/flutter-text.md) | [한국어](../ko/flutter-text.md)

# Flutter text, fonts and line metrics

Extend the [layout baseline](flutter-layout.md), [state cases](flutter-state.md) and [editing cases](flutter-input.md) with the following source checks. Record spans, resolved style, language, base direction, font assets, scaling at each used size, available width, placeholder sizes and selection. Keep content, measured lines, paint and the accessible label distinct. No font or text measurements ran here.

## Trace the source

For each unnamed constructor compare caller labels to [registered receiver spellings](flutter-declarations.md). A name match can lead to a bundle, a reason, a read or a write. Unmatched inputs may travel in other paths. Check the [content table](../../rules/input/content.v1.json), ancestors, spans and text environment separately.

| Type | Inputs | Name matches | Other labels |
| --- | --- | --- | --- |
| [`widgets.Text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L497) | 18 | 15 | `key`, `semanticsLabel`, `semanticsIdentifier` |
| [`widgets.RichText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6514) | 16 | 13 | `key`, `text`, `selectionRegistrar` |
| [`painting.TextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L468) | 26 | 24 | `inherit`, `package` |
| [`painting.StrutStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L291) | 11 | 8 | `leading`, `debugLabel`, `package` |
| [`painting.TextPainter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L620) | 12 | 11 | `text` |
| [`painting.TextSpan`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_span.dart#L74) | 11 | 1 | `text`, `children`, `style`, `recognizer`, `mouseCursor`, `onEnter`, `onExit`, `semanticsLabel`, `semanticsIdentifier`, `spellOut` |
| [`widgets.WidgetSpan`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L71) | 4 | 0 | `child`, `alignment`, `baseline`, `style` |
| [`painting.PlaceholderDimensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L75) | 4 | 3 | `baselineOffset` |

1. [`Text` build](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L723) selects plain data or a rich span. A style that inherits is merged with the nearest `DefaultTextStyle`. An explicit style with `inherit = false` breaks this merge. Check bold text and [spacing overrides](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L1445) after the merge. This override path recurses into exact `TextSpan` children and leaves other inline children alone. The same build reads line height, letter spacing and word spacing overrides. A declared paragraph spacing override needs separate consumer evidence.
2. Resolve the explicit [`TextScaler`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L20), otherwise an explicit legacy linear factor, otherwise the surrounding scaler. Respect constructor exclusions on supplying both. For [nonlinear scaling](https://docs.flutter.dev/release/breaking-changes/deprecate-textscalefactor), measure the mapping at each used size. Never substitute one observed ratio for all runs.
3. Overflow precedence here is widget, effective style, then default text style. [`RichText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6514) constructed directly defaults to start alignment, wrapping, clipping, parent width basis, manual hyphens and no scaling. [`RenderParagraph`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L913) uses the width limit for wrapping or ellipsis. Otherwise line breaking can see an unbounded width while the returned box is constrained.
4. [`TextPainter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1270) requires text and direction before layout. Keep widths non-NaN and ordered. A supplied line limit is positive and the [ellipsis setter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L975) asserts against an empty string. Read actual [line metrics](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1843), [selection boxes](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1712) and [logical position at an offset](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1760). Preferred line height alone cannot stand in for these observations.

## Style and metrics

| Type | Values |
| --- | --- |
| `dart:ui.TextAlign` | `left`, `right`, `center`, `justify`, `start`, `end` |
| `dart:ui.TextDirection` | `rtl`, `ltr` |
| `dart:ui.TextBaseline` | `alphabetic`, `ideographic` |
| `dart:ui.FontStyle` | `normal`, `italic` |
| `dart:ui.TextLeadingDistribution` | `proportional`, `even` |
| `dart:ui.TextDecorationStyle` | `solid`, `double`, `dotted`, `dashed`, `wavy` |
| `dart:ui.PlaceholderAlignment` | `baseline`, `aboveBaseline`, `belowBaseline`, `top`, `bottom`, `middle` |
| `dart:ui.Hyphens` | `manual`, `hidden` |
| `painting.TextWidthBasis` | `parent`, `longestLine` |
| `painting.TextOverflow` | `clip`, `fade`, `ellipsis`, `visible` |

[`TextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L482) defaults to inheritance. The other 25 inputs have no non-null caller default. Preserve omitted values until inheritance, package resolution and paint decisions are known.

| Input | Local or inherited default | Check |
| --- | --- | --- |
| `inherit`, `debugLabel` | `true`, `null` | The first controls merging. The second helps trace style origin. |
| `fontFamily`, `fontFamilyFallback`, `package`, `locale` | `null` | Keep package qualification, family order, locale and actual fallback per glyph. |
| `fontSize`, `fontWeight`, `fontStyle`, `fontFeatures`, `fontVariations` | `null` | Distinguish selected face, variation settings, enabled features and scaled size. |
| `letterSpacing`, `wordSpacing`, `textBaseline`, `height`, `leadingDistribution` | `null` | Observe advance, baseline, line box and leading separately. The height assertion rejects NaN. |
| `color`, `foreground`, `backgroundColor`, `background` | `null` | Each color and its corresponding paint are mutually exclusive. Inspect inherited paint before resolving. |
| `shadows`, `decoration`, `decorationColor`, `decorationStyle`, `decorationThickness`, `overflow` | `null` | Keep shadow order, underline and strike details, ink bounds and overflow behavior. |

- [`StrutStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L300) has 11 optional inputs. Check family, fallback, package, size, weight, style, height, leading, distribution, forced height and debug label. In debug, size must be positive when supplied, leading nonnegative, and a package requires a family or fallback. Compare a line's minimum metrics with forced height when taller glyphs or inline widgets occur.
- [`TextHeightBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1487) defaults to applying height to the first ascent and last descent, with proportional distribution. Inspect actual baselines, unscaled ascent, descent and changes at outer lines. `height = 1` is not a promise to reproduce the font's natural line height.
- For [`WidgetSpan`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L71), a child is required, bottom alignment is the default and the 3 baseline-relative alignments require a baseline. Match [placeholder dimensions](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1112) to inline children in order. A text-only painter has no authority to invent child geometry.

## Font inputs and converter limits

All 28 [`FontFeature`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L203) and 6 [`FontVariation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1029) constructor names occur in the corresponding [Rust normalizer](../../crates/dui-native-map/src/flutter/font_settings.rs). Check branch behavior and font support separately. A recognized tag can have no effect on the selected font.

| Type | Constructor | Domain or branch |
| --- | --- | --- |
| `FontWeight` | [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L62) | Integer 1–1000. `normal = 400` and `bold = 700`. Named hundreds are a subset. |
| `FontFeature` | `new`, `enable`, `disable` | Tag length 4, generic value nonnegative, default 1. Check 1 and 0 for enabled and disabled. |
| `FontFeature` | `characterVariant`, `stylisticSet` | Indices 1–99 and 1–20 respectively. Check zero padding and both bounds. |
| `FontFeature` | `alternative`, `notationalForms`, `swash`, `localeAware` | Explicit alternate, optional values defaulting to 1, or locale enablement defaulting to true. Probe negative alternates separately. |
| `FontFeature` | `alternativeFractions`, `contextualAlternates`, `caseSensitiveForms`, `denominator`, `fractions`, `historicalForms`, `historicalLigatures`, `liningFigures`, `numerators`, `oldstyleFigures`, `ordinalForms`, `proportionalFigures`, `randomize`, `stylisticAlternates`, `scientificInferiors`, `subscripts`, `superscripts`, `tabularFigures`, `slashedZero` | Fixed tags. Validate actual glyph substitution or advance with a supporting font. |
| `FontVariation` | `new` | Axis length 4, `[−32768, 32768)`. Keep the actual font axis range as separate evidence. |
| `FontVariation` | `italic`, `opticalSize`, `slant`, `width`, `weight` | `[0, 1]` · `> 0` · `(−90, 90)` · `≥ 0` · `[1, 1000]` |

The Rust normalizer accepts 4 printable ASCII bytes in the range 32–126 and nonnegative integer feature values through 2147483647. SDK constructor length checks, [debug encoding checks](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L985) and Rust validation have different boundaries. The normalizer inserts tags into a map, so the last duplicate key remains. Preserve the original sequence before comparing with engine behavior. Confirm availability of [the actual font asset](https://docs.flutter.dev/cookbook/design/fonts).

## Independent measurements

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| G21 | At source sizes 12, 16 and 32 compare linear 1.5 with an observed nonlinear setting. | Linear expectations 18, 24 and 48. Record nonlinear outputs independently and remeasure wraps and baselines. <a id="case-g21"></a> |
| G22 | Use `Text` and `RichText` under the same default style. Remove the explicit scale and then remove inheritance. | Check effective size and style on the outer and inner spans. Distinguish inherited resolution from direct constructor defaults. <a id="case-g22"></a> |
| G23 | Narrow a mixed Korean, Arabic and emoji paragraph across its first break. Switch base direction, font order and locale separately. | Record visual runs and logical source ranges. Compare break, ascent, descent, baseline, missing glyphs and selection geometry. <a id="case-g23"></a> |
| G24 | Set `maxLines` to 1, 2 and null. Toggle wrapping and compare all overflow policies. | Compare line count, visible source end, `didExceedMaxLines`, fade or ellipsis and final clip. Try 0 under assertions. <a id="case-g24"></a> |
| G25 | Insert a 24-high inline widget into a smaller line. Change baseline mode and force the strut height. | Compare placeholder index, child scale and offset, line top and bottom, overflow and actual hit area. Omit a required baseline as a negative case. <a id="case-g25"></a> |
| G26 | Change line height, letter, word and paragraph spacing overrides independently. Repeat with a custom span. | Check the consumed values and the exact subtree affected. Compare unmodified neighboring paragraphs to catch leaked or unused overrides. <a id="case-g26"></a> |
| G27 | Compare custom weight 450, `w400` and a competing `wght` axis. Repeat with the variable face removed. | Record font identity, reported weight, variation axis and actual glyph advance. Leave the selected fallback unknown if no evidence identifies it. <a id="case-g27"></a> |
| G28 | Try repeated `tnum` keys, a 3-character tag, an unknown 4-character tag and a non-ASCII tag. | Separate assertion, conversion rejection, accepted unknown tag, font effect and visible gap. Keep unsupported input without applying raw text. <a id="case-g28"></a> |
| G29 | Change only the speech label and spell-out flag. Keep the painted text and font fixed. | Require identical layout and an independently checked semantics difference. Device pronunciation needs separate evidence. <a id="case-g29"></a> |
| G30 | Remove one required asset while holding style, locale and text fixed. | Distinguish a known fallback, missing glyph, missing font metrics and unrenderable text. A replacement box cannot verify the original run. <a id="case-g30"></a> |

Compare [DUI text preparation](../../crates/dui-native-map/src/flutter/text_style.rs) with the resolved input, then verify [line strut](../../crates/dui-layout/src/engine/line_strut.rs), [clamping](../../crates/dui-layout/src/engine/line_clamp.rs) and [selection](../../crates/dui-layout/src/engine/text_selection.rs) at shared layout. Check final glyphs and decoration only after geometry. Record font data, fallback availability and engine revision with the reference.
