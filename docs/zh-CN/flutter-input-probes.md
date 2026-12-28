[English](../en/flutter-input-probes.md) | 简体中文 | [한국어](../ko/flutter-input-probes.md)

# Flutter 按输入位置对照取值

[位置查询](flutter-input-paths.md) · [省略与空值](flutter-input-defaults.md) · [枚举清单](flutter-enums.md) · [现有用例](flutter-argument-cases.md)

[dui `756beee0e`](https://github.com/de-novo/dui/tree/756beee0ef1d747d103c7885ea95736e0f1b4133) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

用 `probe` 选择首次变化，除有记录的依赖需要联动外固定其余输入。按外层类型或选定的精确类名互斥分类。各列统计全部位置、构造位置及分析器允许空字面量的位置。此处提出的观测均为 `unverified`。

| 类别 | 位置 | 构造 | 可传空值 | 对照内容 |
| --- | --- | --- | --- | --- |
| `binary` | 2085 | 1493 | 478 | 对照真假。可空标志分别检查继承和不确定状态。 |
| `enum` | 1932 | 1192 | 788 | 每次只换一个可公开选择的成员。合并等效结果前核查接收分支、平台及主题。 |
| `number` | 3612 | 1860 | 1142 | 保留单位。对每个已知边界检查相等、最邻近合法侧及拒绝侧。分别核查有限性与联动边界。 |
| `time` | 270 | 151 | 94 | 固定时钟、日历及区域。对照端点、允许时的零时长和变化一个时钟单位或一天。 |
| `text` | 1060 | 637 | 580 | 缩放及方向对照时固定内容。再按文本或模式类型允许的范围改变空值、换行或匹配。 |
| `record` | 1 | 1 | 1 | 对照整对缺失和完整值对。允许时固定一项改变另一项。 |
| `sequence` | 667 | 385 | 257 | 检查元素类型、长度、顺序及重复。类型化字节保留偏移、单位和对齐。 |
| `generic` | 226 | 68 | 87 | 在源调用处确认上界与实际类型，再比较该实例化类型接受及拒绝的值。 |
| `callback` | 1602 | 1149 | 1124 | 对照登记、调用、载荷、返回值和后续重建。仅在允许时检查缺失。 |
| `notify` | 408 | 251 | 218 | 固定初值及所有者。对照信号、替换及分离。异步值包含完成或错误。 |
| `resolved` | 337 | 236 | 336 | 对照空状态与可达组合。分别记录解析结果、回退值及控制器更新。 |
| `environment` | 1135 | 122 | 134 | 保持组件输入不变，改变一个继承设置。用本地覆盖交叉核对。 |
| `geometry` | 1880 | 739 | 720 | 按适用情形对照紧松约束、方向解析或坐标变换。区分布局、绘制及命中区域。 |
| `paint` | 2614 | 1727 | 2206 | 对照显式值及继承值。按适用情形保留色彩空间、透明度、边顺序、半径及裁剪上下文。 |
| `child` | 2012 | 1508 | 1325 | 固定祖先结构。对照身份、替换或父级关系。分开保留键与槽位。 |
| `typed` | 4330 | 1442 | 1538 | 其他类。追踪准确类型、构造或提供方及消费成员。不能据此推断数字区间、回调载荷或视觉效果。 |
| `dynamic` | 22 | 7 | 22 | 追踪消费方的转换、检查和查找。无类型限制的入口在下游仍可能拒绝值。 |
| `void` | 1 | 0 | 1 | [`PopupMenuDivider.represents`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/popup_menu.dart#L162) 有必填 `void` 位置，方法体恒返回假。独立核查结果与参数影响。 |

## 签名内部

嵌套[类型表](flutter-input-paths.md)在 `key` 上添加完整 `input` 和 `part` 路径。按点从左到右读取，从一编号。`presence` 表示回调参数必填或可选。`kind`、`type`、`typeSource`、`alias` 及 `aliasSource` 描述该部分。`suffix` 的 `none` 与 `question` 记录解析后的类型写法。泛型仍可能需代换。

- `CupertinoApp.routes` 的 [`sdk02418.5`](../evidence/flutter/3.50.4/nested/cupertino-01.tsv) 中 `type1` 是字符串键，`type2` 是构建器。`type2.arg1` 是上下文，`type2.return` 是组件。注册路由无法证明访问过。
- `CupertinoDatePicker.selectionOverlayBuilder` 的 [`sdk02835.16`](../evidence/flutter/3.50.4/nested/cupertino-01.tsv) 允许构建器缺失及返回空值。调用时 `arg2:columnCount` 和 `arg3:selectedIndex` 为必填命名输入。分开测试这三项判断。
- `RawFloatingCursorPoint.startLocation` 的 [`sdk36146.2`](../evidence/flutter/3.50.4/nested/services.tsv) 是可空记录。`field1` 为 `Offset`，`field2` 为 `TextPosition`。单个位置均不可空。

2,974 个输入含 5,152 项，最大深度为 4。除 1,602 个直接回调位置外，44 个输入含 45 个嵌套回调类型。仅有 `Function` 或 `Function?` 类型的 5 个输入没有具体签名，保留在 `typed`。

## 有限选项

将 `typeSource` 关联到[枚举项表](../evidence/flutter/3.50.4/variants.tsv)中的 `owner`。读取 `path`、`name` 和从零开始的[声明顺序](https://dart.dev/language/enums) `ordinal`。以 `id`、`site` 定位声明。选值前检查 `public` 和 `deprecated`。序号不能定义传输编码。

224 个枚举包含 910 个公开项及一个私有 `ContentSensitivity._unknown`。私有项只用于来源核对。1,932 个直接输入使用 189 种枚举。128 个输入中另有 130 处嵌套，涉及 25 种。类型集可能重叠。测试通过本地检查的公开选项，允许时单独测试省略及显式空值。
