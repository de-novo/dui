[English](../en/flutter-implementation-types.md) | 简体中文 | [한국어](../ko/flutter-implementation-types.md)

# Flutter 形参身份、默认值与类型收窄

[定位实现](flutter-implementations.md) · [读表](flutter-implementation-fields.md) · [形参变化](flutter-implementation-types.md) · [未读取](flutter-implementation-unread.md) · [外部重写](flutter-implementation-samples.md) · [输入效果对照](flutter-implementation-effects.md) · [接收者用例](flutter-implementation-cases.md) · [值传递](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

从[比较文件](flutter-implementations.md)中的 `fromMember` 和 `toMember` 开始。即使显示签名相似也要遵循[具名与位置形参规则](https://dart.dev/language/functions)。在 `parameters` 查实际序号。生成设置器的 `site` 指字段。依赖声明可能没有本地形参键。

## 按名称或位置配对

| `pairing` | 行 | 依据 |
| --- | --- | --- |
| `aligned` | 9,660 | `8,090` 个位置及 `1,570` 个具名参数的名称与序号相同。 |
| `renamed` | 126 | 按位置匹配。在 `ic01115` 中 `Simulation.x` 用 `time`，选中方法用 `timeInSeconds`。 |
| `moved` | 68 | 按名称匹配。`ic00776` 中 `oldLayer` 从 `3` 移到 `4`，`backdropId` 从 `4` 移到 `3`。 |
| `added` | 152 | 均为可选。目标新增 `119` 个具名和 `33` 个位置参数。先查选定目标的省略规则，再取默认值。 |
| `noTarget` | 1 | `ic01601` 对三个抽象所有者比较 `Diagnosticable.toString` 和 `Object.toString`。相应 `minLevel` 保持未解析。此次扫描无具体接收者丢失该位置。 |

## 区分省略与空值

已匹配的 `9,854` 个位置在 `nulls` 和 `covariant` 中各有两个标记，依次为来源和目标。`literalNull` 采用从 Dart 空类型出发的严格赋值检查。`83` 对仅目标允许空值，`42` 对仅来源允许。后 `42` 对的来源类型为 `39` 个 `Object?`、`2` 个 `Size?`、`1` 个 `RenderObject?`。可空形参仍可能在主体中拒绝空值。

| `omission` | 配对 | 核对选中声明 |
| --- | --- | --- |
| `fixed` · `relaxed` | 8,715 · 22 | 两侧必填或仅来源必填。后者有 `5` 个新增显式默认值。调用处能否省略仍取决于调用接口。 |
| `implied` · `sameSource` | 902 · 188 | 两侧均为可选。都无显式默认值，或拼写与记录的常量信息相同。 |
| `becameExplicit` · `becameImplicit` | 23 · 2 | 可选位置新增或失去显式默认值。[范围限制](flutter-implementation-cases.md)见 `ic07087`，省略最低诊断级别见 `ic01611` 或 `ic01612`。 |
| `different` · `sameRoot` | 1 · 1 | `ic01609` 从 `DiagnosticLevel.info` 变为 `DiagnosticLevel.debug`。`ic00909` 增加库前缀，仍为同一 `ClipOp.intersect` 常量。 |

## 用 Dart 分析器比较

`via` 标记直接重写、上级类型接收者、具体查询或仅类型查询，可重叠。`functionChecks` 先检查目标函数类型是否为来源的子类型，再反向检查。`12,171` 个有向配对中，`10,168` 个双向通过，`1,404` 个仅第一项通过，`593` 个仅第二项通过，`6` 个均未通过。此为[函数类型比较](https://dart.dev/language/type-system)。[协变重写](https://dart.dev/language/extend)另需实参检查。

| 双向未通过 | 需检查的收窄和放宽 |
| --- | --- |
| `ic11086` | `AndroidViewController._sendCreateMessage` 将必填 `Size?` 改为 `Size`，将 `Future<void>` 改为 `Future<bool>`。 |
| `ic11433` · `ic11755` | `WindowScope` 与 `MediaQuery` 中的 `InheritedModel.updateShouldNotifyDependent` 接收更具体的模型和更宽的 `Set<Object>`。 |
| `ic04805` | `RenderObject.describeSemanticsClip` 把 `RenderObject?` 收窄为 `RenderObject`，把 `Rect?` 收窄为 `Rect`。 |
| `ic12087` · `ic12088` | 条片子项移动与移除将子项收窄至 `RenderBox`，位置参数从 `int` 放宽至 `Object`。 |

`positions.original` 依次给出四个判定。先检查来源形参类型到目标及反向的子类型关系，再按严格赋值重复两个方向。对 `48` 个泛型配对的 `127` 个参数位，通过分析器的函数类型实例化，分别共享两侧的方法类型变量复查。两次替换结果一致。原先不可比的 `38` 个位置中，`35` 个双向通过，`3` 个放宽。`checked` 合计 `9,144` 个双向通过、`603` 个收窄和 `107` 个放宽。两对双向通过的 `Future.whenComplete` 甚至显示不同类型。分开记录分析器身份与[实际调用](flutter-handoff-cases.md)。
