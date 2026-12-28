English | [简体中文](../zh-CN/flutter-bindings.md) | [한국어](../ko/flutter-bindings.md)

# Flutter control bindings and omissions

[Find any widget by name](flutter-widget-lookup.md) · [Trace an input](flutter-widget-counts.md) · [Lookup cases](flutter-widget-comparisons.md)

At [2f0e2f23c](https://github.com/de-novo/dui/tree/2f0e2f23ccaceaa63b939449b0e26f4a5f48961b), compare the Flutter part of [bindings](../../rules/controls/bindings.v1.json) with the resolved Flutter 3.50.4 [declarations](flutter-declarations.md). Join on owner and constructor, treating an unnamed constructor as the class spelling. Retain the resolved URI in the evidence. This is a lookup audit. It does not establish that the CLI extracts these calls or that any state is drawn correctly.

## Which object to inspect

Among 186 class-table keys, 179 are class names, 5 are named constructors and 2 are search appearances. Of the 179 classes, 96 are stateful widgets, 75 are stateless widgets and `ErrorWidget` creates a render object directly. For the remaining 7, follow the consumer.

| Names | Inspect |
|---|---|
| `CupertinoSheetRoute`, `ModalBottomSheetRoute` | Navigator entry, barrier, route result and built child |
| `NavigationRailDestination`, `Step` | Parent index, active part, label and selected icon or step state |
| `SearchDelegate` | Concrete subclass, query, suggestions, results and close value |
| `BannerPainter`, `FlutterLogoDecoration` | Host geometry, paint commands and repaint dependencies |

[`SearchAnchor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L558) adds a distinct owner. `SearchAnchor.docked` and `SearchAnchor.full-screen` record appearance, with `isFullScreen` taking precedence over the theme platform. Android and iOS default to full screen. The constructor key `material.SearchAnchor.bar` identifies the entry control. Keep that key and the open view separate.

## Count each constructor once

The [name index](../../crates/dui-native-map/src/content/names.rs) preserves an exact class entry ahead of a constructor overlay. The Flutter table has no package prefixes. Of 53 constructor rules, 36 add no overrides and 17 specialize the base. `material.ExpansionPanelList.radio` also appears in the class table. Thus 186 + 53 − 1 = 238 distinct keys.

Of those 238, remove the 2 appearances and the class key `widgets.SystemContextMenu` without an unnamed public constructor. The remaining 235 match the SDK, including 178 unnamed and 57 named constructors. The 180 owners have 246 explicit public constructors with 4,029 arguments. The 11 constructors below, with 208 arguments, lack an exact key. A producer may still supply equivalent facts through another route. Require evidence before counting that route.

| Case | Constructor | Arguments | Probe |
| --- | --- | --- | --- |
| C21 | [`cupertino.CupertinoActivityIndicator.partiallyRevealed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/activity_indicator.dart#L50) | 4 | Compare partial reveal at 0, 0.5 and 1 with a spinning indicator. |
| C49 | [`cupertino.CupertinoSliverNavigationBar.search`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L1009) | 21 | Track the required search field when the large title collapses. |
| C72 | [`material.ActionChip.elevated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/action_chip.dart#L134) | 26 | Compare resting and pressed elevation with the same label. |
| C71 | [`material.Badge.count`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/badge.dart#L67) | 13 | Try 999 and 1,000 at the default maximum. Check the overflow label and hidden state. |
| C72 | [`material.ChoiceChip.elevated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/choice_chip.dart#L114) | 32 | Vary selection independently of press and elevation. |
| C25 | [`material.Dialog.fullscreen`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L92) | 6 | Compare insets, shape, safe area and back handling with the ordinary dialog. |
| C72 | [`material.FilterChip.elevated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filter_chip.dart#L126) | 37 | Separate filtering, checkmark and deletion callbacks. |
| C15 / C16 | [`material.SearchAnchor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L129) | 32 | Capture both app builders and the view selection rule above. |
| C61 | [`material.TabBar.secondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L1067) | 32 | Compare primary and secondary defaults with the same controller. |
| C69 | [`widgets.ErrorWidget.withDetails`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5650) | 2 | Keep the exception and build mode separate from the paint result. |
| C19 | [`widgets.SystemContextMenu.editableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L69) | 3 | Record editable state, platform availability and native menu visibility. |

## Argument rules and derived facts

Follow [control argument precedence](../../crates/dui-native-map/src/content/bindings.rs). Check the exact binding and named overrides before the 38 shared labels. For the 235 matched constructors, count each parameter occurrence once. A label match does not prove a value passes the rule.

| Match | Total | Style destination | Reason | Bundle or no write | No style path |
|---|---|---|---|---|---|
| Local rule | 82 | 12 | 35 | 0 | 35 |
| Shared rule | 426 | 19 | 44 | 0 | 363 |
| Explicit null rule | 4 | 0 | 2 | 0 | 2 |
| No matching rule here | 3,309 | 1,414 | 122 | 64 | 1,709 |
| Σ | 3,821 | 1,445 | 203 | 64 | 2,109 |

The 4 null rules cover `centerTitle` on medium and large sliver bars and `duration` and `curve` on `FlutterLogo`. Among the 3,309 other arguments are 5 positional inputs for `Text`, `SelectableText` and `ErrorWidget`. Check [content](../../rules/input/content.v1.json), motion, style and runtime event evidence before classifying the 1,709 occurrences with neither label nor receiver match.

Of 91 class-specific argument keys, 19 on 8 bindings have no identically named parameter among the matched constructors. Check their producers before calling them missing parameters.

| Case | Count | Evidence to request |
|---|---|---|
| C37 | 1 | `CupertinoDatePicker.dateTimeOrder` comes from [localized words](../../rules/input/content/flutter-words.v1.json). Keep `dateOrder` distinct. |
| C43 | 1 | `CupertinoListSection.type` depends on the chosen constructor. |
| C42 | 1 | Follow the borderless editor inside `CupertinoTextFormFieldRow.child`. |
| C09 | 1 | `Radio.checked` requires the effective group and comparison with the item value. |
| C11 / C12 | 13 | Trace 6 slider and 7 range slider facts through `sliderTheme`. Check track gap, shapes, overlay and value indicators by part. |
| C74 | 2 | `picture` on `FlutterLogo` and `FlutterLogoDecoration` needs a produced mark. Check picture availability separately. |

## Appearance and measurement scope

Of 186 bindings, 83 find a control kind directly in [Flutter](../../rules/controls/flutter.v1.json), 53 use the [Material 3 base](../../rules/controls/material3.v1.json) and 50 find it in [Cupertino](../../rules/controls/cupertino.v1.json). Look up individual parts after inheritance. A kind lookup does not verify its slots or state values.

The [measurement file](../../rules/controls/measured/flutter.v1.json) contains 517 Material 3 and 81 Cupertino entries. Its 598 cases have 39 distinct kinds. Of the 82 bound kinds, 38 intersect that set. The other 44 need separate evidence. The extra measured kind `time-input` appears in 10 cases of `TimePickerDialog` input mode. Of 598 state lists, 407 are empty and 191 specify a state. An empty list represents no state annotation in this file. It cannot prove default, disabled or interactive coverage.

Use the [state rules](flutter-state.md) and [transition cases](flutter-transitions.md) to select the observation and the independent control.
