[English](../en/flutter-decisions.md) | 简体中文 | [한국어](../ko/flutter-decisions.md)

# Flutter 逐项声明判定

[各源码表](flutter-records.md) · [证据字段](flutter-operation-fields.md) · [核查实例](flutter-operation-cases.md) · [此前保留项](flutter-use-gaps.md)

[dui `12230dda1`](https://github.com/de-novo/dui/tree/12230dda123f3ebab94d0bd520b225773e4e7368) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

最初标为 `unclassified` 的 20,698 项中，18,634 项有直接、经形参或经候选上级契约的正文引用。其他 2,064 项需要另行检查。以下按声明计数，不能据此度量已运行功能、已观测屏幕或不同样式属性。

1. 在[源码索引](flutter-records.md)中选文件，按 `id` 连接两张表。例如打开[声明](../evidence/flutter/3.50.4/declarations/material-13.tsv)和[操作](../evidence/flutter/3.50.4/operations/material-13.tsv)的 `sdk26809`。[所选读取](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1727)位于构建方法中，`allContexts` 也保留[诊断读取](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1055)。
2. 按 `role` 看应测角色，按 `contract` 看声明操作，按 `via` 看如何找到使用点，按 `limit` 看下一步。选输入前检查 `conditions` 和[源文件](../evidence/flutter/3.50.4/sources.tsv)。分支可能跳过整个操作。
3. 保留[源码记录](flutter-record-fields.md)的原始原因和重叠角色。再通过[模型与渲染器](flutter-traces.md)追踪实际部位、时点、值和接收者。此处操作匹配后，运行和视觉结果仍均为 `unverified`。

## 证据路径

| `via` | 总数 | `unclassified` | 判定 |
| --- | --- | --- | --- |
| `direct` | 18153 | 12526 | 正文使用声明本身 |
| `bound` | 10212 | 2680 | 正文使用经形参绑定到达的形参或字段 |
| `base` | 3426 | 3424 | 正文使用上级契约。核验接收者 |
| `boundBase` | 30 | 4 | 先绑定形参再到候选上级契约 |
| — | 15843 | 2064 | 无此路径。参照 `limit` 和其他证据 |
| Σ | 47664 | 20698 | — |

[重定向工厂](https://dart.dev/language/constructors#redirecting-factory-constructors)很关键。只追踪字段及父构造形参时，20,698 项中有 2,268 项缺少路径。核对 72 个重定向工厂的 206 个形参，补上 203 项 `bound` 和 1 项 `boundBase`。其余 2 项 `sdk06089`、`sdk06091` 通向[长度断言](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L13)。另查[断言及测试记录](flutter-operation-cases.md)。

## 各声明首要判定

按下表顺序取首次匹配项，并保留其他[审查维度](flutter-roles.md)。这是为各标识静态选出的待核查问题。`presentation` 可包含实际功能尚无定论的已登记输入。结合准确引用或保留理由使用各角色。

| `role` | 总数 | `unclassified` | 判定 |
| --- | --- | --- | --- |
| `outOfRoots` | 201 | 136 | 所选导入之外。排除移动端结论 |
| `type` | 2329 | 0 | 类型声明。检查成员和实际子类型 |
| `construct` | 2123 | 0 | 构造。核查所选路径及参数 |
| `typeAlias` | 341 | 0 | 追踪目标类型，单计写法 |
| `enumCase` | 910 | 0 | 有限变体之一。核查选择输入 |
| `constant` | 11782 | 0 | 原清单其他值。检查查询或使用 |
| `contract` | 2434 | 2425 | 下表命名契约操作。核查实际接收者 |
| `readback` | 2966 | 2966 | 取值器。对比相关操作前后 |
| `emptyBody` | 106 | 106 | 空方法或函数体。检查重写 |
| `returnsWidget` | 170 | 170 | 返回 `Widget`。核对父级与插槽 |
| `command` | 1486 | 1486 | `void` 或 `Future<void>` 方法或函数。核查副作用与完成 |
| `compute` | 3092 | 3092 | 其他方法或函数。核查结果、副作用、异常 |
| `builder` | 280 | 148 | 组件构建器。绑定实参与选中子项 |
| `callback` | 1668 | 988 | 其他可调用输入。确认调用与载荷 |
| `setter` | 404 | 311 | 其他写入。分别核查写入与后续读取 |
| `semanticsInput` | 678 | 435 | `semantics`。比较无障碍节点及动作 |
| `resolvedStyle` | 407 | 90 | `stateValue`。按实际状态集解析 |
| `composition` | 2040 | 1514 | `composition`。追踪子项、键或渲染对象 |
| `stateInput` | 406 | 209 | `state`。区分初始、受控及恢复值 |
| `geometry` | 1980 | 857 | `geometry` 或 `geometry2`。比较边界与单位 |
| `presentation` | 5063 | 1515 | `appearance`、`paint` 或 `themes`。检查胜出值与部位 |
| `environment` | 265 | 184 | `environment`。改变一个继承输入 |
| `interaction` | 2053 | 1275 | `input`、`events`、`scroll` 或 `route`。检查事件顺序 |
| `timing` | 668 | 427 | `time` 或 `temporal`。比较固定时刻 |
| `resource` | 140 | 82 | `resource` 或 `asset`。核查选中字节与加载结果 |
| `infrastructure` | 599 | 435 | `infrastructure`、`host`、`dependencies` 或 `runtime`。认定屏幕效果前先核查消费方 |
| `boolean` | 1109 | 614 | `gate`。检查两个取值及省略。含 `Switch.value` 等受控布尔量 |
| `openType` | 120 | 72 | `opaque`。先解析缺失、泛型或动态类型 |
| `data` | 1844 | 1161 | `payload` 或 `modeldata`。追踪分支、格式或内容消费方 |
| Σ | 47664 | 20698 | — |

## 选取的操作契约

打开 [504 个准确根声明](../evidence/flutter/3.50.4/contracts.tsv)。根是承担特定职责的方法或设值器。重写仅纳入分析器关系中同侧的成员。SDK 列包括清单子集和内部定义。此正向清单可扩展，缺少契约的效果仍未定。

| `contract` | 根 | 清单 | `unclassified` | SDK | 检查项 |
| --- | --- | --- | --- | --- | --- |
| `layout` | 61 | 347 | 347 | 603 | 输入、预估、基线及赋予的几何 |
| `paint` | 99 | 229 | 220 | 425 | 绘制命令、裁剪、段落、效果与图层顺序 |
| `semantics` | 121 | 159 | 159 | 187 | 无障碍树、描述、处理器登记与传递 |
| `pointer` | 35 | 170 | 170 | 248 | 命中路径、竞争识别器及接受的指针 |
| `key` | 15 | 31 | 31 | 58 | 焦点、物理按键、动作与快捷键 |
| `edit` | 30 | 38 | 38 | 48 | 连接、选区、值编辑与表单校验 |
| `scroll` | 17 | 26 | 26 | 44 | 滚动约束、活动与位置变化 |
| `route` | 43 | 60 | 60 | 65 | 路由和浮层操作，含返回结果 |
| `state` | 14 | 129 | 129 | 785 | 生命周期、依赖变更与状态更新 |
| `time` | 17 | 17 | 17 | 17 | 动画与帧调度 |
| `host` | 16 | 41 | 41 | 45 | 通道、资源请求及交付 |
| `build` | 13 | 694 | 694 | 1371 | 组件子树、元素与渲染对象构建 |
| `dirty` | 12 | 18 | 18 | 22 | 失效或调度。核对后续处理 |
| `diagnostic` | 11 | 490 | 490 | 539 | 检查及调试绘制。常规行为另查 |
| Σ | 504 | 2449 | 2440 | 4457 | — |

契约数包含移动导入之外的 15 个声明，其首要判定仍为 `outOfRoots`。按 `contractPath` 查看重写链。[布局](https://api.flutter.dev/flutter/rendering/RenderObject/performLayout.html)、[绘制](https://api.flutter.dev/flutter/rendering/RenderObject/paint.html)和[无障碍](https://api.flutter.dev/flutter/rendering/RenderObject/describeSemanticsConfiguration.html)需要不同证据。在线文档变化时按 SDK 表锁定声明。
