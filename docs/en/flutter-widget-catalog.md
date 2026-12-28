English | [简体中文](../zh-CN/flutter-widget-catalog.md) | [한국어](../ko/flutter-widget-catalog.md)

# Flutter widget catalog and SDK coverage

[Find any widget by name](flutter-widget-lookup.md) · [Trace an input](flutter-widget-counts.md) · [Lookup cases](flutter-widget-comparisons.md)

Search the [control cases](flutter-scenarios.md) for 173 concrete widget owners and the [other widget cases](flutter-widget-scenarios.md) for 371 more. The two sets partition the 544 exported concrete widget classes in Flutter 3.50.4. The [official index](https://docs.flutter.dev/reference/widgets) names 203 of them. This is a static cross-check. App reachability, rendering and platform verification are separate.

## Count types once

Use the [pinned audit](flutter-audit.md), [export method](flutter-declarations.md) and [binding owners](flutter-bindings.md) at [143734198](https://github.com/de-novo/dui/tree/143734198f8cd3d5e072447303c321db342a2c2c). In the analyzed units, 931 of 3,484 class declarations are [`Widget`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart) or have it in their resolved ancestry. Use the resolved declaration identity across re-exports and include implemented interfaces. Of 931, the selected public entry libraries export 577. The remainder includes 343 private and 11 public-named declarations outside those exports. The latter include conditional alternatives and window APIs. Retain the selected branch and don't combine homonyms.

Keep 33 abstract classes for app subclass analysis. The next table partitions concrete types by defining library and first matching base from left to right. `ProxyWidget` here excludes its two preceding subgroups. `RootWidget` and `ViewCollection` take other paths.

| Library | `StatefulWidget` | `StatelessWidget` | `RenderObjectWidget` | `InheritedWidget` | `ParentDataWidget` | `ProxyWidget` | Other | Σ | Bound |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 117 | 51 | 100 | 18 | 6 | 3 | 2 | 297 | 11 |
| material | 74 | 64 | 0 | 51 | 0 | 0 | 0 | 189 | 116 |
| cupertino | 38 | 17 | 0 | 3 | 0 | 0 | 0 | 58 | 46 |
| Σ | 229 | 132 | 100 | 72 | 6 | 3 | 2 | 544 | 173 |

Concrete does not ensure public construction or mobile availability. [`SelectableRegionSelectionStatusScope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3524) has only a private constructor. Observe the inherited value under its producer. [`PlatformSelectableRegionContextMenu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart) throws on build in the IO branch. [`AppKitView` and `HtmlElementView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart) target other platforms. The deprecated `ButtonBar`, `RawKeyboardListener` and `WillPopScope` remain in these counts. Recheck each call site and each private wrapper that an app reaches.

The [independent packages](flutter-packages.md) export 190 Material and 59 Cupertino concrete widget classes from their own sources. In this comparison the extra names are `MaterialUiCompatibilityBridge` and `CupertinoUiCompatibilityBridge`. Record the resolved package URI before looking up a name or counting a wrapper.

## Reconcile catalog cards

The [catalog](https://docs.flutter.dev/ui/widgets) and its 14 category pages report Flutter 3.50 and 2026-12-09. The alphabetical index reports 3.50 and 2026-05-05. At the 2026-12-28 KST review, the index had 114 framework widget URLs, 1 services URL, 53 `material_ui` URLs and 61 `cupertino_ui` URLs. Resolve each linked API by library, kind and member against the pinned SDK and package lock. `latest` URLs can change. Both resolutions agreed on these target categories.

| Page | Cards | URL ∪ | Concrete ∪ | Bound | Other concrete |
| --- | --- | --- | --- | --- | --- |
| [index](https://docs.flutter.dev/reference/widgets) | 229 | 229 | 203 | 87 | 116 |
| [accessibility](https://docs.flutter.dev/ui/widgets/accessibility) | 3 | 3 | 3 | 0 | 3 |
| [animation](https://docs.flutter.dev/ui/widgets/animation) | 29 | 29 | 26 | 0 | 26 |
| [assets](https://docs.flutter.dev/ui/widgets/assets) | 4 | 4 | 3 | 0 | 3 |
| [async](https://docs.flutter.dev/ui/widgets/async) | 2 | 2 | 2 | 0 | 2 |
| [basics](https://docs.flutter.dev/ui/widgets/basics) | 11 | 11 | 11 | 6 | 5 |
| [cupertino](https://docs.flutter.dev/ui/widgets/cupertino) | 61 | 61 | 47 | 40 | 7 |
| [input](https://docs.flutter.dev/ui/widgets/input) | 4 | 4 | 4 | 1 | 3 |
| [interaction](https://docs.flutter.dev/ui/widgets/interaction) | 12 | 12 | 12 | 0 | 12 |
| [layout](https://docs.flutter.dev/ui/widgets/layout) | 46 | 46 | 44 | 4 | 40 |
| [material](https://docs.flutter.dev/ui/widgets/material) | 28 | 28 | 24 | 24 | 0 |
| [painting](https://docs.flutter.dev/ui/widgets/painting) | 10 | 10 | 10 | 0 | 10 |
| [scrolling](https://docs.flutter.dev/ui/widgets/scrolling) | 27 | 26 | 24 | 7 | 17 |
| [styling](https://docs.flutter.dev/ui/widgets/styling) | 3 | 3 | 3 | 0 | 3 |
| [text](https://docs.flutter.dev/ui/widgets/text) | 3 | 3 | 3 | 1 | 2 |
| 14 ∪ | 243 | 212 | 188 | 75 | 113 |

The last row combines only the 14 categories. All 212 URLs there occur in the index. Of these, 184 occur once, 25 twice and 3 three times. [Scrolling](https://docs.flutter.dev/ui/widgets/scrolling) repeats `CustomScrollView` within one page. The 17 index-only links include 15 concrete classes, `ExpansionPanel` and `TabController`.

The remaining 26 of the 229 index cards resolve as follows. Use the target of the link. For example `CupertinoCheckBox` points to `CupertinoCheckbox` and the generic button entry points to `ButtonStyle`.

| Target | Σ | Identity |
| --- | --- | --- |
| Abstract widget | 2 | `AnimatedWidget`, `ImplicitlyAnimatedWidget` |
| Non-widget class | 21 | `AnimatedListState`, `AssetBundle`, `ButtonStyle`, `CupertinoColors`, `CupertinoDesktopTextSelectionControls`, `CupertinoDialogRoute`, `CupertinoDynamicColor`, `CupertinoLocalizations`, `CupertinoModalPopupRoute`, `CupertinoPage`, `CupertinoPageRoute`, `CupertinoScrollBehavior`, `CupertinoTabController`, `CupertinoTextSelectionControls`, `CupertinoTextThemeData`, `CupertinoThemeData`, `CupertinoThumbPainter`, `ExpansionPanel`, `SliverChildBuilderDelegate`, `SliverChildListDelegate`, `TabController` |
| Function | 2 | `showDatePicker`, `showTimePicker` |
| Named constructor | 1 | `FloatingActionButton.extended` |

For a drift check, collect `a.card.outlined-card` entries. Sort all 472 UTF-8 records of `page + TAB + href + LF` bytewise including repeats and fragments. Use the page column above, including `index`. The SHA-256 digest was `d95afee1707c46c2eaadae1855a14a811d2200da149cb93bb5b25532d6df158b`. Compare changed targets before reusing the counts.

## Find the missing evidence

Use the class linked in the index and the owner of a [control entry](flutter-bindings.md), including `SearchAnchor`. Count explicit public constructors on those owners. Join the receiver of each [matrix spelling](flutter-declarations.md) by declaration identity, including inherited members reached through that spelling. A destination records a registered model path. A reason records an unconverted spelling. Other paths are bundles or no-write entries.

| Index | Control | Classes | Constructors | Arguments | With paths | Paths | Destinations | Reasons | Other |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ✓ | ✓ | 87 | 131 | 2,288 | 80 | 706 | 589 | 89 | 28 |
| ✓ | – | 116 | 163 | 1,640 | 83 | 278 | 209 | 41 | 28 |
| – | ✓ | 86 | 108 | 1,683 | 62 | 516 | 444 | 56 | 16 |
| – | – | 255 | 287 | 1,857 | 138 | 461 | 300 | 87 | 74 |
| Σ |  | 544 | 689 | 7,468 | 363 | 1,961 | 1,542 | 273 | 146 |

Of the 371 outside the control set, 221 have 739 receiver paths, including 509 with a destination, 128 with a reason and 102 others. For the 150 with no receiver path, inspect inherited values, content, structure, layout, accessibility and event rules. Among the 255 outside both lists, 138 already have paths. Adding a control for every unmatched name would double-count existing work and conflate providers with visible parts.

Among those 255, 117 have no match in any of the 3 lookups. Find them by the absence of both markers in [W01–W55](flutter-widget-scenarios.md). Start with W35 and W36. All 15 of their types lack all 3 matches. A missing key handler or traversal rule can change the next screen while leaving the initial image intact.
