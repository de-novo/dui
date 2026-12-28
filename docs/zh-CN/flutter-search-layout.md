[English](../en/flutter-search-layout.md) | 简体中文 | [한국어](../ko/flutter-search-layout.md)

# Flutter 项目案例 · 搜索几何与颜色

[项目输入](flutter-search.md) · [模型比较](flutter-search-model.md) · [重放](flutter-search-scenarios.md)

以下为源码推导预期。仅本次计算固定 [Compass](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml#L24) `a5bccd247`、Flutter `3.50.4` 和独立 [Material 包](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/filled_button.dart#L90) `1.5.0`。使用 Android 或 iOS、标准密度、普通对比、无粗体覆盖、LTR、英语和稳定主题。先核对应用真实锁文件。栅格化前保留逻辑像素。

## 按钮的位置

在有限[主体](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/scaffold.dart#L1139)中放入[完整表单](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_screen.dart#L35)。以下主体宽度与[媒体宽度](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/dimens.dart#L39)均等于 `W`。`H` 为脚手架处理边衬后的可用高度。`T` 为[页头安全区](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/safe_area.dart#L124)增加的顶部空间。假定水平边衬为零、列占满宽度且无额外继承内边距。任一条件变化时重新计算。

| 项 | 推导 |
| --- | --- |
| `X` · `V` | 仅 `600 < W < 840` 时横纵屏幕内边距为 [100 和 64](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/dimens.dart#L62)。含两端在内的其他宽度用 [20 和 24](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/dimens.dart#L11)。[提交上方](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L54)固定为 24。 |
| `T + V + 64 + 24` | [页头](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_screen.dart#L39)把[搜索框](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/search_bar.dart#L33)与[高度 40 的控件](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/home_button.dart#L21)置于同一行。取较高者。 |
| `140 + 88 + 88` | [大洲](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L30)在加载和失败时高度仍固定。[日期](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_date.dart#L39)及[人数](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_guests.dart#L32)各占 `24 + 64`。 |
| `24 + 52 + V` | [子项](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_submit.dart#L61)请求高度 52。在按钮垂直内边距为零时超过[最小高度 40](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L89)和[最小命中框 48](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/constants.dart#L27)。分别核查[视觉约束](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L479)、[外框](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L702)及[命中行为](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L742)。 |
| `F = T + 480 + 2V` | 固定高度之和。[空余间隔](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1250)为 `max(0, H − F)`，[溢出](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1329)为 `max(0, F − H)`。即便按钮可见，正溢出也表示整体未放下。 |
| `(X, Y, B, 52)` | 相对于主体的提交框。[横向拉伸](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L873)得到 `B = W − 2X`。顶部 `Y = max(H, F) − V − 52`。像素取整前应用[列](https://api.flutter.dev/flutter/widgets/Column-class.html)及[约束规则](https://docs.flutter.dev/ui/layout/constraints)。 |

| W | H | T | X | V | B | F | 空余间隔 | 溢出 | Y |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 390 | 844 | 0 | 20 | 24 | 350 | 528 | 316 | 0 | 768 |
| 390 | 844 | 47 | 20 | 24 | 350 | 575 | 269 | 0 | 768 |
| 600 | 844 | 0 | 20 | 24 | 560 | 528 | 316 | 0 | 768 |
| 601 | 844 | 0 | 100 | 64 | 401 | 608 | 236 | 0 | 728 |
| 839 | 844 | 0 | 100 | 64 | 639 | 608 | 236 | 0 | 728 |
| 840 | 844 | 0 | 20 | 24 | 800 | 528 | 316 | 0 | 768 |
| 1200 | 800 | 0 | 20 | 24 | 1160 | 528 | 272 | 0 | 724 |
| 390 | 529 | 0 | 20 | 24 | 350 | 528 | 1 | 0 | 453 |
| 390 | 528 | 0 | 20 | 24 | 350 | 528 | 0 | 0 | 452 |
| 390 | 527 | 0 | 20 | 24 | 350 | 528 | 0 | 1 | 452 |
| 390 | 480 | 0 | 20 | 24 | 350 | 528 | 0 | 48 | 452 |
| 601 | 608 | 0 | 100 | 64 | 401 | 608 | 0 | 0 | 492 |
| 601 | 607 | 0 | 100 | 64 | 401 | 608 | 0 | 1 | 492 |

## 文字缩放改变可用宽度

[Compass](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L27)设置 `labelLarge` 为字号 18、字重 400。检查[合并](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L618)及[本地化几何](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L1867)。普通[按钮](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/filled_button.dart#L103)采用[生成的内边距](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L84)。在此 [Material 3 默认值](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L492)下，令 `s = textScaler.scale(18)`、`r = s / 14`。[单侧内边距](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/filled_button.dart#L492)在比率 1、2、3 处按 24、12、6 [插值](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L306)，范围外保持常数。[标准密度](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L3376)下纵向内边距为零。

| `s` | `r` | 单侧 | `B = 350` 内部宽度 |
| --- | --- | --- | --- |
| 12 | 6/7 | 24 | 302 |
| 14 | 1 | 24 | 302 |
| 18 | 9/7 | 144/7 | 2162/7 |
| 27 | 27/14 | 90/7 | 2270/7 |
| 28 | 2 | 12 | 326 |
| 36 | 18/7 | 60/7 | 2330/7 |
| 42 | 3 | 6 | 338 |
| 54 | 27/7 | 6 | 338 |

每行是缩放函数在一个字号处的输出。恒等缩放时单侧为 `144/7`，约 20.57。[文本](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L753)另行使用实际缩放函数。记录原函数、14 和 18 处的输出、继承字体度量、行框、基线和裁剪。仅高度 52 的槽位不能确定字形是否放得下。DPR 从 1 改到 2 时固定应用尺寸。

## 静止与输入时的颜色

[系统主题选择](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main.dart#L34)跟随[亮度](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/app.dart#L1027)。在过渡端点分别采用[浅色](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/colors.dart#L19)和[深色](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/colors.dart#L31)。每个状态按控件样式、继承按钮样式和默认值顺序取首个非空[解析值](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L388)。此处没有局部按钮覆盖。[前景色](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/button_style_button.dart#L607)替换[继承文本样式](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/material.dart#L471)上的标签颜色。

| 状态 | `RRGGBBAA` | 浅色 | 深色 |
| --- | --- | --- | --- |
| [`enabled`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L31) | `primary` / `onPrimary` | `101010ff` / `fff7faff` | `fff7faff` / `101010ff` |
| [`disabled`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L28) | `onSurface` × 0.12 / [0.38](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L38) | `1010101f` / `10101061` | `ffffff1f` / `ffffff61` |
| [`pressed`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L46) | `onPrimary` × 0.10 | `fff7fa1a` | `1010101a` |
| [`hovered`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L49) | `onPrimary` × 0.08 | `fff7fa14` | `10101014` |
| [`focused`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L52) | `onPrimary` × 0.10 | `fff7fa1a` | `1010101a` |

前两行列出背景与前景。其余仅列叠加层，按解析顺序排列。[不透明度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L345)将透明度字节四舍五入。合成前值与像素分开。[高度效果](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L66)先检查禁用再检查按下，两者均为 0，悬停为 1，其余为 0。[形状](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/generated/filled_button_defaults_m3.g.dart#L121)为体育场形。输入值不能预测短暂的水波像素。记录[主题插值](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/app.dart#L1085)、[水波工厂](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/theme_data.dart#L508)、状态、裁剪和时刻。
