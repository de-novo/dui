English | [简体中文](../zh-CN/flutter-fixture-style.md) | [한국어](../ko/flutter-fixture-style.md)

# Flutter style samples, aliases and controls

For SDK replay, check the [520 sample values](flutter-sample-values.md), [controls](flutter-sample-controls.md) and the [value types of all 2,251 aliases](flutter-alias-types.md).

[Scope and counts](flutter-fixtures.md) · [Indirect matches](flutter-fixture-joins.md) · [474 paths](flutter-fixture-cases.md) · [431 follow-ups](flutter-fixture-followup.md)

[dui `407ff46a8`](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528) · [Flutter `3.50.4`](flutter-audit.md)

Use the [conversion registry](flutter-conversion.md) to identify a possible write. A sample describes one input arrangement. Read the generated companions and compare with the one-input removal control before attributing a change. The following is a static reconciliation of stored inputs and harness conditions. It records no new execution or renderer result.

## Reconcile 520 style rows

The 520 Flutter rows in [style samples](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json) have 352 distinct input names. Keep these separate from the 520 [host verdict records](flutter-model.md). For each sample the [inventory reader](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/tools/check/src/inventory/evidence.rs#L208) skips the entire row if `unresolved` is positive. It keeps each property with a string `kind` other than `unresolved` and retains the global one-based case number. [Look up](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/tools/check/src/inventory/evidence.rs#L282) the input and property together.

| Rows | Stored output | Effect on lookup |
| --- | --- | --- |
| 508 | Nonempty with `unresolved = 0` | 866 occurrences, 665 different input and property pairs, 343 inputs, 198 properties. |
| 6 | Empty with `unresolved = 0` | Each belongs to a definition with no direct write. No property is indexed. |
| 3 | [SM1018](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26775) · [SM1144](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29739) · [SM1153](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29875) | `magnification = 1.5`, one resolved and one unresolved `lensMagnification` value per row. Both omitted by this lookup. |
| 3 | [SM1021](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26825) · [SM1147](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29789) · [SM1156](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29925) | `perspective = 1.5`, empty style with one unresolved item per row. Examine the valid range separately. |

Compare each surviving property with the [8,474 declared pairs](flutter-model.md). First match the primary input, then any input explicitly recorded in `with`. Keep any remainder for inspection. The 622 direct matches describe this file only. Other tests and generated aliases can address more pairs. `fillLayers` and `scrollbarInsetStart` are absent from these 198 observed property names in the file.

| First matching source | Occurrences | Distinct pairs |
| --- | --- | --- |
| Primary input | 792 | 622 |
| `with` | 68 | 37 |
| Other | 6 | 6 |
| Total | 866 | 665 |

## Reconstruct the six remaining pairs

[Companions](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/native-samples.mjs#L305) enter the [generated facts](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/native-samples.mjs#L330) before the main input. The [stored row](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/native-samples.mjs#L356) only includes `others` in `with`. All nine relevant Flutter samples lack `with`. Use the [input definition](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json) and include the missing prerequisites in a replay.

| Row | Main input | Generated context | Additional properties |
| --- | --- | --- | --- |
| [SM884](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L23511) | `material.Material.surfaceTintColor` | `Material.color` = `255/255/255/255`, `Material.elevation` = `2 dp` | `elevationLight`, `elevation` |
| [SM963](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L25358) | `painting.BoxDecoration.shape` | `SizedBox.width` = `40 dp`, `SizedBox.height` = `40 dp` | `width`, `height` |
| [SM993](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26012) | `painting.TextStyle.height` | `TextStyle.leadingDistribution` | `leadingDistribution` |
| [SM1249](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L32173) | `widgets.Text.overflow` | `Text.maxLines` | `maxLines` |

Also keep `useMagnifier` for [SM795](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L21286), [SM1018](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26775), [SM1144](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29739) and [SM1153](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29875), and `fontFamily` set to `Inter` for [SM984](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L25781). For a control remove only the main input and retain direction, unit, target, parent, order and companions. Compare values after selection. Check the separate style fixtures for an absent direction ([ST2](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/flutter.json#L64)), a visible node that preserves size ([ST8](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/flutter.json#L544)) and a zero-width solid side ([ST15](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/flutter.json#L726)). A missing direction, an intentional empty style and partial conversion require distinct outcomes.

The unresolved perspective rows supply a value outside the [render object](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/list_wheel_viewport.dart#L168), [scroll view](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L604) and [viewport](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L1032) constructor assertions. Keep them as negative inputs. With assertions enabled, compare `0`, the [default](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/list_wheel_viewport.dart#L193) `0.003`, `0.01` and `1.5` against `0 < perspective ≤ 0.01`. Record release behavior separately. At a valid perspective, hold item extent constant and compare `magnification = 1.5` with `useMagnifier` off and on. Inspect both writes before checking the winning value.

## No direct writes and bundles

Six definitions and their 43 aliases have empty direct write lists. Compare the selected value with the full `noEffect` list in the linked definition. Three paths also have explicit surroundings labels. Inspect [SE1](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-edit-scroll.json#L4), [SC78](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L81) and [SC79](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L82) for selection controls and icon scaling.

| Definition | Aliases | `noEffect` | Case | Stored value |
| --- | --- | --- | --- | --- |
| [`widgets.DecoratedBox.position`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L14859) | 4 | 1 | [SM1080](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L28489) | `background` |
| [`widgets.EditableText.selectionControls`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L15081) | 0 | 8 | [SM1105](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29012) | `materialTextSelectionControls` |
| [`widgets.Flex.textBaseline`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L15265) | 8 | 1 | [SM1119](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29259) | `alphabetic` |
| [`widgets.Icon.applyTextScaling`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L15367) | 1 | 1 | [SM1124](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29366) | `false` |
| [`widgets.Image.repeat`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L15506) | 3 | 1 | [SM1135](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29582) | `noRepeat` |
| [`widgets.ScrollView.clipBehavior`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L16294) | 27 | 3 | [SM1212](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31225) | `hardEdge` |

Of 218 bundle inputs in 63 groups, 17 appear in content arguments across 13 groups. None of these 218 is named by `proves`. See the first case for each supplied path. Follow the fields actually read inside the object and the [effective theme](flutter-themes.md).

| Input | Group | First case |
| --- | --- | --- |
| `cupertino.CupertinoApp.theme` | `cupertino.CupertinoThemeData` | [CC139](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L694) |
| `cupertino.CupertinoTheme.data` | `cupertino.CupertinoThemeData` | [CC141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L704) |
| `material.BottomNavigationBarTheme.data` | `material.BottomNavigationBarThemeData` | [CC160](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L799) |
| `material.CheckboxTheme.data` | `material.CheckboxThemeData` | [CC89](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L444) |
| `material.InputDecorationTheme.data` | `material.InputDecoration` | [CC102](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L509) |
| `material.ListTileTheme.data` | `material.ListTileThemeData` | [CC97](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L484) |
| `material.MaterialApp.darkTheme` | `material.ThemeData` | [CC153](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L764) |
| `material.MaterialApp.theme` | `material.ThemeData` | [CC137](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L684) |
| `material.ProgressIndicatorTheme.data` | `material.ProgressIndicatorThemeData` | [CC115](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L574) |
| `material.RadioTheme.data` | `material.RadioThemeData` | [CC91](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L454) |
| `material.SliderTheme.data` | `material.SliderThemeData` | [CC107](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L534) |
| `material.SwitchTheme.data` | `material.SwitchThemeData` | [CC94](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L469) |
| `material.TextField.decoration` | `material.InputDecoration` | [CC52](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L259) |
| `material.Theme.data` | `material.ThemeData` | [CC95](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L474) |
| `material.ThemeData.cupertinoOverrideTheme` | `cupertino.NoDefaultCupertinoThemeData` | [CC140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L699) |
| `material.ThemeData.snackBarTheme` | `material.SnackBarThemeData` | [CC117](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L584) |
| `widgets.MediaQuery.data` | `widgets.MediaQueryData` | [CC263](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L1314) |

## Alias preconditions

The [alias test](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/convert-flutter.test.mjs#L42) looks up each defining `as` sample, with `direction = ltr`, its parent if present, saved values and any `with` inputs. Of 2,251 aliases, 2,245 have a defining sample. Of 7,556 combinations, the [target and state guard](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/convert-flutter.test.mjs#L58) excludes 65 on 25 aliases with companions in `with`. The 7,491 remaining candidate comparisons span 2,220 aliases, including 2,177 with destinations and 43 with no writes. Exactly 1,989 of these 2,220 have neither a label nor an exact input in the eight files.

[Check](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/convert-flutter.test.mjs#L62) the selected target, state and style. For `selectedText` the comparison strips the selection highlight. The test threshold `> 1500` is shared across platforms. For the 31 aliases without comparisons, six lack any sample and 25 lose all their samples under the guard. Six of those 25 have explicit input evidence elsewhere in these files.

| Alias | `as` | Skipped rows | Input |
| --- | --- | --- | --- |
| `cupertino.CupertinoScrollbar.thicknessWhileDragging` | `widgets.RawScrollbar.thickness` | 4 | — |
| `material.CarouselView.itemExtent` | `widgets.ListView.itemExtent` | 2 | [SC154](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L157) |
| `material.MaterialGap.size` | `widgets.ListView.itemExtent` | 2 | — |
| `material.ReorderableListView.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `material.Scrollbar.thickness` | `widgets.RawScrollbar.thickness` | 4 | [SE14](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-edit-scroll.json#L17) |
| `material.ScrollbarThemeData.minThumbLength` | `widgets.RawScrollbar.minThumbLength` | 4 | — |
| `material.ScrollbarThemeData.thickness` | `widgets.RawScrollbar.thickness` | 4 | — |
| `material.StepStyle.gradient` | `painting.BoxDecoration.gradient` | 0 | — |
| `material.TabBarView.viewportFraction` | `widgets.PageController.viewportFraction` | 2 | — |
| `painting.ShapeDecoration.gradient` | `painting.BoxDecoration.gradient` | 0 | — |
| `rendering.RenderSliverFillViewport.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `rendering.RenderSliverFillViewport.viewportFraction` | `widgets.PageController.viewportFraction` | 2 | — |
| `rendering.RenderSliverFixedExtentBoxAdaptor.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `rendering.RenderSliverFixedExtentList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `rendering.RenderSliverPersistentHeader.maxExtent` | `widgets.ListView.itemExtent` | 2 | [SC89](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L92) |
| `rendering.RenderSliverVariedExtentList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `rendering.SliverGridDelegateWithMaxCrossAxisExtent.childAspectRatio` | `rendering.SliverGridDelegateWithFixedCrossAxisCount.childAspectRatio` | 1 | — |
| `rendering.SliverGridDelegateWithMaxCrossAxisExtent.mainAxisExtent` | `rendering.SliverGridDelegateWithFixedCrossAxisCount.mainAxisExtent` | 2 | — |
| `widgets.IconThemeData.fill` | `widgets.Icon.fill` | 0 | — |
| `widgets.IconThemeData.grade` | `widgets.Icon.grade` | 0 | — |
| `widgets.IconThemeData.opticalSize` | `widgets.Icon.opticalSize` | 0 | — |
| `widgets.IconThemeData.weight` | `widgets.Icon.weight` | 0 | — |
| `widgets.RawScrollbar.minOverscrollLength` | `widgets.RawScrollbar.minThumbLength` | 4 | — |
| `widgets.ReorderableList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `widgets.ScrollbarPainter.minLength` | `widgets.RawScrollbar.minThumbLength` | 4 | — |
| `widgets.ScrollbarPainter.minOverscrollLength` | `widgets.RawScrollbar.minThumbLength` | 4 | — |
| `widgets.ScrollbarPainter.thickness` | `widgets.RawScrollbar.thickness` | 4 | [SE15](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-edit-scroll.json#L18) |
| `widgets.SliverFillViewport.viewportFraction` | `widgets.PageController.viewportFraction` | 2 | [SC86](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L89) |
| `widgets.SliverFixedExtentList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `widgets.SliverPersistentHeaderDelegate.maxExtent` | `widgets.ListView.itemExtent` | 2 | [SC90](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L93) |
| `widgets.SliverReorderableList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |

## Independent removal controls

The [Rust example](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/main.rs#L21) uses generated facts. To estimate its candidate counts without running it, assume each stored sample has the same primary input and multiplicity as the current generator. Use the last fact in each generated row and each position in the 14 Flutter lines of [compound inputs](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L29), 31 positions in total. For each [destination input](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/inputs.rs#L28) collect templates for that spelling and its defining ID if aliased. [Substitute](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/inputs.rs#L152) the tested spelling only at the nominated position.

| Group | Paths | Sample templates | Compound templates | Sum |
| --- | --- | --- | --- | --- |
| Definitions | 360 | 514 | 24 | 538 |
| Aliases | 2,208 | 7,513 | 85 | 7,598 |
| Total | 2,568 | 8,027 | 109 | 8,136 |
| Of these, `–` | 37 | 49 | 18 | 67 |

Every one of the 2,568 linked paths has at least one candidate on this assumption. The 37 with no [fixture signal](flutter-fixtures.md) include 12 definitions, six aliases missing examples and 19 excluded by the alias guard. The first 18 paths require compound templates. For the other 19 the removal harness can use 49 sample templates. No declared bundle, no-write or unconverted path belongs to this Flutter destination set.

| Path | Template source | Count |
| --- | --- | --- |
| `cupertino.CupertinoScrollbar.thicknessWhileDragging` | [SM1205](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31019) · [SM1206](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31042) · [SM1207](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31065) · [SM1208](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31088) | 4 |
| `material.MaterialGap.size` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `material.ReorderableListView.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `material.ScrollbarThemeData.minThumbLength` | [SM1198](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30817) · [SM1199](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30840) · [SM1200](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30863) · [SM1201](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30886) | 4 |
| `material.ScrollbarThemeData.thickness` | [SM1205](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31019) · [SM1206](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31042) · [SM1207](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31065) · [SM1208](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31088) | 4 |
| `material.StepStyle.gradient` | [`33`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L33) | 1 |
| `material.TabBarView.viewportFraction` | [SM1179](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30325) · [SM1180](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30347) | 2 |
| `painting.DecorationImage.alignment` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.colorFilter` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.fit` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.image` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.invertColors` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.opacity` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.repeat` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.scale` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.ShapeDecoration.gradient` | [`33`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L33) | 1 |
| `rendering.RenderSliverFillViewport.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `rendering.RenderSliverFillViewport.viewportFraction` | [SM1179](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30325) · [SM1180](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30347) | 2 |
| `rendering.RenderSliverFixedExtentBoxAdaptor.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `rendering.RenderSliverFixedExtentList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `rendering.RenderSliverVariedExtentList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `rendering.SliverGridDelegateWithMaxCrossAxisExtent.childAspectRatio` | [SM1028](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26924) | 1 |
| `rendering.SliverGridDelegateWithMaxCrossAxisExtent.mainAxisExtent` | [SM1033](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L27193) · [SM1034](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L27216) | 2 |
| `widgets.Icon.fill` | [`37`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L37) | 1 |
| `widgets.Icon.grade` | [`38`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L38) | 1 |
| `widgets.Icon.opticalSize` | [`39`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L39) | 1 |
| `widgets.Icon.weight` | [`40`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L40) | 1 |
| `widgets.IconThemeData.fill` | [`37`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L37) | 1 |
| `widgets.IconThemeData.grade` | [`38`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L38) | 1 |
| `widgets.IconThemeData.opticalSize` | [`39`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L39) | 1 |
| `widgets.IconThemeData.weight` | [`40`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L40) | 1 |
| `widgets.RawScrollbar.minOverscrollLength` | [SM1198](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30817) · [SM1199](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30840) · [SM1200](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30863) · [SM1201](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30886) | 4 |
| `widgets.ReorderableList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `widgets.ScrollbarPainter.minLength` | [SM1198](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30817) · [SM1199](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30840) · [SM1200](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30863) · [SM1201](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30886) | 4 |
| `widgets.ScrollbarPainter.minOverscrollLength` | [SM1198](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30817) · [SM1199](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30840) · [SM1200](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30863) · [SM1201](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30886) | 4 |
| `widgets.SliverFixedExtentList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `widgets.SliverReorderableList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |

[Compare](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/output.rs#L46) winning values by property, part, state and condition. [Exclude](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/output.rs#L63) full outputs with gaps, undeclared properties, unchanged winners and recognized constant defaults. For a regular input, [one accepted change](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/main.rs#L75) can clear the input. Keep a separate comparison per property and state if claiming more. These counts do not certify 8,474 pairs or exercise the [application path](flutter-traces.md).
