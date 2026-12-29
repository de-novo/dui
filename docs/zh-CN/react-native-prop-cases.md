[English](../en/react-native-prop-cases.md) | 简体中文 | [한국어](../ko/react-native-prop-cases.md)

# 会改动画面的 React Native 属性检查

[按组件查阅](react-native-props.md#inputs) · [来源声明](../evidence/react-native/0.89.1/props/owners.tsv) · [覆盖](../evidence/react-native/0.89.1/props/edits.tsv) · [观测边界](react-native-ui.md#layers)

以下是 `0.89.1` 的对照方案。分开记录源码预期、实际调用方、平台事件和绘制结果。固定平台、方向、布局、资源、数据和时钟，每次只改变一个输入。设备结果均未验证（`unverified`）。

<a id="press"></a>

## RN02 · 一个操作和两处声明

[`ViewProps`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L578) 合并[指针 `onClick`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L112) 与 [Android `onClick`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewPropTypes.js#L395)。名称相同，事件引用分别为 `PointerEvent` 和 `GestureResponderEvent`。[`Pressable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L183) 从继承集合移除 `onMouseEnter` 与 `onMouseLeave`，公开 `onHoverIn` 和 `onHoverOut`。转发属性之后再[展开内部处理函数](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L356)。保留目标实际绑定的处理函数。

| 检查 | 预期分支 | 独立观测 |
| --- | --- | --- |
| [按下反馈](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L243) | 对比 `children` 与 `style` 的固定值和函数形式。按下后在内部释放，再按下并取消。 | 记录可见标题、背景和处理函数顺序。`testOnly_pressed` 预览无法证明手势发生。 |
| [自有 `pointerType` 属性的点击](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L531) | 即使值为空，点击路径也提前返回。 | 分别统计指针、释放与点击。该点击预期不增加 `onPress`。 |
| [非指针激活](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L538) | `currentTarget` 与 `target` 不同时在此处停止传播。匹配且启用的目标可以调用 `onPress`。 | 比较 `disabled` 前后内外层次数。分开记录读屏焦点、操作和回调。 |

`importantForAccessibility` 的[触摸声明](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L74)与 [Android 声明](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ViewAccessibility.js#L271)在[交叉类型](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L124)中合并。受影响的 4 个位置均保留两个声明 ID。在包含可聚焦标签的子项上比较 `no` 与 `no-hide-descendants`。记录[克隆子项收到的值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L269)及最终焦点顺序。


<a id="progress"></a>

## RN03 · 进度与可见性

[Android 公开声明](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroidTypes.js#L20)关联 `styleAttr` 与 `indeterminate`。为 `false` 时样式必须是 `Horizontal`，且必填 `progress`。为 `true` 时有 7 种样式名称，分支无 `progress` 字段。对照 `0`、`0.0009`、`0.001`、`0.5` 与 `1`。负值、超过 `1` 及矛盾的样式单列为约定外探测。

[封装层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.android.js#L49)在样式、不确定状态和动画省略或为 undefined 时给出 `Normal`、`true`、`true`。[原生规格](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/progressbarandroid/specs/ProgressBarAndroidNativeComponent.js#L25)的进度默认值是 `0`。[Android 容器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ProgressBarContainerView.kt#L41)乘以 [`1000`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/progressbar/ProgressBarContainerView.kt#L82) 后转为整数。预期交给平台的值为 `0`、`0`、`1`、`500` 和 `1000`。最终填充需独立测量。切换 `animating`，分别检查子项的 `INVISIBLE` 标志、占用的框与周围布局。

<a id="presence"></a>

## RN04 · 省略、空值与显式值

592 处归属声明中，Flow 外层有 511 处可空或 null 选项，生成的 TypeScript 外层有 4 处直接出现 `null`。引用内部还可能有其他选项。使用项目编译器和锁文件对照调用方诊断。对必填名称 [`FlatList.data`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L41) 和 [`DrawerLayoutAndroid.drawerPosition`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroidTypes.js#L58)，先区分省略、`undefined` 与 `null`。两处生成记录均明确包含 `undefined`。对抽屉的 `left` 和 `right` 比较[转交值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L110)与实际打开侧。

[列表计数](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L541)区分无类数组输入、空数组，以及 5 项分 2 列。预期行数分别为 0、0、3。检查空状态组件、最后的不满行、项目键与实际挂载窗口。行数为 0 时仍可能显示页头、页脚与空状态。


<a id="image"></a>

## RN05 · 子项和引用

[`Image.children`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L324) 可选，Flow 类型为 `empty`。生成声明含 `never` 与 `undefined`。使用有效的本地图片比较无子项、`null`、`false` 与文本元素。[iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.ios.js#L183) 和 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L185) 都拒绝非空子项，包括 `false`。Android 还拒绝同时传入 `defaultSource` 和 `loadingIndicatorSource`。区分输入被拒与图片加载失败。[`ImageBackground`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L386)替换子项和样式字段。分开验证可见叠加内容和图片层。

[调用签名](../evidence/react-native/0.89.1/props/facades.tsv)中 15 个入口另设 `ref`，2 个经过宿主签名，1 个记录已包含 `ref`，另有 9 个类路径、1 个间接类型和 4 个未在此显式声明引用的路径。[`TextInput`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L899) 将调用方引用作为[展开之后的 `forwardedRef`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L954) 转交。检查重新挂载后真正获得焦点的宿主、各平台键盘与选区。引用声明不会增加可见框。
