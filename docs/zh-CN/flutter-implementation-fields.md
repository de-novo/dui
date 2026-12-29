[English](../en/flutter-implementation-fields.md) | 简体中文 | [한국어](../ko/flutter-implementation-fields.md)

# Flutter 接收者表与一致性核验

[定位实现](flutter-implementations.md) · [读表](flutter-implementation-fields.md) · [形参变化](flutter-implementation-types.md) · [未读取](flutter-implementation-unread.md) · [外部重写](flutter-implementation-samples.md) · [输入效果对照](flutter-implementation-effects.md) · [接收者用例](flutter-implementation-cases.md) · [值传递](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

结合[共享文件](flutter-implementations.md)与[源码身份](flutter-record-fields.md)查阅。方法名称不足以识别声明。记录定义位置与访问方向、接收者、泛型替换和解析目标。短横线表示无记录。标记列用 `0` 和 `1` 表示布尔值。序号从 `1` 开始。源码区间不含终点。

## 查询键

| 集合 | 关联列 | 含义 |
| --- | --- | --- |
| `owners` | `owner` · `site` · `kind` · `mobile` · `public` · `exported` | 声明标识、位置、接收者类型、单元选择、公开名称及导出依据。`constructors` 包括分析器提供的构造入口。分别检查 `slots`、`publicSlots` 和 `localSlots`。 |
| `members` | `member` · `declaration` · `owner` · `kind` · `origin` · `shape` · `initial` | `im` 表示一个声明访问方向上的签名。生成访问器的位置映射到字段。`initial` 指向可确定的 SDK 声明所有者原始记录。 |
| `lookups` | `owner` · `name` · `interface` · `inherited` · `selected` | 查看分析器的[接口与继承具体成员映射](https://pub.dev/documentation/analyzer/latest/dart_element_element/InterfaceElement-class.html)。再按定义库查询接收者类型的具体方法、获取器或设置器。视为执行候选前检查 `status`。 |
| `overrides` | `edge` · `local` · `base` | `io` 表示一次[直接重写](https://pub.dev/documentation/analyzer/latest/dart_element_element/InterfaceElement/getOverridden.html)。从替换后的上级声明向本地声明比较。同一源码对可能有多条继承路径。 |
| `routes` | `route` · `owner` · `base` · `contextual` · `interface` · `selected` | `ir` 记录具体接收者上级类型自身声明的成员。先应用接收者上级类型实参，再比较替换后的成员与选中的成员。包含接收者自身未重写的继承实现。 |
| `comparisons` · `positions` · `parameters` | `comparison` · `member` · `ordinal` | `same` 表示成员记录相同。对 `ic` 比较见[形参变化](flutter-implementation-types.md)。 |

以电子表格运算符开头的名称添加 `name:` 前缀。设置器键以 `=` 结尾。负号一元运算使用分析器键 `unary-`。改用显示名称 `-` 会改变 `13` 个查询结果并遗漏 `11` 个上级类型替换匹配。其余 `3` 个一元位置为本所有者上无具体查询结果的抽象声明。

## 范围核对

| 检查 | 计数与限制 |
| --- | --- |
| [访问路径](flutter-access-paths.md) | `57,275` 条实例路径中导出 SDK 所有者的 `56,563` 条在位置、方向、本地标记、签名和抽象状态上相符。其余 `712` 条属于依赖所有者。完整调查增加 `91` 个未导出公开所有者的 `1,310` 个公开位置以及私有所有者的 `41,727` 个公开位置。 |
| [直接配对](flutter-dispatch.md) | `10,142` 行与先前声明扫描顺序一致。`962` 行指向 SDK 集合外。其余 `9,180` 行对应 `9,115` 个来源、目标、方向组合。 |
| `routes` | `2,611` 个具体所有者有路径。`101,578` 条路径中 `3,745` 条因类型替换改变上级记录。按声明比较，`74,048` 条相同，`27,507` 条改变，`23` 条没有查询结果。路径仍可返回抽象目标。 |
| `members` | `38,904` 个记录含 `230` 个依赖记录及 `26` 个扩展类型表示。`native` 标记外部声明。读取获取器或写入设置器无法证明屏幕变化。 |

`x` 和 `d` 复用[外部目标](../evidence/flutter/3.50.4/external-targets.tsv)与[源码标识](../evidence/flutter/3.50.4/external-sources.tsv)。共享表链接额外的 `ix` 和 `id`。嵌入的 `_js_types/js_types.dart` 与固定 SDK 的 `_internal/js_shared/lib/js_types.dart` 逐字节相同。保留所有单元作为总体。移动结论只采用移动单元选择。

## 结果复核

使用固定分析器和[覆盖配置](flutter-decisions.md)重查。最后两次扫描的 `714` 个单元、`0` 个错误、`247` 个警告、`877` 条信息、所有者和查询、直接重写、接收者路径及配对测试均一致。通过替换后上级类型的接口映射再次查询，每条路径的声明和函数类型均匹配。重读 `51` 个共享文件核对 `367,364` 行、`45,559` 个不同源码位置及所有接收者、参数位和比较关联。两次查询使用同一分析器，属于静态证据。
