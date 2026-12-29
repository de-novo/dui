[English](../en/flutter-origin-fields.md) | 简体中文 | [한국어](../ko/flutter-origin-fields.md)

# Flutter 值来源表

[分析结果](flutter-origins.md) · [系统和引擎](flutter-origin-system.md) · [对象值](flutter-origin-objects.md) · [几何与布局](flutter-origin-geometry.md) · [时序变化](flutter-origin-session.md) · [同名项](flutter-origin-spelling.md)

[dui `448fb8562`](https://github.com/de-novo/dui/tree/448fb856256a5aec3d160c156a64726b565a467c) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

沿用[登记表](flutter-registry-fields.md)和相同[源单元](../evidence/flutter/3.50.4/sources.tsv)、[成员标识](flutter-implementation-fields.md)、[引用标识](flutter-handoff-fields.md)。原传递表仅发布选定证据。此处新增行沿用完整顺序。短横线表示缺少关联，与 Dart 值区分。

## 八张表

| 文件 | 行 | 关联与限制 |
| --- | --- | --- |
| [`keys`](../evidence/flutter/3.50.4/origins/keys.tsv) | 255 | `fr` 保留原定义、路径、条件、源位置、候选与判断。`scenario` 将每键关联至一项对照。`readFields` 统计声明及所选目标体内直接读取字段、顶层变量与取值器的次数。`nearby` 保留隐式、`this` 或 `super` 接收者。 |
| [`dispatch`](../evidence/flutter/3.50.4/origins/dispatch.tsv) | 1,482 | 按所有者与含设值后缀的名称将 `fr + concrete` 接到[接口查找](flutter-implementation-types.md)。核对 `self` 或 `ir` 路径、实现位置与解析签名。 |
| [`bindings`](../evidence/flutter/3.50.4/origins/bindings.tsv) | 231 | 按 `rx` 步骤将所选字段关联到[构造存储](flutter-registry-storage.md)。`same` 表示接收者包含构造所有者，`child` 表示包含其子类型，`nested` 表示无此关系。参数到存储的方式另看 `grade`。 |
| [`members`](../evidence/flutter/3.50.4/origins/members.tsv) | 585 | `id` 定位原成员、选定实现、写入端或相邻声明。反查 `paths` 和 `nearby`。列出移动体内读、写、断言及初始化次数，另列测试及示例总数和各方向首个位置。 |
| [`writes`](../evidence/flutter/3.50.4/origins/writes.tsv) | 828 | `subject` 与 `site` 保留这些声明的显式写入与初始化引用。`W` 表示赋值，`S` 表示初始化。区分 `body`、`excluded`、`tests` 与 `example`。构造字段形参可见于 [`bindings`](../evidence/flutter/3.50.4/origins/bindings.tsv) 。 |
| [`spelling`](../evidence/flutter/3.50.4/origins/spelling.tsv) | 49 | `fs` 标记原同名对。检查移动选择、省略和[默认值标识](flutter-input-defaults.md)。`use` 列出参数引用。`forward` 与 `back` 是边集合。只有 `give` 与 `take` 是到 `meet` 的有序路径。 |
| [`steps`](../evidence/flutter/3.50.4/origins/steps.tsv) | 83 | 沿 `hv` 从 `source` 到 `target`。保留参数绑定、表达式形式、可能的计算与所有者。设值器可能在赋值前返回。 |
| [`uses`](../evidence/flutter/3.50.4/origins/uses.tsv) | 785 | `hr` 关联 `body` 与 `source`。保留接收表达式、阶段、延迟执行、测试及周围运算。`member` 有 `710` 条，`input` 有 `51` 条，`back` 有 `81` 条，其中 `57` 条与 `member` 重叠。 |

## 复核关联

在[接收者](../evidence/flutter/3.50.4/registry/receivers.tsv)选 `named = storage = getter = 0`，在[比较表](../evidence/flutter/3.50.4/registry/comparisons.tsv)另选 `match = name`。两组键不重叠，合计 `237` 个原目标。对移动范围每个具体类或枚举取自身及解析后的基类型。要求目标接收者在其中。避免扩展到继承取值器的全部使用者。

`243` 个键在 `399` 个类型上关联 `905` 个不同接口槽及 `366` 个选定目标。另有 `8` 个静态键、`1` 个扩展类型表示和 `3` 个缺少本地具体接收者的基成员，分别是 `SearchDelegate.leadingWidth`、`ThemeExtension.type` 和 `ShaderWarmUp.size`。后者仍可有基础实现。

字段关联含 `225` 个不同输入。首组 `204` 条路径到达同一所有者的 `202` 个输入。第二组 `27` 条中同所有者 `9` 条、子类型 `11` 条、其他嵌套关系 `7` 条。与同名搜索分开。同名搜索沿移动体内绑定、赋值、初始化及传参到首个字段或局部值。从候选成员沿取值器、更新及直接结果或成员调用追踪。每个可达声明保留一条最短路径，包括条件使用与计算。未假设一般别名解析、返回值替换、调用顺序或分支可达。`33` 对对应 `29` 个不同字段。无交集时查看 [`FO58–74`](flutter-origin-spelling.md) 的人工源码核对。

## 独立复计

原目标与具体目标合计 `433` 个，再加 `42` 个写入端和 `110` 个相邻依赖。`585` 个声明的 `33,000` 条引用占 `32,999` 个位置。[`u011:1373C12`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1373) 同一操作既读又写。两份分析器结果按声明、来源和类别核对的 `15,244` 条 SDK 引用计数相同，`647` 个 SDK 写入或初始化位置全部一致。其中 `3` 处属于排除文件。测试与示例引用仅作使用证据。

回读 `4,298` 行，所有选定接收者路径、字段关联及收录路径均与[固定表](flutter-registry.md)和源位置核对。此检查无法确定运行调用或产品支持。
