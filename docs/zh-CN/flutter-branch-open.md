[English](../en/flutter-branch-open.md) | 简体中文 | [한국어](../ko/flutter-branch-open.md)

# Flutter 开放取值用例

[分支查询](flutter-branches.md) · [字段指南](flutter-branch-fields.md) · [取值路径](flutter-switches.md) · [有限域用例](flutter-branch-finite.md) · [其他模式](flutter-branch-open.md) · [复核步骤](flutter-branch-runs.md) · [检查](flutter-guards.md)

[dui `096a34a4b`](https://github.com/de-novo/dui/tree/096a34a4b8012a86056bde36c13030c4a744c2d3) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[选择式表](../evidence/flutter/3.50.4/branches/selectors.tsv)保留 `164` 处开放开关。其 `638` 个分支涵盖数值、字符串、对象字段、运行时类型和含开放分量的记录。另有 `46` 个模式条件未枚举值域。在声明类型允许的范围内分别测试匹配、仅一项不匹配及结构不匹配。分别记录绑定和分支。

## 守卫用例

| 源码 | `guard` | 改变与检查 |
| --- | --- | --- |
| [`cb12566`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/data_table.dart#L1165) · `DataTable` | `cp12677` | 对比第 `0`、`1` 列。显示复选框且省略其边距时首个内缩减半。显式零仍为给定值。 |
| [`cb21391`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1742) · `SearchBar` | `cp21262` | 先使局部图标颜色等于默认值，再只改变颜色。分别比较自定义主题保留与最终图标。 |
| [`cb21556`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/segmented_button.dart#L314) · `SegmentedButton.styleFrom` | `cp21430` | 固定前景。对比打包值 `0` 和透明度为零但颜色通道非零的值。先检查全部省略的短路路径。 |
| [`cb23651`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L331) · `Tab` | `cp23480` | 单独改变继承的图标颜色，保持尺寸不变。将选中及未选中标签与对应默认值对比。 |
| [`cb28505`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/matrix_utils.dart#L52) · `MatrixUtils.getAsScale` | `cp28162` | 从相等对角缩放开始。改变一个对角值，再单独添加平移。区分相等判断与整个矩阵模式。 |
| [`cb29332`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1629) · `TextPainter` | `cp29021` | 组合零及正偏移和两种亲和方向。对上游亲和，在相同偏移比较换行符和普通字符之后的位置。先比较插入点边缘，再查绘制。 |
| [`cb29702`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L1349) · `TextStyle.getTextStyle` | `cp29443` | 先省略字号，再给定字号，分别测试 `noScaling` 和自定义缩放。组合旧系数与缩放器前检查兼容断言。 |
| [`cb32442`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2689) · `RenderObject.markNeedsLayout` | `cp32412` | 对已附着且未标脏的对象分别在重新布局边界及其下方测试。核对排队对象、向父级传播和已标脏后的重复调用。 |
| [`cb34597`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3679) · `RenderRepaintBoundary` | `cp34718` · `cp34719` | 对比 `4` 次和 `5` 次绘制。可行时比较低比率下有无非对称绘制。诊断输出与画面内容分开。 |
| [`cb38749`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binding.dart#L236) · `ServicesBinding` | `cp38901` | 分别测试无分隔符、在偏移 `0` 处和更晚位置有分隔符。分开核对包名和许可证正文。 |
| [`cb39207`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L670) · `AndroidViewController` | `cp39322` · `cp39323` | 比较首次和额外按下，再比较额外和最后抬起。保留移除前的索引和活动数量。Android 传递需独立证据。 |
| [`cb41433`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L198) · `Action` | `cp41271` | 调试检查允许时对空意图比较兼容和不兼容的泛型。分开记录诊断和调用。 |
| [`cb43785`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4360) · `EditableText` | `cp43585` · `cp43586` · `cp43588` · `cp43590` | 分别在有无待显示工具栏时开始和结束滚动。结束前改变编辑值。比较内部、同一子树及无关来源。在非空断言前检查提前退出。 |
| [`cb44804`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L460) · `Focus.maybeOf` | `cp44574` | 对比无提供者、普通节点和作用域节点。对最后一种切换 `scopeOk`。区分查找和实际焦点。 |
| [`cb45706`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L4827) · `Element` | `cp45503` | 依赖集合缺失、为空或有成员时停用。统计原继承所有者上的移除次数。 |
| [`cb48879`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L2766) · `Overlay` | `cp49147` | 分别在有无延迟子项时分离。有子项时改变其展示父级的附着状态，记录分离顺序。 |
| [`cb55634`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L1607) · `WidgetInspectorService` | `cp55832` · `cp55834` | 同一元素选两次，再选另一个渲染对象。比较选择通知，不推断用户点击。 |
| [`cb56095`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L104) · `WidgetSpan` | `cp56272` | 嵌套未指定、相等和不同字号的文本片段。记录每个子项前后的栈。 |

## 关系模式

对[关系表](../evidence/flutter/3.50.4/branches/relations.tsv)中的每个边界，比较前一可表示双精度数、精确边界和后一可表示数。解读前重新应用先前分支。非法输入或仅用于诊断的结果不能算作画面验收证据。

| 对象 | 有序边界 | 检查 |
| --- | --- | --- |
| [`cb03119`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/dialog.dart#L1553) | `17` · `19` · `21` · `24` | 字号变化时检查上界包含关系。插值与常量相接时同时记录分支和返回尺寸。 |
| [`cb03481`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/menu_anchor.dart#L954) | `0.4` · `0.6` | 两个精确比值都在居中区间。 |
| [`cb10401`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L300) | `1` · `2` · `3` | 相等时分别检查首个几何值、第二段插值起点与最后几何值。 |
| [`cb16433`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L2381) | `0.25` · `0.75` | 相等时分别检查首段与末段抖动。对比相邻动画样本的位置。 |
| [`cb23878`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L1847) | `0` | 精确的 `-1`、`1`、`0` 已提前处理。仅在相邻位置可用时核对插值。 |
| [`cb27415`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/colors.dart#L41) | `60` · `120` · `180` · `240` · `300` | 相等时进入下一色相区间。保留输入颜色模型与通道顺序。 |
| [`cb27852`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/flutter_logo.dart#L337) | `0` · `0` | 比较正、负与零位置。分开记录所选宽高比和适配尺寸。 |
| [`cb29846`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/spring_simulation.dart#L290) | `0` · `0` | 用有效弹簧参数检查临界阻尼两侧及相等处。时间采样前比较计算的判别式。 |
| [`cb30699`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/debug_overflow_indicator.dart#L131) | `10` · `1` | 相等时严格大于不成立。诊断精度与像素几何分开比较。 |
| [`cb34597`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3679) | `0.9` · `0.5` · `0.3` · `0.1` | 绘制次数守卫可跳过全部阈值。相等时使用下一可用分支。 |
