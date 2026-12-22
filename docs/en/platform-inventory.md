English | [简体中文](../zh-CN/platform-inventory.md) | [한국어](../ko/platform-inventory.md)

# Platform inventory

[Reference inputs](../../scripts/platforms/sources.json) define the collection scope independently of demo usage. The optional snapshot step needs Python 3.10+, Xcode SDK 26.5 and GPUI 0.3.0 in the Cargo cache. It skips existing inputs. Use a fresh directory to refresh moving references. Keep SDK data local.

```sh
python3 scripts/platforms/snapshot.py target/sdk-inputs
python3 scripts/platforms/catalog.py target/sdk-inputs target/platforms
python3 -B scripts/platforms/test_catalog.py
node --test scripts/platforms/convert.test.mjs scripts/support-matrix.test.mts
node scripts/platforms/native-samples.mjs --write
cargo test -p dui-core --test native_style_fixtures
```

The offline step combines Webref and Chromium data with SDK snapshots. It writes source hashes, a candidate catalog and a [binding](../../rules/input/native.v1.json) report. Candidates include methods, overloads and nonvisual APIs. Coverage is partial. The Apple inputs cover four modules each, using public symbol graphs for iOS and declaration scanning for macOS. Compose covers nine modules. Qt and WinUI include type indexes and selected base members. A missing name is inconclusive. Markup, annotations and SDK changes can affect extraction.

