[English](../en/react-native-transform-cases.md) | 简体中文 | [한국어](../ko/react-native-transform-cases.md)

# React Native 变换场景

[操作查询](../evidence/react-native/0.89.1/processing/operations.tsv) · [处理路径](react-native-processing.md#routes) · [证据](react-native-ui.md#layers)

采用 `0.89.1` 版本。[对象声明](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/private/_TransformStyle.js#L49)和[开发校验](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L159)都列出 14 种操作。原生已处理数组还识别 `scaleZ`，原生字符串转换还识别 `translate3d`。用这 16 个名称查询。`stringCase` 标示具名 JS 解析分支。其他键可进入[通用分支](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L154)。单凭短横线无法判断操作会被拒绝。

<a id="order"></a>

## RN23 · 交换两项操作顺序

使用中心为原点且祖先无变换的 `200 × 80` 盒子，在中心右侧 `4` 个单位处放标记。向右平移 `10%` 并放大 `2` 倍。[平移量](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/Transform.cpp#L179)基于盒宽解析。[矩阵累积](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewProps.cpp#L558)与[乘法](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/Transform.cpp#L359)使最右侧操作先作用到点。[dui 列表读取器](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/transforms.rs#L251)反转一次。分别保留存储顺序和作用到点的顺序。

| 声明顺序 | 宽度 | 标记相对中心的位移 |
| --- | --- | --- |
| `translateX` → `scale` | 200 | `4 × 2 + 20 = 28` |
| `scale` → `translateX` | 200 | `(4 + 20) × 2 = 48` |
| `translateX` → `scale` | 100 | `4 × 2 + 10 = 18` |
| `scale` → `translateX` | 100 | `(4 + 10) × 2 = 28` |

以上是计算对照值。分别比较原始区域、投影顶点、绘制标记、裁剪和触摸目标。改用负平移、零缩放、小数区域及缺失动画采样重复。动画时点未知时保持未解析。

<a id="matrix"></a>

## RN24 · 改变矩阵形式

用等价形式比较 `12` 和 `8` 的平移。从单位矩阵开始，更改平移量，独立于变换读取器核实一个点。[公开指南](https://reactnative.dev/docs/transforms)介绍列主序的 16 个值。其余形式按源路径分别记录。

| 输入 | SDK 源路径 | dui 读取边界 |
| --- | --- | --- |
| 6 | [原生字符串](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L614)展开 CSS 矩阵。[开发数组校验](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L206)拒绝此长度。 | [共用读取器](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/transforms.rs#L18)接收此长度的数字列表。原始文本另行记录。 |
| 9 | [已处理数组](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L370)将单独矩阵展开为 16 项。索引 `6` 和 `7` 移至 `12` 和 `13`。 | 作为转换缺口保留来源。丢弃最后一行会损失信息。 |
| 16 | 单独的已处理数组复制所有项。再加入缩放以测试多操作拒绝。 | 分别检查完整 `matrix3d` 数据、齐次分量与投影。 |

<a id="axes"></a>

## RN25 · 同时核对单位、原点与拒绝条件

- [平移](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L73)。比较字符串中的单一长度、两个数字或百分比，以及第三个长度 `5px`。JS 字符串路径可将第二轴补零，或将 `translate3d` 规范成三项。开发校验允许 2 或 3 项。[原生已处理平移](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L526)要求恰好 2 项。[原生字符串转换](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L262)另有深度路径。[dui 输入准备](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native/transforms.rs#L33)要求原始 `translate` 为二元组，并将数字映射到 `dp`。它不对完整变换字符串分词。
- [原点](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransformOrigin.js#L26)。在字符串路径中比较 `top right` 和 `100% 0% 0px`。数组测试两项、完整三项及深度使用百分比。[原生数组读取](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L688)和 [dui 原点准备](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native/transforms.rs#L122)均要求原始三元组中的深度为数值。检查[默认中心](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native/transforms.rs#L99)、显式角点和投影旋转下的非零深度。
- [角度和透视](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L235)。比较 `90deg` 和 `1.57079632679rad`、无单位角度及透视值 `-1`、`0` 和 `1`。JS 开发透视校验拒绝零。[dui 读取器](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/transforms.rs#L77)要求正距离。不要从数字类型校验推断投影结果。
- [完整列表](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native/transforms.rs#L63)。探测空列表、64 项和 65 项、同一操作两个键以及末项无效。保留输入、原因、来源与前面有效的项作为证据。不能用缩短的列表替代转换失败。现有[失败测试](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/tests/react_native_transforms.rs#L99)对部分形式记录了这些预期。未运行 SDK、转换器或查看器。
