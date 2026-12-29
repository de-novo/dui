[English](../en/flutter-predicate-targets.md) | 简体中文 | [한국어](../ko/flutter-predicate-targets.md)

# Flutter 公开构造记录之外的检查

[符号及方法](flutter-predicates.md) · [公开输入](flutter-input-paths.md) · [公开抛出](flutter-throws.md)

[dui `5a20e454c`](https://github.com/de-novo/dui/tree/5a20e454c22275e0b3a0af574a71961f485670fc) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

沿形参依赖到达声明清单外的 87 个构造记录。检查正文得到 16 个构造函数的 25 个位置。23 处有来自 86 个不同公开位置的 160 条输入关联。最后 2 处没有这类引用。与公开清单内的 998 处断言及 59 处抛出分开。此追踪未覆盖任意辅助调用或运行时分派。

| ID | 来源 | 关联 | 输入 | 局部条件 | 通过 | 拒绝 | 相同表达 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| FH01 | [`_RRectLike.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L1112) | 12 | `tlRadiusX` | `x ≥ 0` | `0` | `−1` | — |
| FH02 | [`_RRectLike.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L1113) | 12 | `tlRadiusY` | `x ≥ 0` | `0` | `−1` | — |
| FH03 | [`_RRectLike.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L1114) | 12 | `trRadiusX` | `x ≥ 0` | `0` | `−1` | — |
| FH04 | [`_RRectLike.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L1115) | 12 | `trRadiusY` | `x ≥ 0` | `0` | `−1` | — |
| FH05 | [`_RRectLike.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L1116) | 12 | `brRadiusX` | `x ≥ 0` | `0` | `−1` | — |
| FH06 | [`_RRectLike.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L1117) | 12 | `brRadiusY` | `x ≥ 0` | `0` | `−1` | — |
| FH07 | [`_RRectLike.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L1118) | 12 | `blRadiusX` | `x ≥ 0` | `0` | `−1` | — |
| FH08 | [`_RRectLike.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L1119) | 12 | `blRadiusY` | `x ≥ 0` | `0` | `−1` | — |
| FH09 | [`FrameTiming._`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2225) | 11 | `n(_data)` | `x = 6 + 5` | `11` | `10 / 12` | — |
| FH10 | [`CupertinoTextThemeData._raw`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_theme.dart#L183) | 3 | `_navActionTextStyle, _actionTextStyle, _primaryColor` | `p(x,y) = 2 ∨ z ≠ null` | `PPØ / ØØP` | `PØØ / ØPØ` | — |
| FH11 | [`DropdownButton._formField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1070) | 1 | `items, value` | `x ∈ {null,[]} ∨ y = null ∨ matches(x,y) = 1` | `([A,B],A) / ([],A)` | `([A,A],A) / ([B],A)` | [FC209](flutter-predicate-pairs.md#fc209) |
| FH12 | [`DropdownButton._formField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1083) | 1 | `itemHeight` | `x = null ∨ x ≥ 48` | `null / 48` | `47` | [FC210](flutter-predicate-bounds.md#fc210) |
| FH13 | [`Typography._withPlatform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L217) | 13 | `platform, black, white` | `x ≠ null ∨ p(y,z) = 2` | `PØØ / ØPP` | `ØPØ / ØØP` | [FC309](flutter-predicate-required.md#fc309) |
| FH14 | [`_LinearTextScaler.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L79) | 4 | `textScaleFactor` | `x ≥ 0` | `0 / 1` | `−1 / NaN` | — |
| FH15 | [`_RenderPhysicalModelBase.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2074) | 2 | `elevation` | `x ≥ 0` | `0` | `−1` | [FC171](flutter-predicate-zero.md#fc171) |
| FH16 | [`PredictiveBackEvent._`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/predictive_back_event.dart#L32) | 1 | `progress` | `x ∈ [0, 1]` | `0 / 1` | `−1 / 2` | [FC056](flutter-predicate-bounds.md#fc056) |
| FH17 | [`_SliverAnimatedMultiBoxAdaptor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L1264) | 2 | `initialItemCount` | `x ≥ 0` | `0` | `−1` | [FC465](flutter-predicate-zero.md#fc465) |
| FH18 | [`_AnimatedScrollView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L559) | 3 | `initialItemCount` | `x ≥ 0` | `0` | `−1` | [FC465](flutter-predicate-zero.md#fc465) |
| FH19 | [`AsyncSnapshot._`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L210) | 2 | `data, error` | `p(x,y) ≤ 1` | `PØ / ØP` | `PP` | — |
| FH20 | [`AsyncSnapshot._`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L211) | 2 | `stackTrace, error` | `x ≠ null ⇒ y ≠ null` | `ØØ / PP` | `PØ` | — |
| FH21 | [`_DarwinView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L220) | 4 | `creationParams, creationParamsCodec` | `x ≠ null ⇒ y ≠ null` | `ØØ / ØP / PP` | `PØ` | [FC558](flutter-predicate-required.md#fc558) |
| FH22 | [`_RestorablePrimitiveValueN.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L120) | 10 | `_defaultValue` | `encodable(x)` | `null / 1` | `Object()` | — |
| FH23 | [`_RestorablePrimitiveValue.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L145) | 5 | `defaultValue` | `encodable(x)` | `1 / “A”` | `Object()` | — |
| FH24 | [`_NativeCanvas.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L7713) | 0 | `recorder.isRecording` | `¬x` | `F` | `T ↑ ArgumentError` | — |
| FH25 | [`_NativeParagraphBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L3593) | 0 | `n(TextLeadingDistribution)` | `x ≤ 2` | `2` | `3 (SDK)` | — |

## 调用者能改变结果吗

用[路径表](../evidence/flutter/3.50.4/constructor-links.tsv)确认到达终点的公开输入。公开边界内部的拒绝条件可能无法通过公开 API 构造。提出应用用例前先核查路径。

- `FH01` 到 `FH08` 检查各角的水平及垂直半径。[`sdk00214.5`](../evidence/flutter/3.50.4/constructor-links.tsv) 进入全部水平检查。共享输入可在后续检查前于首处失败。隔离一个角时对照接收不同半径的构造函数。
- `FH09` 核查 6 个[阶段](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2120)及 5 个[其他项](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2153)。[公开构造](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2203)固定生成 11 项。改变时间只改变项值，不改变长度。
- `FH11` 与 `FH12` 位于[延迟构建器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1865)内。从两个不同值中选一个。保留[当前状态](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1909)，从非空列表删除所选值或使其重复。区分[初始匹配](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown.dart#L1843)与构建时匹配。预计失败前核对实际保留状态。
- `FH16` 从[映射](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/predictive_back_event.dart#L36)获取进度。保持滑动边缘有效。缺键、数字类型错误或边缘越界可能先失败。`FH18` 在公开非负检查后接收[含分隔项的数量](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L255)。输入 0、1、2 分别变成 0、1、3。
- `FH19` 与 `FH20` 约束组合。[数据及错误构造](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L220)将不同位置固定为空值。`FH22` 与 `FH23` 要求[消息编码成功](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L1001)。任意对象只用于编解码对照。带类型的基本值包装可能更早拒绝。
- `FH24` 是普通抛出。[`Canvas`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6890) 重定向到原生构造。对照空闲记录器与正在另一画布上记录的记录器。`FH25` 在[启用支撑高度编码](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L3589)时检查[枚举大小](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1445)。此版本仅 2 项，第三项需不同版本。
