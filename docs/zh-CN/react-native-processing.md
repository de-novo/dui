[English](../en/react-native-processing.md) | 简体中文 | [한국어](../ko/react-native-processing.md)

# React Native 样式处理路径

[样式清单](react-native-styles.md) · [变换场景](react-native-transform-cases.md) · [绘制场景](react-native-paint-cases.md)

字符串 `matrix(1, 0, 0, 1, 12, 8)` 与含相同六个数字的列表可能经过不同路径。比较前记录名称、原始形式、构建模式、平台、功能标志、最终接收方和胜出值。[SDK 输入](react-native-entry.md#inputs)固定为 `0.89.1`，dui 引用固定为 `fa6c72325f5b232645732ac771efe0eba8bd335b`。所有运行及像素对比仍为 `unverified`。

<a id="routes"></a>

## 选择处理路径

| 证据 | 行 | 范围 |
| --- | --- | --- |
| [`attributes`](../evidence/react-native/0.89.1/processing/attributes.tsv) | 156 | 样式名、所属路径、JS 选择点、两种标志状态、原生候选和规则目标 |
| [`fields`](../evidence/react-native/0.89.1/processing/fields.tsv) | 113 | 15 个样式路径下的嵌套成员、元组位置与轴映射项 |
| [`terms`](../evidence/react-native/0.89.1/processing/terms.tsv) | 542 | 外层与嵌套选项，将尺寸、颜色和动画来源保留为具名边界 |
| [`operations`](../evidence/react-native/0.89.1/processing/operations.tsv) | 16 | 声明、JS 校验、数组路径、CSS 路径和 dui 读取器中的变换名 |
| [`variants`](../evidence/react-native/0.89.1/processing/variants.tsv) | 33 | 字体选项、两条共用转换路径、平台文件中的名称匹配及字体标签映射 |

1. 从 157 个所属路径逐项追踪[属性注册](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ReactNativeStyleAttributes.js#L83)。156 个名称包含 122 个直接传递项、1 个 `shadowOffset` 尺寸比较、1 个始终启用的 `fontVariationSettings` 处理器和 32 个受标志控制的条目。受控条目包括 18 个颜色和 4 对背景名称。共有 12 个不同的处理函数。直接传递项也可能在后续改变。
2. `enableNativeCSSParsing` 的 [JS 回退值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/featureflags/ReactNativeFeatureFlags.js#L417)与[原生默认值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsDefaults.h#L220)均为 `false`。开启后，[选择点](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ReactNativeStyleAttributes.js#L27)跳过这些 JS 处理器，直接转交受控输入。记录两层的实际标志。原生解析器接受的字符串和数组可能不同。引用缺失仅表示本次查找未找到直接对应项。

3. 一起追踪 `style`、`member` 和 `alternative`。数字间的点分隔从一开始计数的连续联合选项。元组从零计数。`[]` 表示元素，竖线分隔选项或别名步骤。字段行包括 92 个必需成员、14 个可选成员、5 个元组位置和映射项的 2 侧。仅合并 4 个实验性背景别名后有 79 个位置。不要将此总数加到[外层选项](react-native-styles.md)。
4. `dui/` 引用使用固定仓库树。用相同路径连接[候选写入](../evidence/react-native/0.89.1/style/links.tsv)。[输入准备函数](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native.rs#L7)仅处理部分输入。规则目标无法证明取值有效、存在绘制操作或图像一致。转换失败时保留来源。已知但超出词汇表的胜出值保留在 `unmodeledStyle` 中。

<a id="limits"></a>

## 优先核实的边界

- 对各[变换测试](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/tests/react_native_transforms.rs#L20)复核实际操作列表。对齐、单位转换、原点、顺序、矩阵维度和单个被拒成员都可能改变结果。引用的是现有测试源，本次未运行。
- 将[宽高比与字体轴测试](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/tests/react_native_styles.rs#L107)同实际采用的 JS 和原生路径对照。保留字体文件、可用轴和实际选定的字面。对照颜色、阴影和图层还需要最终表面及裁剪信息。
