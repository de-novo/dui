English | [简体中文](../zh-CN/flutter-formats.md) | [한국어](../ko/flutter-formats.md)

# Flutter date, number and plural data

[Resolution](flutter-locales.md) · [Messages](flutter-messages.md) · [Calendar constraints](flutter-calendars.md) · [Scenarios](flutter-locale-scenarios.md)

The measurements below are pure Dart library results. Widget composition, application choice, glyphs, caret placement, spoken text, gestures and pixels remain `unverified`. The two columns for Material and Cupertino patterns are static joins to the [generated classes](flutter-locale-index.md).

## Reproduction boundary

Use the existing Dart `3.14.4` runtime and [intl 0.20.3](https://pub.dev/packages/intl/versions/0.20.3) at the [workspace lock](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L585), SHA-256 `1ca20c894b1717686a2319b8548763d812bc0aabdac580420a44c5178c57a867`. Use two fresh processes, `TZ=UTC`, `Intl.defaultLocale = en_US` and instant `2024-02-29T07:05:09Z`. Take the union of ARB suffixes and translation class locales, including both short and script-qualified Hong Kong and Taiwan tags. All 122 inputs retain their spelling through `Intl.canonicalizedLocale`.

| Layer | Comparison |
| --- | --- |
| [SDK](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/utils/date_localizations.dart#L17) | Initialize only the shipped [date data](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_date_localizations.dart#L13). For control use `date_symbol_data_local.initializeDateFormatting` in the other process. Preloaded tables and the order of registration belong to the environment. |
| [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L751) · [numbers](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L779) | For date and number independently, test `localeExists` for full tag, then language, then use default. Date counts are 97 / 23 / 2, number counts 98 / 22 / 2. `bo` and `ug` reach the fixture default. A direct date formatter for either failed here. |
| [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/cupertino_localizations.dart#L533) | Date availability selects one argument for date and number. For `es_ES` this path selected `es` for the number, Material selected `es_ES`. A direct `DateFormat.yMd` for `zh_Hant_HK` chose `zh_HK`, while the SDK availability path chose `zh`. |
| [Parse](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L183) | Run `yMd` then `parseStrict` with UTC enabled for the fixture. All 122 round trips returned the anchor date. All 244 appended tails, one space or `!`, failed. The SDK compact parser catches `FormatException` and uses local time by default. Probe civil dates across a zone change independently. |
| [Week](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L192) | For the Material index add 1 to `FIRSTDAYOFWEEK` modulo 7. Sunday 0 for 40 inputs, Monday 1 for 79, Saturday 6 for 3. Preserve the unrotated narrow weekday array and rotate only at the relevant consumer. |

## Data-dependent differences

13 inputs changed at least one measured field between the SDK and full date tables. The other 109 agreeing on the sampled fields do not establish general equivalence. In particular `ar` produced Arabic-Indic versus ASCII digits in the compact date. The two `U+200F` marks remained. Preserve code points, font and direction separately.

| Input | Different fields | First field, SDK | First field, full |
| --- | --- | --- | --- |
| `ar` | `yMd`, `jm`, `HH`, `m`, `mm`, `s`, `MMMEd`, `yMMMMEEEEd` | `٢٩<RLM>/٢<RLM>/٢٠٢٤` | `29<RLM>/2<RLM>/2024` |
| `as` | `jm` | `am ৭:০৫` | `পূৰ্বাহ্ন ৭:০৫` |
| `bn` | `yMMMMEEEEd` | `বৃহস্পতিবার, ২৯ ফেব্রুয়ারী, ২০২৪` | `বৃহস্পতিবার, ২৯ ফেব্রুয়ারি, ২০২৪` |
| `es_ES` | `Date argument`, `DateFormat.locale`, `Cupertino NumberFormat.locale` | `es` | `es_ES` |
| `hy` | `MMMEd` | `29 փտվ, հնգ` | `փտվ 29, հնգ` |
| `ml` | `yMMMMEEEEd` | `2024, ഫെബ്രുവരി 29, വ്യാഴാഴ്‌ച` | `2024 ഫെബ്രുവരി 29, വ്യാഴാഴ്‌ച` |
| `or` | `jm` | `7:05 ପୂ` | `7:05 AM` |
| `pa` | `jm` | `7:05 ਪੂ.ਦੁ.` | `7:05 AM` |
| `si` | `MMMEd`, `yMMMMEEEEd` | `පෙබ 29 බ්‍රහස්` | `නවම් 29 බ්‍රහස්` |
| `te` | `jm` | `7:05 ఉ` | `7:05 AM` |
| `th` | `E`, `MMMEd` | `พฤ.` | `พฤหัส` |
| `vi` | `E`, `MMMEd` | `Th 5` | `Thứ 5` |
| `zh_TW` | `MMMEd`, `yMMMMEEEEd` | `2月29日 週四` | `2月29日週四` |

## How to read the measurements

`D / N` gives date and number arguments under the Material selection order. `·` denotes the fixture default. The date and grouped `1234567` are actual results. `W` uses the Sunday-based index. Preserve `<LRM>` = `U+200E`, `<RLM>` = `U+200F`, `<NBSP>` = `U+00A0` and `<NNBSP>` = `U+202F`. Ordinary spaces remain spaces.

`M` represents the [raw clock choice](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L442) before any forced hour setting. `C` is [date order](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/cupertino_localizations.dart#L236) followed by [combination order](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/cupertino_localizations.dart#L269), with `A` for `date_dayPeriod_time` and `B` for `date_time_dayPeriod`. `—` records the absent Cupertino locale. The [Material time string](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L205) is composed by the framework. `jm` in the first table is a control format.

`P` reports `Intl.pluralLogic` from `lib/intl.dart` with explicit number cases disabled and every branch supplied, for `0 1 2 3 4 5 6 10 11 12 20 21 22 25 99 100 101 1.5` in order. `0 1 2 F M O` denote `zero one two few many other`. Re-enabling explicit cases gave `012` for the first three arguments in all 122 rows, changing at least one branch in 120 rows. With nullable alternatives the pinned logic can fall back from `two` to `few` then `other`. For an actual key, recheck available branches, locale name of the generated class and formatted substitution.

| Locale | D / N | `yMd` | `1234567` | W | M | C | P |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `af` | `af` / `af` | `2024-02-29` | `1<NBSP>234<NBSP>567` | 0 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `am` | `am` / `am` | `29/2/2024` | `1,234,567` | 0 | `H:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `ar` | `ar` / `ar` | `٢٩<RLM>/٢<RLM>/٢٠٢٤` | `1,234,567` | 6 | `h:mm a` | `dmy/B` | `012FFFFFMMMMMMMOOO` |
| `as` | `as` / `as` | `২৯-০২-২০২৪` | `১২,৩৪,৫৬৭` | 0 | `H:mm` | `mdy/B` | `11OOOOOOOOOOOOOOOO` |
| `az` | `az` / `az` | `29.02.2024` | `1.234.567` | 1 | `H:mm` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `be` | `be` / `be` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `mdy/B` | `M1FFFMMMMMM1FMMM1O` |
| `bg` | `bg` / `bg` | `29.02.2024<NNBSP>г.` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `bn` | `bn` / `bn` | `২৯/২/২০২৪` | `১২,৩৪,৫৬৭` | 0 | `H:mm` | `mdy/B` | `11OOOOOOOOOOOOOOOO` |
| `bo` | · / · | `2/29/2024` | `1,234,567` | 0 | `HH:mm` | `ymd/B` | `OOOOOOOOOOOOOOOOOO` |
| `bs` | `bs` / `bs` | `29. 2. 2024.` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1FFFOOOOOO1FOOO1O` |
| `ca` | `ca` / `ca` | `29/2/2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `cs` | `cs` / `cs` | `29. 2. 2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `mdy/B` | `O1FFFOOOOOOOOOOOOM` |
| `cy` | `cy` / `cy` | `29/2/2024` | `1,234,567` | 1 | `HH:mm` | `dmy/B` | `012FOOMOOOOOOOOOOO` |
| `da` | `da` / `da` | `29.2.2024` | `1.234.567` | 1 | `HH.mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `de` | `de` / `de` | `29.2.2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `de_CH` | `de_CH` / `de_CH` | `29.2.2024` | `1'234'567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `el` | `el` / `el` | `29/2/2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en` | `en` / `en` | `2/29/2024` | `1,234,567` | 0 | `h:mm a` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_AU` | `en_AU` / `en_AU` | `29/02/2024` | `1,234,567` | 1 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_CA` | `en_CA` / `en_CA` | `2024-02-29` | `1,234,567` | 0 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_GB` | `en_GB` / `en_GB` | `29/02/2024` | `1,234,567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_IE` | `en_IE` / `en_IE` | `29/2/2024` | `1,234,567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_IN` | `en_IN` / `en_IN` | `29/2/2024` | `12,34,567` | 0 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_NZ` | `en_NZ` / `en_NZ` | `29/02/2024` | `1,234,567` | 1 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_SG` | `en_SG` / `en_SG` | `29/02/2024` | `1,234,567` | 0 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `en_ZA` | `en_ZA` / `en_ZA` | `2024/02/29` | `1<NBSP>234<NBSP>567` | 0 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_419` | `es_419` / `es_419` | `29/2/2024` | `1,234,567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_AR` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_BO` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_CL` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_CO` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_CR` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_DO` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_EC` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_ES` | `es` / `es_ES` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_GT` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_HN` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_MX` | `es_MX` / `es_MX` | `29/2/2024` | `1,234,567` | 0 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_NI` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_PA` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_PE` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_PR` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_PY` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_SV` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_US` | `es_US` / `es_US` | `29/2/2024` | `1,234,567` | 0 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_UY` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `es_VE` | `es` / `es` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `et` | `et` / `et` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `eu` | `eu` / `eu` | `2024/2/29` | `1.234.567` | 1 | `HH:mm` | `ymd/B` | `O1OOOOOOOOOOOOOOOO` |
| `fa` | `fa` / `fa` | `۲۰۲۴/۲/۲۹` | `۱٬۲۳۴٬۵۶۷` | 6 | `H:mm` | `ymd/B` | `11OOOOOOOOOOOOOOOO` |
| `fi` | `fi` / `fi` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `HH.mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `fil` | `fil` / `fil` | `2/29/2024` | `1,234,567` | 0 | `HH:mm` | `mdy/B` | `1111O1O1111111O111` |
| `fr` | `fr` / `fr` | `29/02/2024` | `1<NNBSP>234<NNBSP>567` | 1 | `HH:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `fr_CA` | `fr_CA` / `fr_CA` | `2024-02-29` | `1<NBSP>234<NBSP>567` | 0 | `HH h mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `ga` | `ga` / `ga` | `29/02/2024` | `1,234,567` | 1 | `HH:mm` | `dmy/B` | `O12FFFFMOOOOOOOOOO` |
| `gl` | `gl` / `gl` | `29/2/2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `gsw` | `gsw` / `gsw` | `2024-02-29` | `1'234'567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `gu` | `gu` / `gu` | `29/2/2024` | `12,34,567` | 0 | `H:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `he` | `he` / `he` | `29.2.2024` | `1,234,567` | 0 | `H:mm` | `dmy/B` | `O12OOOOOOOOOOOOOOO` |
| `hi` | `hi` / `hi` | `29/2/2024` | `12,34,567` | 0 | `h:mm a` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `hr` | `hr` / `hr` | `29. 02. 2024.` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1FFFOOOOOO1FOOO1O` |
| `hu` | `hu` / `hu` | `2024. 02. 29.` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `ymd/A` | `O1OOOOOOOOOOOOOOOO` |
| `hy` | `hy` / `hy` | `29.02.2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `id` | `id` / `id` | `29/2/2024` | `1.234.567` | 0 | `HH.mm` | `dmy/B` | `OOOOOOOOOOOOOOOOOO` |
| `is` | `is` / `is` | `29.2.2024` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOO1OOOO1O` |
| `it` | `it` / `it` | `29/02/2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `ja` | `ja` / `ja` | `2024/2/29` | `1,234,567` | 0 | `H:mm` | `ymd/B` | `OOOOOOOOOOOOOOOOOO` |
| `ka` | `ka` / `ka` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `dmy/A` | `O1OOOOOOOOOOOOOOOO` |
| `kk` | `kk` / `kk` | `29.02.2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `km` | `km` / `km` | `29/2/2024` | `1,234,567` | 0 | `h:mm a` | `dmy/B` | `OOOOOOOOOOOOOOOOOO` |
| `kn` | `kn` / `kn` | `29/2/2024` | `1,234,567` | 0 | `H:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `ko` | `ko` / `ko` | `2024. 2. 29.` | `1,234,567` | 0 | `a h:mm` | `ymd/A` | `OOOOOOOOOOOOOOOOOO` |
| `ky` | `ky` / `ky` | `2024-29-02` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `lo` | `lo` / `lo` | `29/2/2024` | `1.234.567` | 0 | `H:mm` | `mdy/B` | `OOOOOOOOOOOOOOOOOO` |
| `lt` | `lt` / `lt` | `2024-02-29` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `ymd/B` | `O1FFFFFOOOO1FFFO1M` |
| `lv` | `lv` / `lv` | `29.02.2024.` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `mdy/B` | `01OOOOO00001OOO01O` |
| `mk` | `mk` / `mk` | `29.2.2024<NNBSP>г.` | `1.234.567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOO1OOOO1O` |
| `ml` | `ml` / `ml` | `29/2/2024` | `12,34,567` | 0 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `mn` | `mn` / `mn` | `2024.02.29` | `1,234,567` | 1 | `HH:mm` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `mr` | `mr` / `mr` | `२९/२/२०२४` | `१२,३४,५६७` | 0 | `h:mm a` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `ms` | `ms` / `ms` | `29/2/2024` | `1,234,567` | 1 | `h:mm a` | `dmy/B` | `OOOOOOOOOOOOOOOOOO` |
| `my` | `my` / `my` | `၂၉/၂/၂၀၂၄` | `၁,၂၃၄,၅၆၇` | 0 | `H:mm` | `mdy/B` | `OOOOOOOOOOOOOOOOOO` |
| `nb` | `nb` / `nb` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `ne` | `ne` / `ne` | `२०२४-०२-२९` | `१२,३४,५६७` | 0 | `H:mm` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `nl` | `nl` / `nl` | `29-2-2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `no` | `no` / `no` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `or` | `or` / `or` | `2/29/2024` | `12,34,567` | 0 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `pa` | `pa` / `pa` | `29/2/2024` | `12,34,567` | 0 | `H:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `pl` | `pl` / `pl` | `29.02.2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `dmy/B` | `M1FFFMMMMMMMFMMMMO` |
| `ps` | `ps` / `ps` | `۲۰۲۴-۰۲-۲۹` | `۱٬۲۳۴٬۵۶۷` | 6 | `HH:mm` | — | `O1OOOOOOOOOOOOOOOO` |
| `pt` | `pt` / `pt` | `29/02/2024` | `1.234.567` | 0 | `HH:mm` | `dmy/B` | `11OOOOOOOOOOOOOOOO` |
| `pt_PT` | `pt_PT` / `pt_PT` | `29/02/2024` | `1<NBSP>234<NBSP>567` | 0 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `ro` | `ro` / `ro` | `29.02.2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `F1FFFFFFFFOOOOOOFF` |
| `ru` | `ru` / `ru` | `29.02.2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `dmy/B` | `M1FFFMMMMMM1FMMM1O` |
| `si` | `si` / `si` | `2024-2-29` | `1,234,567` | 1 | `H:mm` | `ymd/A` | `11OOOOOOOOOOOOOOOO` |
| `sk` | `sk` / `sk` | `29. 2. 2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `mdy/B` | `O1FFFOOOOOOOOOOOOM` |
| `sl` | `sl` / `sl` | `29. 2. 2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O12FFOOOOOOOOOOO1F` |
| `sq` | `sq` / `sq` | `29.2.2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `sr` | `sr` / `sr` | `29. 2. 2024.` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1FFFOOOOOO1FOOO1O` |
| `sr_Cyrl` | `sr` / `sr` | `29. 2. 2024.` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1FFFOOOOOO1FOOO1O` |
| `sr_Latn` | `sr_Latn` / `sr_Latn` | `29. 2. 2024.` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1FFFOOOOOO1FOOO1O` |
| `sv` | `sv` / `sv` | `2024-02-29` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `sw` | `sw` / `sw` | `29/2/2024` | `1,234,567` | 1 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `ta` | `ta` / `ta` | `29/2/2024` | `12,34,567` | 0 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `te` | `te` / `te` | `29/2/2024` | `12,34,567` | 0 | `H:mm` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `th` | `th` / `th` | `29/2/2024` | `1,234,567` | 0 | `a h:mm` | `dmy/B` | `OOOOOOOOOOOOOOOOOO` |
| `tl` | `tl` / `tl` | `2/29/2024` | `1,234,567` | 0 | `HH:mm` | `mdy/B` | `1111O1O1111111O111` |
| `tr` | `tr` / `tr` | `29.02.2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `ug` | · / · | `2/29/2024` | `1,234,567` | 0 | `HH:mm` | `ymd/A` | `OOOOOOOOOOOOOOOOOO` |
| `uk` | `uk` / `uk` | `29.02.2024` | `1<NBSP>234<NBSP>567` | 1 | `HH:mm` | `mdy/B` | `M1FFFMMMMMM1FMMM1O` |
| `ur` | `ur` / `ur` | `29/2/2024` | `1,234,567` | 0 | `h:mm a` | `dmy/B` | `O1OOOOOOOOOOOOOOOO` |
| `uz` | `uz` / `uz` | `29/02/2024` | `1<NBSP>234<NBSP>567` | 1 | `H:mm` | `mdy/B` | `O1OOOOOOOOOOOOOOOO` |
| `vi` | `vi` / `vi` | `29/2/2024` | `1.234.567` | 1 | `HH:mm` | `dmy/B` | `OOOOOOOOOOOOOOOOOO` |
| `zh` | `zh` / `zh` | `2024/2/29` | `1,234,567` | 1 | `a h:mm` | `ymd/B` | `OOOOOOOOOOOOOOOOOO` |
| `zh_HK` | `zh_HK` / `zh_HK` | `29/2/2024` | `1,234,567` | 0 | `a h:mm` | `ymd/A` | `OOOOOOOOOOOOOOOOOO` |
| `zh_Hans` | `zh` / `zh` | `2024/2/29` | `1,234,567` | 1 | `a h:mm` | `ymd/B` | `OOOOOOOOOOOOOOOOOO` |
| `zh_Hant` | `zh` / `zh` | `2024/2/29` | `1,234,567` | 1 | `a h:mm` | `ymd/A` | `OOOOOOOOOOOOOOOOOO` |
| `zh_Hant_HK` | `zh` / `zh` | `2024/2/29` | `1,234,567` | 1 | `a h:mm` | `ymd/A` | `OOOOOOOOOOOOOOOOOO` |
| `zh_Hant_TW` | `zh` / `zh` | `2024/2/29` | `1,234,567` | 1 | `a h:mm` | `ymd/B` | `OOOOOOOOOOOOOOOOOO` |
| `zh_TW` | `zh_TW` / `zh_TW` | `2024/2/29` | `1,234,567` | 0 | `a h:mm` | `ymd/B` | `OOOOOOOOOOOOOOOOOO` |
| `zu` | `zu` / `zu` | `2024-02-29` | `1,234,567` | 0 | `H:mm` | `mdy/B` | `11OOOOOOOOOOOOOOOO` |
