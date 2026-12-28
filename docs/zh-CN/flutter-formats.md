[English](../en/flutter-formats.md) | 简体中文 | [한국어](../ko/flutter-formats.md)

# Flutter 日期、数字和复数数据

[解析](flutter-locales.md) · [消息](flutter-messages.md) · [日历限制](flutter-calendars.md) · [场景](flutter-locale-scenarios.md)

以下测量来自纯 Dart 库。组件构建、应用选择、字形、光标位置、朗读、手势和像素仍为 `unverified`。Material 与 Cupertino 两个模式列静态关联[生成类](flutter-locale-index.md)。

## 复现范围

使用已有的 Dart `3.14.4` 运行时和[工作区锁文件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L585)指定的 [intl 0.20.3](https://pub.dev/packages/intl/versions/0.20.3)，SHA-256 为 `1ca20c894b1717686a2319b8548763d812bc0aabdac580420a44c5178c57a867`。分别启用两个新进程，固定 `TZ=UTC`、`Intl.defaultLocale = en_US` 与时点 `2024-02-29T07:05:09Z`。取 ARB 后缀和翻译类区域标记的并集，含香港、台湾的短标记与带文字标记。`Intl.canonicalizedLocale` 保留了全部 122 个输入的拼写。

| 层 | 对照 |
| --- | --- |
| [SDK](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/utils/date_localizations.dart#L17) | 仅初始化附带的[日期数据](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n/generated_date_localizations.dart#L13)。对照组在另一进程中使用 `date_symbol_data_local.initializeDateFormatting`。已有表和注册顺序属于环境事实。 |
| [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L751) · [数字](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L779) | 日期与数字分别按完整标记、语言检查 `localeExists`，再用默认值。日期为 97 / 23 / 2，数字为 98 / 22 / 2。`bo` 和 `ug` 回退到试验默认值。两者直接创建日期格式均失败。 |
| [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/cupertino_localizations.dart#L533) | 按日期可用性同时选择日期与数字的参数。`es_ES` 的数字在此路径选择 `es`，Material 则为 `es_ES`。直接以 `zh_Hant_HK` 创建 `DateFormat.yMd` 选到 `zh_HK`，SDK 可用性路径选到 `zh`。 |
| [解析](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L183) | 用 `yMd` 格式化再在试验中启用 UTC 调用 `parseStrict`。122 项均还原基准日期。末尾追加一个空格或 `!` 的 244 项全部失败。SDK 短日期解析捕获 `FormatException`，默认使用当地时间。跨时区的民用日期另查。 |
| [星期](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L192) | Material 索引为 `FIRSTDAYOFWEEK` 加 1 再对 7 取模。星期日 0 有 40 项，星期一 1 有 79 项，星期六 6 有 3 项。保留原始窄星期数组，在使用处按需旋转。 |

## 随数据变化的差异

SDK 和完整日期表间有 13 个输入至少一项测量字段不同。其余 109 个抽样字段相同也不足以确认完全等价。特别是 `ar` 短日期分别用了阿拉伯印度数字与 ASCII 数字。两处 `U+200F` 保留。分开保存码点、字体与方向。

| 输入 | 差异字段 | 首字段，SDK | 首字段，完整 |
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

## 测量表读法

`D / N` 为按 Material 选择顺序得到的日期、数字参数，`·` 表示试验默认值。日期与分组后的 `1234567` 为实测结果。`W` 为星期日起算索引。保留 `<LRM>` = `U+200E`、`<RLM>` = `U+200F`、`<NBSP>` = `U+00A0` 和 `<NNBSP>` = `U+202F`。普通空格保持不变。

`M` 表示强制时制之前的[时钟选项](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L442)。`C` 依次为[日期顺序](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/cupertino_localizations.dart#L236)及[组合顺序](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/cupertino_localizations.dart#L269)，`A` 表示 `date_dayPeriod_time`，`B` 表示 `date_time_dayPeriod`。`—` 表示 Cupertino 缺少该语言。[Material 时间文本](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/material_localizations.dart#L205)由框架组合。首张差异表的 `jm` 是对照格式。

`P` 是 `lib/intl.dart` 中 `Intl.pluralLogic` 提供全部分支且关闭显式数字匹配时的结果。输入顺序为 `0 1 2 3 4 5 6 10 11 12 20 21 22 25 99 100 101 1.5`。`0 1 2 F M O` 对应 `zero one two few many other`。重新启用显式匹配后，122 行的前三项都是 `012`，120 行至少一个分支变化。选项可空时，固定版可从 `two` 回退到 `few` 再到 `other`。实际消息要重新检查可用分支、生成类区域名称与格式化替换。

| 区域标记 | D / N | `yMd` | `1234567` | W | M | C | P |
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
