[English](../en/flutter-registry-writes.md) | 简体中文 | [한국어](../ko/flutter-registry-writes.md)

# Flutter 定义、选择与模型写入

[登记输入](flutter-registry.md) · [数据表说明](flutter-registry-fields.md) · [读写](flutter-registry-access.md) · [字段路径](flutter-registry-storage.md) · [类型变化](flutter-registry-values.md) · [对照步骤](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`receivers`](../evidence/flutter/3.50.4/registry/receivers.tsv) · [`definitions`](../evidence/flutter/3.50.4/registry/definitions.tsv) · [`writes`](../evidence/flutter/3.50.4/registry/writes.tsv) · [`lookups`](../evidence/flutter/3.50.4/registry/lookups.tsv) · [`readers`](../evidence/flutter/3.50.4/registry/readers.tsv) · [`destinations`](../evidence/flutter/3.50.4/registry/destinations.tsv) · [`gaps`](../evidence/flutter/3.50.4/registry/gaps.tsv)

先查实际接收者的 `fr`。`366` 个[定义](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native.v1.json)与 `2,251` 个别名共享规则，包含 `2,568` 个关联键和 `49` 个无直接写入的键。[其他输入](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native-inputs/flutter.v1.json)包括 `218` 个组合输入和 `905` 个已评估缺口。组合本身无直接写入，展开后可产生子输入。

## 保留目标部位和状态

对于已知键，[查询](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/inputs/mod.rs#L224)采用其自身登记项。通过 `fromID` 解析一层别名。保留输入上下文。[展开](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/inputs/bundles.rs#L123)用 `/` 连接非空部位。从传入的 `on` 开始，依次附加别名或组合的 `localOn`、定义的 `ruleOn` 和传入的 `inner`。在前一状态上追加登记状态。表中 `on` 和 `state` 仅包含登记增加的部分。

别名中 `807` 个添加部位，`269` 个添加状态，`133` 个两者都加。有 `5` 个别名与定义都追加部位。保留 `CupertinoListSection.additionalDividerMargin` 和 `dividerMargin` 的 `divider/line`、`CupertinoListTile.leadingSize` 的 `leading/indicator`、`RawScrollbar.trackRadius` 与 `ScrollbarPainter.trackRadius` 的 `track/thumb`。另行核对实际目标。

## 展开分支后计数

| 阶段 | 数量 | 检查 |
| --- | --- | --- |
| `rw` | 612 | 单项 `188` 个、数组位置 `423` 个、列表 `1` 个。保留每处对应的规则选项。 |
| `ra` | 640 | `593` 个固定位置及另外 `19` 个位置的 `47` 个选项。[选择器](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/resolution/bindings.rs#L11)识别输入缺失。若有指定则查 `fallback`。 |
| `select` · `fixed` | 634 | 将选中对象的键[覆盖](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/inputs/declarations/catalog.rs#L36)到基础项。保留 `6` 个跳过选项用于负向对照。 |
| `values` | 485 | 分布在 `207` 个有效选项。另有 `62` 个使用 `constant`。结合单位和条件查看[`57` 个登记类型](flutter-conversion.md)。 |
| 目标属性 | 694 | 主属性 `634` 次、镜像 `4` 次、附加 `56` 次。按[矩阵采集器](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/tools/check/src/matrix/sources.rs#L65)处理，去重后 `360` 个定义得到 `651` 个定义与属性对。 |

`fr2273` 的关联输入 `fr2272` 决定 `ra185` 和 `ra186`。关闭遮蔽时跳过写入。`fr3219` 的关联输入 `fr3215` 选中 `ra398` 至 `ra401` 的 `4` 项，跳过 `ra402` 至 `ra406` 的 `5` 项。此规则缺失时采用字符串键 `null`。分别记录缺失、显式 null 和未知名称。

## 双向重建

展开别名后按接收者和属性去重。`8,474` 对中，`8,380` 对只在主属性中出现。另有 `88` 对只来自 `also`，例如 `fr0528` 的 `position`、`top` 和 `transform`。另有 `4` 对只由镜像给出，包括 `fr3445` 的 `right`。余下 `2` 对在 `fr1893` 同时出现在主属性和镜像中，`ra158` 与 `ra159` 交换两侧。对同一部位提供竞争输入，核对实际方向和最终取值。

`6` 个空写入列表属于 `fr3155`、`fr3215`、`fr3256`、`fr3280`、`fr3315` 和 `fr3548`，有 `43` 个别名。逐值检查实际的 [`noEffect` 列表](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/resolution/bindings.rs#L194)。其他值需另有证据。独立规则列标出 `905` 个缺口中的 `216` 条周边规则和 `2` 条绘制路径。`111` 个部件输入在 `needs` 指向登记名。调查周围对象如何使用它，在确认使用处、单位和最终值后再给写入归因。
