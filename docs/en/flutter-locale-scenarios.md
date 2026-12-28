English | [简体中文](../zh-CN/flutter-locale-scenarios.md) | [한국어](../ko/flutter-locale-scenarios.md)

# Flutter locale and calendar scenarios

[Resolution](flutter-locales.md) · [Classes](flutter-locale-index.md) · [Messages](flutter-messages.md) · [Applications](flutter-app-locale.md) · [Formats](flutter-formats.md) · [Controls](flutter-calendars.md)

These are proposed comparisons. The source predictions are pinned. Only the specified [Dart data](flutter-formats.md) and primitive parsing samples were measured. No app, generator, widget suite or mobile device ran. Keep all screen comparisons `unverified` until an independent baseline exists.

For every pair freeze build, runtime, fonts, viewport, zone, clock, project data and frame times. Keep a source ID plus occurrence, route, scope, provider, phase and input order. Collect the initial frame, event, loading state, first completed frame and quiet frame separately. Compare resolved resources, callback order, selected values, direction, rectangles, line wrapping and semantics. Use the [host limits](flutter-host.md) and [observation rules](flutter-observations.md) for absent or blocked paths.

## Resolution and order

`P` is preference order. `S` is supported order. Each row starts from an independent state unless it explicitly changes that state.

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| Z01 | `P=[] S=[ko,en_US]` | First supported `ko`. Compare dispatcher single fallback `und` separately. |
| Z02 | `S=[]` | App assertion. No assumed default on a failed lookup. |
| Z03 | `iw_BU → he_MM` | Equal after aliases. Compare retained spellings and the absence of a redundant locale event. |
| Z04 | `P=[zh_Hant_HK] S=[zh_Hans_HK,zh_Hant_TW]` | `zh_Hant_TW` |
| Z05 | `P=[en_NZ,ko] S=[ko,en_GB]` | `en_GB` |
| Z06 | `P=[en_NZ,en_AU] S=[en_GB,en_AU]` | `en_AU` |
| Z07 | `P=[ja,en_NZ,ko] S=[en_GB,ko]` | `ko` |
| Z08 | `P=[fr_CA] S=[ko,en_CA]` | `en_CA` |
| Z09 | `P=[ja] S=[en_US,ko] → [ko,en_US]` | `en_US → ko` |
| Z10 | `localeListResolutionCallback → null` · `localeResolutionCallback → fr` · `S=[en]` | Returned `fr` wins. Verify each provider and debug checks separately. |
| Z11 | `P=[ko] S=[ko,en]` · `locale=en` | Read `en`, update platform list, clear override. Inspect latest cached platform result. |
| Z12 | Same supported iterable, new callback only | Compare first read without override, then platform notification and explicit locale read. |

## Resources and loading

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| Z13 | `zh_Hans_TW → zh_TW → zh_Hant_HK` | `ZhHans → ZhHantTw → ZhHantHk` |
| Z14 | `sr_Cyrl → sr_Latn` | Compare inherited base values and script overrides, direction and font fallback. |
| Z15 | `es_ES` | `WidgetsLocalizationEsEs` · `MaterialLocalizationEs` · `CupertinoLocalizationEs` |
| Z16 | `ps` | Check RTL and missing Cupertino provider independently. |
| Z17 | One resource type, two supporting delegates. Reverse them. | Only the first loads. Disable support on the first to admit the second. |
| Z18 | Nested `Localizations.override` with custom delegates | Check inherited providers by type and neighboring subtree isolation. |
| Z19 | Loaded `en`, delayed `ar` | Compare requested semantics locale with loaded direction and labels before completion. |
| Z20 | First load delayed, then rejected | Capture deferral balance, hidden first frame, error and timeout. |
| Z21 | Request `ko → en`, finish `en → ko` | Check for a late overwrite, repeat after disposal. |
| Z22 | `shouldReload=false → true` | Keep locale and delegate runtime type. Log actual loads and dependent rebuilds. |
| Z23 | `ps.deleteButtonTooltip` · `ps.scrimOnTapHint` | Compare explicit empty text with leftover `$modalRouteName`. |
| Z24 | `ug` · `2024-02-29` | Inspect both range labels for `fullDate$` and check `ltr` against actual glyph runs. |

## App, formatting and input

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| Z25 | Compass · `P=[ko]` | With the comparison default `en_US`, verify which provider was reached. Inspect framework and app strings separately. |
| Z26 | Compass · `nameTrips`, `selected(0)`, `selected(2)` | Use a synthetic name in mixed scripts. Compare replacement, number spelling and bidi ordering. |
| Z27 | Compass · `2024-02-29 → 2025-02-28` | Same-month branch across years. Change locale after first formatting and compare later display and sharing source. |
| Z28 | `l10n.yaml` + `synthetic-package=true` | Expect tool error. Inspect existing output age independently. |
| Z29 | `app_en.arb` + `@@locale=ko` | Conflict before lookup. Repeat with a locale variant and no base language. |
| Z30 | `[en,fr] → [fr,en]` · only `en` available | Preferred-list order can affect the missing-entry check. Confirm advertised locales against actual generated cases. |
| Z31 | `Intl.selectLogic` · `morning`, `Morning`, `prefix.morning` | With `morning=a` and `other=b` measured `a b a`. |
| Z32 | `ko` · `0 1 2` | All choices supplied. Compare `012` with explicit cases and `OOO` without. Check missing branches separately. |
| Z33 | `zh_Hant_HK` · `DateFormat.yMd` | Compare direct lookup `zh_HK` with preflight `zh` and different field order. |
| Z34 | `ar` · `2024-02-29` · `-12.5` | Compare date digits across data tables. Preserve `U+200F` in the compact date and `U+200E` in the signed decimal. |
| Z35 | `bo` · `ug` · `es_ES` | Inspect default date and number fallback for the first pair and independent number selection for the last. |
| Z36 | `en` · `2/29/2023`, `2/29/2024`, `2/29/2024!` | Strict parsing measured fail, pass, fail. Next reject a valid date by predicate and compare the two error kinds. |

