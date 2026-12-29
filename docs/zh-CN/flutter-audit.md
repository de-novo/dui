[English](../en/flutter-audit.md) | 简体中文 | [한국어](../ko/flutter-audit.md)

# Flutter 移动端分析

**Flutter 默认保持静态发现。** 官方组件测试宿主无需移动设备即可挂载选定的 Dart 代码。标准进程的隔离与资源限制仍待核查。当前 CLI 发现声明的路由。真实应用从 Flutter 到 GPUI 的对照尚未验证。

[下一版决策](flutter-next.md) · [组件查询](flutter-widget-lookup.md) · [场景索引](flutter-scenario-index.md) · [全部主题](flutter-topics.md)

[首屏与下一操作](flutter-next.md#first-screen) · [参数查询](flutter-widget-roles.md#lookup) · [其他属性来源](flutter-paint-evidence.md#other-starts) · [保存与恢复](flutter-replay-saves.md)

## 选择起点

| 问题 | 从这里开始 |
| --- | --- |
| 组件实际使用哪个值？ | [名称与构造](flutter-widget-lookup.md) → [参数](flutter-arguments.md) → [条件](flutter-checks.md) → [使用者](flutter-consumers.md) → [回读](flutter-accessors.md) |
| Android 与 iOS 有何差异？ | [平台选择](flutter-mobile-scope.md) · [自适应控件](flutter-adaptive.md) · [输入](flutter-interaction.md) · [语义](flutter-semantics.md) · [原生调用](flutter-channels.md) |
| 能否观测原版？ | [构建产物](flutter-builds.md) · [官方宿主](flutter-host.md) · [帧事实](flutter-observations.md) · [既有证据](flutter-host-evidence.md) |
| dui 能保留与绘制什么？ | [模型目标](flutter-model.md) · [转换](flutter-conversion.md) · [Rust 与 CLI](flutter-migration.md) · [四条追踪](flutter-traces.md) |
| 先验证哪个页面？ | [Compass 搜索](flutter-search.md) · [预期布局与颜色](flutter-search-layout.md) · [重放](flutter-search-scenarios.md) · [对照记录](flutter-evidence.md) |

## 调查确认的范围

[dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3) 的 [UI 索引](flutter-widget-roles.md#lookup)核对了所查组件和辅助类型的全部 697 个入口与 7,526 个位置。另见[补充对照](flutter-scenario-index.md#supplements)。实际项目适用性、未登记输入、运行值、独立帧及[整个平台判定](https://github.com/de-novo/dui/issues/2048)仍待确认。本次核查未运行 Flutter 应用、移动构建或组件测试。

| 单位 | 发现 | 限制 |
| --- | --- | --- |
| [SDK 标识](flutter-roles.md) | 共 47,664 条。[所选移动入口](flutter-mobile-scope.md)到达 699 个文件中的 47,463 条。 | 导入无法证明分支执行。清单仍有 20,698 条 `unclassified`。在[补充核查](flutter-effect-checks.md)中追踪未决问题。 |
| [组件所有者](flutter-widget-counts.md) | 导出具体类型 544 个，公开构造 689 个，输入位置 7,468 个。 | 另计 7 个控件所有者。分别检查能否公开构造及移动支持。 |
| [样式候选](flutter-style-gaps.md) · [路径审查](flutter-missing-paths.md) | 选取 1,672 个声明。公开候选 1,666 个中有 23 个缺少精确路径。 | 此选择规则外的输入仍未决。`completeStyleCount` 保持为空。 |
| [样式接收路径](flutter-declarations.md) | 3,740 种拼写解析到 3,678 个源码目标。905 条有未转换原因。 | 保留共同标识、取值与设值差异、上下文及单位。 |
| [样例证据](flutter-fixtures.md) · [例外](flutter-fixture-joins.md) | 905 条中有 393 条在同一案例中同时有标签和输入写法，81 条部分匹配，431 条需要另寻起点。 | 跟踪接收者和最终值。只改一个条件，与对照组比较。 |
| [样本值](flutter-sample-values.md) · [别名类型](flutter-alias-types.md) | 520 个样式行中有九行需要明确的数值或枚举对照。2,251 个别名中有 172 个移除空值后仍无子类型关系。 | 先解析实际成员值，检查[原始行](flutter-sample-index.md)后再重放。 |
| [模型属性](flutter-model.md) | 共 200 个目标。既有 Flutter 对照与 30 个重合，其中 27 个有正向证据。 | 不同样本与渲染器结果无法证明当前 CLI 已验证。 |
| [对照计划](flutter-scenario-index.md) | 31 组共 849 个不同 ID。 | [平台验证](https://github.com/de-novo/dui/issues/2048)仍需核实适用性、组合及结果。 |

## 复现快照

按 [6dd2b414b](https://github.com/de-novo/dui/tree/6dd2b414bf0272cd2ef32cde6dbe7e5d4cd81f2a) 的[清单指南](platform-inventory.md)和[固定版本](../../scripts/platforms/reference/pins.json)操作。SDK 文件只保留在本地。

- [Flutter 3.50.4](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib) · 695 Dart
- [dart:ui](https://storage.googleapis.com/flutter_infra_release/flutter/9cd60c2018612c4602571f959abc20236181c996/sky_engine.zip) · 19 Dart
- Dart 3.14.4 · analyzer 14.8.0 · [flutter.dart](../../scripts/platforms/reference/flutter.dart)
- `flutter-sdk.jsonl` SHA-256 `7409e3fd3364680afad1df3777be4add59d7bb9a31996489d27ced0a05e4f926`

摘要一致。保留原标识以复核此表。其中含 `web` 库的 80 条记录。仅减去这 80 条还剩 47,584 条，包括共用、桌面及未选中的替代项。移动源码对照使用[入口并集](flutter-mobile-scope.md)。两种数量均无法确定公开移动接口总数。

| 库 | 声明 | 构造函数 | 参数 | 显式默认值 | 矩阵路径 |
|---|---|---|---|---|---|
| animation | 445 | 46 | 181 | 24 | 5 |
| cupertino | 3538 | 101 | 1312 | 317 | 253 |
| dart:ui | 1910 | 136 | 1026 | 165 | 140 |
| dart_plugin_registrant | 1 | 0 | 0 | 0 | 0 |
| foundation | 853 | 68 | 497 | 90 | 7 |
| gestures | 1307 | 85 | 771 | 90 | 13 |
| material | 19778 | 423 | 8250 | 831 | 2073 |
| painting | 1752 | 132 | 1400 | 212 | 183 |
| physics | 114 | 12 | 70 | 13 | 1 |
| rendering | 3435 | 208 | 2223 | 261 | 312 |
| scheduler | 105 | 4 | 42 | 6 | 0 |
| semantics | 697 | 21 | 213 | 14 | 0 |
| services | 2434 | 102 | 738 | 92 | 29 |
| widget_previews | 59 | 6 | 19 | 2 | 0 |
| widgets | 11156 | 787 | 6856 | 1013 | 724 |

全量快照的 47,664 个标识对应 37,785 条路径。2,132 个构造函数有 12,968 个参数，其中 570 个名称以下划线开头。其余 12,398 个已有参数记录，只计一次。

23,623 个可调用位置中，10,130 个必需，3,130 个声明默认值，2,059 个无本地默认式并转发给父类形参，其余 8,304 个可选。最初采集器记录了 1,734 个字面默认值。用[解析表](flutter-arguments.md)检查所有位置，包括其余 1,396 个表达式。[枚举表](flutter-enums.md)将 224 个所有者及 910 个公开拼写值与私有哨兵分开。

## 追踪路径

合并[矩阵](../../rules/support-matrix.v1.json)中 `modelProperties[].sourceInputs` 与 `inputConverters.native` 的 Flutter 键。移除 `Flutter/` 后精确匹配。首次拼写对照得到参数以外的匹配 3,660 个、仅参数匹配 51 个、需要其他所有者或扩展的 29 个。[解析对照](flutter-declarations.md)已确认全部 3,740 个接收拼写对应的源码目标。

同一批路径分为已连接 2,568 条、组合 218 条、无写入 49 条、未转换 905 条。2,251 个别名与这些类别重叠。单独追踪 200 个不同目标。

| 原因 | 路径 | 检查对象 |
|---|---|---|
| surroundings | 291 | 继承环境 |
| not-visual | 275 | 事件、焦点和语义 |
| element | 131 | 树和生命周期 |
| component | 120 | 部件和组合 |
| context | 87 | 单位和前提 |
| resource | 1 | `RenderImage.image` |

比较 `TextField.cursorWidth` 省略及 6、10 逻辑像素。[宿主记录](../../.github/pr-evidence/flutter-caret-proof/README.md)中省略时为 2。追踪同部件同状态的 `caretWidth`。保留 `CircularProgressIndicator` 和 `LinearProgressIndicator` 的 `color`、`valueColor` 四条接收路径，两个字段均声明于 `ProgressIndicator`。动画当前值可优先于静态颜色。

按原源码拼写对照[构造参数 12,968 个位置](flutter-declarations.md)，有目标 3,016 个、未转换原因 886 个、其他登记 366 个、无路径 8,700 个。下次对照采用调用侧名称。修正 539 个具名形参后依次为 3,122、1,052、378 和 **8,416**。同名仍须核查[字段与使用者](flutter-field-uses.md)。`Semantics.new` 的 84 个参数都转发到父类。单独核查[操作与无障碍](flutter-semantics.md)。

## 移动端默认值和边界

链接指向固定版本框架。断言仅作为调试检查。发布构建行为、主题解析值和原生辅助功能须独立观测。

| 原文 | 规则和边界 |
|---|---|
| [Opacity](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart) | 必填 0…1。为 0 时仍可响应点击。单独核对语义。 |
| [Visibility](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart) | 保留大小需要保留动画和状态。保留焦点需要保留状态。单独检查隐藏时的焦点。 |
| [Positioned](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart) | 左、右、宽最多指定 2 项。纵轴同理。 |
| [Container](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/container.dart) | 颜色和装饰不能同时指定。裁剪需要装饰。 |
| [InteractiveViewer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart) | 默认 0.8…2.5。最小值须为有限正数，最大值不得更小。 |
| [ToggleableStateMixin](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/toggleable.dart) | 父级接受每次更改时三态提议值为 false → true → null → false。 |
| [SegmentedButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/segmented_button.dart) | 至少 1 个分段。默认不允许多选和空选。 |
| [RangeSlider](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart) | 默认 0…1。两端须在范围内且非递减。分段数省略或为正。 |
| [TextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart) | 启用状态依次取控件、装饰、true。遮蔽文本只允许 1 行。只读默认 false。 |
| [DropdownButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart) | 列表非空且选中值非 null 时必须恰有 1 个匹配项。 |
| [CupertinoDatePicker](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart) | 分钟间隔须为 60 的正因数，初始分钟须对齐。比较 15 和 7。 |
| [NavigationBar](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_bar.dart) | 至少 2 个目标。索引从 0 开始且小于长度。 |
| [showDialog](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart) | 默认点击遮罩关闭。对比下方 Cupertino 默认值。 |
| [showCupertinoDialog](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart) | 默认点击遮罩不关闭。单独检查显式覆盖和返回。 |
| [AndroidView / UiKitView](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart) | 创建参数需要编解码器。记录视图类型、手势归属和边界。未观测的原生子项保持未知。 |

宿主比对时分别记录控件、元素、布局、绘制、命中和语义。控件测试可覆盖选定场景。实际应用入口、系统键盘、嵌入式原生视图和沙箱限制仍未确认。参见[宿主评估](https://github.com/de-novo/dui/issues/1495)和[集成](https://github.com/de-novo/dui/issues/2038)。
