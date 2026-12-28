[English](../en/flutter-origins.md) | 简体中文 | [한국어](../ko/flutter-origins.md)

# Flutter 构造核对后的值来源

[表格说明](flutter-origin-fields.md) · [系统和引擎](flutter-origin-system.md) · [对象值](flutter-origin-objects.md) · [几何与布局](flutter-origin-geometry.md) · [时序变化](flutter-origin-session.md) · [同名项](flutter-origin-spelling.md)

[dui `448fb8562`](https://github.com/de-novo/dui/tree/448fb856256a5aec3d160c156a64726b565a467c) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**值来自哪里？** [登记表](flutter-registry.md)中未匹配构造的 `216` 个键，有 `29` 个经具体类型关联公开输入。其余 `187` 个请查下面的初始化、父级赋值、取值器、环境或引擎边界。另查原先仅同名的 `49` 对，其中 `33` 对输入与读取到达同一字段声明。同一声明可能属于不同对象，也可能参与计算。

## 选择核对路径

| 文档 | 键 | 案例 | 优先观测 |
| --- | --- | --- | --- |
| [系统与引擎](flutter-origin-system.md) | 62 | `FO01–12` | 视图标识、分发器更新、图像或段落标识、原生访问 |
| [对象值](flutter-origin-objects.md) | 67 | `FO13–27` | 工厂、类型实参、主题与覆盖、断言模式 |
| [几何与布局](flutter-origin-geometry.md) | 59 | `FO28–46` | 约束、父级数据、布局和绘制阶段 |
| [时序变化](flutter-origin-session.md) | 28 | `FO47–57` | 控制器挂接、动画时刻、路由和对象生命周期 |
| [同名项](flutter-origin-spelling.md) | 39 | `FO58–74` | 参数、写入端与接收者、条件读取及转换 |

在 [`keys`](../evidence/flutter/3.50.4/origins/keys.tsv) 查 `fr` 行，用 `scenario` 找检查项。范围含两端。这 `74` 项检查补充[组件案例](flutter-widget-runs.md)与[场景目录](flutter-scenario-index.md)，各自数量保持不变。[表格说明](flutter-origin-fields.md)列出关联方法和限制。

## 保留原转换判断

| 原匹配 | `linked` | `bundle` | `unconverted` | 键 | 经具体接收者找到候选字段的键 |
| --- | --- | --- | --- | --- | --- |
| `none` | 81 | 1 | 134 | 216 | 26 + 1 + 2 = 29 |
| `name` | 22 | 3 | 14 | 39 | 2 + 0 + 3 = 5 |

复核[输入定义](https://github.com/de-novo/dui/blob/448fb856256a5aec3d160c156a64726b565a467c/rules/input/native-inputs/flutter.v1.json)、[写入](https://github.com/de-novo/dui/blob/448fb856256a5aec3d160c156a64726b565a467c/rules/input/native.v1.json)与[矩阵](https://github.com/de-novo/dui/blob/448fb856256a5aec3d160c156a64726b565a467c/rules/support-matrix.v1.json)。首组有 `183` 对接收者与属性，涉及 `78` 个可能属性。第二组 `28` 对涉及 `19` 个。逐键保留位置及部位或状态条件。计数含备选目标，不能预测最终胜者。

| 分组 | `not-visual` | `surroundings` | `context` | `element` | `component` | [缺项记录](../evidence/flutter/3.50.4/registry/gaps.tsv) |
| --- | --- | --- | --- | --- | --- | --- |
| `none` | 70 | 42 | 10 | 9 | 3 | 134 |
| `name` | 3 | 3 | 3 | 0 | 5 | 14 |

首组两个未转换键新增字段关联。`fr0796` 携带芯片密度，`fr3544` 携带滚动方向。保留元素或方向上下文。`fr0787` 是 `icon` 上可空的 `IconThemeData` 组合。先解析可用值，再考虑其组成。缺值保持缺失。

## 追踪两种选区颜色

| `fs` | `fr` | [赋值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L377) | [`steps`](../evidence/flutter/3.50.4/origins/steps.tsv) | [`uses`](../evidence/flutter/3.50.4/origins/uses.tsv) |
| --- | --- | --- | --- | --- |
| `fs05321` | `fr2770` | `selectionColor → _selectionPainter` | `hv076473, hv077256` | `hr140285, hr141791` |
| `fs05396` | `fr2769` | `promptRectColor → _autocorrectHighlightPainter` | `hv076477, hv077256` | `hr140365, hr141791` |

同一字段声明 `u421:2851C10` 出现两次。分别绑定两个绘制器。不能因写入或读取目标相同而合并两色。用 [`FO69`](flutter-origin-spelling.md) 交换两色，用 [`FO25`](flutter-origin-objects.md) 核对选区几何。

此次检查静态声明和源操作，未运行应用、宿主、渲染器或设备。后续按[证据记录](flutter-evidence.md)分别保存独立观测、模型转换、渲染结果与验证判断。新观测均待验证。