## Controls and frame changes

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| Z37 | `firstDate = lastDate = 2024-02-29` | Vary time fields on that calendar day. Try null initial selection, exact date, day before and day after. |
| Z38 | `2024-02-28 … 2024-03-01` · block `2024-02-29` | Record endpoints, interior checks actually made, highlight path and confirm or cancel. |
| Z39 | `locale=ar` · `textDirection=ltr` | Compare nearest direction with language-specific labels. Repeat without explicit locale using the same theme on single and range helpers. |
| Z40 | `en_GB` · `23:59` · `alwaysUse24HourFormat=false → true` | Capture display, typing, validation and confirmation separately. Repeat with `24:00` and `23:60`. |
| Z41 | `12 AM → 12 PM` · `1 PM → 11 PM` | For 12-hour input check `00 → 12` and `13 → 23`. Verify cancellation leaves caller state unchanged unless its handlers say otherwise. |
| Z42 | `05`, `٥`, `۰۵`, `０５` | Use the identical minute field with paste and keyboard entry. Inspect parsing, selection and validation flags. |
| Z43 | `minuteInterval=15` · `07:00 → 07:14 → 07:15` | Aligned, misaligned, aligned. Try `0`, `7` and `60` intervals separately. |
| Z44 | `dateAndTime → date` · same blocked day | Use fresh states. Trace predicate calls, scroll correction, guard and callback. Repeat with a midday lower bound. |
| Z45 | `monthYear` · `minimumDate=2024-03-15` · `2024-04-01` vs `2024-04-20` | Scroll both to March. Compare validity before emission and the first day returned. |
| Z46 | `CupertinoTimerPicker` · `23:59:59 → 24:00:00` | At unit intervals the first duration meets the bound, the next fails its assertion. Recheck minute and second divisibility separately. |
| Z47 | `ko → ar` · `320 × 568` · `1.0 → 2.0` | First vary language alone, then scale alone, then both. Capture weekday order, logical padding, month navigation, focus, overflow, tap targets and semantic label order. |
| Z48 | `light → dark` · pending `en → ar` | Hold the selected date. Compare colors, selected and disabled markers, helper text, restored scroll, semantics and subsequent action. Keep app state changes separate. |

## Independent source checks

The 28 linked files include the pinned localization package tests and selected framework app, RTL, date, time and locale files. Dart syntax yielded 18 direct `test` calls and 736 direct `testWidgets` calls, excluding calls with a receiver. File counts include neighboring tests. Loops, groups, skips and helper calls prevent interpreting this as an executed case count.

| File | `test` | `testWidgets` |
| --- | --- | --- |
| [`flutter_localizations/test/basics_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/basics_test.dart) | 0 | 4 |
| [`flutter_localizations/test/cupertino/date_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/cupertino/date_picker_test.dart) | 0 | 2 |
| [`flutter_localizations/test/cupertino/translations_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/cupertino/translations_test.dart) | 0 | 11 |
| [`flutter_localizations/test/material/date_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/material/date_picker_test.dart) | 0 | 11 |
| [`flutter_localizations/test/material/date_time_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/material/date_time_test.dart) | 4 | 17 |
| [`flutter_localizations/test/material/tabs_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/material/tabs_test.dart) | 0 | 1 |
| [`flutter_localizations/test/material/time_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/material/time_picker_test.dart) | 0 | 14 |
| [`flutter_localizations/test/material/translations_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/material/translations_test.dart) | 0 | 16 |
| [`flutter_localizations/test/override_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/override_test.dart) | 0 | 7 |
| [`flutter_localizations/test/text_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/text_test.dart) | 0 | 4 |
| [`flutter_localizations/test/widgets/translations_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/widgets/translations_test.dart) | 0 | 1 |
| [`flutter_localizations/test/widgets_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/test/widgets_test.dart) | 0 | 27 |
| [`flutter/test/cupertino/app_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/app_test.dart) | 0 | 25 |
| [`flutter/test/cupertino/date_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/date_picker_test.dart) | 3 | 82 |
| [`flutter/test/cupertino/localizations_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/cupertino/localizations_test.dart) | 0 | 2 |
| [`flutter/test/material/app_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/app_test.dart) | 3 | 63 |
| [`flutter/test/material/calendar_date_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/calendar_date_picker_test.dart) | 0 | 64 |
| [`flutter/test/material/date_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/date_picker_test.dart) | 0 | 108 |
| [`flutter/test/material/date_picker_theme_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/date_picker_theme_test.dart) | 3 | 17 |
| [`flutter/test/material/date_range_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/date_range_picker_test.dart) | 0 | 81 |
| [`flutter/test/material/input_date_picker_form_field_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/input_date_picker_form_field_test.dart) | 0 | 19 |
| [`flutter/test/material/localizations_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/localizations_test.dart) | 0 | 3 |
| [`flutter/test/material/time_picker_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/time_picker_test.dart) | 0 | 96 |
| [`flutter/test/material/time_picker_theme_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/time_picker_theme_test.dart) | 4 | 16 |
| [`flutter/test/widgets/app_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/app_test.dart) | 1 | 27 |
| [`flutter/test/widgets/directionality_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/directionality_test.dart) | 0 | 4 |
| [`flutter/test/widgets/localizations_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/localizations_test.dart) | 0 | 10 |
| [`flutter/test/widgets/rtl_test.dart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/rtl_test.dart) | 0 | 4 |
