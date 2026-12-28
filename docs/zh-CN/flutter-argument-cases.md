[English](../en/flutter-argument-cases.md) | 简体中文 | [한국어](../ko/flutter-argument-cases.md)

# Flutter 声明场景

[参数索引](flutter-arguments.md) · [读写](flutter-argument-access.md) · [取值域](flutter-enums.md) · [构造函数查询](flutter-construction.md)

这些是 Flutter 3.50.4 的拟议检查。固定其他输入。保存所选库、类型、成员、参数顺序、源码范围、调用类型、目标类型与模式。在宿主测试前用官方分析器判断无效调用。无效调用不计入渲染分母。对有效输入沿独立路径比较观测值、回调、语义与输出。执行和渲染均未验证。

## 参数身份与省略

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| D01 | [`Offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L234) · 对 (3, 4) 取负并另试减去 (1, 2)。 | 区分零参数和单参数成员。比较 (−3, −4) 与 (2, 2)。 <a id="case-d01"></a> |
| D02 | [`CatmullRomSpline`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L745) · 从其他库传入 `startHandle`，再试 `_startHandle`。 | 只接受公开标签。将私有字段保留为目标。 <a id="case-d02"></a> |
| D03 | [`CupertinoPageRoute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L310) · 省略 `fullscreenDialog`，再设为 false 和 true。 | 省略时取 [`PageRoute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L30) 的 false。另记显式 false。检查选中的转场和返回行为。 <a id="case-d03"></a> |
| D04 | [`AlertDialog.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L508) · 比较省略 `insetPadding`、传入 0 边距和显式空值。 | 仅前两种有效。先检查平台分支，再把几何结果归因于参数。 <a id="case-d04"></a> |
| D05 | [`SearchAnchor.bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L210) · 同时省略 `searchController` 和 `textCapitalization`。分别提供，再逐个尝试空值。 | 此工厂的两者均拒绝显式空值。独立跟踪控制器所有权、生效键盘配置与保留的查询。 <a id="case-d05"></a> |
| D06 | [`NetworkImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1586) · 无需取数据，解析[条件导入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L20)。 | 区分公开重定向、选中目标和备用目标。确认省略的比例为 1.0。无法获得的图像保持未解析。 <a id="case-d06"></a> |
| D07 | [`Gradient.sweep`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5226) · 省略可选位置参数尾部，再显式传同样的尾部并以 2π 为结束角度。 | 先按弧度比较，再进行转换。仅将起始角移到结束角，检查严格不等式。 <a id="case-d07"></a> |
| D08 | [`LongPressGestureRecognizer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/long_press.dart#L283) · 省略 `postAcceptSlopTolerance`，另传空值及 0。 | 本地空值覆盖[父类默认值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L618)。比较三种情况下接受之后的移动。 <a id="case-d08"></a> |

## 实现、取值域与访问

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| D09 | [`RangeSliderThumbShape.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider_parts.dart#L102) · 通过基类型和 [`RoundRangeSliderThumbShape`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider_parts.dart#L822) 省略 `thumb` 与 `textDirection`。 | 区分抽象契约与可空实现。分别通过两种静态类型测试显式空值。 <a id="case-d09"></a> |
| D10 | [`ContentSensitivity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L113) · 在隔离边界上提供服务响应 0、3、4、空值。 | 区分 `autoSensitive`、显式不支持的特殊值、索引错误和空值检查。把所提供的响应记录为测试输入。 <a id="case-d10"></a> |
| D11 | [`SelectionChangedCause`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1266) · 按源码名称选择 `scribble` 和 `stylusHandwriting`。 | 一个枚举值，两种写法。分开检查弃用信息与选择回调。 <a id="case-d11"></a> |
| D12 | [`BaselineOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985) · 尝试省略、空值和 0。对有效输入分别加 8。 | 拒绝省略。区分缺失与数值结果 8，保留到布局阶段。 <a id="case-d12"></a> |
| D13 | [`TabBarScrollController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L884) · 与 [`UniformType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5621) 比较直接构造。 | 具体 final 类有隐式构造函数。拒绝直接构造密封类。解释滚动状态前先看挂接情况。 <a id="case-d13"></a> |
| D14 | [`timeDilation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L45) · 隔离比较 0、当前值、其他正值并还原。 | 检查启用的断言、相同值退出及存在调度器时重置时间基准。另查非调试模式下[平台覆盖](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart#L106)抛出的异常。 <a id="case-d14"></a> |
| D15 | [`RenderTransform.transform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2617) · 设置相等和变化的矩阵，赋值后再改调用方矩阵。 | 比较提前返回、值复制以及绘制和语义失效。分别观测变换后的边界与命中测试。 <a id="case-d15"></a> |
| D16 | [`TextEditingController.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L300) · 连写两次有效编辑，再提供无效的组合范围。 | 区分局部断言、继承读取、相等判断和通知。未观测的输入法会话结果保持未验证。 <a id="case-d16"></a> |
