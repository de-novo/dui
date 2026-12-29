[English](../en/flutter-implementation-unread.md) | 简体中文 | [한국어](../ko/flutter-implementation-unread.md)

# Flutter 原始读取路径为空的输入

[定位实现](flutter-implementations.md) · [读表](flutter-implementation-fields.md) · [形参变化](flutter-implementation-types.md) · [未读取](flutter-implementation-unread.md) · [外部重写](flutter-implementation-samples.md) · [输入效果对照](flutter-implementation-effects.md) · [接收者用例](flutter-implementation-cases.md) · [值传递](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`unread.tsv`](../evidence/flutter/3.50.4/implementations/unread.tsv) 中 `2,176` 行在[首次传递搜索](flutter-handoff-limits.md)均无 `usePath`。涉及 `1,357` 个声明，显示的所有者路径为 `1,351` 个。保留原 `input` 键。将 `shape` 与主体 `start` 至 `end` 区间和形参位置 `site` 分开读取。没有直接读取的声明仍可确定调用方契约。

## 每个位置的一个主要判定

| `status` | 数量 | 下一步核查 |
| --- | --- | --- |
| `body` | 1,076 | 不同实现于断言和名称筛选的辅助代码外读取对应输入。含两个抽象设置器。核实接收者。 |
| `copy` · `compare` · `debug` | 29 · 1 · 6 | 最优替代为[按名称筛选的辅助代码](flutter-handoff-fields.md)。查调用者与结果用途。 |
| `assert` · `noRead` · `native` | 6 · 52 · 39 | 优先匹配处于断言内、无直接读取或止于原生声明。判断构建模式限制前核查其他候选。 |
| `upstream` · `upstreamEmpty` | 666 · 29 | 无合适的其他实现，但上级契约含相应参数。后者主体为空。沿 `aligned` 查上级序号。 |
| `ownBody` · `empty` | 44 · 10 | 没有匹配的上级位置或其他接收者实现。核查[逐项默认主体](flutter-implementation-effects.md)。 |
| `static` · `function` | 22 · 5 | 检查选中的静态或顶层主体。此处不能通过类重写选择替代实现。 |
| `sampleOnly` | 19 | 仅在[外部示例和测试](flutter-implementation-samples.md)查到对应位置的实现。 |
| `baseField` · `storage` | 30 · 93 | 构造入口存入字段。前者有上级成员引用，后者需查调用者及外部使用者。 |
| `ignored` · `stub` | 1 · 1 | [`YearPicker.initialDate` 和 I/O 上下文菜单子项](flutter-handoff-limits.md)有不同限制。 |
| `excluded` | 47 | 位于移动单元之外。包括 `34` 个方法、`8` 个设置器、`4` 个构造及 `1` 个函数输入。 |

## 下级实现与上级契约证据

`alternatives` 统计选中不同声明的接收者与参数对。将 `representative` 和 `ordinal` 对应到[替代路径文件](flutter-implementations.md)。`target` 指接收形参，`refs` 统计其直接解析引用。`reader`、`site`、`role`、`exit`、`deferred` 记录代表引用及是否跨嵌套函数边界。无目标位置时查依赖记录。

`24,194` 个输入中 `9,175` 个绑定到索引内的实例方法或设置器。`1,850` 个有 `22,262` 条替代路径。其中此前未读取的 `1,209` 个位置有 `12,453` 条路径。依次优先普通主体、字段存储、复制、比较、诊断、断言、排除单元、未读取目标、原生、依赖和抽象入口。此顺序用于定位源码，无法预测实际接收者。

`783` 个位置的 `overrides` 指向直接上级。只有 `770` 个在 `aligned` 中有相应上级参数位。点后的数字是上级序号。例如带间隙滑块增加的 `additionalActiveTrackHeight` 虽有方法重写，上级方法却无相应位置。

## 通过获取器追踪存储字段

`129` 个构造位置中 `124` 个关联 `108` 个不同字段。[`storage.tsv`](../evidence/flutter/3.50.4/implementations/storage.tsv) 对 `30` 个位置的 `25` 个字段记录 `127` 个接收者与输入组合。`fields` 统计组合数。每处读取各一行，若上级获取器无合格读取则保留一条 `noRead` 记录。先按 `relation` 筛选再查 `use`。

| `relation` | 组合 | 判定 |
| --- | --- | --- |
| `self` | 30 | 同一接收者类型。`29` 个有读取，`1` 个没有。核查实际对象。 |
| `derived` | 93 | 构造所有者是接收者的上级类型。需证明实际选中该实例。 |
| `other` | 4 | 从接收者证据中排除。`LayoutBuilder` 与 `SliverLayoutBuilder` 共享存储字段，部分对话框路由也是如此。 |

排除后 `25` 个输入位置至少有一个普通主体读取，其他 `5` 个只有诊断或断言依据。绑定回调前[比较约束类型](flutter-implementation-cases.md)。
