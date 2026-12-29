[English](../en/flutter-registry-access.md) | 简体中文 | [한국어](../ko/flutter-registry-access.md)

# Flutter 登记路径的读取与写入

[登记输入](flutter-registry.md) · [数据表说明](flutter-registry-fields.md) · [字段路径](flutter-registry-storage.md) · [类型变化](flutter-registry-values.md) · [模型写入](flutter-registry-writes.md) · [对照步骤](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`receivers`](../evidence/flutter/3.50.4/registry/receivers.tsv) · [`sides`](../evidence/flutter/3.50.4/registry/sides.tsv) · [`style`](../evidence/flutter/3.50.4/registry/style.tsv)

使用固定 SDK 的[导出接口](flutter-access-paths.md)、库和所属类型标识。仅去掉一次 `Flutter/` 前缀。实例名优先选读，否则选写。在声明类型上核对静态成员。此次选择排除构造函数。有另一方向时也单独保留。

## 一个路径的两个方向

| 来源 | 读 | 写 | 检查 |
| --- | --- | --- | --- |
| `reader` | 3,683 | 286 | 按 `target` 查[已发布声明](flutter-records.md)。隐式设值器可以与读取端共用字段。 |
| `internal` | 55 | 26 | 接收类型公开。上级成员来自 `7` 个隐藏类型。用[内部目标](flutter-access-bases.md)定位 `31` 个不同位置。 |
| `formal` | 1 | 0 | `fr2680` 使用表示成员 [`BaselineOffset.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985)。`sdk29852` 定位扩展类型。读取表示位置的 `double?` 值。 |
| 合计 | 3,739 | 312 | 只读 `3,428` 个，双向 `311` 个，只写 `1` 个。`4,051` 个方向对应 `3,943` 个不同目标。 |

选中的 `3,740` 个方向对应 `3,678` 个声明位置。`311` 个双向键中，`24` 个共享声明，`287` 个目标不同。`4,040` 个实例方向都与[接收者查询](flutter-implementations.md)的接口签名一致。`11` 个静态方向不参与动态选择。`195` 个实例行是 `typeOnly`，需另查具体接收者。即使已登记，也保留 `abstract`、`deprecated`、`protected` 和 `testing` 标记。

## 可写值与读回值的差别

代入接收者类型后，对照写入参数与取值器结果。`311` 个双向键中有 `309` 个值类型相等，另外 `2` 个仅写入时允许 null。两者都读回非空结果。分别追踪输入意图和后续结果。

| 键 | 输入 | 结果与对照 |
| --- | --- | --- |
| `fr2756` | [`RenderEditable.cursorHeight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1098) · `sdk30147` → `sdk30146` | 依次写入 `null`、`12`、`null`。存值变化会请求布局。换字体后对照 `preferredLineHeight` 和显式高度。重复最后的 null 检查相等返回。 |
| `fr2914` | [`RenderTable.rowDecorations`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L537) · `sdk32787` → `sdk32786` | 写入含空行的列表，再清空。比较原先读出的不可变列表与新读出的空列表。分别核对旧绘制器释放及后续绘制。查看位置 `318` 的 `eachRow`。 |
| `fr2921` | [`RenderTransform.transform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2617) · `sdk31448.1` | 此名称仅公开 `Matrix4` 设值器。比较平移矩阵和单位矩阵，记录变换后的绘制及命中坐标。别名指向的 `fr3699` 是另一个读取路径。 |

## 名称冲突与遗漏

`fr2583` 到 `fr2586` 的 `LinearBorder.bottom`、`end`、`start`、`top` 都有构造与读取。读取类型为 `LinearBorderEdge?`。此表中 `api` 缺名的 `4` 个方向来自 `CircularProgressIndicator` 与 `LinearProgressIndicator` 的 `color` 和 `valueColor`。保留[基类读取](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L100)，核对动画再确定最终颜色。
