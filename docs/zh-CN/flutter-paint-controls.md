[English](../en/flutter-paint-controls.md) | 简体中文 | [한국어](../ko/flutter-paint-controls.md)

# Flutter 编辑、焦点与选区

[分析结果](flutter-paint-evidence.md) · [核对取值](flutter-paint-values.md) · [文本行与基线](flutter-paint-text.md) · [界面场景](flutter-paint-cases.md) · [数据表说明](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**在同一帧记录原文、输入框、选区两个端点和焦点所有者。** 空输入框的光标宽度一致并不能说明输入后的位置。使用已有样式对照前，先核对[编辑场景](flutter-paint-cases.md)。

## 位置与方向

[Flutter 偏移](https://api.flutter.dev/flutter/dart-ui/TextPosition/offset.html)按 [Dart 字符串](https://api.dart.dev/dart-core/String-class.html)的 UTF-16 码元计数。[`TextPoint`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-core/src/source_model/text_selection.rs#L24)在具体文本节点内按 UTF-8 字节计数，位置须处于字符边界。原文 `A한😀é` 最后两个标量为 `U+0065 U+0301`，下表使用这一确切序列。

| 位置 | UTF-16 | UTF-8 |
| --- | --- | --- |
| 起点 | 0 | 0 |
| `U+0041` | 1 | 1 |
| `U+D55C` | 2 | 4 |
| `U+1F600` | 4 | 8 |
| `U+0065` | 5 | 9 |
| `U+0301` | 6 | 11 |

UTF-16 偏移 3 切开代理对。偏移 5 位于标量边界，却处于同一组合字素内部。拒绝无效转换，用 SDK 验证字素移动。对端点排序前保留[基点与活动端](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing.dart#L13)、换行处的归属方向和输入法组合区。无效负偏移、反向选择、折行、遮蔽文本或替代片段都需各自的原文对应。不能从字形宽度猜测位置。

## 三项独立判断

| 检查 | SDK | dui |
| --- | --- | --- |
| 焦点与位置 | [绘制光标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L3050)需要有效的折叠选区。分别保留[局部外框](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1810)、滚动偏移、光标可见性、闪烁阶段及焦点。 | `textarea` 或 `text`、`search`、`number` 类 `input` 需要[焦点标记](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/caret.rs#L42)。[输入路径](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/control_text.rs#L428)从首行开始，RTL 时取右端。这里看不到读取任意插入偏移的逻辑。 |
| 形状 | [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L904)默认宽度 2.0 dp，半径和高度可空。[绘制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L3033)接收双轴半径。 | [`ra181`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L13050)在 [`x=y`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-native-map/src/resolution/bindings.rs#L148) 时取 `x` 的 dp 值。[GPUI](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/caret.rs#L172)把半径限制在宽度的一半。这条路径的椭圆半径保留为未解析。 |
| 顺序 | [`paintCursorAboveText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L909)默认为 `false`。[iOS 上的 Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1592) 和 [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1613)传入 `true`。同时核对平台偏移与生效半径。 | 未指定图层时，[绘制顺序](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/caret.rs#L60)依赖形状。分别比较删除显式设置及移除控件上下文。 |

## 存档对照能说明什么

[`EditableText` 对照组](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/scripts/platforms/flutter-host/test/caret_controls_test.dart#L35)使用 240 dp 宽的输入框。[`caret`](../evidence/flutter/3.50.4/paint/caret.tsv) 关联两个尺寸和两种密度下的 232 个原始对照与 32 个移除对照。[转换样例](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/scripts/flutter-caret/editable.mts#L1)只记录选区用于测量。差异按整个窗口统计。

| 样例 | 后缀 | 窗口 | 输入框外框相同 | 像素一致 | 差异减少 |
| --- | --- | --- | --- | --- | --- |
| 空输入框 | `default`, `other`, `wide` | 48 | 36 | 36 | 0 |
| CJK | `insert0`, `insert1`, `insert2`, `insert3` | 64 | 48 | 0 | 0 |
| Latin | `latin0`, `latin2`, `latin5` | 48 | 36 | 0 | 0 |
| 顺序 | `implicit`, `under`, `over` | 48 | 36 | 0 | 0 |
| 直角 | `square` | 8 | 8 | 8 | 2 |
| 圆角 | `smaller`, `round` | 16 | 16 | 0 | 4 |
| 移除 | `wide-delete`, `over-delete` | 32 | 24 | 0 | 0 |

15 dp 时全部 60 个模型输入框的起点低了 3 dp。23 dp、390×844、1× 时，`水水水` 偏移 0–3 的 SDK 横坐标为 0、23、46、69 dp，相差的像素数分别为 116、233、233、235。偏移大于 0 的 80 个窗口都有差异。插入点、输入框原点和字形覆盖均可能影响结果。

[圆角记录](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret-proof/corners.json)中全部 16 个圆角对照都存在差异。30 dp 行中的 7×13 dp 光标在 1× 时起于 9 dp，2× 时起于 8.5 dp。半径 3 dp 时分别相差 20 和 36 个像素。[`order`](../evidence/flutter/3.50.4/paint/order.tsv) 单独保留 [32 组绘制顺序对照](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret-proof/layers.json)。保留默认值并删除设置时，差异数总与隐式情况相同。移除上下文后 32 项的差异数全部增加。计数相同不能证明像素相同。这两张表核对了现有记录，此处缺少完整原始窗口集。

## 选区与手柄

| 步骤 | 边界 |
| --- | --- |
| [`showSelectionHandles`](https://api.flutter.dev/flutter/widgets/EditableText/showSelectionHandles.html) | [默认假](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L886)。此路径[更新浮层](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4572)还需要控件或上下文菜单构建器。[Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1381)检查手势标志、键盘原因、只读折叠、启用状态和文本。长按及手写可在非空检查前通过。[Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1198)对折叠和键盘更改隐藏手柄。 |
| [`ra398–401`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L15115) | 值为真时，两种 Material 选择分别写入 `drops`，两种 Cupertino 选择分别写入 `pins`。四种桌面情况和空值跳过。缺失按空值选择。假无效果。保留自定义控件的支持缺口。 |
| [`textSelection`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/text_selection.rs#L99) | 将[非空范围](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/text_selection.rs#L263)关联到已绘制片段。[高亮几何](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/text_selection.rs#L141)确定首段左端和末段右端。`ra187` 把 `max` 映射到 [`auto`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/text_selection.rs#L541)。核对双向顺序、多行和裁剪片段。此路径不能证明折叠选区的单个手柄。 |
| [`selectionHandles`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/selection_handles.rs#L37) | [绘制](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/paint_tree.rs#L165)需要两个端点。各自需要所属框和文本父级样式。水滴宽 22。图钉的圆直径 12、杆宽 2、伸出行外 10.5。实际触控区域须独立验证。 |
| [`selectionHandleColor`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/selection_handles.rs#L108) | `ra190` 写入 RGBA。[Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_selection.dart#L83)回退到配色方案主色。[Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_selection.dart#L125)读取自身主题，折叠时可留出不可见的框。通用绘制依次回退到文字色、黑色。让主题主色区别于两者。 |
