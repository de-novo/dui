[English](../en/flutter-locale-scenarios.md) | 简体中文 | [한국어](../ko/flutter-locale-scenarios.md)

# Flutter 区域与日历场景

[解析](flutter-locales.md) · [类](flutter-locale-index.md) · [消息](flutter-messages.md) · [应用](flutter-app-locale.md) · [格式](flutter-formats.md) · [控件](flutter-calendars.md)

以下为建议对照。源码预测固定到指定版本。仅测量了列出的 [Dart 数据](flutter-formats.md)和基本解析样例。未运行应用、生成器、组件测试或移动设备。独立基准建立前所有画面对照均为 `unverified`。

每组固定构建、运行时、字体、视口、时区、时钟、项目数据与帧时间。保存源码 ID、出现位置、路由、范围、提供者、阶段与输入次序。分别记录初帧、事件、载入中、首次完成帧和稳定帧。比较资源、回调顺序、选中值、方向、矩形、换行和语义。缺失或阻塞路径按[宿主限制](flutter-host.md)与[观测规则](flutter-observations.md)处理。

## 解析与顺序

`P` 为偏好顺序，`S` 为支持顺序。除明确的状态变更外每行从独立状态开始。

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| Z01 | `P=[] S=[ko,en_US]` | 首个支持项为 `ko`。另比对分发器单值回退 `und`。 <a id="case-z01"></a> |
| Z02 | `S=[]` | 应用断言。查询失败时不假设默认值。 <a id="case-z02"></a> |
| Z03 | `iw_BU → he_MM` | 别名处理后相等。核查原始拼写与冗余通知。 <a id="case-z03"></a> |
| Z04 | `P=[zh_Hant_HK] S=[zh_Hans_HK,zh_Hant_TW]` | `zh_Hant_TW` <a id="case-z04"></a> |
| Z05 | `P=[en_NZ,ko] S=[ko,en_GB]` | `en_GB` <a id="case-z05"></a> |
| Z06 | `P=[en_NZ,en_AU] S=[en_GB,en_AU]` | `en_AU` <a id="case-z06"></a> |
| Z07 | `P=[ja,en_NZ,ko] S=[en_GB,ko]` | `ko` <a id="case-z07"></a> |
| Z08 | `P=[fr_CA] S=[ko,en_CA]` | `en_CA` <a id="case-z08"></a> |
| Z09 | `P=[ja] S=[en_US,ko] → [ko,en_US]` | `en_US → ko` <a id="case-z09"></a> |
| Z10 | `localeListResolutionCallback → null` · `localeResolutionCallback → fr` · `S=[en]` | 返回的 `fr` 优先。分别核对提供者支持和调试检查。 <a id="case-z10"></a> |
| Z11 | `P=[ko] S=[ko,en]` · `locale=en` | 先读 `en`，更新平台列表，再清除覆盖。检查最新平台缓存。 <a id="case-z11"></a> |
| Z12 | 支持序列相同，仅换回调 | 比较无覆盖的首次读取、平台通知及显式区域读取。 <a id="case-z12"></a> |

## 资源与加载

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| Z13 | `zh_Hans_TW → zh_TW → zh_Hant_HK` | `ZhHans → ZhHantTw → ZhHantHk` <a id="case-z13"></a> |
| Z14 | `sr_Cyrl → sr_Latn` | 核对继承值、文字覆盖、方向和字体回退。 <a id="case-z14"></a> |
| Z15 | `es_ES` | `WidgetsLocalizationEsEs` · `MaterialLocalizationEs` · `CupertinoLocalizationEs` <a id="case-z15"></a> |
| Z16 | `ps` | 分别核对 RTL 和 Cupertino 提供者缺失。 <a id="case-z16"></a> |
| Z17 | 交换同一资源类型的两个可用委托。 | 只加载首项。首项不支持时可选第二项。 <a id="case-z17"></a> |
| Z18 | 带自定义委托的嵌套 `Localizations.override` | 检查各类型继承及相邻子树隔离。 <a id="case-z18"></a> |
| Z19 | 已载入 `en`，延迟 `ar` | 完成前比较请求的语义区域与已加载方向、标签。 <a id="case-z19"></a> |
| Z20 | 初次加载延迟后失败 | 记录延迟及解除、未显示首帧、错误和超时。 <a id="case-z20"></a> |
| Z21 | 请求 `ko → en`，完成 `en → ko` | 核查迟到覆盖，销毁后再测。 <a id="case-z21"></a> |
| Z22 | `shouldReload=false → true` | 保持区域和委托运行类型。记录实际载入与依赖重建。 <a id="case-z22"></a> |
| Z23 | `ps.deleteButtonTooltip` · `ps.scrimOnTapHint` | 区分显式空文本与残留 `$modalRouteName`。 <a id="case-z23"></a> |
| Z24 | `ug` · `2024-02-29` | 检查范围两端 `fullDate$`，并对照 `ltr` 与实际字形段。 <a id="case-z24"></a> |

