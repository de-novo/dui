[English](../en/react-native-styles.md) | 简体中文 | [한국어](../ko/react-native-styles.md)

# React Native 样式声明和转换对照

[UI 分析](react-native-ui.md) · [画面属性](react-native-props.md) · [样式场景](react-native-style-cases.md) · [SDK 来源](react-native-entry.md#inputs) · [样式传递](react-native-style-admission.md)

采用 `0.89.1` 和 [dui `0d2c221f5`](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/rules/input/native.v1.json)。从组件声明的样式记录开始，在[接收记录](../evidence/react-native/0.89.1/style/receivers.tsv)中查找字段，按 `path` 查[清单](../evidence/react-native/0.89.1/style/inventory.tsv)。先核对[输入值](../evidence/react-native/0.89.1/style/atoms.tsv)，再跟踪[写入规则](../evidence/react-native/0.89.1/style/writes.tsv)和[目标候选](../evidence/react-native/0.89.1/style/links.tsv)。将实际输入、方向、顺序和未解析原因与画面一起保存。

<a id="fields"></a>

## 三组计数的关系

| 记录 | 组合后的自身路径 | 含继承的名称数 | 判断 |
| --- | --- | --- | --- |
| [`ViewStyle`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L906) | 129 | 129 | 7 个重复边框宽度保留后面的声明，两处均为数字。 |
| [`TextStyle`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L1058) | 23 | 152 | 继承 129 个。文本属性仍可能改变或消费样式。 |
| [`ImageStyle`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L1069) | 5 | 133 | 继承 128 个。`overflow` 改为 `visible` 或 `hidden`。仅[视图声明](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L568)额外包含 `scroll`。 |

[164 处声明](../evidence/react-native/0.89.1/style/sites.tsv)合并重复宽度后得到 157 条归属路径。414 个接收位置中有 257 个复用视图路径。156 个不重复拼写与 [JavaScript 样式属性表](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ReactNativeStyleAttributes.js#L83)完全一致。`overflow` 一个拼写有 2 条归属路径。5 个[覆盖记录](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/private/_StyleSheetTypesOverrides.js#L11)为空，更换版本后需复核。

<a id="gaps"></a>

## 仅一侧有的路径

与[已有快照](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/tests/react_native_0_89_1.json)的 157 条路径一致。[离线检查](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/tests/react_native_sdk.rs#L45)也已区分这些差异。注册表的 163 个输入包括 159 个直接项和 [4 个别名](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/rules/input/native-inputs/react-native.v1.json)。并集 166 条，其中 154 条两侧都有。下表系统列为 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.ios.js#L193) 和 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.android.js#L212) 基础视图配置中的行号。横线表示该处无直接拼写。

| 路径 | 集合 | iOS | Android | 属性候选 |
| --- | --- | --- | --- | --- |
| `TextStyle.userSelect` | `sdk-only` | — | — | 0 |
| `ViewStyle.borderBlockEndWidth` | `registry-only` | 271 | — | 4 |
| `ViewStyle.borderBlockStartWidth` | `registry-only` | 267 | — | 4 |
| `ViewStyle.borderBlockWidth` | `registry-only` | 248 | — | 5 |
| `ViewStyle.borderInlineColor` | `registry-only` | — | — | 2 |
| `ViewStyle.borderInlineEndColor` | `registry-only` | — | — | 2 |
| `ViewStyle.borderInlineEndWidth` | `registry-only` | — | — | 5 |
| `ViewStyle.borderInlineStartColor` | `registry-only` | — | — | 2 |
| `ViewStyle.borderInlineStartWidth` | `registry-only` | — | — | 5 |
| `ViewStyle.borderInlineWidth` | `registry-only` | — | — | 5 |
| `ViewStyle.cursor` | `sdk-only` | 211 | — | 0 |
| `ViewStyle.pointerEvents` | `sdk-only` | 240 | 387 | 0 |


[继承检查](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/src/inputs/react_native.rs#L22)在子项查找时排除仅注册表存在的 9 个名称。对归档中的 3,815 个源文件忽略大小写搜索，3 个块向宽度仅在 iOS 配置与[视图头文件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Views/RCTView.h#L105)出现。行内方向名称均无匹配。范围包括 `Libraries`、`src`、`React`、`ReactApple`、`ReactCommon` 和 `ReactAndroid`，扩展名为 `js`、`flow`、`ts`、`cpp`、`c`、`h`、`hpp`、`kt`、`java`、`mm`、`m`、`swift`、`kts` 与 `xml`。生成代码与动态名称可能不同。块向颜色[已有声明](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L848)，需单独验证。

<a id="values"></a>

## 转换前的值边界

[值元素](../evidence/react-native/0.89.1/style/atoms.tsv)沿外层联合与无参数命名别名查到记录、集合、元组、基本类型或未解析引用。157 条路径中，34 条外层取值有限，49 条混合显式字面量与开放选项，74 条需检查结构。长度允许字符串并不证明所有字符串均有效。应用样式前将[按类型区分的标记](../evidence/react-native/0.89.1/style/tokens.tsv)与各条规则的 `values` 和 `skip` 核对。

| 值域 | 证据 | 解释 |
| --- | --- | --- |
| `finite` | 165 行。标记匹配 142 个，显式跳过 2 个，缺少标记 10 个，无注册键 11 个。 | 原有 32 条路径和 152 个拼写均一致。加上 `cursor` 和 `includeFontPadding`，再将 9 个数字字重与对应字符串分开。 |
| `mixed` | [尺寸](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L41)中 `auto` 出现 49 次，32 次匹配。 | 其余 17 次属于 `maxHeight`、`maxWidth` 与 15 个内边距名称。逐项检查 0、百分比、`auto` 和移除。 |
| `shape` | 74 条路径 | 跟踪内部字段、单位和处理器。空标记列表无法确定接受或拒绝。 |

<a id="model"></a>

## 注册规则与目标候选

[240 条写入定义](../evidence/react-native/0.89.1/style/writes.tsv)使用 20 种转换器。[278 对输入与属性](../evidence/react-native/0.89.1/style/links.tsv)还包括 4 个别名目标和 34 个可能的镜像目标。移除仅注册表存在的输入后剩 244 对。[96 个模型属性](../evidence/react-native/0.89.1/style/properties.tsv)均仍有声明路径。`hostNames` 仅作跨平台属性参考，无法验证 React Native 的输入。[支持矩阵](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/rules/support-matrix.v1.json)和[保存的 Yoga 结果](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/.github/pr-evidence/react-native-layout/README.md)采用不同证据。

`dui/` 基于记录的 dui 提交，`rn/` 基于发布包。横线表示本次核对无记录。`group` 区分 `both`、`alias`、`sdk-only` 与 `registry-only`。按条件写入保留单位、优先级、值映射、自动行为和默认标记。字典匹配只确认拼写，仍需检查原始输入类型与所选转换器。本次未运行产品测试、应用构建或查看器。
