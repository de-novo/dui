English | [简体中文](../zh-CN/flutter-migration.md) | [한국어](../ko/flutter-migration.md)

# Flutter conversion paths and product reach

[Revision](https://github.com/de-novo/dui/tree/63b769c91f46447a412049166a4da6426f56e856) for [#2033](https://github.com/de-novo/dui/issues/2033) and [#2038](https://github.com/de-novo/dui/issues/2038). The CLI has a Flutter route discovery path. The native style converter has a separate proof path. Neither the discovery report nor the proof bridge supplies an executed Flutter screen to the shipped renderer. This is a static source and manifest review.

[Later check · icon direction](#icon-direction) · [First mobile action](mobile-comparison.md#trials)

## CLI and proof tools


- [Map dispatch](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui/src/screen_map.rs) can select [native route discovery](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui/src/native_map.rs) with no explicit target. Check profile exclusions and app root first. A matching JavaScript native package can take precedence over a colocated `pubspec.yaml`. The [Dart tool](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/flutter/bin/discover.dart) requires a Flutter SDK dependency and scans Dart files under `lib`.
- The [discovery manifest](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/flutter/pubspec.yaml) pins analyzer 14.7.0. The [SDK review](flutter-declarations.md) uses 14.8.0. Record each executable, tool lock and package configuration separately. The CLI hashes Dart version output and embedded files, attempts an offline locked dependency restore and can retry with network access. An empty cache is a separate prerequisite. This audit ran neither restore.
- The archive holds declared screens, resolved and unresolved relations, limitations and any separate source previews. `report.json` has an empty `cells` list in this path. A screen declaration supplies no live state, resolved decoration, hit result or pixel proof.
- Inspect every [workspace member](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/Cargo.toml), take local ordinary and build dependencies from [dui](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui/Cargo.toml) transitively, including optional and target sections, excluding dev dependencies. Even that conservative set reaches 14 of 17 members and omits [dui-native-map](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/Cargo.toml). No binary inspection or dynamic execution was performed.
- In proof tools [offline conversion](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/scripts/platforms/convert.mjs) binds input order, context and source. [Style handling](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/style-facts.mjs) and [object transfer](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/inputs.mts) use the [WASM bridge](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/rust.mts) and [example entry](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/examples/native-map-tools.rs). Follow [Rust selection and writes](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/declarations/write.rs) for the exact path. Unitless, unknown unit, absent value, explicit null, opaque callbacks and unresolved results have distinct representations.

## Context operations


Within [surroundings](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/rules/input/native-surroundings.v1.json), identify a dispatch decision by table and operation, a binding by operation and full input path, and an implementation by file and function. Store options, activation, defaults, output and failure separately. For each Rust migration compare original and replacement for the same frozen cases. Record product wiring and independent comparison as additional requirements. These decisions are separate from the [57 style readers](flutter-conversion.md).

388 rules select 74 operations for 427 distinct input paths. Of these 205 are linked, 216 assessed outside the direct converter, 3 registered without writes and 3 outside the style list. `safeArea` is shared with Compose and `barBackground` with Android. Keep one decision per operation plus platform options.

The last 3 are [CarouselController.initialItem and leadingItem](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1900) and [FlexibleSpaceBarSettings.isScrolledUnder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/flexible_space_bar.dart#L419). Record initial position, attached scroll read and inherited scroll state separately. See [the readback case](flutter-traces.md).

## Rust entry points


The [Flutter dispatch table](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/mod.rs) has 40 operations for 265 paths through [the bridge](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/flutter.mts). It names 38 distinct functions. `limitWhenOpen` and `sizeWhenOpen` share a function, as do `flutterOpenType` and `flutterTextStyle`. Check argument-specific decisions separately.

| Operation | Entry | IDs | Linked | Assessed | First spelling |
| --- | --- | --- | --- | --- | --- |
| `actionLine` | [`placement::action_line`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L236) | 2 | 0 | 2 | `material.SnackBar.actionOverflowThreshold` |
| `barRoom` | [`buttons::room`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L98) | 2 | 0 | 2 | `material.ButtonBar.layoutBehavior` |
| `behindBar` | [`placement::behind`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L216) | 2 | 0 | 2 | `material.Scaffold.extendBody` |
| `borderLayer` | [`defaults::border`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L222) | 2 | 0 | 2 | `material.Material.borderOnForeground` |
| `buttonText` | [`buttons::text_color`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L71) | 6 | 0 | 6 | `material.MaterialButton.textTheme` |
| `cellOrder` | [`defaults::cell`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L261) | 2 | 0 | 2 | `widgets.TwoDimensionalScrollView.mainAxis` |
| `chipCheck` | [`buttons::chip`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L179) | 1 | 0 | 1 | `material.ChipThemeData.brightness` |
| `cursorNotifier` | [`editing::notifier`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/editing.rs#L71) | 1 | 1 | 0 | `rendering.RenderEditable.showCursor` |
| `denser` | [`defaults::density`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L134) | 3 | 0 | 3 | `material.RawMaterialButton.visualDensity` |
| `displayCorners` | [`defaults::corners`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L279) | 1 | 0 | 1 | `dart:ui.FlutterView.displayCornerRadii` |
| `edgesInside` | [`placement::edges`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L71) | 1 | 0 | 1 | `widgets.RelativePositionedTransition.size` |
| `filterLayer` | [`defaults::filter`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L186) | 3 | 0 | 3 | `widgets.BackdropFilter.blendMode` |
| `flutterOpenType` | [`text_style::settings`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/text_style.rs#L235) | 2 | 2 | 0 | `painting.TextStyle.fontFeatures` |
| `flutterTextStyle` | [`text_style::settings`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/text_style.rs#L235) | 166 | 166 | 0 | `painting.TextStyle.decoration` |
| `freeChild` | [`buttons::free`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L279) | 1 | 0 | 1 | `widgets.InteractiveViewer.constrained` |
| `heightShadow` | [`buttons::shadow`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L145) | 1 | 0 | 1 | `material.DropdownButton.elevation` |
| `iconColors` | [`defaults::icon`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L253) | 1 | 0 | 1 | `widgets.ImageIcon.useOriginalColors` |
| `leftCursor` | [`defaults::cursor`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L246) | 2 | 0 | 2 | `widgets.EditableText.backgroundCursorColor` |
| `limitWhenOpen` | [`placement::constrained`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L31) | 4 | 0 | 4 | `rendering.RenderLimitedBox.maxWidth` |
| `lineColor` | [`buttons::line`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L195) | 1 | 0 | 1 | `material.TabBar.automaticIndicatorColorAdjustment` |
| `magnifierPlace` | [`defaults::magnifier`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L65) | 1 | 0 | 1 | `cupertino.CupertinoTextMagnifier.horizontalScreenEdgePadding` |
| `menuAligned` | [`buttons::menu`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L134) | 3 | 0 | 3 | `material.ButtonThemeData.alignedDropdown` |
| `middleAt` | [`defaults::middle`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L85) | 2 | 0 | 2 | `cupertino.CupertinoMenuItem.leadingMidpointAlignment` |
| `middleOfBar` | [`placement::middle`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L182) | 5 | 0 | 5 | `material.AppBar.centerTitle` |
| `movedEdge` | [`placement::moved`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L112) | 1 | 0 | 1 | `material.RefreshIndicator.edgeOffset` |
| `ownRoom` | [`placement::room`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L61) | 2 | 0 | 2 | `rendering.RenderConstrainedOverflowBox.fit` |
| `placeInParent` | [`placement::offset`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L174) | 1 | 0 | 1 | `rendering.BoxParentData.offset` |
| `raisedBar` | [`buttons::bar`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L252) | 2 | 0 | 1 | `material.SliverAppBar.forceElevated` |
| `raisedSurface` | [`buttons::surface`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L213) | 1 | 0 | 1 | `material.ThemeData.applyElevationOverlayColor` |
| `scrollbarOrientation` | [`wheel::orientation`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/wheel.rs#L80) | 2 | 2 | 0 | `material.Scrollbar.scrollbarOrientation` |
| `selectionControls` | [`editing::controls`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/editing.rs#L60) | 1 | 0 | 0 | `widgets.EditableText.selectionControls` |
| `shareOfChild` | [`placement::share`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L129) | 4 | 0 | 4 | `widgets.SizeTransition.sizeFactor` |
| `sizeWhenOpen` | [`placement::constrained`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L31) | 2 | 0 | 2 | `widgets.Placeholder.fallbackWidth` |
| `strutFont` | [`defaults::font`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L290) | 9 | 9 | 0 | `widgets.Text.strutStyle` |
| `tabMark` | [`placement::mark`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L224) | 3 | 0 | 3 | `material.TabBar.indicatorSize` |
| `tooltipPlace` | [`defaults::tooltip`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L30) | 5 | 0 | 5 | `widgets.TooltipPositionContext.target` |
| `treeStep` | [`placement::tree_step`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L94) | 2 | 0 | 2 | `rendering.RenderTreeSliver.indentation` |
| `typography` | [`typography::styles`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/typography.rs#L51) | 1 | 0 | 1 | `material.ThemeData.typography` |
| `wheelBounds` | [`wheel::bounds`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/wheel.rs#L5) | 10 | 10 | 0 | `widgets.ListWheelScrollView.itemExtent` |
| `wheelLens` | [`wheel::lens`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/wheel.rs#L38) | 4 | 4 | 0 | `widgets.ListWheelScrollView.magnification` |

## Entries in the proof scripts


The other 34 operations for 162 paths start in [script handlers](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/surroundings.mjs#L26-L55). Follow delegated calls, including `notchedBar` in [drawing](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/drawing.mts#L127-L140) and direction planning in [control resolution](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/control-resolution.mjs#L1-L5). Listing a script entry does not imply that the entire operation remains to be moved.

| Operation | Entry | IDs | Linked | Assessed | First spelling |
| --- | --- | --- | --- | --- | --- |
| `barBackground` | [`android-windows.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/android-windows.mjs#L22) | 4 | 0 | 4 | `services.SystemUiOverlayStyle.systemNavigationBarContrastEnforced` |
| `boxInLine` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L51) | 2 | 2 | 0 | `painting.PlaceholderSpan.alignment` |
| `callback` | [`callback-results.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/callback-results.mjs#L15) | 27 | 2 | 25 | `rendering.RenderClipOval.clipper` |
| `callbackPlace` | [`callback-results.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/callback-results.mjs#L30) | 2 | 0 | 2 | `material.Tooltip.positionDelegate` |
| `carouselItems` | [`carousel-items.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/carousel-items.mjs#L7) | 5 | 0 | 3 | `material.CarouselView.flexWeights` |
| `clipMode` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L7) | 14 | 1 | 13 | `rendering.ClipRRectLayer.clipBehavior` |
| `clippedOverlap` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L89) | 4 | 0 | 4 | `rendering.RenderSliverClipRRect.clipOverlap` |
| `collapsingBackground` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L102) | 1 | 0 | 1 | `material.FlexibleSpaceBar.collapseMode` |
| `columnsByWidth` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L131) | 1 | 0 | 1 | `rendering.SliverGridDelegateWithMaxCrossAxisExtent.maxCrossAxisExtent` |
| `crossOrder` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L138) | 5 | 0 | 5 | `rendering.RenderViewportBase.crossAxisDirection` |
| `decodedSize` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L40) | 4 | 0 | 4 | `painting.ResizeImage.width` |
| `eachRow` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L71) | 1 | 0 | 1 | `rendering.RenderTable.rowDecorations` |
| `fillRemaining` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L72) | 1 | 0 | 1 | `widgets.SliverFillRemaining.hasScrollBody` |
| `imageCenter` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L29) | 4 | 1 | 3 | `painting.DecorationImage.centerSlice` |
| `keyboard` | [`screen-insets.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/screen-insets.mjs#L34) | 3 | 0 | 3 | `cupertino.CupertinoPageScaffold.resizeToAvoidBottomInset` |
| `lineOfFont` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L61) | 1 | 1 | 0 | `painting.TextStyle.decorationThickness` |
| `middleTitle` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L117) | 1 | 0 | 1 | `cupertino.CupertinoSliverNavigationBar.alwaysShowMiddle` |
| `notchedBar` | [`drawing.mts`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/drawing.mts#L127) | 3 | 0 | 3 | `material.BottomAppBar.shape` |
| `ownColumns` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L41) | 2 | 0 | 2 | `rendering.RenderTable.textDirection` |
| `ownOffset` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L58) | 1 | 0 | 1 | `widgets.SlideTransition.textDirection` |
| `ownOrder` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L29) | 5 | 0 | 5 | `rendering.RenderFlex.textDirection` |
| `ownPicture` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L48) | 4 | 0 | 4 | `widgets.Icon.textDirection` |
| `ownSides` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L24) | 14 | 0 | 14 | `rendering.RenderAligningShiftedBox.textDirection` |
| `pageEnds` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L62) | 2 | 0 | 2 | `widgets.PageView.padEnds` |
| `restingBackground` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L110) | 2 | 0 | 2 | `cupertino.CupertinoNavigationBar.automaticBackgroundVisibility` |
| `safeArea` | [`screen-insets.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/screen-insets.mjs#L16) | 16 | 0 | 16 | `widgets.SafeArea.left` |
| `scrollbarSide` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L63) | 1 | 0 | 1 | `widgets.ScrollbarPainter.textDirection` |
| `selectionToolbar` | [`toolbar-places.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/toolbar-places.mjs#L18) | 14 | 0 | 14 | `cupertino.CupertinoAdaptiveTextSelectionToolbar.anchors` |
| `shrinkingHeader` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L79) | 2 | 0 | 2 | `rendering.RenderSliverPersistentHeader.minExtent` |
| `shrinkingRow` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L124) | 1 | 0 | 1 | `cupertino.CupertinoSliverNavigationBar.bottomMode` |
| `sliverStack` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L142) | 4 | 4 | 0 | `rendering.RenderViewportBase.paintOrder` |
| `textScale` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L16) | 2 | 0 | 0 | `widgets.Icon.applyTextScaling` |
| `viewLimits` | [`screen-insets.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/screen-insets.mjs#L26) | 4 | 0 | 4 | `dart:ui.ViewConstraints.minWidth` |
| `zeroOffset` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L51) | 5 | 0 | 5 | `material.ReorderableListView.anchor` |

## Other decisions and open work


[Value selection](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L54-L63) has 8 distinct keys for 6 operations outside the direct list. `animation` is a selector namespace. Keep its resolved API per sample.

| Entry | Inputs |
| --- | --- |
| [`byAnimation`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L44) | `animation` |
| [`byAppearance`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L24) | `cupertino.CupertinoDynamicColor` |
| [`byProgress`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/flutter-choices.mjs#L27) | `animation.Tween` |
| [`byShade`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L36) | `material.MaterialColor`, `material.MaterialAccentColor` |
| [`bySystem`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L47) | `dart:ui.SystemColorPalette` |
| [`byTheme`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/flutter-choices.mjs#L24) | `material.ThemeData`, `material.ColorScheme` |

[Drawing](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/scripts/platforms/drawing.mjs) has 38 Flutter IDs for 25 [operations](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/rules/input/drawing.v1.json). Two assessed shader callbacks overlap the style list. The other 36 are outside it. Together the three context, selection and drawing sets here contain 473 distinct keys. Of these, 47 add keys outside the 3,740 style spellings, including value selectors. They use different units of analysis.

| Operation | Inputs |
| --- | --- |
| `arc` | `dart:ui.Canvas.drawArc` |
| `background` | `rendering.RenderEditable.painter` |
| `calls` | `widgets.SnapshotWidget.painter` |
| `circle` | `dart:ui.Canvas.drawCircle` |
| `clipPath` | `dart:ui.Canvas.clipPath`, `dart:ui.Canvas.clipRRect`, `dart:ui.Canvas.clipRSuperellipse`, `rendering.ClipPathLayer.clipPath`, `rendering.ClipRRectLayer.clipRRect`, `rendering.ClipRSuperellipseLayer.clipRSuperellipse`, `rendering.ClipRectLayer.clipRect` |
| `clipRect` | `dart:ui.Canvas.clipRect` |
| `color` | `dart:ui.Canvas.drawColor`, `dart:ui.Canvas.drawPaint` |
| `concat` | `dart:ui.Canvas.transform` |
| `contentMask` | `rendering.RenderShaderMask.shaderCallback`, `rendering.ShaderMaskLayer.shader`, `widgets.ShaderMask.shaderCallback` |
| `foreground` | `rendering.RenderCustomPaint.foregroundPainter`, `rendering.RenderEditable.foregroundPainter`, `widgets.CustomPaint.foregroundPainter` |
| `image` | `dart:ui.Canvas.drawImage`, `dart:ui.Canvas.drawImageRect` |
| `line` | `dart:ui.Canvas.drawLine` |
| `oval` | `dart:ui.Canvas.drawOval` |
| `path` | `dart:ui.Canvas.drawPath`, `dart:ui.Canvas.drawRSuperellipse` |
| `points` | `dart:ui.Canvas.drawPoints` |
| `rect` | `dart:ui.Canvas.drawRect` |
| `restore` | `dart:ui.Canvas.restore` |
| `rotate` | `dart:ui.Canvas.rotate` |
| `roundRect` | `dart:ui.Canvas.drawRRect` |
| `save` | `dart:ui.Canvas.save` |
| `saveLayer` | `dart:ui.Canvas.saveLayer` |
| `scale` | `dart:ui.Canvas.scale` |
| `skew` | `dart:ui.Canvas.skew` |
| `translate` | `dart:ui.Canvas.translate` |
| `vertices` | `dart:ui.Canvas.drawVertices` |

Keep the 7 [content actions](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/controls.rs) (`tabItems`, `lying`, `fieldLines`, `spelling`, `panels`, `treeRows`, `wheelBands`) and the [control mappings](flutter-bindings.md), [motion](flutter-motion.md), [drawing behavior](flutter-paint.md) and [semantic actions](flutter-semantics.md) separate. This baseline identifies dispatch and implementation sites. The individual branch decisions inside each reader, script, callback and renderer do not yet have a shared migration or execution verdict.

<a id="icon-direction"></a>

## Follow the back arrow through the reader change

The tables above describe `63b769c91`. The comparison used [`b6b67dd71`](https://github.com/de-novo/dui/tree/b6b67dd712a0822a1ef06f6228658c6e9181d36e) on 2026-12-29. The same [fixture inputs](../evidence/flutter/3.50.4/effects/facts.tsv) can exercise different readers. In the later [`Cargo.toml`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/Cargo.toml#L1-L22) the same dependency walk from [`dui`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui/Cargo.toml#L1-L17) reaches 14 of 17 members and still excludes `dui-native-map`. Keep the [`native-source`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui/src/native_map.rs#L222-L280) archive, proof tools and the running app separate.

1. **Declaration.** In Flutter 3.50.4 use [`Icons.arrow_back`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart#L2290-L2294) with the [matching font](flutter-icons.md). [`Icon.textDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L260-L265) falls back to the surrounding direction. [`matchTextDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_data.dart#L43-L55) defaults to `false` on [`IconData`](https://api.flutter.dev/flutter/widgets/IconData/matchTextDirection.html), but the arrow sets it to `true`. Only a direction-sensitive icon in effective RTL gets the centered [`Transform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L328-L352). The reflection leaves hit testing unchanged. Compare the same code point and font with the flag off.

2. **Conversion.** The historical [`ownPicture`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L48-L55) handler delegated to [`direction::plan`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/resolution/controls/direction.rs#L70-L100). The calculation file is byte-identical across these revisions. In the later path [`directionRules`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/adapters/native-map/visual-context.mts#L40-L46) invokes [`visual_context`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/adapters/native-map/visual-context.mts#L11-L22). Rust checks the outer [`direction`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui-native-map/examples/bridge/surroundings/visual/direction.rs#L167-L202) and finds the last [`.matchTextDirection`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui-native-map/examples/bridge/surroundings/visual/direction.rs#L116-L143) fact. For opposite directions with the flag set, [`direction::plan`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui-native-map/src/resolution/controls/direction.rs#L70-L100) requests a centered horizontal reflection for local RTL and no additional transform for local LTR. [`visual_edit`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui-native-map/examples/bridge/surroundings/visual/direction.rs#L215-L229) clears the flag on that fact in both cases. Check the edited occurrence, especially when a child supplies a second flag. Value selection has a separate [`select`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui-native-map/examples/bridge/surroundings/choices.rs#L66-L122) entry.

3. **Model and drawing.** The [registry](../evidence/flutter/3.50.4/registry/receivers.tsv) routes `fr3289` through [`ownPicture`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/rules/input/native-surroundings.v1.json#L39-L41) while `fr3293` can write [`contentMirroring`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/rules/input/native.v1.json#L15419-L15426). A separate [glyph check](flutter-icons.md) can reach the expected [`rtl`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/scripts/platforms/content.test.mjs#L90-L95) keyword. GPUI prepares a [`symbol`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/adapters/render-gpui/src/shared/symbol_image.rs#L62-L78) and applies [`image_content::apply`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/adapters/render-gpui/src/shared/symbol_image.rs#L125-L144). The content adjustment combines `writingDirection` with the keyword and the flip from [`imageOrientation`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/adapters/render-gpui/src/shared/image_content.rs#L121-L142). A unit check covers cancellation by [`flip`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/adapters/render-gpui/src/shared/image_content.rs#L278-L287). Inspect any outer transform separately. Two reflections can cancel.

### Test the missing direction combinations

All 4 [`FX47` fixtures](flutter-context-boxes.md#fx47) use outer `ltr`, local `rtl` and the flag set. [`SC041`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/fixtures/native-surroundings/flutter.json#L44-L46), `SC042` and `SC043` use an icon, rendered image and image configuration respectively. [`SC177`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/fixtures/native-surroundings/flutter.json#L180-L180) uses an animated icon. Only the icon matches `FX47-I05` in the [12 trials](../evidence/flutter/3.50.4/direction/trials.tsv). `ambient` means no local override. Use the [source revisions](../evidence/flutter/3.50.4/direction/sources.tsv) to compare this trace.

- **`FX47-I05`.** Keep all [6 ordered declarations](../evidence/flutter/3.50.4/effects/targets.tsv). Both origin axes start at `0dp`. A horizontal reflection follows. Then both axes receive `50%` and `contentMirroring` receives `none`. Verify the winning origin and a right-pointing arrow on a nonzero box. The fixture gives expectations only.

- **`FX47-I07 → FX47-I09 → FX47-I11`.** Keep ambient RTL and allow mirroring. Inherit, force LTR, then force RTL. Expect right → left → right. On `FX47-I09` check for residual automatic mirroring. With the flag off, expect left in all 6 cases. Remove the outer direction from the proof facts separately and record the missing context.

- **Independent check.** First verify glyph identity and orientation without an override. Put the icon in the same enabled back control on each OS. Hold the bounds fixed, compare label, hit region and actual destination, then disable it. Compare the original build with both GPUI paths at the same revision. An icon alone has no back action. All new observations, delivery, rendering and repeatability remain `unverified`.
