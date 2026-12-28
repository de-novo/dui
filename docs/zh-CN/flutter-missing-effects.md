[English](../en/flutter-missing-effects.md) | 简体中文 | [한국어](../ko/flutter-missing-effects.md)

# Flutter 缺少样式路径的实际效果

[23 个声明与源码统计](flutter-missing-paths.md) · [原有案例](flutter-style-gaps.md) · [转换](flutter-conversion.md) · [独立对照](flutter-evidence.md)

各节跟踪原有案例中效果最早可能丢失的环节。采用相同的 [Flutter `3.50.4` 和 dui `deaec1f8c` 输入](flutter-missing-paths.md)。数值为计算或建议的探测输入。实际帧、回调、原生传递和产品支持仍未验证。即使最终值相同也保留输入和消费方。


<a id="effect-h01"></a>

## [H01](flutter-style-gaps.md#case-h01) · 哪个绘制操作使用遮罩？

[`Paint.maskFilter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1575) 在 `null` 时清除，以 binary32 保存模糊标准差。[引擎](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/paint.cc#L194)检查绘制操作是否使用遮罩。[模糊工厂](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/display_list/effects/dl_mask_filter.h#L53)仅接受有限正数。用 `3` 对照 `normal`、`solid`、`outer` 和 `inner`。再试 `0`、`−1` 和 `1e-50`，末项在 binary32 中变成 `0`。可读到模糊描述时引擎仍可能没有遮罩。

[绘制验证路径](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/scripts/platforms/drawing.mjs#L153)委托给[图层处理](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/scripts/platforms/layer-filters.mjs#L114)，缺少标准差时变为 `0`，未知样式会报告。对照[外部遮罩命令](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/scripts/platforms/layer-filters.test.mjs#L129)、原版形状边界与半透明绘制。区分形状遮罩、图像滤镜与阴影。拒绝仅观测该属性的对照。

<a id="effect-h02"></a>

## [H02](flutter-style-gaps.md#case-h02) · 能否实际取得系统色？

[`SystemColor.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1703) 默认为 `null`。显式提供值可使该实例受支持。固定移动端库报告 `platformProvidesSystemColors = false`。直接读取[调色板条目](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1768)可能抛错。[`ThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L687) 的[请求默认值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L414)为假，在此条件下即使请求也[保持原样](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1829)。

测试中 58 次直接读取均在同一文件。检查[浅色](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/theme_data_test.dart#L586)与[深色](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/theme_data_test.dart#L792)的跳过条件。[登记表](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/rules/input/native-inputs/flutter.v1.json#L7418)列出调色板读取器。分别保留能力、区分大小写的颜色名、提供值和所选回退值。测试无值、显式透明与不透明，再测试不受支持的调色板读取。

<a id="effect-h03"></a>

## [H03](flutter-style-gaps.md#case-h03) · 光标露出时移动了什么？

比较 `scrollPadding` 省略、`0` 和非对称。每边默认 `20`。追踪 [Cupertino 表单行](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L232) → [字段](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1621)，以及[下拉](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L1317)、[搜索锚点](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1310) → [搜索栏](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1826)或[表单字段](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L284) → [Material 字段](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1737)。均到达 [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4613)。此调度路径要求渲染对象、有效选区与已连接的滚动控制器。

有控件时[手柄间距](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4633)可能增大底边。手柄高 `24`、锚点 Y 为 `8`、[最小值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/constants.dart#L19)为 `48` 时，手柄贡献 `24/2 − 8 + 48/2 = 28`。请求的 `20` 变成 `28`。对照折叠、反向选择与[无选择框](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4652)。分开记录请求矩形、内部滚动、祖先移动与布局内边距。

<a id="effect-h04"></a>

## [H04](flutter-style-gaps.md#case-h04) · 哪个前景色生效？

在 [Flutter 控件文件](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/rules/controls/flutter.v1.json#L69)中统计以 `/` 分隔的首段恰为 `$` 加完整角色名的字符串值。排除继承文件。四个名称也均在 [Android 主题样本](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/rules/controls/measured/flutter-theme.v1.json#L5)中。令牌引用只说明可能的消费方。仅改一个方案颜色，对照原版，再覆盖组件并验证优先级。

| 角色 | 引用 | 首次对照 |
| --- | --- | --- |
| [`onPrimary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filled_button.dart#L562) | 61 | 启用填充按钮的前景与按下叠层，分别有无局部样式。 |
| [`onSecondary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button.dart#L746) | 0 | [Material 2](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button.dart#L494) 的浮动操作按钮。此处 [Material 3](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button.dart#L809) 选择 `onPrimaryContainer`。默认色相同可能掩盖差异。 |
| [`onError`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/badge.dart#L504) | 2 | 有标签和无标签的徽章。将文字颜色与错误背景分开。 |
| [`onSurface`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/filled_button.dart#L551) | 212 | 禁用填充按钮背景不透明度 `0.12`，前景 `0.38`。保留原始透明通道与合成顺序。 |

<a id="effect-h05"></a>

## [H05](flutter-style-gaps.md#case-h05) · 是否进入了回退过渡？

`popGestureInProgress` 为真时，[共享](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L83)与[全屏](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L161)分支使用预测过渡。否则 `fallbackColor` 分别传给前向淡入和缩放过渡。无显式颜色时核查主题表面色。[淡入背景](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/page_transitions_theme.dart#L547)在次动画不运行时透明。[缩放过渡](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/page_transitions_theme.dart#L673)有独立进入背景。

固定表面色并设置不同的回退色。按相同时刻对照程序弹出、手势开始、取消与提交。将颜色绑定到过渡层和阶段。系统手势传递独立于[框架回调](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L253)核查。

<a id="effect-h06"></a>

## [H06](flutter-style-gaps.md#case-h06) · 键盘如何改变位置？

[`MediaQueryData.viewInsets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L312) 将物理单位转为逻辑单位。[Scaffold](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L3217) 推导两组边距。视图底部边距 `24` 且允许调整时，底部遮挡从 `0` 到 `300` 会使 `(minInsets.bottom, minViewPadding.bottom)` 从 `(0, 24)` 变为 `(300, 0)`。关闭调整时保持 `(0, 24)`。左右与顶部值单独检查。

高度 `844` 的脚手架内放置高 `56` 的[停靠按钮](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button_location.dart#L590)。假设调整量为零，无底栏、提示条与底部面板。开启调整后[内容底部](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L1087)为 `844 → 544`，安全边距为 `24 → 44`。对照中间值 `844 − 28 − 24 = 792` 与 `544 − 28 − 44 = 472`。[最终上限](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/floating_action_button_location.dart#L627)分别为 `764` 和 `744`。各状态取较小值，得到 `Y = 764 → 472`。

[上下文表](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/rules/input/native-surroundings.v1.json#L6)将 `viewInsets` 用作事实。[查找](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/adapters/native-map/surroundings.mjs#L91)时可从屏幕事实推导。[键盘规则](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/adapters/native-map/screen-insets.mjs#L34)生成[底部内边距](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/crates/dui-native-map/src/placement/viewport/insets.rs#L37)，[工具栏规则](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/adapters/native-map/toolbar-places.mjs#L21)读取底边值。按钮位置需独立核查。拒绝重复应用键盘偏移。

<a id="effect-h07"></a>

## [H07](flutter-style-gaps.md#case-h07) · 浮动光标能移到哪里？

[`floatingCursorAddedMargin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L326) 按左、上、右、下排列，默认为 `(4, 4, 4, 5)`。框 `120 × 48`、文字 `90 × 40`、行高 `20` 时，[边界](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L2456)为 `(−4, −4, 94, 25)`。零边距时为 `(0, 0, 90, 20)`。宽高取较小范围，底边再减首选行高。

追踪[起始与更新](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3881)。关闭原点重置且使用默认边距时，`(120, 50)` 被[限制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L2444)到 `(94, 25)`。启用原点重置，越界后反向。分别保留原始偏移、调整原点、限位偏移、选定文字位置、返回动画与光标绘制宽度。

<a id="effect-h08"></a>

## [H08](flutter-style-gaps.md#case-h08) · 根节点受哪个空间约束？

空 [`ViewConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L33) 在 DPR `1` 强制零尺寸。[`fromView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L40) 将物理约束除以设备比率得到逻辑约束。[布局](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L201)读取逻辑边界。[提交](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L360)时把逻辑尺寸[乘以比率并施加物理约束](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L97)。

DPR `3` 时，紧约束 `1080 × 2400` 变为 `360 × 800`。另对转换方法输入逻辑 `360 × 800` 和物理宽度上限 `1000`。高度不限时得到 `1000 × 2400`。记录两套约束、比率及根节点结果尺寸。仅凭第二项独立探测不能推断实际有效配置。

<a id="effect-h09"></a>

## [H09](flutter-style-gaps.md#case-h09) · 部分边距无穷时何时失败？

[`InteractiveViewer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L73) 和[构建器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L118)默认零边距。子级 `200 × 100`，边距 `(10, 20, 30, 40)` 时，[平移边界](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L526)为 `(−10, −20, 230, 140)`。记录变换后的视口与矩阵。边界扩张与子级布局、命中区域分开。

启用断言时，仅一边无穷会在[构造时](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L99)失败。仅左边与上边为正无穷会使两轴之和皆无穷，可通过此项。触发非零平移。[后续矩形断言](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L530)会拒绝部分无穷矩形。四边皆无穷时允许[无限平移](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L577)。发行行为另行验证。

<a id="effect-h10"></a>

## [H10](flutter-style-gaps.md#case-h10) · 引擎收到了哪条边的值？

在 Android 上对照 [API 29](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterView.java#L739) 和 [API 30 及以上](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterView.java#L764)。DPR `3` 时物理右边距 `12`、底边距 `36`。固定版本的[诊断字符串](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/renderer/FlutterRenderer.java#L1267)在底边标签处重复了右边值。[JNI 调用](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/renderer/FlutterRenderer.java#L1324)与[原生传递](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/platform_view_android_jni_impl.cc#L410)分别传递这两个值。拒绝仅用此诊断行作为依据。

[解码](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L241)将负边距限制为零。[MediaQuery](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L313) 在此应得逻辑右边 `4`、底边 `12`。记录[订阅者](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1887)和[变化通知](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2333)。此字段是环境事实。仅凭系统手势区域不能证明指针被拦截或应用添加了内边距。

<a id="effect-h11"></a>

## [H11](flutter-style-gaps.md#case-h11) · 圆角信息缺失还是直角？

[Android 默认值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/renderer/FlutterRenderer.java#L1427)使用[未设置标记](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L85) `−1`。[API 31 及以上](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterView.java#L848)可逐角供给半径，缺少的角记为 `0`。启用断言时，[解码](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L155)检查一致性。混合已设置与未设置可在此引发 `ArgumentError`。[未设置分支](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L175)返回 `null`。四个零则产生实际对象。

按左上、右上、右下、左下顺序，物理 `(8, 0, 12, 4)` 在 DPR `2` 下为逻辑 `(4, 0, 6, 2)`。[MediaQuery](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L360) 和 [dui 视图规则](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/rules/input/native-surroundings.v1.json#L383)的 [Rust 转换](https://github.com/de-novo/dui/blob/deaec1f8c12aed3aa6f305a480572b3bcb72a98e/crates/dui-native-map/src/flutter/defaults.rs#L279)均从物理半径开始。不得把一侧结果再传到另一侧。比较实际页面裁剪。缺失时[共享过渡](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L531)使用[插值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L375)，[全屏](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/predictive_back_page_transitions_builder.dart#L712)使用 `32`。显式零跳过两个回退分支。

<a id="effect-h12"></a>

## [H12](flutter-style-gaps.md#case-h12) · 诊断标签是否重绘？

[`SemanticsDebugger.labelStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/semantics_debugger.dart#L29) 默认黑色、字号 `10`、高度 `0.8`。[测试](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/semantics_debugger_test.dart#L515)检查绘制器的值。[绘制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/semantics_debugger.dart#L311)按语义节点裁剪并居中显示从左到右的标签。把诊断叠层与应用排版和无障碍语音分开。

固定所有者、代数及指针，仅更改样式。[重绘判定](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/semantics_debugger.dart#L217)比较这三项，未比较样式。检查[渲染对象](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L447)与实际像素，再分别改变指针或代数。其他原因仍可能触发重绘。关闭调试器后验证发布标签与操作。
