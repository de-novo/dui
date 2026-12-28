English | [简体中文](../zh-CN/flutter-model.md) | [한국어](../ko/flutter-model.md)

# Flutter inputs and the common model

[Trace a visible difference to its evidence](flutter-paint-evidence.md) · [Screen cases](flutter-paint-cases.md)

Check the [fixture evidence](flutter-fixtures.md) and the [style samples and removal controls](flutter-fixture-style.md) before counting a registered destination as reproduced.

At [63b769c91](https://github.com/de-novo/dui/tree/63b769c91f46447a412049166a4da6426f56e856), the [source model](source-model.md) has 553 style properties. Flutter has possible direct paths to 200. Only 27 of these have a positive Flutter host comparison on at least one model cell. The comparisons have no join to the originating input, so even these 27 need evidence from the selected app and state.

Use [declaration identity](flutter-declarations.md), [candidate gaps](flutter-style-gaps.md), [value conversion](flutter-conversion.md) and [worked traces](flutter-traces.md) together. All counts come from reading the pinned files. This review executed no application, renderer or comparison.


## What to inspect first

| Signal | Properties | Next evidence |
| --- | --- | --- |
| No supported concrete GPUI example | 5 | Test the strut, caret and handle cases below first. |
| Mixed examples | 38 | Take the exact value form and state through layout and drawing. |
| Only supported concrete examples | 157 | Check omitted value, alternate state and producer linkage. Coverage of other values remains unknown. |

| Property | Definition | Paths | Negative cells | First check |
| --- | --- | --- | --- | --- |
| `lineStrutFontWeight` | `widgets.Text.strutStyle` | 9 | 4 | Vary strut weight alone under a fixed font |
| `lineStrutFontStyle` | `widgets.Text.strutStyle` | 9 | 5 | Normal and italic with and without forced strut height |
| `caretCornerRadius` | `material.TextField.cursorRadius` | 6 | 35 | Square, rounded and clipped edges at both densities |
| `selectionHandles` | `widgets.EditableText.showSelectionHandles` | 1 | 5 | Collapsed, expanded and hidden handles |
| `selectionHandleColor` | `material.TextSelectionThemeData.selectionHandleColor` | 3 | 5 | Theme versus explicit color on the visible handle |

## Reproduce both directions


1. Select `Flutter/` in [native definitions](../../rules/input/native.v1.json) and the Flutter block in [native inputs](../../rules/input/native-inputs/flutter.v1.json). Expand every `inputs` array and check uniqueness within and across sets. No Flutter definition, alias group or bundle adds `directAlso` here.
2. Follow [matrix selection](../../tools/check/src/matrix/sources.rs). For each definition take `writes` if present, even when empty. Otherwise use its single write. Include `list`. Resolve every non-null `by.cases` over the base write, include `also`, and add the opposite side only for an explicit `mirrored` value of true or `swapped`. Count each property once per spelling, even across conditional alternatives.
3. Join alias `as` to the defining entry, keeping the receiver, `on` destination and `state` condition. Reverse [matrix](../../rules/support-matrix.v1.json) `modelProperties[].sourceInputs.Flutter` to pairs. The independently expanded sets agree on all 8,474 input and property pairs. Check the property order against [the schema](../../schemas/source-model.v1.schema.json).

| Group | Linked | No writes | Other | Total |
| --- | --- | --- | --- | --- |
| Definitions | 360 | 6 | 0 | 366 |
| Aliases | 2,208 | 43 | 0 | 2,251 |
| Bundles | 0 | 0 | 218 | 218 |
| Registered | 2,568 | 49 | 218 | 2,835 |
| Assessed outside direct conversion | 0 | 0 | 905 | 905 |
| All spellings | 2,568 | 49 | 1,123 | 3,740 |

The 360 linked definitions yield 651 distinct definition and property pairs. After alias expansion, 1,424 linked spellings have one possible destination and 1,144 have several. For example, `widgets.Text.style` has 19 destinations. Check which fields are actually present. To reproduce the pair set hash, remove `Flutter/`, sort by spelling and then property in code point order, use a tab between fields and LF after each pair. SHA-256 of the UTF-8 bytes without header is `928958d5e400718e2226ebb1170590131d65603ad5dedfc8b4a991a059f3e030`.

- The 566 alias groups refer to 202 Flutter definitions. For 1,308 alias spellings neither selector is present, 674 have only `on`, 136 only `state` and 133 both. Preserve each condition through instance selection and overrides.
- The 85 bundle groups refer to 63 types. Resolve members, overrides and fallbacks before counting their effects. The 49 no-write spellings require their specific `noEffect` values. An unlisted variant remains open.
- Intersect the 905 assessments with [secondary consumers](../../tools/check/src/matrix/consumers.rs) by full ID. 216 have [surroundings](../../rules/input/native-surroundings.v1.json) and 2 have [drawing](../../rules/input/drawing.v1.json) operations for `ShaderMask` and `RenderShaderMask`. These 218 assessed inputs are disjoint from the 218 bundles. The remaining 687 include 275 nonvisual, 131 element, 120 component, 85 context, 75 surroundings and 1 resource assessment. Each still needs its recorded reason.


## Renderer and independent comparisons


For the 200 properties, [GPUI cells](../../rules/render/gpui.json) give 3,271 supported examples across all sources and 164 unsupported concrete examples. The latter include 154 without official proof and 10 concrete placeholders. Exclude the 200 `=unresolved` sentinels from concrete counts. The 569 supported native-host cells include other toolkits. These counts cannot qualify Flutter.

For Flutter only, read [host verdicts](../../adapters/render-gpui/fixtures/platform-verdicts.json) with [evidence rules](../../tools/check/src/matrix/evidence.rs). Use the complete cell including spaces. Keep raw notes and check the recorded series before choosing the strongest result for each platform and cell. Favor direct, then equivalent, unequal and no visible effect. An equivalent comparison reuses an existing picture.

| Variant | Direct | Equivalent | No visible effect | Unequal | Total |
| --- | --- | --- | --- | --- | --- |
| `flutter` | 3 | 4 | 1 | 0 | 8 |
| `flutter-caret` | 0 | 10 | 0 | 0 | 10 |
| `flutter-focus` | 1 | 43 | 0 | 0 | 44 |
| `flutter-layers` | 13 | 0 | 0 | 0 | 13 |
| `flutter-styles` | 28 | 309 | 10 | 0 | 347 |
| `flutter-styles@metrics` | 0 | 90 | 0 | 0 | 90 |
| `flutter-text-mask` | 1 | 0 | 3 | 0 | 4 |
| `flutter-text-mask@2x` | 1 | 0 | 3 | 0 | 4 |
| Raw | 47 | 456 | 17 | 0 | 520 |
| Unique | 45 | 455 | 9 | 0 | 509 |
| In direct property set | 44 | 431 | 8 | 0 | 483 |

The 509 distinct cells refer to 32 properties. Outside the 200, `scrollbarThickness` has 1 direct and 24 equivalent and `pixelSnapping` has 1 with no visible effect. Within the 200, 30 have any record, including 3 with only invisible changes. For the 170 without a record, obtain an independent host observation or keep verification open.

## Property lookup


Look up the property in the [matrix](support-matrix.md) for all spellings. Here `G` records geometry impact and `I` inheritance. Of 200, 82 have only `G`, 28 only `I`, 21 both and 69 neither. Definitions and paths count possible producers. GPUI shows supported / unsupported concrete examples across all sources. Flutter shows direct / equivalent / no visible effect for distinct host cells. No unequal verdict was recorded. A dash means absent evidence.

### No positive example

| Property | `G I` | Definitions | Paths | GPUI | Flutter |
| --- | --- | --- | --- | --- | --- |
| `caretCornerRadius` | `-I` | 1 | 6 | 0/35 | 0/0/1 |
| `lineStrutFontStyle` | `G-` | 1 | 9 | 0/5 | 0/0/1 |
| `lineStrutFontWeight` | `G-` | 1 | 9 | 0/4 | 0/0/1 |
| `selectionHandleColor` | `-I` | 1 | 3 | 0/5 | — |
| `selectionHandles` | `-I` | 1 | 1 | 0/5 | — |

### Mixed examples

| Property | `G I` | Definitions | Paths | GPUI | Flutter |
| --- | --- | --- | --- | --- | --- |
| `anchorPlacement` | `G-` | 6 | 6 | 9/1 | — |
| `backdropBlur` | `--` | 3 | 9 | 46/1 | — |
| `blendMode` | `--` | 1 | 5 | 19/14 | 13/0/0 |
| `borderBottomWidth` | `G-` | 2 | 8 | 35/1 | — |
| `borderLeftWidth` | `G-` | 1 | 5 | 35/1 | — |
| `borderRightWidth` | `G-` | 1 | 5 | 35/1 | — |
| `borderTopWidth` | `G-` | 1 | 5 | 35/1 | — |
| `borderWidth` | `G-` | 1 | 2 | 35/1 | — |
| `caretColor` | `-I` | 6 | 14 | 3/2 | 1/2/0 |
| `caretHeight` | `-I` | 1 | 7 | 35/1 | 1/33/1 |
| `caretLayer` | `-I` | 2 | 2 | 3/2 | 1/2/1 |
| `caretWidth` | `-I` | 1 | 6 | 35/1 | 1/34/0 |
| `contentTintColor` | `--` | 1 | 6 | 3/2 | — |
| `controlThumbColor` | `--` | 1 | 13 | 1/3 | — |
| `controlTrackColor` | `--` | 1 | 19 | 1/3 | — |
| `elevation` | `--` | 3 | 104 | 6/29 | — |
| `elevationLight` | `-I` | 1 | 101 | 3/2 | — |
| `fontMetricsRounding` | `GI` | 4 | 176 | 4/3 | 1/2/1 |
| `imageSampling` | `-I` | 1 | 15 | 5/2 | — |
| `initialScrollOffsetX` | `G-` | 1 | 2 | 36/1 | — |
| `initialScrollOffsetY` | `G-` | 1 | 2 | 36/1 | — |
| `layoutQuarterTurns` | `G-` | 2 | 2 | 2/1 | 1/1/0 |
| `leadingDistribution` | `GI` | 4 | 175 | 3/1 | — |
| `lineStrutLeading` | `G-` | 1 | 9 | 3/1 | — |
| `lineStrutLeadingDistribution` | `G-` | 1 | 9 | 4/1 | — |
| `lineStrutLineHeight` | `G-` | 1 | 9 | 4/1 | — |
| `scrollbarPlacement` | `G-` | 3 | 3 | 3/6 | 1/2/1 |
| `selectionHighlightHeight` | `-I` | 1 | 6 | 7/2 | 5/2/1 |
| `selectionHighlightWidth` | `-I` | 1 | 6 | 4/1 | 2/2/0 |
| `shadowBlur` | `--` | 1 | 1 | 35/1 | — |
| `shadowSpread` | `--` | 1 | 1 | 35/1 | — |
| `shadowX` | `--` | 1 | 1 | 35/1 | — |
| `shadowY` | `--` | 1 | 1 | 35/1 | — |
| `textBoxEdge` | `GI` | 1 | 10 | 9/14 | — |
| `textScale` | `GI` | 1 | 21 | 4/1 | 1/2/0 |
| `tickMarks` | `--` | 2 | 2 | 2/2 | — |
| `wheelCurvature` | `--` | 4 | 4 | 3/1 | 1/2/0 |
| `wheelOffAxis` | `--` | 4 | 4 | 2/1 | 1/1/0 |

### Recorded examples supported

| Property | `G I` | Definitions | Paths | GPUI | Flutter |
| --- | --- | --- | --- | --- | --- |
| `accentColor` | `-I` | 1 | 28 | 5/0 | — |
| `alignContent` | `G-` | 2 | 5 | 10/0 | — |
| `alignItems` | `G-` | 9 | 47 | 7/0 | — |
| `alignSelf` | `G-` | 1 | 4 | 9/0 | — |
| `aspectRatio` | `G-` | 2 | 4 | 4/0 | — |
| `background` | `--` | 12 | 586 | 3/0 | — |
| `blockEllipsis` | `-I` | 1 | 7 | 4/0 | — |
| `borderBottomColor` | `--` | 1 | 5 | 3/0 | — |
| `borderBottomLeftRadius` | `--` | 7 | 142 | 36/0 | — |
| `borderBottomRightRadius` | `--` | 7 | 142 | 36/0 | — |
| `borderBottomStyle` | `G-` | 1 | 5 | 12/0 | — |
| `borderColor` | `--` | 1 | 8 | 3/0 | — |
| `borderLeftColor` | `--` | 1 | 5 | 3/0 | — |
| `borderLeftStyle` | `G-` | 1 | 5 | 12/0 | — |
| `borderRightColor` | `--` | 1 | 5 | 3/0 | — |
| `borderRightStyle` | `G-` | 1 | 5 | 12/0 | — |
| `borderStyle` | `G-` | 2 | 4 | 12/0 | — |
| `borderTopColor` | `--` | 1 | 5 | 3/0 | — |
| `borderTopLeftRadius` | `--` | 7 | 142 | 36/0 | — |
| `borderTopRightRadius` | `--` | 7 | 142 | 36/0 | — |
| `borderTopStyle` | `G-` | 1 | 5 | 12/0 | — |
| `bottom` | `G-` | 1 | 6 | 37/0 | — |
| `boxShadow` | `--` | 4 | 30 | 3/0 | — |
| `boxShape` | `--` | 1 | 1 | 10/0 | — |
| `boxSizing` | `G-` | 1 | 53 | 4/0 | — |
| `caretOffsetX` | `-I` | 2 | 2 | 35/0 | 1/34/0 |
| `caretOffsetY` | `-I` | 2 | 2 | 35/0 | 1/34/0 |
| `clipShape` | `--` | 4 | 11 | 10/0 | — |
| `color` | `-I` | 5 | 290 | 3/0 | — |
| `colorScheme` | `--` | 1 | 7 | 5/0 | — |
| `columnDividerColor` | `--` | 1 | 3 | 4/0 | — |
| `columnDividerStyle` | `--` | 1 | 3 | 12/0 | — |
| `columnDividerWidth` | `--` | 1 | 3 | 35/0 | — |
| `columnGap` | `G-` | 5 | 20 | 36/0 | — |
| `contentLanguage` | `GI` | 4 | 182 | 4/0 | — |
| `contentMirroring` | `--` | 1 | 7 | 4/0 | — |
| `contentTintMode` | `--` | 1 | 5 | 8/0 | — |
| `cornerBottomLeftShape` | `--` | 2 | 87 | 6/0 | — |
| `cornerBottomRightShape` | `--` | 2 | 87 | 6/0 | — |
| `cornerTopLeftShape` | `--` | 2 | 87 | 6/0 | — |
| `cornerTopRightShape` | `--` | 2 | 87 | 6/0 | — |
| `direction` | `G-` | 11 | 83 | 7/0 | — |
| `display` | `G-` | 9 | 63 | 25/0 | — |
| `edgeCutoutMargin` | `--` | 1 | 1 | 35/0 | — |
| `edgeRendering` | `-I` | 1 | 7 | 6/0 | — |
| `elevationAmbientColor` | `--` | 1 | 54 | 3/0 | — |
| `elevationSpotColor` | `--` | 1 | 54 | 3/0 | — |
| `fillLayers` | `--` | 9 | 11 | 3/0 | — |
| `fillRule` | `-I` | 1 | 1 | 4/0 | — |
| `filter` | `G-` | 2 | 11 | 13/0 | — |
| `firstBaselineOffset` | `G-` | 1 | 2 | 36/0 | — |
| `flexBasis` | `G-` | 4 | 7 | 41/0 | — |
| `fontFamily` | `GI` | 4 | 169 | 3/0 | — |
| `fontFeatures` | `GI` | 3 | 165 | 3/0 | — |
| `fontSize` | `GI` | 4 | 182 | 47/0 | — |
| `fontStyle` | `GI` | 3 | 165 | 4/0 | — |
| `fontVariationAxes` | `GI` | 7 | 173 | 3/0 | — |
| `fontWeight` | `GI` | 5 | 171 | 3/0 | — |
| `foregroundLayers` | `--` | 1 | 2 | 5/0 | — |
| `gap` | `G-` | 1 | 3 | 36/0 | — |
| `gridAutoColumns` | `G-` | 1 | 3 | 9/0 | — |
| `gridTemplateColumns` | `G-` | 2 | 3 | 9/0 | — |
| `gridTemplateRows` | `G-` | 1 | 1 | 9/0 | — |
| `grow` | `G-` | 5 | 8 | 3/0 | — |
| `height` | `G-` | 28 | 195 | 41/0 | — |
| `heightStep` | `G-` | 2 | 2 | 35/0 | 1/34/0 |
| `hyphenation` | `GI` | 1 | 4 | 5/0 | — |
| `imageResolution` | `G-` | 6 | 6 | 3/0 | 1/2/0 |
| `imageSlice` | `--` | 1 | 1 | 3/0 | — |
| `inlineTruncation` | `--` | 2 | 8 | 4/0 | — |
| `justifyContent` | `G-` | 9 | 48 | 9/0 | — |
| `justifyItems` | `G-` | 1 | 3 | 7/0 | — |
| `justifySelf` | `G-` | 1 | 3 | 9/0 | — |
| `left` | `G-` | 15 | 28 | 37/0 | — |
| `lensFocusOffsetX` | `--` | 3 | 3 | 35/0 | 1/34/0 |
| `lensFocusOffsetY` | `--` | 3 | 3 | 35/0 | 1/34/0 |
| `lensMagnification` | `--` | 10 | 10 | 3/0 | — |
| `letterSpacing` | `GI` | 3 | 168 | 37/0 | — |
| `lineHeight` | `GI` | 4 | 181 | 38/0 | — |
| `lineStrutFontFamily` | `G-` | 1 | 9 | 5/0 | — |
| `lineStrutFontSize` | `G-` | 1 | 9 | 36/0 | — |
| `lineStrutMode` | `G-` | 1 | 9 | 4/0 | — |
| `marginBottom` | `G-` | 4 | 30 | 37/0 | — |
| `marginEnd` | `G-` | 3 | 30 | 37/0 | — |
| `marginStart` | `G-` | 3 | 32 | 37/0 | — |
| `marginTop` | `G-` | 5 | 31 | 37/0 | — |
| `maxHeight` | `G-` | 11 | 69 | 42/0 | — |
| `maxLines` | `G-` | 1 | 22 | 4/0 | — |
| `maxWidth` | `G-` | 9 | 63 | 42/0 | — |
| `minHeight` | `G-` | 11 | 94 | 41/0 | — |
| `minInteractiveSize` | `G-` | 1 | 13 | 35/0 | — |
| `minLines` | `G-` | 1 | 5 | 3/0 | — |
| `minWidth` | `G-` | 12 | 89 | 41/0 | — |
| `opacity` | `--` | 3 | 21 | 3/0 | — |
| `order` | `G-` | 1 | 6 | 3/0 | — |
| `outlineColor` | `--` | 6 | 145 | 3/0 | — |
| `outlineOffset` | `--` | 6 | 141 | 36/0 | — |
| `outlineStyle` | `--` | 6 | 145 | 12/0 | — |
| `outlineWidth` | `--` | 6 | 141 | 35/0 | — |
| `overflowX` | `G-` | 8 | 100 | 7/0 | — |
| `overflowY` | `G-` | 9 | 102 | 7/0 | — |
| `paddingBottom` | `G-` | 3 | 140 | 36/0 | — |
| `paddingEnd` | `G-` | 3 | 145 | 36/0 | — |
| `paddingStart` | `G-` | 4 | 148 | 36/0 | — |
| `paddingTop` | `G-` | 3 | 140 | 36/0 | — |
| `paragraphSpacing` | `GI` | 1 | 2 | 35/0 | — |
| `placementFallbacks` | `G-` | 3 | 4 | 27/0 | — |
| `placementVisibility` | `G-` | 6 | 11 | 6/0 | — |
| `position` | `G-` | 15 | 42 | 7/0 | — |
| `replacedContentFit` | `--` | 1 | 5 | 9/0 | — |
| `replacedContentPosition` | `--` | 1 | 6 | 6/0 | — |
| `right` | `G-` | 7 | 13 | 37/0 | — |
| `rowDividerColor` | `--` | 1 | 3 | 4/0 | — |
| `rowDividerStyle` | `--` | 1 | 3 | 12/0 | — |
| `rowDividerWidth` | `--` | 1 | 3 | 35/0 | — |
| `rowGap` | `G-` | 5 | 12 | 36/0 | — |
| `scrollbarInsetBottom` | `--` | 6 | 8 | 35/0 | 1/34/0 |
| `scrollbarInsetEnd` | `--` | 6 | 8 | 35/0 | 1/34/0 |
| `scrollbarInsetStart` | `--` | 6 | 8 | 35/0 | 1/34/0 |
| `scrollbarInsetTop` | `--` | 6 | 8 | 35/0 | 1/34/0 |
| `scrollbarWidth` | `G-` | 2 | 21 | 5/0 | — |
| `shadowColor` | `--` | 1 | 1 | 3/0 | — |
| `shrink` | `G-` | 1 | 1 | 3/0 | — |
| `strokeAlignment` | `--` | 2 | 2 | 3/0 | — |
| `strokeLineCap` | `-I` | 1 | 3 | 5/0 | — |
| `strokeLineJoin` | `-I` | 1 | 1 | 5/0 | — |
| `strokeMiterlimit` | `-I` | 1 | 1 | 3/0 | — |
| `strokePaint` | `-I` | 1 | 4 | 5/0 | — |
| `strokeWidth` | `-I` | 1 | 5 | 36/0 | — |
| `subtreeFit` | `G-` | 1 | 2 | 10/0 | — |
| `textAlign` | `GI` | 3 | 18 | 11/0 | — |
| `textBoxTrim` | `G-` | 1 | 10 | 6/0 | — |
| `textDecorationColor` | `--` | 3 | 165 | 3/0 | — |
| `textDecorationLine` | `--` | 3 | 165 | 6/0 | — |
| `textDecorationStyle` | `--` | 3 | 165 | 7/0 | — |
| `textDecorationThickness` | `--` | 3 | 165 | 38/0 | — |
| `textFillColor` | `-I` | 1 | 1 | 4/0 | — |
| `textMask` | `GI` | 2 | 9 | 7/0 | 1/0/0 |
| `textShadow` | `-I` | 3 | 167 | 3/0 | — |
| `textStrokeColor` | `-I` | 1 | 1 | 4/0 | — |
| `textStrokeWidth` | `-I` | 1 | 1 | 35/0 | — |
| `textWidthBasis` | `GI` | 1 | 9 | 4/0 | — |
| `top` | `G-` | 14 | 30 | 37/0 | — |
| `transform` | `G-` | 8 | 23 | 6/0 | — |
| `transformOriginX` | `G-` | 3 | 15 | 36/0 | — |
| `transformOriginY` | `G-` | 3 | 15 | 36/0 | — |
| `verticalAlign` | `G-` | 2 | 2 | 47/0 | — |
| `visibility` | `-I` | 1 | 2 | 5/0 | — |
| `wheelCompactness` | `--` | 4 | 4 | 3/0 | 1/2/0 |
| `wheelPerspective` | `--` | 3 | 3 | 3/0 | 1/2/0 |
| `whiteSpace` | `GI` | 1 | 6 | 8/0 | — |
| `width` | `G-` | 24 | 165 | 41/0 | — |
| `widthStep` | `G-` | 2 | 2 | 35/0 | 1/34/0 |
| `wordSpacing` | `GI` | 3 | 168 | 37/0 | — |
| `wrap` | `G-` | 1 | 2 | 7/0 | — |
| `writingDirection` | `GI` | 1 | 21 | 4/0 | — |
| `zIndex` | `--` | 4 | 4 | 4/0 | — |