`unchecked` means no assessment. `unmapped` identifies a measured CSS gap. `unconverted:<reason>` marks an assessed native input that stays unconverted for the [reason](#assessed-gaps) the registry records. `converter-inert` marks an input whose accepted constants draw nothing. A native binding accepts only the indicated value shape. Renderer fractions count [existing model test cells](support-matrix.md) for each concept. Empty cells have no recorded tests. These counts do not measure source execution or pixel fidelity.

Use one dui style property per row in `concepts.csv`. Input columns list recorded paths, including indirect CSS effects. Renderer columns count supported test cases over registered cases. A blank means no record. Use `concept-inputs.csv` to trace each link to a declaration. A candidate may affect several properties. Its ID hashes platform, kind, path, declaration identity and source file, so changes to these fields require review. Group implementation issues by shared model concept. Keep unchecked candidates separate until evidence establishes a link.

## Offline conversion

```sh
node scripts/platforms/android.mjs res/layout/main.xml < res/layout/main.xml
node scripts/platforms/convert.mjs < facts.json
```

The Android command reads UTF-8 layout XML and retains hierarchy, unmatched attributes and literal source ranges. Resource references for registered fields stay unresolved. The second command accepts one element’s ordered facts. Each fact provides platform, qualified path, value, optional unit and a [style source](source-model.md) named `from`. Supply lengths with proven model units and colors as four RGBA bytes. Unknown inputs retain their source and reason. Both commands validate declaration fragments against the schema. They do not run on the default map path or establish native layout, cascade or rendering.

In declaration order the later declaration of a property wins. A later fact that cannot be read still replaces the earlier value: the property gets the model's `unresolved` value instead of keeping the stale one. An entry marked `assigns` is a plain property assignment, so a later fact of that input also removes what an earlier one wrote, even when the later constant writes nothing, as for WinUI `Visible` after `Collapsed` or Qt `clip: false` after `clip: true`. Compose `Modifier` functions and SwiftUI view modifiers are marked `modifier`, because they wrap one another instead of replacing one another: repeated padding adds up, the outer size constraint wins and transforms compose. When two modifier calls set one property, every declaration of it stays unresolved; equal keywords are the one exception. The order of size and padding modifiers decides `boxSizing` (entries marked `box`). Compose lists modifiers from the outside in and SwiftUI from the inside out. A size outside every padding sizes the border box, padding outside every size adds to a content box, and an interleaved order leaves `boxSizing` unresolved.

The model maps CSS `word-spacing` and Flutter `painting.TextStyle.wordSpacing` to `wordSpacing`. Web inputs accept `normal` and signed lengths. Percentages remain unresolved. The offline Flutter converter requires an explicit `dp` unit. GPUI applies the adjustment to word separators after whitespace processing, both when measuring lines and when positioning glyphs.

Vector paint inputs take resolved values too. Android vector drawables and Compose `VectorPath` give stroke widths in viewport units without a unit, which the model stores as the drawing's user units. Flutter, Core Animation and SwiftUI stroke widths require `dp` and must be positive, because zero means a hairline or platform default there. Constants such as `evenOdd`, `Round` or a Boolean switch convert only through the values listed in the registry entry. `Shape.trim(from:to:)` sets two properties and is not in the inventory yet.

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

### Compound inputs

One registry entry may write several properties. Such an entry has `writes` instead of one `property` and `kind`. A call or value object arrives as one fact whose `value` holds each bound argument or member as `{value, unit}` under its documented name, for example `{"horizontal": {"value": 16, "unit": "dp"}}` for Compose `padding(horizontal:)` or `{"left": …, "right": …, "top": …, "bottom": …}` for a Flutter `EdgeInsets`. The producer supplies arguments left at their SDK defaults. A name the entry does not list makes the whole fact unresolved, so a new overload or an unknown member never converts partly.

| Write field | Meaning |
| --- | --- |
| `field` | The argument the write reads. Without it the write reads the whole fact value, as for an Android attribute that sets four edges. |
| `fields` | Role names mapped to arguments, for values built from several arguments such as a translation, a scale or four corner radii. All roles or none must be present. |
| `values` | Constants and their meaning: a keyword, a number or a whole model value. With `partial`, a constant this write does not list writes nothing here. |
| `when` | The write applies only when another argument holds one of the listed members, as for a SwiftUI `Edge.Set`. |
| `equal` | Two physical sides convert to one logical side only when both are equal, as for `EdgeInsets.symmetric`. |
| `unset` | A `null` argument means not set. Without it, `null` (a system default) leaves the fact unresolved. |
| `precedence` | Which write wins when two set one property. Within one call, explicit Compose `Text` arguments rank above the matching `style` member. |
| `default` | A constant the platform uses until something sets the property, such as `boxSizing: border-box` for Android, React Native, GPUI and Flutter `Container` sizes, or GPUI's solid border style. Any explicit declaration of the property replaces it, whatever the order. |
| `needs` | The write applies only when the named arguments hold one of the listed constants, or with `true` any non-null value. Otherwise the fact stays unresolved, as for a Flutter `Text.style` height without the merged `leadingDistribution`. |
| `owners` | With kind `owner`, the constant depends on the element tag that owns the input, as the Android `tint` mode does: `SRC_ATOP` for `ImageView` and `ImageButton`, `SRC_IN` for `vector`, `bitmap`, `nine-patch` and `shape`. Another owner leaves that property unresolved and converts the rest. |

An entry can also list `accepts` (arguments that must hold one of the listed constants, such as a rectangular shape), `required` (arguments that must be present), `ignore` (arguments with no style meaning for this node, such as the child placement of a SwiftUI frame, which the caller's wrapper node owns), `noEffect` (constants that draw nothing) and `substitute` (a constant that the SDK documents to act as another under a condition, such as Compose `MiddleEllipsis`, which falls back to `Clip` when `maxLines` is 2 or more). If one write fails, the whole fact stays unresolved. Two writes with the same property and precedence also leave it unresolved unless they write the same value.

Some inputs mean something different when another fact of the same element is present. `context` lists such conditions. Each reads the last fact of the named input: `missing` holds when that input is absent or unresolved, `any` and `atLeast` test its value, and an unresolved value leaves the fact unresolved. A holding condition either substitutes the constant `as`, or leaves the fact unresolved with its reason. `scope: "parent"` names a fact of the parent, which one element's facts never show. `overrides` names properties that an input replaces whatever other inputs set, such as Android `lineHeight` over `lineSpacingExtra`; when the overriding input is unresolved, the overridden declarations are unresolved too. `keepUnresolved` writes the model's `unresolved` value when the input cannot be read, because the absent property would read as a default the SDK does not use, such as a transform pivot at the centre.

Android layout attributes have no source order. The XML reader therefore orders each property's declarations by the precedence the [attribute reference](https://developer.android.com/reference/android/R.attr) documents: `padding` over `paddingTop` and `paddingVertical`, `paddingStart` and `paddingEnd` over `padding`, `layout_margin` over every edge, `lineHeight` over `lineSpacingExtra`, and `tintMode` over the owner's default mode of `tint`. When two attributes set different values without a documented order, as `layout_marginHorizontal` and `layout_marginStart` do, or when an unresolved attribute would win, the property stays unresolved. The reader also passes assessed gaps from `unconverted`, so their reasons reach `unresolvedStyle`, and each fact carries its element tag as `owner`. Separate `translationX/Y`, `rotation` and `scaleX/Y` attributes, and Qt `rotation` and `scale`, form one transform list, also across separate declarations; a later value of a part replaces the earlier one. Translation is applied after layout, so it comes first. Rotation and scale turn about the same pivot and commute only for a uniform scale, so a non-uniform scale with a rotation stays unresolved. Qt `transformOrigin` and Android `transformPivotX/Y` write `transformOriginX/Y`. GTK multiplies the CSS `opacity` by the widget opacity, so the two inputs form one product.

Notable conversions and limits:

- Size constants: Android `match_parent` and `wrap_content` become `fill` and `fit`, Compose `fillMaxWidth()` with fraction 1 becomes `fill`, and Flutter `double.infinity` is the constant `infinity`. Android, React Native, GPUI and Flutter `Container` sizes include padding ([`R.attr.padding`](https://developer.android.com/reference/android/R.attr#padding): "A view's size will include its padding"), so they also write `boxSizing: border-box`. A Flutter `Expanded` child gets exactly its share, so it also writes zero minimum sizes.
- Weights: Android `layout_weight` and Compose `weight` share all the remaining space by their proportion, while `grow` below a sum of 1 hands out only that fraction. A weight converts when it is at least 1, or 0 on Android. A fractional weight and a parent `weightSum` need the siblings and stay unresolved.
- Visibility: Android `visible`, Flutter `Visibility(visible: true)` and GPUI `Visible` write nothing, because on these platforms a hidden ancestor hides the whole subtree and the model's `visible` would show the child again. UIKit `isHidden` and AppKit `hidden` stay unconverted: a hidden arranged view leaves a stack view's layout.
- Alignment: GPUI places `Start` and `FlexStart` at opposite edges of a reversed row or column, or of lines that wrap in reverse. The model has one `start` keyword, so these values stay unresolved there. `align_self` depends on the parent's wrapping and stays unresolved for them. A SwiftUI flexible frame converts only when an axis has both a minimum and a maximum. Then the frame takes the proposed size clamped to them. With only a maximum it takes the larger of its child and the proposal, and no model property holds that.
- Text: Android `letterSpacing` is in ems. `textStyle` flags write weight and slant. `ellipsize`, Compose and Flutter `TextOverflow`, SwiftUI `truncationMode`, and UIKit and AppKit line break modes write `inlineTruncation`, `blockEllipsis` and `truncationPosition`. SwiftUI `lineLimit` also writes `blockEllipsis`, because SwiftUI marks truncation with an ellipsis. Start and middle ellipses need a single line: with 2 or more lines Android draws none and Compose falls back to `Clip`. A Flutter ellipsis converts only with `maxLines`, because without it Flutter drops every line after the first one that overflows. `DefaultTextStyle` places the extra space of a line height proportionally when `leadingDistribution` is null. A `Text.style` or bare `TextStyle` height needs the `leadingDistribution` it merges with, and a Compose line height needs a `LineHeightStyle` of `Center` with `Trim.None`; otherwise they stay unresolved. SwiftUI font designs map to the CSS generic families `system-ui`, `ui-serif`, `ui-monospace` and `ui-rounded`. Font weights without published numeric values, such as SwiftUI `Font.Weight` and `bold()`, stay unconverted.
- Gradients: a Flutter `LinearGradient` or SwiftUI `LinearGradient` converts when both ends lie on a centre line along one axis, the tile mode clamps and every stop is opaque. Other geometry needs the laid-out size, and translucent stops depend on interpolation that the SDKs do not document.
- Shadows: Compose `shadow` with a rectangle writes `elevation` and its two colours. A single Flutter `BoxShadow` writes the five `shadow*` properties. Its blur comes from the SDK rule `sigma = radius × 0.57735 + 0.5`. Content-shaped shadows (SwiftUI `shadow`, Core Animation layer shadows) and borders drawn inside the bounds without moving content (Compose `border`, SwiftUI `border`, `CALayer.borderWidth`) stay unconverted, because the model has no such property.
- Borders and opacity: a Flutter `BorderSide` of width 0 with a solid style is a one-pixel hairline and stays unresolved; with style `none` it converts. GPUI border widths default to a solid style, which `border_style` `Dashed` replaces. Qt and GPUI apply opacity to each item or draw, so they write `opacityCompositing: per-draw`; Qt `layer.enabled: true` composites the item as one image (`group`). AppKit `NSBox` `fillColor` and `cornerRadius` draw only for a custom box with a line border, and `NSTextField.backgroundColor` only with `drawsBackground`, so they stay unconverted.

### Assessed gaps

`unconverted` lists assessed inputs that stay unconverted, each with one reason from `reasons`. The converter reports the reason text in `unresolvedStyle`.

| Reason | Meaning |
| --- | --- |
| `not-visual` | It changes behaviour, focus, input, accessibility or motion, not what one state draws. |
| `runtime-state` | It is drawn only in a runtime state, such as focus, press, selection or an empty field. |
| `context` | Its meaning depends on the owning class, the parent layout or a wrapper node that the caller must resolve first. |
| `resource` | The value is a drawable, image, shape or theme object that needs resource resolution. |
| `physical-side` | It names a physical left or right side, and the model stores start and end sides. |
| `no-model-property` | No model property holds this concept yet. |
| `no-recipe` | The SDK reference does not document its values, unit or composition precisely enough to convert. |
| `text-grammar` | The value is text in another grammar, which this converter does not parse. |
| `shorthand` | The toolkit resolves it into longhands, which arrive as their own facts. |

Inventory members that are neither bound nor listed remain `unchecked`. The registry assesses the style members of each platform's main view, text, layout and paint APIs. It does not assess every inventory record.

Concepts without a model property include a size that is the larger of the content and the proposal, borders drawn inside the bounds, content-shaped drop shadows and blur filters, colour filters such as brightness and saturation, background tints and blend modes of a background drawable, text background colour, line height as a multiple of the font's natural spacing, automatic text sizing between limits, 3D rotation, general matrices and layout-affecting rotation, sizes that ignore the parent's constraints, and children clipped to their own bounds by their parent.

### Recorded samples

`scripts/platforms/native-samples.mjs` builds one sample fact for each write in the registry and records the result in [`fixtures/native-styles/samples.json`](../../fixtures/native-styles/samples.json). The converter test fails when the record is stale. The `native_style_fixtures` test in `dui-core` checks every recorded declaration, and every declaration in the per-platform fixtures, against the model's value rules for its property.

