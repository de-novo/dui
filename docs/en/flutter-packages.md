English | [简体中文](../zh-CN/flutter-packages.md) | [한국어](../ko/flutter-packages.md)

# Flutter package and locale differences

Follow a package switch from [paired declarations](flutter-package-deltas.md) and [unchanged consumers](flutter-package-consumers.md) to [compatibility transfer](flutter-compatibility.md), [contrast and button tables](flutter-expressive.md), [affected paths](flutter-package-effects.md) and [verification scenarios](flutter-package-scenarios.md).

The [locale analysis](flutter-locales.md) expands this edition into a [class matrix](flutter-locale-index.md) and [message table](flutter-messages.md).

[Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock) still exports [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/material.dart) and [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/cupertino.dart) with deprecation notices. The [migration guide](https://docs.flutter.dev/release/breaking-changes/material-ui-and-cupertino-ui) describes separate packages. Start with the app's resolved import URI and lock, even when both libraries expose the same class name. Do not change imports during an audit.

## Comparison boundary

Use the [declaration method](flutter-declarations.md) at [2e6e69418](https://github.com/de-novo/dui/tree/2e6e694183bd9b9bc498be16b2e15d58935caf7d) with the SDK workspace lock as a comparison case. A different app lock needs a fresh comparison. Verify archive SHA-256 before reading the library.

| Input | Dart files | Archive digest or SDK revision |
|---|---|---|
| [material_ui 1.5.0](https://pub.dev/packages/material_ui/versions/1.5.0) | 227 | `32d98f11cf5942a095a8c3e01b03e4de3b17941437713dcf36b1088fb62e23d2` |
| [cupertino_ui 1.1.1](https://pub.dev/packages/cupertino_ui/versions/1.1.1) | 56 | `c23816577a1280cff409e989541767887011f8f1d8c1863a794ed308af46f2a9` |
| [flutter_localizations](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib) | 9 | `fd84ba6db81a704a5cc59ea539c3ecc244c930b3` |

The 292 additional units produced 0 analyzer errors, 0 warnings and 1,071 informational diagnostics. Count exports by name and resolved source, then compare public declarations by kind and owner. Compare arguments by named label or position, displayed type, nullability, requiredness, default clause, forwarded default and deprecation marker. Identical displayed types can still reference different libraries.

| SDK → package | Material | Cupertino |
|---|---|---|
| Export names | 1,894 → 2,023 | 1,491 → 1,613 |
| Same source target | 1,370 | 1,370 |
| Existing name, different source | 524 | 121 |
| Added / removed export names | 129 / 0 | 122 / 0 |
| Local public declarations | 14,803 → 29,878 | 2,529 → 7,869 |
| Constructors | 423 → 544 | 101 → 221 |
| Constructor arguments | 5,205 → 6,421 | 1,014 → 2,211 |
| New on existing constructors | 13 | 4 |
| New on localization constructors | 1,200 | 1,190 |
| New on migration bridges | 3 | 3 |
| Matrix receiver names retaining owner spelling and type display | 2,073 / 2,073 | 253 / 253 |

All 6,219 existing constructor arguments passed these comparisons. Count the shared framework exports once across packages. Preserve the 645 changed source identities separately. A match does not establish assignment compatibility, a registered converter for the new URI, a resolved style, or the same behavior.

## Changes to check in an app

These are the 17 additional optional named arguments on existing constructors. A missing local expression means implicit null. Check package code under `lib/src` in the pinned archives, then use the [scenario IDs](flutter-scenarios.md).

| Owner | New label | Check |
| --- | --- | --- |
| C02 · `ButtonStyle` | `sizeVariant`, `shapeVariant`, `iconButtonWidth` | `xSmall / small / medium / large / xLarge` × `round / square` × `narrow / standard / wide`. Compare per-button style before theme. Measure paint and hit bounds. |
| C02 · `IconButtonThemeData` | `variant` | Omission resolves to `material3` in the Material 3 branch. Contrast `material3Expressive` for the 30 triples above. |
| C47 · `DataTable`, `DataTableThemeData`, `PaginatedDataTable` | `sortIconBuilder` | Only sortable columns call the builder with sorted and ascending flags. Table precedes theme, then the built-in arrow. Capture the returned widget. |
| C13 · `InputDecoration` | `labelTextDirection` | Compare ambient, `ltr` and `rtl` on the label independently of the editing direction. `collapsed` fixes this field at null. |
| C04 · `MaterialPage`, `MaterialPageRoute`, `CupertinoPage`, `CupertinoPageRoute` | `includeRouteSemantics` | Default true. Toggle the route scope and explicit child nodes. Record focus, pop and announcements separately. |
| C29 · `MenuAnchor` | `semanticLabel` | Compare omission and a supplied label on the open submenu, then check exclusion on close. |
| C02 · `ThemeData` | `contrastLevel` | Defaults to 0.0. Without a seed, debug accepts 0.0, 0.5 and 1.0. With a seed check −1.0…1.0 with the SDK precision tolerance. Test 0.25 on both branches. |
| C68 · `TooltipThemeData` | `ignorePointer` | Widget, then theme, then whether a plain message exists. Compare a rich message, hover, touch and dismissal. |
| C27 · `CupertinoSheetRoute`, `CupertinoSheetTransition` | `hasPlatformViews` | Default false. True changes transform filtering. Test the entering and underlying sheets independently. A flag cannot prove native synchronization. |

The same labels also reach `ButtonStyle.copyWith` and `IconButton.styleFrom` (3 each), `DataTableThemeData.copyWith`, `InputDecoration.copyWith` and `TooltipThemeData.copyWith` (1 each). The Cupertino sheet flag also reaches `showCupertinoSheet` and `CupertinoSheetTransition.delegateTransition`. For C37 check the added `CalendarDelegate.keyboardInputFormatters` method. Its base result is null.

## Changes behind stable names

For each matched local public declaration except type containers, compare analyzer tokens from the first token after comments and metadata through the end token. Material differs in 46 of 14,367 (13 constructors, 28 methods and 5 getters). Cupertino differs in 10 of 2,435 (7 constructors, 2 methods and 1 function). The comparison includes signatures. Private helpers, dependency changes and platform branches can change behavior even for an identical token sequence.

- C59 · [`CupertinoTabBar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/bottom_tab_bar.dart) requires at least 2 items in the SDK debug assertion. The package accepts 1. Check 0, 1 and 2 items, negative index and index equal to length.
- C13 · `TextField`, `CupertinoTextField` and `CupertinoTextField.borderless` change identity checks to equality checks for newline and keyboard type. Vary single line, multiline and keyboard action. No distinct runtime result was established. Together with the tab and contrast changes these are all 5 changed constructor assertion sets.
- C14, C31, C51 · Follow the package implementations of `Autocomplete`, `PopupMenuButton` and `DrawerHeader`. Record option highlight as selected semantics, menu enabled and expanded state with a child, and heading semantics. Check the semantic tree even if paint is unchanged.

## Locale selection and fallback

Compare the [generated language sets and resources](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n) with each package's `lib/src/l10n`. For each same-named ARB file, compare the union of top-level keys excluding metadata beginning with `@`. The Material and Cupertino pairs had no missing keys or unequal values. This check leaves placeholder metadata, app translations, fonts, plural formatting and screen output open.

| Library | Language codes | Locale classes | SDK ARB | Equal message pairs |
|---|---|---|---|---|
| Widgets | 82 | 120 | 117 | — |
| Material | 82 | 119 | 116 | 17,206 |
| Cupertino | 81 | 118 | 115 | 4,404 |

[Resolve the locale](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart) with the list callback, then the single-locale callback, then the [basic matcher](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart) if neither returned a value. Retain order, script and country. With no preferences the first supported locale wins. Load the first supporting delegate per runtime type. Record the resolved locale, type, direction, message, formatted value, text scaler and font separately. The [internationalization guide](https://docs.flutter.dev/ui/internationalization) explains the app configuration.

| Case | Proposed setup and decisive observation |
|---|---|
| L01 · C37 | `ko-KR` → `en-US`. Change supported order and supply an app delegate before the global delegate. Check which date label, format and validation message survive. <a id="case-l01"></a> |
| L02 · C13 | Prefer `zh-Hant-TW`, offer `zh-Hans` and `zh-Hant`. Check script selection before a language-only fallback. Repeat with an explicit field direction. <a id="case-l02"></a> |
| L03 · C29 | Compare `ar` and `ps`. Widgets and Material include both. Cupertino lacks `ps`. With no matching delegate record the missing resource and any lookup failure. Never invent an English label. <a id="case-l03"></a> |
| L04 · C04 | Compare a package parent with a legacy child before and after `MaterialUiCompatibilityBridge` or `CupertinoUiCompatibilityBridge`. Check both theme lookups and delegate types. The bridges are deprecated and map selected theme fields. <a id="case-l04"></a> |
| L05 · C19 | The [Widgets comment](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/widgets_localizations.dart) lists `sd`. The generated set excludes it. Check the generated RTL entries `ar / fa / he / ps / ur` and an explicit app delegate for `sd` separately. <a id="case-l05"></a> |

These are source comparisons and proposed observations. No migration, host execution, spoken output or rendering was tested.
