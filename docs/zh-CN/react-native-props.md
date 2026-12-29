[English](../en/react-native-props.md) | 简体中文 | [한국어](../ko/react-native-props.md)

# React Native 各组件的画面属性

[UI 分析](react-native-ui.md) · [入口边界](react-native-entry.md#counts) · [按组件查阅](#inputs) · [分类](#roles) · [例外与检查](react-native-prop-cases.md)

要检查 `Pressable.style`，先在[输入位置](../evidence/react-native/0.89.1/props/positions.tsv)查找 `Pressable` 与 `style`。按 `owners` 查阅[声明](../evidence/react-native/0.89.1/props/owners.tsv)，使用回调形式之前对照 `earlier` 与[组合记录](../evidence/react-native/0.89.1/props/edits.tsv)。仅看先前的 `View` 字段会漏掉[按下分支](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L363)。

<a id="inputs"></a>

## 字段与必填名称

[`0.89.1`](react-native-entry.md#inputs) 中的 26 个常规入口和 6 个预览入口共含 3,275 个不同的组件与字段组合。分开保留 `ProgressBarAndroid` 的 2 个声明分支。下表 33 行共 3,393 个位置，其中 118 个组合重复。必填组合为 21 个，占 23 个位置。必填名称的值仍可能为空。无必填名称仅表示选定的属性记录没有必填字段，实际操作仍可能需要额外条件。

| 声明来源与分支 | 名称数 | 必填名称 | 组合变动数 |
| --- | --- | --- | --- |
| [`ActivityIndicator`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L67) | 118 | — | 1 |
| [`Button`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L160) | 25 | `title` | 0 |
| [`DrawerLayoutAndroid`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroidTypes.js#L36) | 125 | `drawerPosition`, `renderNavigationView` | 1 |
| [`FlatList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L187) | 214 | `data` | 21 |
| [`Image`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L351) | 139 | — | 9 |
| [`ImageBackground`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L386) | 141 | — | 11 |
| [`InputAccessoryView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/InputAccessoryView.js#L36) | 4 | `children` | 0 |
| [`KeyboardAvoidingView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Keyboard/KeyboardAvoidingView.js#L57) | 118 | — | 1 |
| [`experimental_LayoutConformance`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/LayoutConformance/LayoutConformance.js#L15) | 2 | `children`, `mode` | 0 |
| [`Modal`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L187) | 129 | — | 1 |
| [`unstable_NativeText`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L21) | 77 | — | 3 |
| [`unstable_NativeView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L578) | 114 | — | 1 |
| [`Pressable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L183) | 130 | — | 8 |
| [`ProgressBarAndroid`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroidTypes.js#L70) · 1 | 119 | `indeterminate`, `progress`, `styleAttr` | 2 |
| [`ProgressBarAndroid`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroidTypes.js#L70) · 2 | 118 | `indeterminate`, `styleAttr` | 2 |
| [`RefreshControl`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/RefreshControl/RefreshControl.js#L97) | 124 | `refreshing` | 1 |
| [`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L578) | 114 | — | 1 |
| [`ScrollView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L832) | 178 | — | 4 |
| [`SectionList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/SectionList.js#L110) | 215 | `sections` | 21 |
| [`StatusBar`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/StatusBar/StatusBar.js#L104) | 4 | — | 0 |
| [`Switch`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L115) | 124 | — | 1 |
| [`Text`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextProps.js#L260) | 74 | — | 2 |
| [`TextInput`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.flow.js#L1025) | 181 | — | 5 |
| [`TouchableHighlight`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L68) | 66 | — | 2 |
| [`TouchableNativeFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableNativeFeedback.js#L65) | 62 | — | 1 |
| [`TouchableOpacity`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableOpacity.js#L77) | 62 | — | 2 |
| [`TouchableWithoutFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L123) | 55 | — | 1 |
| [`View`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L578) | 114 | — | 1 |
| [`VirtualizedList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedListProps.js#L287) | 213 | `getItem`, `getItemCount` | 8 |
| [`VirtualizedSectionList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedSectionList.js#L109) | 217 | `getItem`, `getItemCount`, `sections` | 11 |
| [`unstable_VirtualView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L62) | 7 | — | 0 |
| [`unstable_VirtualColumn`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/column/VirtualColumn.js#L32) | 5 | `children`, `items` | 0 |
| [`unstable_VirtualRow`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/row/VirtualRow.js#L32) | 5 | `children`, `items` | 0 |

[分支表](../evidence/react-native/0.89.1/props/branches.tsv)中 `0` 表示单个记录，`1` 与 `2` 按联合类型的顺序排列。计数包含继承名称、系统条件输入和禁止传入内容的 `Image.children`。`ref` 见[调用形式](../evidence/react-native/0.89.1/props/facades.tsv)。React 通用属性、字段内部的对象成员、方法参数和动态生成的属性不计入其中。

<a id="roles"></a>

## 按字段确定首项检查

408 个不同名称对应 592 个归属声明。为便于查询，每个名称只选一个主分类，其他影响另行跟踪。`disabled` 影响状态、无障碍和交互。`alt` 可能影响无障碍名称和暴露情况。`hitSlop` 改变触摸范围。`onTintColor` 是颜色，`onEndReachedThreshold` 是阈值。仅凭前缀无法识别事件。

| 主分类 | 名称数 | 归属声明 | 分支位置 |
| --- | --- | --- | --- |
| `action` | 38 | 48 | 194 |
| `asset` | 11 | 11 | 21 |
| `content` | 13 | 33 | 56 |
| `edit` | 29 | 29 | 31 |
| `event` | 102 | 140 | 1259 |
| `identity` | 10 | 25 | 99 |
| `layout` | 42 | 50 | 143 |
| `motion` | 5 | 5 | 10 |
| `mount` | 14 | 23 | 152 |
| `observe` | 4 | 4 | 12 |
| `semantics` | 46 | 89 | 1138 |
| `slot` | 14 | 18 | 49 |
| `state` | 17 | 27 | 35 |
| `style` | 48 | 69 | 162 |
| `typography` | 15 | 21 | 32 |


<a id="review"></a>

## 如何读取和核对证据

1. 从[包输入](react-native-entry.md#inputs)和 [dui `ee366263c`](https://github.com/de-novo/dui/blob/ee366263c40a5720e2959ef32c39a2ac33ba840f/docs/en/react-native-ui.md)开始。沿具名导入和导出找到属性声明。[`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/SafeAreaView/SafeAreaView.js#L27) 和 [`unstable_NativeView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewNativeComponent.js#L15) 使用 `ViewProps`。`unstable_VirtualView`、`unstable_VirtualColumn` 与 `unstable_VirtualRow` 使用组件参数记录。保留经过[列表依赖](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/index.js#L27)的路径。
2. [名称关联](../evidence/react-native/0.89.1/props/links.tsv)含 91 条 Flow 和 89 条生成声明引用。跟踪明确的展开、基础记录、交叉、字面键和 `Omit` 组合，保留各联合分支。`positions` 中的 `chain` 按顺序记录 Flow 归属。竖线分隔同时生效的归属。`earlier` 保留仍存在的名称被覆盖或显式排除的先前位置。已移除的名称直接查 `edits`。短横线表示本表无对应项。
3. 63 个不同的 Flow 组合变动中，35 个替换继承的名称，27 个显式移除字段，1 个保留交叉两侧。含复用共 122 次。生成声明常用 `Omit` 表示覆盖，需按先前归属和字段核对。592 处声明中有 588 处至少保留在一个分支。判断平台行为前先核对被替换的 `onClick`、`role`、`adjustsFontSizeToFit` 和 `onEndReached`。
4. 两条语法路径在字段名、归属名称和可选标记上一致。`need` 按属性标记记录。`null` 和 `void` 记录 Flow 直接写法，包括 [maybe 类型](https://flow.org/en/docs/types/maybe/)。`tsNull` 和 `tsUndefined` 记录生成声明的外层选项。`shape`、`refs`、`literals` 及对应的 `ts` 列描述外层语法。保留 `tabIndex` 值 `0` 和 `-1` 的符号。不推断引用内部的可用值、类型兼容性或运行默认值。
5. `label` 仅检测声明归属名中的 `IOS`、`Android` 或 `TV`，只用作线索。例如 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextProps.js#L48) 和 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextProps.js#L120) 都声明 `adjustsFontSizeToFit`。靠后的归属无法证明任一系统的行为。
