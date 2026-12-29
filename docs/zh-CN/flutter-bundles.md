[English](../en/flutter-bundles.md) | 简体中文 | [한국어](../ko/flutter-bundles.md)

# Flutter 主题与样式输入

[界面案例](flutter-bundle-cases.md) · [选择规则](flutter-bundle-controls.md) · [其他 UI 输入](flutter-bundle-extra.md) · [表格说明](flutter-bundle-fields.md)

[dui `cbc1b4b28`](https://github.com/de-novo/dui/tree/cbc1b4b280e4852ecb0be588dfd56065b34fcb37) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**哪个值会出现在界面上？** 从界面差异入手。固定一个实例、一个部位和一帧。先选择适用的主题和状态，再比较属性。多条路径可以指向同一候选属性。

| 差异 | 先检查 | 证据 |
| --- | --- | --- |
| 切换主题后对比度过低 | 检查选中的根。在 `64` 种有效条件中，框架有 `18` 种选用当前应用根选择器之外的高对比度主题。 | [`FB01`](flutter-bundle-cases.md) · [`contrast`](../evidence/flutter/3.50.4/bundles/contrast.tsv) |
| 输入方向或轮廓缺口异常 | 主题默认值与装饰的成员不同。测量浮动标签的移动。 | [`FB02–03`](flutter-bundle-cases.md) · [`decoration`](../evidence/flutter/3.50.4/bundles/decoration.tsv) |
| 字形颜色或大小异常 | 区分应用栏图标、操作、图标主题与局部开关。记录原始大小处的缩放函数。 | [`FB04–05`](flutter-bundle-cases.md) · [`shared`](../evidence/flutter/3.50.4/bundles/shared.tsv) |
| 按下或选择反馈异常 | 逐个状态集比较解析结果，包括转交给下一来源的空值。 | [`FB06–08`](flutter-bundle-cases.md) · [`resolvers`](../evidence/flutter/3.50.4/bundles/resolvers.tsv) |
| 网格、圆角或封面图异常 | 读取成员前检查实际委托、装饰子类型以及当前动画值。 | [`FB09–10`](flutter-bundle-cases.md) · [`overrides`](../evidence/flutter/3.50.4/bundles/overrides.tsv) |
| 缺失文字、操作、播报或动效 | 结合样式检查内容、上下文与交互，包括没有取值器的命名实参。 | [`FA01–16`](flutter-bundle-extra.md) · [`extra`](../evidence/flutter/3.50.4/bundles/extra.tsv) |

## 如何核对单条结果

[`paths-02`](../evidence/flutter/3.50.4/bundles/paths-02.tsv) 的 `fp07451` 从 `MaterialApp.theme`（`fr1478`）经 `ThemeData.inputDecorationTheme`（`fr2345`）查找 `TextField/hint` 的 `hintTextDirection`（`fr1292`）。[登记表](flutter-registry.md)可写入 `writingDirection`。第二步 `fe2468` 在 `InputDecorationThemeData` 上没有对应取值器。需要实际装饰或已解析方向。不能仅因存在写入规则就把缺失的提示方向当成主题值。

## 嵌套输入范围

[`roots`](../evidence/flutter/3.50.4/bundles/roots.tsv) · [`fields`](../evidence/flutter/3.50.4/bundles/fields.tsv) · [`paths-01`](../evidence/flutter/3.50.4/bundles/paths-01.tsv) · [`paths-02`](../evidence/flutter/3.50.4/bundles/paths-02.tsv)

| 单位 | 合计 | 分组 |
| --- | --- | --- |
| 外层输入 | 218 | `85` 组投向 `63` 个类型。即使可以从另一输入到达，各外层输入仍各自作为追踪起点。 |
| 登记成员 | 788 | 嵌套 `85` 个、有写入候选 `622` 个、无直接写入 `1` 个、未转换 `80` 个 |
| 直接步骤 | 3,145 | 嵌套 `461` 个，末端 `2,684` 个。解包后类型相同 `2,902` 个、仅目标可空 `36` 个、缺少取值器 `207` 个。 |
| 按深度分组的路径 | 11,618 | `1 → 2,684` · `2 → 5,222` · `3 → 3,460` · `4 → 252` |
| 按输出分组的路径 | 11,618 | `10,309 linked` · `125 noWrites` · `1,184 unconverted`。`703` 个不同末端共指向 `118` 种候选模型属性。 |
| 按成员访问分组的路径 | 11,618 | `10,279 same` · `240 rightNull` · `1,099 absent`。缺失步骤影响 `893 linked` 和 `206 unconverted` 条路径。`899` 条需检查具体类型，`200` 条需检查输入装饰映射。 |

**证据边界。** 这些是固定版本表与 SDK 中的可能路径。未执行应用。分开记录声明、有效取值器、观测值、转换选中的值、GPUI 输出和独立验证。后续结果保留 `unverified`。见[选择规则](flutter-bundle-controls.md)、[复核](flutter-bundle-fields.md)与[宿主限制](flutter-observations.md)。
