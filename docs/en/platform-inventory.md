English | [简体中文](../zh-CN/platform-inventory.md) | [한국어](../ko/platform-inventory.md)

# Platform inventory

[Reference inputs](../../scripts/platforms/sources.json) define the collection scope independently of demo usage. The optional snapshot step needs Python 3.10+, Xcode SDK 26.5 and GPUI 0.3.0 in the Cargo cache. It skips existing inputs. Use a fresh directory to refresh moving references. Keep SDK data local.

```sh
python3 scripts/platforms/snapshot.py target/sdk-inputs
python3 scripts/platforms/catalog.py target/sdk-inputs target/platforms
python3 -B scripts/platforms/test_catalog.py
node --test scripts/platforms/convert.test.mjs scripts/support-matrix.test.mts
```

The offline step combines Webref and Chromium data with SDK snapshots. It writes source hashes, a candidate catalog and a [binding](../../rules/input/native.v1.json) report. Candidates include methods, overloads and nonvisual APIs. Coverage is partial. The Apple inputs cover four modules each, using public symbol graphs for iOS and declaration scanning for macOS. Compose covers nine modules. Qt and WinUI include type indexes and selected base members. A missing name is inconclusive. Markup, annotations and SDK changes can affect extraction.

`unchecked` means no assessment. `unmapped` identifies a measured CSS gap. A native binding accepts only the indicated value shape. Renderer fractions count [existing model test cells](support-matrix.md) for each concept. Empty cells have no recorded tests. These counts do not measure source execution or pixel fidelity.

Use one dui style property per row in `concepts.csv`. Input columns list recorded paths, including indirect CSS effects. Renderer columns count supported test cases over registered cases. A blank means no record. Use `concept-inputs.csv` to trace each link to a declaration. A candidate may affect several properties. Its ID hashes platform, kind, path, declaration identity and source file, so changes to these fields require review. Group implementation issues by shared model concept. Keep unchecked candidates separate until evidence establishes a link.

## Offline conversion

```sh
node scripts/platforms/android.mjs res/layout/main.xml < res/layout/main.xml
node scripts/platforms/convert.mjs < facts.json
```

The Android command reads UTF-8 layout XML and retains hierarchy, unmatched attributes and literal source ranges. Resource references for registered fields stay unresolved. The second command accepts one element’s ordered facts. Each fact provides platform, qualified path, value, optional unit and a [style source](source-model.md) named `from`. Supply lengths with proven model units and colors as four RGBA bytes. Unknown inputs retain their source and reason. Both commands validate declaration fragments against the schema. They do not run on the default map path or establish native layout, cascade, modifier ordering or rendering.

The model maps CSS `word-spacing` and Flutter `painting.TextStyle.wordSpacing` to `wordSpacing`. Web inputs accept `normal` and signed lengths. Percentages remain unresolved. The offline Flutter converter requires an explicit `dp` unit. GPUI applies the adjustment to word separators after whitespace processing, both when measuring lines and when positioning glyphs.

Vector paint inputs take resolved values too. Android vector drawables and Compose `VectorPath` give stroke widths in viewport units without a unit, which the model stores as the drawing's user units. Flutter, Core Animation and SwiftUI stroke widths require `dp` and must be positive, because zero means a hairline or platform default there. Constants such as `evenOdd`, `Round` or a Boolean switch convert only through the values listed in the registry entry. `Shape.trim(from:to:)` sets two properties and is not converted yet.

The [text shadow model](source-model.md#6-style) uses one `textShadow` property. The native rows below describe resolved facts for the offline converter. Each color is an RGBA byte tuple. A missing or unsupported required field leaves the whole list unresolved.

| Input | Value and unit | Order and conversion |
| --- | --- | --- |
| [CSS `text-shadow`](https://www.w3.org/TR/css-text-decor-3/#text-shadow-property) | `none` or a comma-separated list of offsets, optional blur and optional color | First shadow on top. Reverse for painting. |
| [`androidx.compose.ui.text.TextStyle.shadow`](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/TextStyle), [`androidx.compose.ui.text.SpanStyle.shadow`](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/SpanStyle) | `{offset: {x, y}, blurRadius, color}`, `px` | One layer |
| [`painting.TextStyle.shadows`](https://api.flutter.dev/flutter/painting/TextStyle/shadows.html) | `[{offset: {dx, dy}, blurSigma, color}]`, `dp` | Paint order. Store `2 × blurSigma` as `blur`. |
| [`Gtk.text-shadow`](https://docs.gtk.org/gtk4/css-properties.html) | `[{x, y, blur, color}]`, `px` | Optional `color`. Reverse for painting. |
| [Android `TextView`](https://developer.android.com/reference/android/widget/TextView#attr_android:shadowRadius) | `R.attr.shadowColor`, `shadowDx`, `shadowDy`, `shadowRadius` | Raw XML floats use drawing pixels. A [zero radius](https://developer.android.com/reference/android/graphics/Paint#setShadowLayer(float,float,float,int)) clears the effect. |
| [React Native `TextStyle`](https://reactnative.dev/docs/text-style-props#textshadowoffset) | `textShadowColor`, `textShadowOffset: {width, height}`, `textShadowRadius` | One layer. Offsets and radius require `dp`. |
| [`UIKit.NSAttributedString.Key.shadow`](https://developer.apple.com/documentation/uikit/nsshadow) | `{shadowOffset: {width, height}, shadowBlurRadius, shadowColor}`, `dp` | One resolved layer in logical coordinates. |
| [`UIKit.UILabel`](https://developer.apple.com/documentation/uikit/uilabel/shadowcolor) | `shadowColor`, `shadowOffset: {width, height}` | Logical offsets in `dp`, no blur. Explicit `null` color clears the effect. |

Supply related fields once per declaration with the same `from`. The XML reader groups attributes only within one element and records the source range from the first through the last contributing attribute. Duplicate or incomplete groups retain their original sources in `unresolvedStyle`. Provide colors without a unit. The converter uses `dp` for resolved UIKit logical points. The model's `pt` represents a typographic length. The GPUI blur is approximate and does not establish pixel parity with a native toolkit.
