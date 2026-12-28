[English](../en/flutter-use-scenarios.md) | 简体中文 | [한국어](../ko/flutter-use-scenarios.md)

# Flutter 使用方验证场景

[引用分类](flutter-consumers.md) · [字段路径](flutter-field-review.md) · [分派](flutter-dispatch.md) · [官方场景](flutter-sample-uses.md) · [不确定性](flutter-use-gaps.md)

以下为建议对照。每对保留解析声明、接收实例、分支、初始树、状态写入、结果帧和独立比较。一次改变一个输入。除行内指定变化外固定约束、主题、输入顺序、区域、字体、缩放和帧时间。原始帧缺失时保留未验证。仅断言拒绝需另查发布模式。

## 标识与分派

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| UC01 | [`Offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L118) · 两次使用相同坐标，再仅改变第二坐标。 | 即使短名相同也分开位置形参、实际字段和取值器。声明计一次。 <a id="case-uc01"></a> |
| UC02 | [`BaselineOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985) · 比较无基线与零基线。 | 主构造、表示字段和类型可能共享偏移。拒绝仅凭偏移连接。转换后仍保留缺失。 <a id="case-uc02"></a> |
| UC03 | [`Text.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5907) · 在稳定父级下更换控件并提升文字缩放。 | 检查元素上的实际控件、行数和边界。仅类型兼容的槽位不能标识出现位置。 <a id="case-uc03"></a> |
| UC04 | [`Checkbox.createState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/checkbox.dart#L410) · 切换选择，重建，再替换键。 | 分开跟踪[元素构造](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5920)、状态标识和选中标记。创建与构建次数可不同。 <a id="case-uc04"></a> |
| UC05 | [`Tween.end`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L360) · 分别改变按钮不透明度和圆弧终点。 | 保留共享字段标识及替换后的类型。拒绝从该 `double` 接收者连到 `Offset` 设置器。 <a id="case-uc05"></a> |
| UC06 | [`ImageShader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5386) · 分开追踪显式基类调用和下一帧。 | `super` 调用不能证明存在调用重写的虚调用。另查资源释放。 <a id="case-uc06"></a> |

## 外观与几何

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| UC07 | [`AppBarThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L414) · 依次仅给 `color`、仅给 `backgroundColor`、同时给两者。 | 比较构造、[复制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L496)和[包装层](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L90)。记录调试冲突、存储值和栏填充色。 <a id="case-uc07"></a> |
| UC08 | [`NavigationRailDestination`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L1101) · 目的项指示器颜色和形状设为与导航栏及主题不同。 | 关闭和开启指示器，核查[导航栏优先级](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L484)与[传递](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L526)。目的项同名字段不能证明逐项覆盖。 <a id="case-uc08"></a> |
| UC09 | [`Stepper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1149) · 在两种方向下依次改变 `margin`、`contentPadding`。 | 核对[存储值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1173)、[垂直内容](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L797)及[水平内容](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L881)。每次变更后比较子项边界。 <a id="case-uc09"></a> |
| UC10 | [`CupertinoTextFormFieldRow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L192) · 改变内边距与前缀，再触发校验。 | 跟踪构造捕获值进入行。即使字段无直接读取也比较输入和错误矩形。 <a id="case-uc10"></a> |
| UC11 | [`CupertinoCheckbox`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/checkbox.dart#L419) · 仅改变已弃用的 `inactiveColor`，再按状态解析 `fillColor`。 | 区分控件字段、状态颜色和[绘制器赋值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/checkbox.dart#L468)。检查启用和禁用对比度。 <a id="case-uc11"></a> |
| UC12 | [`RenderAnimatedSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/animated_size.dart#L245) · 改变约束，再在相同约束下请求重新布局。 | 确认实际执行的[布局入口](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2816)及隐式调用。比较插值边界前逐帧记录。 <a id="case-uc12"></a> |

## 交互与语义

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| UC13 | [`GestureDetector`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1055) · 仅设 `onTapMove`，再加入点按回调。 | 检查识别器创建和[绑定的处理器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1070)。单靠[识别器方法](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap.dart#L778)不能确认控件收到回调。 <a id="case-uc13"></a> |
| UC14 | [`CupertinoTextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1604) · 聚焦输入框，在外部按下、移动、松开。失焦后重复。 | 比较 [Material 参数](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1723)和两种 Cupertino 构造器。按下与松开分别跟踪至[焦点检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5721)和默认操作。 <a id="case-uc14"></a> |
| UC15 | [`RawScrollbar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1023) · 按压延迟依次设为零和正值，立刻拖动。 | 检查[滑块识别器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L2183)及拖动开始时刻。单独测量[淡入淡出时间](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1477)。 <a id="case-uc15"></a> |
| UC16 | [`ButtonStyleButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L242) · 移除按压回调，保留长按，再同时移除。 | 每次核查启用、焦点资格、状态色和播报操作。已启用按钮也可能没有点击回调。 <a id="case-uc16"></a> |
| UC17 | [`ControlsDetails`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L604) · 把默认控件换为[示例构建器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/material/stepper/stepper.controls_builder.0.dart#L35)。 | 按下前检查两个回调的标识，记录各操作和重建后父级选中的步骤。 <a id="case-uc17"></a> |
| UC18 | [`SemanticsConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L6629) · 设置并清除按钮属性。合并语义后重复。 | 比较[标记复制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L3847)、节点标识和操作列表。没有设备观测则原生语音未验证。 <a id="case-uc18"></a> |

## 生命周期与阴性对照

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| UC19 | [`YearPicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388) · 仅改已弃用初始日期，再改选择。 | 比较新选择发出的年与月。另查其他日期控件的初始化。 <a id="case-uc19"></a> |
| UC20 | [`RestorationBucket`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L516) · 仅改 `debugOwner`，以固定恢复数据重启。 | 区分调试元数据、恢复值和可见状态。归因于恢复前对照数据变化。 <a id="case-uc20"></a> |
| UC21 | [`TwoDimensionalViewport`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L251) · 在两次构建间反转一轴并改变裁剪。 | 以[测试子类](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L148)为创建和[更新](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L168)的源码依据。检查可见子项和裁剪边缘命中。 <a id="case-uc21"></a> |
| UC22 | [`TextFormField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L223) · 返回校验错误，切换构建器，再重置。 | 比较捕获的构建器、错误控件、焦点和无障碍。仅存储[字段](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L586)无法预测结果。 <a id="case-uc22"></a> |
| UC23 | [`RenderParagraph.text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L423) · 依次写入相同内容、仅语义变化及更大的字体。 | 分别记录比较结果、失效和实际布局。设置器写入次数不能预测几何。 <a id="case-uc23"></a> |
| UC24 | [`Path.fillType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2921) · 对有重叠区域的轮廓使用不同填充规则。 | 比较路径值、命中测试、原始遮罩、转换概念与 GPUI 结果。无独立遮罩时像素未验证。 <a id="case-uc24"></a> |