## 应用、格式与输入

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| Z25 | Compass · `P=[ko]` | 在比较默认值 `en_US` 下核对实际提供者。分查框架与应用文本。 <a id="case-z25"></a> |
| Z26 | Compass · `nameTrips`, `selected(0)`, `selected(2)` | 用混合文字的合成名称核对替换、数字和双向顺序。 <a id="case-z26"></a> |
| Z27 | Compass · `2024-02-29 → 2025-02-28` | 跨年同月分支。首次格式化后切换区域，对照后续显示与分享内容来源。 <a id="case-z27"></a> |
| Z28 | `l10n.yaml` + `synthetic-package=true` | 预期工具错误。另查现存产物时间。 <a id="case-z28"></a> |
| Z29 | `app_en.arb` + `@@locale=ko` | 查找前冲突。复测只有变体而无基础语言时的情况。 <a id="case-z29"></a> |
| Z30 | `[en,fr] → [fr,en]` · 仅有 `en` | 偏好顺序可能影响缺失检查。核对声明支持列表与实际生成分支。 <a id="case-z30"></a> |
| Z31 | `Intl.selectLogic` · `morning`, `Morning`, `prefix.morning` | 给定 `morning=a` 和 `other=b`，实测 `a b a`。 <a id="case-z31"></a> |
| Z32 | `ko` · `0 1 2` | 提供所有选项。对比启用显式匹配时的 `012` 和关闭时的 `OOO`。另查缺少分支。 <a id="case-z32"></a> |
| Z33 | `zh_Hant_HK` · `DateFormat.yMd` | 比较直接查询 `zh_HK` 与预检查 `zh` 的字段顺序。 <a id="case-z33"></a> |
| Z34 | `ar` · `2024-02-29` · `-12.5` | 核查不同数据表的日期数字，保留短日期的 `U+200F` 和带符号小数的 `U+200E`。 <a id="case-z34"></a> |
| Z35 | `bo` · `ug` · `es_ES` | 前两项查日期和数字默认回退，末项查独立数字选择。 <a id="case-z35"></a> |
| Z36 | `en` · `2/29/2023`, `2/29/2024`, `2/29/2024!` | 严格解析实测失败、成功、失败。再用条件拒绝有效日期，比较两种错误。 <a id="case-z36"></a> |

## 控件和帧变化

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| Z37 | `firstDate = lastDate = 2024-02-29` | 改变当天时间分量。测试初始未选、同日、前一天和后一天。 <a id="case-z37"></a> |
| Z38 | `2024-02-28 … 2024-03-01` · 禁用 `2024-02-29` | 记录端点、实际内部检查、高亮路径与确认或取消。 <a id="case-z38"></a> |
| Z39 | `locale=ar` · `textDirection=ltr` | 比较最近方向与语言文案。移除显式区域后用同一主题复测单日和范围函数。 <a id="case-z39"></a> |
| Z40 | `en_GB` · `23:59` · `alwaysUse24HourFormat=false → true` | 分开记录显示、输入、验证与确认。复测 `24:00` 和 `23:60`。 <a id="case-z40"></a> |
| Z41 | `12 AM → 12 PM` · `1 PM → 11 PM` | 在 12 小时输入下核对 `00 → 12` 与 `13 → 23`。除非处理器改变状态，取消后调用方状态应保留。 <a id="case-z41"></a> |
| Z42 | `05`, `٥`, `۰۵`, `０５` | 在相同分钟字段粘贴与键入。检查解析、选区与验证标志。 <a id="case-z42"></a> |
| Z43 | `minuteInterval=15` · `07:00 → 07:14 → 07:15` | 对齐、未对齐、对齐。另测 `0`、`7`、`60` 间隔。 <a id="case-z43"></a> |
| Z44 | `dateAndTime → date` · 同一禁用日 | 分别从新状态开始，跟踪条件调用、滚动修正、检查及回调。用中午下界复测。 <a id="case-z44"></a> |
| Z45 | `monthYear` · `minimumDate=2024-03-15` · `2024-04-01` vs `2024-04-20` | 均滚动到三月。比较回调前的有效性与返回的首日。 <a id="case-z45"></a> |
| Z46 | `CupertinoTimerPicker` · `23:59:59 → 24:00:00` | 单位间隔下第一个时长满足边界，第二个断言失败。分别核查分与秒的整除条件。 <a id="case-z46"></a> |
| Z47 | `ko → ar` · `320 × 568` · `1.0 → 2.0` | 依次单独改变语言、缩放，再同时改变。记录星期顺序、逻辑内边距、月份导航、焦点、溢出、命中范围与语义标签次序。 <a id="case-z47"></a> |
| Z48 | `light → dark` · 等待 `en → ar` | 固定选中日期。核对颜色、选中及禁用标志、提示、恢复滚动、语义和后续动作。另记应用状态变化。 <a id="case-z48"></a> |

## 独立源码检查

链接的 28 个文件包括固定的本地化包测试，以及所选框架应用、RTL、日期、时间和区域文件。Dart 语法分析找到无接收者的直接 `test` 调用 18 处、`testWidgets` 调用 736 处。文件统计包含相邻测试。循环、分组、跳过与辅助调用使其不能等同实际运行案例数。

| 文件 | `test` | `testWidgets` |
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
