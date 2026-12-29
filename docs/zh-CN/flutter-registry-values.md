[English](../en/flutter-registry-values.md) | 简体中文 | [한국어](../ko/flutter-registry-values.md)

# Flutter 输入类型和接收值的比较

[追踪全部仅同名对](flutter-origin-spelling.md) · [证据](flutter-origin-fields.md)

[登记输入](flutter-registry.md) · [数据表说明](flutter-registry-fields.md) · [读写](flutter-registry-access.md) · [字段路径](flutter-registry-storage.md) · [模型写入](flutter-registry-writes.md) · [对照步骤](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`comparisons`](../evidence/flutter/3.50.4/registry/comparisons.tsv) · [`reads`](../evidence/flutter/3.50.4/registry/reads.tsv) · [`sides`](../evidence/flutter/3.50.4/registry/sides.tsv)

按 `input` 和 `fr` 关联。左侧是参数类型，右侧是接收者类型代入后的取值器返回类型，`fr2921` 则为设值器参数。名称匹配使用所属类型和公开参数名，包含位置参数。仅凭名称无法证明值被接收、存储或转换。

| `match` | 同名 | 异名 | 含义 |
| --- | --- | --- | --- |
| `storage` | 3,923 | 1,271 | 依赖指向选中字段。查看[步骤](flutter-registry-storage.md)。 |
| `read` | 580 | 1,540 | 取值器读取可达字段。`461` 个取值器体内的 `999` 处引用形成 `2,420` 条关联，其中 `4` 条延后。需核对实际实例与分支。 |
| `name` | 49 | 0 | 本次只匹配到名称。检查工厂目标、计算读取或独立控件。 |

并集为 `5,314` 个位置与 `3,524` 个键之间的 `7,363` 次比较。剩下的 `216` 个键含 `81` 个关联项、`1` 个组合项和 `134` 个未转换项，需从静态成员、引擎结果等实际来源检查。`owners` 将登记类型与构造函数所属类型比较。`self` 为相同，`base` 为上级，`child` 为下级，`other` 为双向均无记录关系。嵌套对象或同级类型也可以到达同一字段。

## 核对两个类型方向

从左读 `bits` 的 `9` 位。依次为分析器类型相等、双向子类型、双向[严格可赋值性](https://pub.dev/documentation/analyzer/latest/dart_element_type_system/TypeSystem/isAssignableTo.html)、提升至非空后的双向子类型、左右各自是否允许 null。每对先读正向。记录来自固定分析器。

`same` 有 `5,324` 对，`leftNull` 和 `rightNull` 各 `425` 和 `47` 对，后两类提升至非空后双向子类型都成立。`narrow` 有 `7` 对，`wide` 有 `22` 对，仅提升后更窄的 `narrowNN` 有 `7` 对。`neither` 有 `1,531` 对。用字符串构造更大的对象时，即便外层表达式有效也可得到此结果。`sides` 比较别名至定义，或次要写入端至主读取端。别名的[类型分类](flutter-alias-types.md)也按此方向。

## 十二个同名比较需再核对

`4,552` 个同名匹配中有 `4,198` 个类型相等，另有 `342` 个在去除外层可空性后一致。以下 `12` 个的值域还有差异。

| 输入 | 接收者 | 读取与对照 |
| --- | --- | --- |
| `sdk00351.1` · `sdk00351.3` | `fr0259` · `fr0261` | [`Color.from`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L153) 接收浮点透明度和绿色。旧[整数通道](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L221)乘 `255`、舍入并限制范围。输入 `0.5` 时这些通道应为 `128`。同时保留颜色空间和浮点分量。 |
| `sdk00357.3` · `sdk00362.2` | `fr0260` | [`Color.fromARGB` 和 `Color.fromRGBO`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L178) 接收整数 `g`。用 `255` 和 `256` 对照低字节除以 `255` 的结果。区分归一化 `g` 和 `green`。 |
| `sdk11077.36` · `sdk11794.19` · `sdk11925.2` · `sdk27473.20` | [`fr0946`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker_theme.dart#L425) · [`fr1072`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L397) · [`fr1084`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_theme.dart#L55) · [`fr2408`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time_picker_theme.dart#L277) | 向 `Object?` 位置传入 `null`、`InputDecorationTheme` 和 `InputDecorationThemeData`。核对可空数据取值器。用其他对象检查断言，另查后续转换。 |
| `sdk27075.5` · `sdk27075.43` | [`fr2345`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L389) · [`fr2307`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L535) | `ThemeData` 从对应包装中取数据或直接接收数据，其他对象引发 `ArgumentError`。独立检查 null 默认值，提取后再核对登记的组合类型。 |
| `sdk39833.4` · `sdk39866.4` | `fr3236` | [`FadeInImage.memoryNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L227) 和 [`FadeInImage.assetNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L325) 接收字符串。追踪图像提供者及可选尺寸调整。用本地证据对照缓存尺寸和加载失败。保留登记原因 `element`。 |
