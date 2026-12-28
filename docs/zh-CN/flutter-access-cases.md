[English](../en/flutter-access-cases.md) | 简体中文 | [한국어](../ko/flutter-access-cases.md)

# Flutter 访问路径对照

[查找](flutter-access-paths.md) · [连接规则](flutter-access-rules.md) · [继承定义](flutter-access-bases.md) · [场景](flutter-scenario-index.md)

[dui `6b830816f`](https://github.com/de-novo/dui/tree/6b830816f712b2d1431c2505f60347ad2fcce82a) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

将这些对照用于已有[状态](flutter-lifecycle-scenarios.md)、[编辑](flutter-edit-scenarios.md)及[输入](flutter-interaction-scenarios.md)场景。以下为固定版本静态预期，未收集运行结果。改变单个属性时固定所有者、导入、帧和其他输入。

| 起点 | 改变一项输入 | 结果判别 |
| --- | --- | --- |
| `sdk39513` · `x0302` · `sdk39520` | 对 [`TextEditingController.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L300) 赋相等编辑值，再仅改变合法选区。启用断言后将组合范围扩至文本之外重复。 | Flutter 设值器检查组合范围并委托给 `x0303`。比较 [`d12:555C7`](../evidence/flutter/3.50.4/external-targets.tsv) 和 `x0302`。相等会停止通知。分别读取完整编辑值并记录监听调用次数。 |
| `sdk31807` · `x0311` · `x0312` · `x0315` | [设置登记器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L267)，重复同一对象，再更换并清除。分别有无[可选内容](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L295)重复。 | 对比监听接入与登记成员状态。重新赋相等登记器会提前返回。分别核查旧、新所有者并保留选中的 `SelectionGeometry`。 |
| `x0295` | 强制最大长度 `1`，比较一个分解重音字母及随后增加第二字母的情况。再改变组合状态和强制策略。检查[截断位置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L545)。 | 比较[字素扩展](../evidence/flutter/3.50.4/access/dependencies.tsv)与选区和组合偏移。分别计用户感知字符及 UTF-16 码元。记录接受的文本、范围和延迟截断。 |
| `x0421` · `x0376` | 单位矩阵改为父级内部平移。固定子项和指针坐标，切换 [`transformHitTests`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1606)。 | 对比布局边界、绘制位置和[命中映射](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2719)。核对原始及平移位置。不可逆变换单独检查。 |
| `x0157` | 对字节 `01 02 03 04` 按各显式字节序、省略字节序及缺末字节情况[读取无符号值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/serialization.dart#L199)。 | 大端为 `0x01020304`，小端为 `0x04030201`。包装层省略时用 `Endian.host`。将值用于消息前检查字节偏移与失败。解码本身无法决定显示。 |
| `sdk31306` · `sdk31311` · `sdk30880` | 对比绘制前后[具体图层读取](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1238)，再从合适接收者核对[受保护写入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3171)。 | `BackdropFilterLayer?` 和 `ContainerLayer?` 属于不同访问侧。区分空值、复用及替换。继承写入不会产生公开配置输入。 |
