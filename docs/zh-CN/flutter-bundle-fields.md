[English](../en/flutter-bundle-fields.md) | 简体中文 | [한국어](../ko/flutter-bundle-fields.md)

# Flutter 主题证据表说明

[结果](flutter-bundles.md) · [界面案例](flutter-bundle-cases.md) · [选择规则](flutter-bundle-controls.md) · [其他 UI 输入](flutter-bundle-extra.md)

[dui `cbc1b4b28`](https://github.com/de-novo/dui/tree/cbc1b4b280e4852ecb0be588dfd56065b34fcb37) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

使用[登记表](flutter-registry-fields.md)的 `fr`、[记录](flutter-record-fields.md)的 `sdk` 与源码位置、[实现关系](flutter-implementation-fields.md)的 `im` 和[输入路径](flutter-handoff-fields.md)。局部 ID 仅适用于这 `17` 个制表符分隔表（`27,434` 行）。保留前导 0。短横表示无条目。路径、类型、源码和 JSON 之外的列表用逗号分隔。

| 资料 | 行 | 键与解读 |
| --- | --- | --- |
| [`roots`](../evidence/flutter/3.50.4/bundles/roots.tsv) | 218 | `fr`。原始与目标类型、中间操作、可空性、父项及接收者。`paths` 含嵌套使用。`roots`、范围和输出计数仅用本起点。 |
| [`paths-01`](../evidence/flutter/3.50.4/bundles/paths-01.tsv) · [`paths-02`](../evidence/flutter/3.50.4/bundles/paths-02.tsv) | 7,000 + 4,618 | `fp`。依次读取 `trail` 与 `edges`。`steps` 为访问方式，`nullable` 列出声明可空的输入。`relation` 优先标明缺失步骤，其次为目标可空。`route` 与 `destinations` 对应末端。 |
| [`fields`](../evidence/flutter/3.50.4/bundles/fields.tsv) | 3,145 | `fe`。父项与成员。将中间操作前后的 `raw` 与 `value` 取值器同登记成员对照。 |
| [`owners`](../evidence/flutter/3.50.4/bundles/owners.tsv) · [`getters`](../evidence/flutter/3.50.4/bundles/getters.tsv) | 164 + 2,271 | `id`、`pg`。只含根或具体比较使用的类型和相关读取。`fr` 按名匹配，`reached` 共享声明。`extra` 指向单独的 UI 检查。 |
| [`receivers`](../evidence/flutter/3.50.4/bundles/receivers.tsv) · [`overrides`](../evidence/flutter/3.50.4/bundles/overrides.tsv) | 165 + 2,332 | `fb` 按结果类型、预期所有者与具体候选分组。结合 `fr` 核对字段。同一类型可参与多次比较。 |
| [`resolvers`](../evidence/flutter/3.50.4/bundles/resolvers.tsv) | 78 | `fr`。声明的 `resolve` 签名、返回类型、出现次数与直接父项数。 |
| [`shared`](../evidence/flutter/3.50.4/bundles/shared.tsv) | 5,119 | 按根、部位、状态、键列重复组。`paths` 为全部路径，`leaves` 为不同末端。路径可属于多个属性。 |
| [`states`](../evidence/flutter/3.50.4/bundles/states.tsv) · [`controls`](../evidence/flutter/3.50.4/bundles/controls.tsv) | 38 + 201 | 原始状态、规范化词和示例。`qr` 关联两种假设查询任一可选的实际[规则项](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/control-parts.v1.json)。`holderLinks` 与 `leafLinks` 按行统计路径。 |

| 资料 | 行 | 补充 UI 检查 |
| --- | --- | --- |
| [`extra`](../evidence/flutter/3.50.4/bundles/extra.tsv) · [`inputs`](../evidence/flutter/3.50.4/bundles/inputs.tsv) | 109 + 1,009 | `fm`。额外成员或构造输入名及其 `FA` 案例。以 `input` 连接有实参的 `74` 个构造器。分开记录名称、存储字段、取值器与使用证据。 |
| [`secondary`](../evidence/flutter/3.50.4/bundles/secondary.tsv) | 843 | `fr` 或 `fm`。[内容](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/content.v1.json)、[动效](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/motion-inputs.v1.json)、[上下文](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/native-surroundings.v1.json)的位置从 0 开始。前两表匹配完整路径模式，上下文用精确名称。`first` 和 `also` 表示表内顺序。 |
| [`decoration`](../evidence/flutter/3.50.4/bundles/decoration.tsv) | 60 | 字段与主题数据的 UI 取值器并集。`read` 仅定位 `applyDefaults` 内的主题读取。 |
| [`contrast`](../evidence/flutter/3.50.4/bundles/contrast.tsv) | 64 | `ftm`。存在位、环境与有序备选。`selected` 为 SDK 分支。`forced`、`system`、`other` 为映射工具的强制根、系统基础与额外外观。`new` 与 `usual` 需另核默认值。 |

## 复核

1. 从 [Flutter 输入](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/native-inputs/flutter.v1.json)将各 `of` 匹配到限定所有者相同的登记成员。检查循环并下探至末端。反向从末端追踪必须复现同样的 `11,618` 条有序路径。分开计算汇总与单条路径。
2. 使用[固定分析器环境](flutter-registry-access.md)。检查实际、操作后及目标取值器，并检查操作后类型已索引的移动端具体子类型。左侧为来源。位串依次为相等、双向子类型、双向严格赋值、提升为非空后双向子类型、左右两侧接受空值。每对均先从左至右。查询缺失时无位串。
3. 核对声明和实现 ID、构造存储、规则模式、状态词汇与部位键。重新计算重复组和亮度案例。[同一版本](flutter-registry.md)的 `4,051` 个登记访问签名全部匹配。后续观测时复核项目特有的覆盖。
