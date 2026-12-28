[English](../en/flutter-audit.md) | 简体中文 | [한국어](../ko/flutter-audit.md)

# Flutter 移动端分析

[按名称查找组件](flutter-widget-lookup.md) · [追踪输入](flutter-widget-counts.md) · [查询案例](flutter-widget-comparisons.md)

[剩余声明与新增引用核查](flutter-effect-checks.md) · [对照案例](flutter-effect-scenarios.md)

[移动平台选择](flutter-mobile-scope.md) · [自适应控件](flutter-adaptive.md) · [移动对比](flutter-adaptive-scenarios.md)

[项目案例](flutter-search.md) · [官方测试核查](flutter-search-tests.md) · [几何和颜色](flutter-search-layout.md) · [按钮映射](flutter-search-model.md) · [项目场景](flutter-search-scenarios.md)

[声明使用方](flutter-consumers.md) · [字段读取](flutter-field-uses.md) · [分派](flutter-dispatch.md) · [效果核查](flutter-use-gaps.md) · [使用方场景](flutter-use-scenarios.md)

[独立包变化](flutter-package-deltas.md) · [兼容主题](flutter-compatibility.md) · [表现型控件](flutter-expressive.md) · [控件影响](flutter-package-effects.md) · [包场景](flutter-package-scenarios.md)

[区域设置解析](flutter-locales.md)、[消息键](flutter-messages.md)、[格式数据](flutter-formats.md)、[选择器](flutter-calendars.md)和[区域设置场景](flutter-locale-scenarios.md)连接语言选择、文本、布局、语义和输入。

[交互跟踪](flutter-interaction.md)将移动指针、键盘和焦点判定关联到[场景](flutter-interaction-scenarios.md)。

[移动编辑](flutter-editing.md)通过[编辑场景](flutter-edit-scenarios.md)跟踪控制器、IME 连接、表单、选择和撤销。

[参数查询](flutter-arguments.md) · [枚举](flutter-enums.md) · [构造路径](flutter-construction.md) · [参数案例](flutter-argument-cases.md)

[移动边界](flutter-native-arguments.md) · [通道](flutter-channels.md) · [插件](flutter-plugins.md) · [平台视图](flutter-platform-views.md) · [纹理](flutter-textures.md) · [原生场景](flutter-native-scenarios.md)

[资源](flutter-assets.md) · [图片](flutter-images.md) · [字体](flutter-fonts.md) · [图标](flutter-icons.md) · [动画路径](flutter-animated-icons.md) · [着色器](flutter-shaders.md) · [Compass 数据](flutter-compass-assets.md) · [资源场景](flutter-resource-scenarios.md)

[元素身份](flutter-identity.md) · [状态归属](flutter-state-index.md) · [应用生命周期](flutter-lifecycle.md) · [恢复](flutter-restoration.md) · [恢复索引](flutter-restoration-index.md) · [U01–U36](flutter-lifecycle-scenarios.md)

[主题](flutter-themes.md) · [主题索引](flutter-theme-index.md) · [颜色与字体](flutter-palette.md) · [颜色名称](flutter-swatches.md) · [媒体](flutter-environment.md) · [文字缩放](flutter-scaling.md) · [环境场景](flutter-environment-scenarios.md)

[构造检查](flutter-checks.md) · [边界和异常案例](flutter-guard-cases.md) · [回调分析](flutter-callables.md) · [签名索引](flutter-signatures.md) · [回调场景](flutter-callback-scenarios.md)

[CLI 路由](flutter-routes.md) · [导航](flutter-navigation.md) · [Compass](flutter-compass.md) · [路由场景](flutter-route-scenarios.md)

[构建](flutter-builds.md) · [宿主限制](flutter-host.md) · [帧事实](flutter-observations.md) · [存档证据](flutter-host-evidence.md) · [宿主场景](flutter-host-scenarios.md)

[公共模型](flutter-model.md) · [转换](flutter-conversion.md) · [Rust 判定](flutter-migration.md) · [证据跟踪](flutter-traces.md)

[声明角色](flutter-roles.md) · [源码范围](flutter-areas.md) · [样式候选与缺失路径](flutter-style-gaps.md)

[绘制与资源](flutter-paint.md)和[动画](flutter-motion.md)覆盖 P01–P20 与 M01–M20。

[布局](flutter-layout.md) · [滚动](flutter-scroll.md) · [文本指标](flutter-text.md)

[无障碍契约](flutter-semantics.md) · [输入检查](flutter-input.md)

[组件目录](flutter-widget-catalog.md) · [控件以外的 371 个组件](flutter-widget-scenarios.md)

[绑定审计](flutter-bindings.md) · [状态与主题](flutter-state.md) · [转换检查](flutter-transitions.md)

[值域](flutter-values.md)和[边界用例](flutter-boundaries.md)涵盖省略、参数流、条件与失败。

[包与区域差异](flutter-packages.md)涵盖独立 UI 包和语言委托。

[声明复核](flutter-declarations.md)解析了全部矩阵路径并校正下文按源码拼写计数的结果。按调用名称，8,416 个构造参数没有直接接收路径。

[移动端场景](flutter-scenarios.md)是比对计划。本次分析未运行应用。[资格评估](roadmap.md#release-gate)尚未完成。

## 复现快照

按 [6dd2b414b](https://github.com/de-novo/dui/tree/6dd2b414bf0272cd2ef32cde6dbe7e5d4cd81f2a) 的[清单指南](platform-inventory.md)和[固定版本](../../scripts/platforms/reference/pins.json)操作。SDK 文件只保留在本地。

- [Flutter 3.50.4](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib) · 695 Dart
- [dart:ui](https://storage.googleapis.com/flutter_infra_release/flutter/9cd60c2018612c4602571f959abc20236181c996/sky_engine.zip) · 19 Dart
- Dart 3.14.4 · analyzer 14.8.0 · [flutter.dart](../../scripts/platforms/reference/flutter.dart)
- `flutter-sdk.jsonl` SHA-256 `7409e3fd3364680afad1df3777be4add59d7bb9a31996489d27ced0a05e4f926`

摘要一致。先按源标识再按路径统计。字段和构造参数可以共用路径。为复现而保留了 80 条网页记录。其余 47,584 条含共享和桌面 API。移动端公共 API 的总范围尚未确认。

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

23,623 个调用参数中有 10,130 个必填、3,130 个显式默认值、2,059 个无本地默认值的父类转发参数和 8,304 个其他可选参数。读取器记录了 1,734 个字面默认值，其余 1,396 个表达式需查看原文。224 个枚举及其 910 个值与常量分开统计。

## 追踪路径

取[矩阵](../../rules/support-matrix.v1.json)中 `modelProperties[].sourceInputs` 与 `inputConverters.native` 的 Flutter 键并集，去掉 `Flutter/` 后精确匹配。3,740 条路径中 3,660 条匹配参数以外的声明，51 条仅匹配参数，29 条需要检查其他所有者或扩展。继承须单独确认。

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

12,968 个构造参数中 3,016 个按所有者和名称匹配目标，886 个记录了原因，366 个有其他登记，8,700 个没有直接路径。`Semantics.new` 的 84 个参数均转发给父类。样式表未涵盖的行为和辅助功能另行检查。`completeStyleCount` 保持 null。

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
