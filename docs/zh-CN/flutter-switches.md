[English](../en/flutter-switches.md) | 简体中文 | [한국어](../ko/flutter-switches.md)

# Flutter 按值选择模式

[分支查询](flutter-branches.md) · [字段指南](flutter-branch-fields.md) · [取值路径](flutter-switches.md) · [有限域用例](flutter-branch-finite.md) · [其他模式](flutter-branch-open.md) · [复核步骤](flutter-branch-runs.md) · [检查](flutter-guards.md)

[dui `096a34a4b`](https://github.com/de-novo/dui/tree/096a34a4b8012a86056bde36c13030c4a744c2d3) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`selectors.tsv`](../evidence/flutter/3.50.4/branches/selectors.tsv) · [`arms.tsv`](../evidence/flutter/3.50.4/branches/arms.tsv) · [`choices.tsv`](../evidence/flutter/3.50.4/branches/choices.tsv) · [`variants.tsv`](../evidence/flutter/3.50.4/branches/variants.tsv) · [`relations.tsv`](../evidence/flutter/3.50.4/branches/relations.tsv)

`1,253` 个开关对象中，`1,089` 个可从声明类型确定有限检查集合。列出 `4,083` 个假设输入。`3,970` 个由首个匹配的模式直接确定目标，`76` 个因之前的模式均失败而进入默认分支。`37` 个还受守卫影响。[有限域用例](flutter-branch-finite.md)说明如何改变守卫。类型内的值仍可能无法到达该位置。

| `family` | `switch` | `switchValue` | 分支 | 有限位置 | `direct` | `default` | `guard` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `public` | 488 | 469 | 3,320 | 957 | 3,476 | 29 | 22 |
| `other` | 48 | 39 | 300 | 87 | 288 | 24 | 7 |
| `external` | 2 | 1 | 11 | 3 | 11 | 0 | 0 |
| `bool` | 6 | 11 | 41 | 17 | 35 | 2 | 4 |
| `record` | 5 | 43 | 201 | 25 | 160 | 21 | 4 |
| `source` | 53 | 88 | 561 | 0 | — | — | — |
| 合计 | 602 | 651 | 4,434 | 1,089 | 3,970 | 76 | 37 |

`public` 表示原[枚举值表](flutter-input-defaults.md)中用于开关的 `142` 种类型，`other` 表示其余枚举中用到的 `52` 种，`external` 表示三种依赖类型。新增 `variants.tsv` 保留原表外全部 `79` 种 SDK 枚举的 `351` 个常量以及依赖中的 `11` 个常量。与原有 `911` 个合计 `1,273` 个。内部所属类型上的公开名称未必对外导出。

[外部来源](../evidence/flutter/3.50.4/external-sources.tsv)中的 `d01` 为 Dart，`d12` 为 `listen`。`web` 仅指本地 SDK 中的 `sky_engine/lib/ui_web/ui_web/browser_detection.dart`。移动范围排除 [`cb05927`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_platform_web.dart#L51) 和 [`cb26609`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_web.dart#L169)，共 `9` 个取值选择和 `9` 个分支。独立软件包见[软件包对比](flutter-packages.md)。

## 读取路径

| 键 | 规则 |
| --- | --- |
| `selectors.tsv` · `subject` · `target` · `nullable` | 按 `subject` 关联表达式。枚举按身份解析，保留每个位置[记录](https://dart.dev/language/records)分量，在可空处加入 `null`。`values` 为零表示此处未枚举。 |
| `arms.tsv` · `selector` · `ordinal` · `pattern` | 按源码顺序读取。`any` 为逻辑或，`record` 要求各位置均匹配，`some` 要求非空。`v` 为原始值。`literal`、`binding` 等带位置的形式需查源码。内层条件见 `forms` 与 `bindings`。 |
| `guard` · `labels` · `empty` · `fallback` | `55` 个开关守卫和 `5` 个模式 `if` 守卫关联 `cp`。四个显式语句标签须另查跳转。`fallback` 标出 `38` 个默认标签和 `85` 个无守卫且无类型的通配符。 |
| `destination` · `first` · `second` | `920` 个空标签中，`871` 个共用后续非空主体，`49` 个到达 `end`。取目标的首位置。主体仍可能跳转或提前退出。 |
| `choices.tsv` · `slot` · `identity` · `value` | 每行是一个有类型的值或有序元组。`slot` 仅在该选择式内有效。枚举声明顺序见相应枚举值文件的 `ordinal`。 |
| `resolution` · `candidates` | 按顺序读取 `arm:mode:destination`。守卫为假时进入下一候选。命中空标签时共用主体，无需测试下一标签。`pass` 表示在条件语句之后继续。 |

`48` 个模式条件包含 `38` 个语句和 `10` 个集合元素。[`cb03454`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/menu_anchor.dart#L636) 和 [`cb03455`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/menu_anchor.dart#L660) 各有 `4` 个[动画状态](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation.dart#L22)，计入 `8` 行。反向或已关闭时关闭请求提前返回。完成或正向时打开请求提前返回。其余 `46` 个条件和含 `23` 个记录的 `164` 个开放开关对象保留作[源码核查](flutter-branch-open.md)。

## 独立核对

沿用[分析配置](flutter-decisions.md)解析 `714` 个单元的身份。模式遍历报告 `0` 个错误、`247` 个警告和 `877` 条信息。再次从表中还原全部有限域、匹配各[模式](https://dart.dev/language/pattern-types)，核对 `4,091` 个候选列表及守卫引用。这能核对同一源码数据的转录和关联，无法独立确认执行。

[平台分析](flutter-platform-choices.md)另行记录了 `156` 处的 `834` 个分支。含一个可空情况在内的 `937` 个值，在两次读取中均得到相同源码目标。Android 和 iOS 在 `107` 处分开，在 `49` 处共用主体。两组都需要宿主对比。
