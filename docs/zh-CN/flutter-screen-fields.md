[English](../en/flutter-screen-fields.md) | 简体中文 | [한국어](../ko/flutter-screen-fields.md)

# Flutter 界面证据表

[界面影响](flutter-screen-effects.md)

[dui `aad4cc321`](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

10 张表共 6,459 条数据。以制表符分隔，横线表示缺失。数组位置从 0 开始，样例 ID 和 `fc` 规则序号从 1 开始。后项可能生效时保留原始次序。链接以[审查版本](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea)为准。

## 按完整路径和位置关联

| 文件 | 行 | 含义 |
| --- | --- | --- |
| [`inputs`](../evidence/flutter/3.50.4/effects/inputs.tsv) | 905 | 每项一个[登记表](flutter-registry-fields.md) `fr` 键。`reason` 与 `group` 保留原判定，`route` 与 `op` 表示独立路径，`role` 是原 SDK 分类，`inspect` 与 `when` 选择新对照。 |
| [`families`](../evidence/flutter/3.50.4/effects/families.tsv) | 139 | 通过 `family` 关联本地化 `page` 及锚点。`keys` 为所审名称的 ID。`FX` 末列包括所有登记输入及匹配样例，即使 `assessed` 为 0。 |
| [`operations`](../evidence/flutter/3.50.4/effects/operations.tsv) | 74 | 每个 `fx` 对应一个操作。列出入口、计算位置及样例数。`possible` 汇集各样例的属性名。组合样例计入每个匹配操作。 |
| [`bindings`](../evidence/flutter/3.50.4/effects/bindings.tsv) | 427 | [Flutter 规则](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/rules/input/native-surroundings.v1.json)中的 `rule` 和 `slot` 位置。`options` 保留其余字段。`tags` 为整条事实的精确标签，`facts` 还包括无标签的输入。 |
| [`cases`](../evidence/flutter/3.50.4/effects/cases.tsv) | 500 | [样例 ID](flutter-fixtures.md) 为 `SC`、`SE`、`SF`、`SP`。`source` 指向原样例。`expected` 描述存档 `gives` 列表。 |
| [`facts`](../evidence/flutter/3.50.4/effects/facts.tsv) | 902 | `F` 标注 623 条主事实，`A` 标注 279 条上下文。保留 `on`、`unit` 和 `direction`。`around` 中的名称匹配不会启动分派。 |
| [`readers`](../evidence/flutter/3.50.4/effects/readers.tsv) | 593 | 去重的事实路径。按包括部位后缀的 `input` 关联。`site` 使用[源码单元](flutter-record-fields.md)。`observe` 指出与构造器参数对应的公开查询。 |
| [`choices`](../evidence/flutter/3.50.4/effects/choices.tsv) | 381 | 主输入值内的 `api` 出现位置。按 `fact` 和 `location` 关联。`eligible` 表示名称可选中规则。嵌套代码和回调结果仍有条件。 |
| [`targets`](../evidence/flutter/3.50.4/effects/targets.tsv) | 1,359 | 以 `case`、`group`、`role` 和 `index` 关联。区分 91 个[属性](flutter-paint-evidence.md)的 1,346 次样式与 13 条绘制命令。`directProperty` 仅检查名称归属。 |
| [`labels`](../evidence/flutter/3.50.4/effects/labels.tsv) | 1,179 | 每个位置的 `proves` 标签，包括上下文 539 项和内容 640 项。`parent` 记录接收路径或外层值。`location` 在上下文从样例起，在内容从控件起。 |

## 计算位置

| `decision` | 操作 | 规则 | 输入 | 审查项 | 路径 |
| --- | --- | --- | --- | --- | --- |
| `direct` | 40 | 249 | 265 | 69 | 从[适配器](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/flutter.mts#L5)进入 Rust 的 [Flutter 分派](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/crates/dui-native-map/src/flutter/mod.rs#L268)。 |
| `delegated` | 25 | 84 | 105 | 99 | 处理器准备输入，使用其他 Rust 计算，包括[视口](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/crates/dui-native-map/src/placement/viewport/mod.rs#L124)、[方向](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/crates/dui-native-map/src/resolution/controls/direction.rs#L70)和[凹口](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/crates/dui-native-map/src/drawing/notch.rs#L147)。 |
| `adapter` | 9 | 55 | 57 | 48 | 直接判断或运算位于[成对事实](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/paired-facts.mjs#L7)或[返回值](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/callback-results.mjs#L15)。通用辅助和后续转换另计。 |

388 条规则的输入名称互不重叠。427 个名称中已关联 205 项、审查项 216 个、`noWrites` 3 项（图标和主题缩放、选择控件）、登记外 3 项（轮播初始项和首项、下方滚动状态）。461 次主输入中有 436 个整项匹配标签。规则可能产生、修改或抑制其他属性。CLI 可达性见[工具边界](flutter-migration.md)。

在[转换边界](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/scripts/platforms/convert.mjs#L162)区分[选值](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/chosen-values.mjs#L54)和[操作顺序](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/surroundings.mjs#L101)。保留来源位置。前项可能消耗或替换后续输入。[上下文读取](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/surroundings.mjs#L88)依次核对平台、部位、最后匹配及[物理量转换](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/surroundings.mjs#L73)。`SC099-A0` 的名称匹配 `FX61`，样例实际使用 `FX41`。

## 全部样例的分类

- 418 个样例在主路径上有一个操作。另有 8 个组合，其中裁剪和回调 5 个、滚轮组合 3 个。14 个裁剪样例预期输出为空，应先检查主动移除。
- 49 个无直接操作的样例有具名选值候选，分别是系统 19、色阶 14、外观 9、主题 6 和进度 1。381 个嵌套 API 名称中 332 个无此规则。仅名称符合无法证明选择。
- 21 个两者均未匹配的样例已有主样式键关联。4 个通过 `size` 进入[绘制路径](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/scripts/platforms/surroundings-proofs.mjs#L37)。蒙版和画布区别见 `SC234–237`。
- 593 条路径中登记键 549 个、登记外且有 SDK 目标的绑定 3 个。另有 32 个 SDK 直接读取或调用、4 个带部位的 `RenderBox.size`。另查[继承的亮度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L455)和[公开参数](../evidence/flutter/3.50.4/inputs/cupertino-02.tsv) `sdk04414.2`。其[私有存储](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/interface_level.dart#L44)可由 [`of`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/interface_level.dart#L51) 公开查阅。其余 3 个为外供的字体族、下划线度量及 Android 中性色。

## 关联的证明范围

| `match` | 输入 | 解释 |
| --- | --- | --- |
| `M` | 393 | 同例有精确标签及输入名称。其中 226 指向整项事实、132 指向参数、33 指向嵌套值、2 指向访问器。 |
| `D` | 3 | `CC137` 配色标签在其他样例有精确输入。保留 `parent` 中的构造器名称。 |
| `P` | 65 | 仅有标签。按[样例关联](flutter-fixture-joins.md)核对嵌套值、别名及接收类型。 |
| `I` | 13 | 仅有输入。归因前需要单独对照。 |
| `none` | 431 | 这些样例中均未匹配。界面需要时使用 [`families`](../evidence/flutter/3.50.4/effects/families.tsv) 的 SDK 对照。 |

`hits` 统计[8 个样例文件](flutter-fixtures.md)中的结构化输入出现次数。`content` 给出 16 个类型成员名称完全匹配的内容规则来源。`ownerChoice` 是所属类型上的候选规则。两者均无法确定生效值。905 项中有 872 个 SDK ID，33 个指向内部源码位置。[`facts`](../evidence/flutter/3.50.4/effects/facts.tsv) 中缺少登记键的项可在 [`readers`](../evidence/flutter/3.50.4/effects/readers.tsv) 中另有 SDK 依据。

未来重放时，[上下文检查](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/scripts/platforms/surroundings-proofs.mjs#L66)要求完整结果、删除精确标签位置后出现差异、逐项移除上下文后产生待解结果。[内容检查](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/scripts/platforms/input-proofs.mjs#L79)有独立的整控件和替代规则。本次仅核对源码关联、字段匹配及存档预期。执行、应用无障碍和像素一致性均为 `unverified`。
