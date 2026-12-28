[English](../en/flutter-paint-evidence.md) | 简体中文 | [한국어](../ko/flutter-paint-evidence.md)

# Flutter 界面还原依据

[核对取值](flutter-paint-values.md) · [文本行与基线](flutter-paint-text.md) · [编辑与选区](flutter-paint-controls.md) · [界面场景](flutter-paint-cases.md) · [数据表说明](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**先看焦点所在的输入框、插入点和下一行文字的位置。** 空输入框可能一致，光标移到词中时画面却有差异。同样的段落输入在初次绘制和更新时也可能出现差异。存档对照中都有这样的记录。

| 界面现象 | 依据 | 下一步 |
| --- | --- | --- |
| 光标停在开头 | 插入点非零的 80 项对照都有差异。这条路径仅记录 SDK 偏移用于测量。字形也可能不同。 | [`FP01–05`](flutter-paint-cases.md) · [`caret`](../evidence/flutter/3.50.4/paint/caret.tsv) |
| 选区或手柄异常 | 模型可表示高亮与手柄样式。实际显示还取决于选区、触发原因、控件类型及端点位置。 | [`FP06–09`](flutter-paint-cases.md) · [`selectionHandles`](flutter-paint-controls.md) |
| 修改后文字移动 | 新启动时 84 条基线全部一致。更新时只有 72 条一致。保留两种状态及恢复原值的状态。 | [`FP10–12`](flutter-paint-cases.md) · [`strut`](../evidence/flutter/3.50.4/paint/strut.tsv) |
| 弹窗、滑块、阴影或图层有差异 | 先查可用空间、滚动轴、正抬升高度或合成上下文。即使有 Flutter 依据，更早的对照失败也可能使该值保持未支持。 | [`FP13–17`](flutter-paint-cases.md) · [`pv2589–2601`](flutter-paint-values.md) |

## 哪些对照被采用

[模型](flutter-model.md)将 Flutter 输入关联到 200 个属性。[`properties`](../evidence/flutter/3.50.4/paint/properties.tsv) 按 GPUI 采用的依据统计具体样例。[`cells`](../evidence/flutter/3.50.4/paint/cells.tsv) 保留完整取值键。3,435 个具体样例中有 3,271 个受支持，其余 164 个另列。另有 200 个 `unresolved` 记录用于缺值占位。这里统计共享渲染器的样例，无法推算 Flutter 界面的还原比例。

| 采用的来源 | 样例 | 局限 |
| --- | --- | --- |
| `browser` | 2,702 | 通用值的已有对照。这些键均没有完全对应的 Flutter 记录。 |
| `flutter · direct` | 28 | 记录显示在指定条件下画面一致且移除该值会产生变化。 |
| `flutter · equivalent` | 402 | 复用已验证的画面。核对原始参照、解析值和删除对照。 |
| `otherHost` | 139 | 106 个没有 Flutter 记录。其余 33 个中 Flutter 直接对照 3 个，复用 29 个，无可见影响 1 个。 |
| `unproved` | 154 | 前置断言失败 47 个，无宿主记录 96 个，无合格结果 9 个，图像核对未通过 2 个。 |
| `placeholder` | 10 | 背景模糊、阴影偏移、模糊、扩展与边框宽度的百分比长度。 |

采用 Flutter 的 430 个样例涉及 24 个属性。在 `caretColor=color`、`caretWidth=length:dp` 和 `scrollbarPlacement=left` 上，其他宿主在 Flutter 直接记录之前满足了条件。`blendMode=plus` 同时有直接对照（`ph001`）和前置断言失败（`pv2589`），汇总状态仍为未支持。[`host`](../evidence/flutter/3.50.4/paint/host.tsv) 保留全部 509 个键的 520 条记录，其中 483 个键属于上述 200 个属性。剩余 26 个涉及 `pixelSnapping` 和 `scrollbarThickness`。找到来源路径之前将其与 Flutter 样式输入分开统计。

## 优先调查项

对有未支持样例的 43 个属性，核对[登记规则可写出的值形式](flutter-paint-values.md)。164 个未支持样例中有 31 个符合 15 个属性的直接写入形式。先看完全没有受支持具体样例的 5 个属性的 7 个形式，仅在目标界面能到达该值时纳入。其余 133 个保留给间接路径、继承、令牌、单位或其他来源检查。

[原始测量和判定规则](flutter-paint-fields.md)分别保留版本。这里只静态复核已有文件，未执行应用或渲染器。下一版本、两个查看器、设备输入和真实应用流程仍为 `unverified`。后续演示不能代替这些对照。
