[English](../en/react-native-host-inputs.md) | 简体中文 | [한국어](../ko/react-native-host-inputs.md)

# 传入 React Native 宿主的字段

[UI 地图](react-native-ui.md) · [宿主输入](react-native-host-inputs.md) · [视图配置](react-native-view-config.md) · [界面核对](react-native-input-cases.md)

先看 `TextInput`。[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/AndroidTextInputNativeComponent.js#L618) 显式声明 `mostRecentEventCount`，由[包装组件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L287)提供。iOS [单行](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/RCTSingelineTextInputNativeComponent.js#L33)和[多行](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/RCTMultilineTextInputNativeComponent.js#L37)注册接收开放对象。只计类型上的键会遗漏[共享配置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/RCTTextInputViewConfig.js#L21)。分别跟踪名称、选择和实际送达。

范围以 [RN `0.89.1`](react-native-entry.md) `83347d9dad0e9049beaa0ed77826832534af0bc2` 和[比较时的 dui](https://github.com/de-novo/dui/tree/6df38f515b863cd27072c9e4193dffb2657abe2c/docs) 为准。依据语法和源码，未执行类型检查器、生成器、目标应用或渲染宿主。[应用专有宿主](react-native-app-views.md)单独处理。

<a id="lookup"></a>

## 查询顺序与计数规则

| 表 | 行 | 解释 |
| --- | --- | --- |
| [宿主](../evidence/react-native/0.89.1/inputs/hosts.tsv) | 28 | `10` 个注册表查询、`3` 个文字类注册和 `15` 个 Codegen 调用。按[分支名称](../evidence/react-native/0.89.1/native/branches.tsv)选系统。 |
| [声明](../evidence/react-native/0.89.1/inputs/declarations.tsv) | 397 | `23` 个文件中 `323` 个字段名。按声明关联 `NH`。`382` 项在至少一个宿主中保留。 |
| [位置](../evidence/react-native/0.89.1/inputs/placements.tsv) | 3004 | 每个宿主与最终字段名一行。跟踪所有者路径、各系统同名公开输入、属性与监听器来源。 |
| [变化](../evidence/react-native/0.89.1/inputs/changes.tsv) | 167 | `158` 次替换，`9` 次排除。分别追踪之前、替换与最终 ID。 |

使用调用的泛型参数，文字则使用[声明的宿主类型](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L81)。跟踪导入别名、只读包装、依次展开与显式排除。`26` 个注册可列出字段。开放输入保持未知。包的 `types_generated` 相同路径只有 `4` 个文件的 `6` 个注册有对应宿主标注。对应列只标识标注位置。
与[公开声明](../evidence/react-native/0.89.1/props/owners.tsv)逐一比较，`195` 项的文件、行和字段都相同，`167` 项仅名称相同，`35` 项无同名公开字段。本页两处 `167` 对应不同集合。字段旁的公开项只表示[分支](react-native-views.md)中同名。`children`、`style`、事件、引用和无障碍别名可沿不同通道传递。短横线表示该维度无匹配。

<a id="values"></a>

## 是否出现、值域与默认值

- `8` 个声明不带可选标记。检查 `mode`、`mostRecentEventCount`、`drawerBackgroundColor`、`indeterminate`、两处 `refreshing` 和两处 `renderState`。[进度条包装组件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.android.js#L51)在省略 `indeterminate` 时提供 `true`。[抽屉](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/drawerlayoutandroid/specs/AndroidDrawerLayoutNativeComponent.js#L53)声明的颜色别名允许空值。是否出现和是否允许空值分开处理。
- 按[值域规则](react-native-values.md)，替换前有 `132` 个有限域、`2` 个混合域、`262` 个其他形态和 `1` 个空类型。这里只描述语法。数值边界、强制转换、环境默认与拒绝行为须有对应层证据。区分键缺失、显式 `undefined`、`null`、零、空字符串和清除旧值。
- 依源位置与字段关联[全部 `38` 个默认值](../evidence/react-native/0.89.1/values/native.tsv)。[`WithDefault`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CodegenTypes.js#L42)将首个参数视为可空，第二个参数保留为候选。[`supportedOrientations`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/modal/specs/RCTModalHostViewNativeComponent.js#L121)有 `5` 种数组元素选项。仅凭 `portrait` 标记无法确认实际数组或方向。

检查[配置和事件](react-native-view-config.md)后再指定[模型目标](react-native-model.md)。名称缺失需要进一步跟踪。支持判定需要独立输出。
