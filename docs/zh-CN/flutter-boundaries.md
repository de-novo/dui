[English](../en/flutter-boundaries.md) | 简体中文 | [한국어](../ko/flutter-boundaries.md)

# Flutter 边界用例

使用[固定 SDK 与值域](flutter-values.md)。下列为建议对照，未运行测试、应用或宿主。每行从最小有效配置开始，固定未提及的输入，每次只违反一个条件。分开记录源码查找、构造、构建、布局、绘制、语义输出和事件。

- `A` · 调试断言。在目标模式复测有效邻值。通过断言不保证结果可用。
- `E` · 断言外显式抛出。检查实际分支与异常类型。
- `R` · 解析或后续使用。观察值何时生效。缺少观测时保持未确认。

## 状态与编辑

| ID | 依据 | 输入 | 判断依据 |
| --- | --- | --- | --- |
| V01 · A + R | [`Slider`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L170) | `min = max = value = 1`, `onChanged` | 相等边界通过范围检查。变更处理需要非空区间。分测回调、禁用样式和语义。 <a id="case-v01"></a> |
| V02 · A | [`RangeSlider`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L154) | `0…1`, `[0,1] / [1,0]`, `divisions = null / 0 / 1` | 端点有序且位于区间内。指定的分段数必须为正。 <a id="case-v02"></a> |
| V03 · A + R | [`LinearProgressIndicator`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L418) | `null / −0.1 / 0 / 1 / 1.1` | null 选择不确定进度。有效数值限制在 0…1。值与控制器不可同时指定。显式最小高度须为正。 <a id="case-v03"></a> |
| V04 · A | [`SegmentedButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/segmented_button.dart#L134) | `segments = 0 / 1 / 2`, `selected = ∅ / {a} / {a,b}` | 至少需要一项。分别检查空选和多选许可。集合非空无法证明标识匹配。 <a id="case-v04"></a> |
| V05 · A | [`DropdownButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L988) | `items = [] / [a] / [b] / [a,a]`, `value = a` | 非空列表且值非 null 时须恰好匹配 1 项。另测空列表分支。 <a id="case-v05"></a> |
| V06 · A | [`TextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L249) | `minLines / maxLines = 1 / 1, 2 / 1, null / null` | 提供的行数须为正且有序。扩展要求两者均为 null。遮蔽输入要求最多 1 行。 <a id="case-v06"></a> |
| V07 · A + R | [`TextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L249) | `obscuringCharacter`, `maxLength = null / −1 / 0 / 1` | 遮蔽字符检查计 1 个 UTF-16 代码单元。对照补充平面字符和组合序列。无限长度标记与 0 及省略不同。 <a id="case-v07"></a> |
| V08 · A | [`InputDecoration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L2783) | `label / hint / helper / prefix / suffix / error` | 每个槽对照仅组件、仅文本、均无和均有。同一对组件和文本不可同时提供。 <a id="case-v08"></a> |
| V09 · A | [`ListTile`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L391) | `isThreeLine = true`, `subtitle = null / Widget` | 三行布局需要副标题。放大文字复测裁切。 <a id="case-v09"></a> |
| V10 · A | [`CupertinoTimerPicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L2199) | `−1 s / 0 / 23:59:59 / 24 h`, `1 / 7 / 15` | 起始值不低于 0 且小于一天。两个间隔均须为 60 的正因数，初始分、秒分别与其对齐。 <a id="case-v10"></a> |
| V11 · A | [`DatePickerDialog`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker.dart#L312) | `first = last`, `initial = null / first / first + 1d` | 按日归一化边界。独立检查拒绝初始日期的谓词。 <a id="case-v11"></a> |
| V12 · A | [`TabController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tab_controller.dart#L110) | `length = 0 / 1 / 2`, `initialIndex = −1 / 0 / length` | 索引非负。长度非 0 时才检查上界。另查后续标签使用。 <a id="case-v12"></a> |

## 布局、滚动与合成

| ID | 依据 | 输入 | 判断依据 |
| --- | --- | --- | --- |
| V13 · A + R | [`Positioned`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4927) | `left / right / width`, `top / bottom / height` | 每轴先给任意 2 项，再给全部 3 项。后者违反定位约束。检查最近的堆栈和父数据。 <a id="case-v13"></a> |
| V14 · A | [`Container`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/container.dart#L255) | `color + decoration`, `clipBehavior ≠ none` | 颜色与装饰冲突。裁切需要装饰。内外边距不能为负。 <a id="case-v14"></a> |
| V15 · A + R | [`FractionallySizedBox`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3273) | `null / −0.1 / 0 / 1 / 1.5` | 提供的比例须非负，可以大于 1。分别检查约束、溢出与裁切。 <a id="case-v15"></a> |
| V16 · A | [`SliverGridDelegateWithFixedCrossAxisCount`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L353) | `crossAxisCount = 0 / 1 / 2`, `childAspectRatio = 0 / 1` | 数量与比例须为正。间距和显式主轴尺寸为 0 可通过本地下界检查。 <a id="case-v16"></a> |
| V17 · A + R | [`Table`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/table.dart#L120) | `baseline`, `[2,2] / [2,1]` | 基线对齐需要基线。分测各行长度不同和行键重复。比较尺寸前检查调试失败。 <a id="case-v17"></a> |
| V18 · A | [`WidgetSpan`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L81) | `baseline / aboveBaseline / belowBaseline / middle` | 前 3 种对齐需要基线。改变文字缩放后对照基线上下高度。 <a id="case-v18"></a> |
| V19 · A + R | [`ListView.builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1409) | `itemExtent / prototypeItem / itemExtentBuilder` | 至多选择 1 种尺寸策略。测试空列表、负数量和超过有限项目数的语义项目数。记录请求的索引。 <a id="case-v19"></a> |
| V20 · A | [`ListView.separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1528) | `findItemIndexCallback / findChildIndexCallback` | 分别提供再同时提供。不可同时指定。重排后分开追踪分隔位置和项目键。 <a id="case-v20"></a> |
| V21 · A + R | [`ScrollView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L107) | `anchor = −0.1 / 0 / 1 / 1.1` | 通过具体子类检查闭区间 0…1。控制器与显式 primary 冲突。收缩包裹与中心键冲突。 <a id="case-v21"></a> |
| V22 · A | [`PageView.builder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L751) | `scrollCacheExtent`, `allowImplicitScrolling` | 指定缓存范围时，范围为正的判断须与标记相同。每个标记下测试 0 和正值。 <a id="case-v22"></a> |
| V23 · A + R | [`DraggableScrollableSheet`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart#L306) | `min / initial / max = 0 / 0.5 / 1` | 尺寸在 0…1 内有序。检查吸附时长为正、边界拖动及向可滚动子项移交。 <a id="case-v23"></a> |
| V24 · A + R | [`InteractiveViewer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L69) | `minScale = 0 / 0.8 / ∞`, `maxScale = 0.7 / 2.5 / ∞` | 最小值须为有限正数。最大值可为无穷但不得小于最小值。另测有限和无限边距混用。 <a id="case-v24"></a> |

## 交互、无障碍与原生子项

| ID | 依据 | 输入 | 判断依据 |
| --- | --- | --- | --- |
| V25 · A + R | [`Visibility`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L246) | `visible = false` | 保留语义或交互需要保留尺寸。尺寸依赖动画，动画依赖状态，焦点能力也依赖状态。逐一检查。 <a id="case-v25"></a> |
| V26 · A + R | [`Opacity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L346) | `−0.1 / 0 / 0.5 / 1 / 1.1` | 超出 0…1 时本地检查失败。在 0 时比较增删指针阻挡后的绘制、命中、语义和焦点。 <a id="case-v26"></a> |
| V27 · A + R | [`GestureDetector`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L238) | `pan + scale`, `pan + vertical + horizontal` | 使用开始回调。两种组合都在调试检查中冲突。单轴和嵌套滚动取消另测。 <a id="case-v27"></a> |
| V28 · A | [`Dismissible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L102) | `secondaryBackground` | 次背景依赖主背景。双向滑动并拒绝一次确认。 <a id="case-v28"></a> |
| V29 · A | [`SemanticsProperties`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1721) | `label / value / hint` | 分别对照纯文本、带属性文本和冲突组合。语义值可能与显示文本不同。 <a id="case-v29"></a> |
| V30 · A | [`SemanticsData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1105) | `textDirection = null / ltr / rtl` | 依次提供非空标签、值、提示或工具提示。须有方向。树顺序与字形顺序分开检查。 <a id="case-v30"></a> |
| V31 · A | [`SemanticsHintOverrides`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1663) | `onTapHint / onLongPressHint` | 比较 null、空文本和非空提示。空文本不通过本地检查。语音反馈需设备证据。 <a id="case-v31"></a> |
| V32 · A | [`AndroidMotionEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L455) | `pointerCount = 2` | 分别将坐标和属性列表设为 1、2、3 项。两者长度都须等于指针数。 <a id="case-v32"></a> |
| V33 · A + R | [`AndroidView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L76) | `creationParams / creationParamsCodec` | 提供参数时需要编解码器。用 `UiKitView` 重复。将子项矩形与原生指针分发和无障碍区分。 <a id="case-v33"></a> |

## 绘制与时间

| ID | 依据 | 输入 | 判断依据 |
| --- | --- | --- | --- |
| V34 · A + R | [`BorderSide`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/borders.dart#L69) | `width = −1 / 0 / 1` | 宽度须非负。实线样式下 0 表示发丝线。多种像素比下与无边框对照。 <a id="case-v34"></a> |
| V35 · A | [`LinearBorderEdge`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/linear_border.dart#L38) | `size = −0.1 / 0 / 0.5 / 1 / 1.1` | 取闭区间 0…1。对照局部边线的对齐与两端裁切。 <a id="case-v35"></a> |
| V36 · A | [`BoxDecoration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_decoration.dart#L93) | `backgroundBlendMode` | 混合模式需要颜色或渐变。对照仅有图像和分别增加这两项的情况。 <a id="case-v36"></a> |
| V37 · E | [`ImageFilter.matrix`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4391) | `15 / 16 / 17` | 矩阵长度不为 16 时抛出 `ArgumentError`。有效输入另查变换顺序和采样。 <a id="case-v37"></a> |
| V38 · A + E | [`Vertices.raw`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6725) | `positions.length = 5 / 6` | 位置数量为奇数触发 `ArgumentError`。坐标为 6 时，如提供颜色和纹理坐标则分别为 3 个与 6 个。无效索引在启用断言时单测。 <a id="case-v38"></a> |
| V39 · A + E | [`ThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L265) | `colorSchemeSeed / colorScheme / primaryColor` | 调试时种子与显式配色、主色或色板冲突。另行传入非 null 且不接受的应用栏主题类型将抛出 `ArgumentError`。 <a id="case-v39"></a> |
| V40 · A | [`TweenSequence`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween_sequence.dart#L53) | `[] / [1] / [1,3]` | 项目非空且总权重为正。每项也检查自身权重为正。对照归一化时间 0.25 前后。 <a id="case-v40"></a> |
| V41 · R | [`Interval`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L176) | `begin / end = 0 / 1, 0.5 / 0.5, 0.8 / 0.2` | 变换时调试检查 0…1 范围及顺序。在时间轴内部取样，包含端点相同的情况。仅构造会遗漏此条件。 <a id="case-v41"></a> |
| V42 · A | [`SpringDescription.withDurationAndBounce`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/spring_simulation.dart#L70) | `0 / 999 / 1,000 µs` | 整数毫秒数必须为正。小于 1 毫秒的正时长也无法通过检查。 <a id="case-v42"></a> |
| V43 · A | [`DrivenScrollActivity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L696) | `0 / 999 / 1,000 µs` | 与上一例对照。这里要求时长本身为正。记录取消、最终偏移及后续惯性运动。 <a id="case-v43"></a> |

## 记录结果

每个输入与省略或有效邻值配对。检查 dui 前记录独立预期观测。若差异仅涉及原生子项、外部字体、真实键盘、异步回调或无障碍服务，对应部分保持未确认。接受与拒绝的变更见[关联流程](flutter-scenarios.md)。
