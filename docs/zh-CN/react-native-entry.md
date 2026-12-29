[English](../en/react-native-entry.md) | 简体中文 | [한국어](../ko/react-native-entry.md)

# React Native 在 iOS 和 Android 上的入口

[UI 分析](react-native-ui.md) · [按钮示例](#button) · [平台条件](#platform) · [统计规则](#counts) · [来源](#inputs)

<a id="button"></a>

## 同一按钮的首个差异

**RN01**。给 `Button` 设置标题 `Save` 和记录次数的按压处理函数，省略颜色与状态覆盖。每次只改变一个条件。以下结果来自源码推断。先分别验证各平台，再比较两个查看器。

| 变化 | iOS | Android | 保留的证据 |
| --- | --- | --- | --- |
| [初始树](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L162) | `TouchableOpacity`、`Save` | `TouchableNativeFeedback`、`SAVE` | 分别核对[外层触摸目标和内层文字](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L258)、无障碍名称、基线和触摸区域。 |
| [默认图层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L305) | 文字 `#007AFF`，字号 `18` | 背景 `#2196F3`，高度效果 `4`，半径 `2`。文字 `white`，字重 `500`。 | 两端文字居中，外边距 `8`。先核对各层作用，再比较像素。 |
| 将 [`color`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L224) 设为 `#305060` | 文字 | 背景 | 检查真值判断与数组顺序，移除后记录同一图层。 |
| 省略 `disabled` 并[将 `aria-disabled` 设为 `true`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L234) | 文字 `#cdcdcd` | 文字 `#a1a1a1`，背景 `#dfdfdf`，高度效果 `0` | [禁用样式](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L330)最后生效。检查公开状态和轻触后的实际调用次数。 |
| 再将 `disabled` 设为 `false` | 恢复指定文字颜色 | 恢复指定背景色 | 检查转交前生效的 `disabled` 值。禁用时预期调用 `0` 次，启用后有效轻触预期调用 `1` 次。 |

`disabled` 依次取显式属性、`aria-disabled`、`accessibilityState.disabled` 中首个非空值。分开检查省略与 `false`。[空 `aria-label`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L263) 回退到 `accessibilityLabel`。`importantForAccessibility` 从 `no` 变为 `no-hide-descendants`。在原生树上检查焦点和子孙节点。仅凭计算后的标题无法确定朗读结果。


<a id="platform"></a>

## 容易混淆的分支

| 输入 | 首处分支 | 独立检查 |
| --- | --- | --- |
| `DrawerLayoutAndroid` | [Android 抽屉](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L106)。[iOS 回退路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroidFallback.js#L31)保留 `UnimplementedView`，打开或关闭时抛错。 | 区分子项可见、抽屉移动和命令失败。 |
| `ProgressBarAndroid` | [Android 控件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.android.js#L59)。[其他分支](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.js#L39)选用相同的回退视图。 | [开发边框](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/UnimplementedViews/UnimplementedView.js#L31)后应用调用方样式。红框无法证明进度。 |
| [`InputAccessoryView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/InputAccessoryView.js#L55) | iOS 在 `React.Children.count` 为 `0` 时返回 `null`。Android 警告后返回 `null`。 | 对比空子项与非空子项、匹配的输入 ID 和键盘焦点。主动返回空值不算漏绘。 |
| [`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/SafeAreaView/SafeAreaView.js#L30) | iOS 选择原生安全区组件。Android 回退为 `View`。 | 固定安全区和父级内边距，记录各平台内容边界。 |
| [`ImageBackground`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageBackground.js#L83) | 外层视图、内层图片和子项。 | 分别改变 `style` 和 `imageStyle`，跟踪实际图片边界与重叠。 |
| [`Animated.ScrollView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/components/AnimatedScrollView.js#L50) | Android 上 `refreshControl` 和 `style` 均非空时进入颠倒父子关系的路径。 | 逐个移除输入，比较变换的接收节点。展开属性前 `scrollEventThrottle` 为 `0.0001`。 |

[`TouchableNativeFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableNativeFeedback.js#L263) 与 [`TouchableWithoutFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L228) 都要求单个可克隆子元素。核对该子项的触摸范围和接收的处理函数。额外添加布局框会改变基准。


<a id="counts"></a>

## 统计规则

[运行入口表](../evidence/react-native/0.89.1/entry/roots.tsv)覆盖 `index.js` 的[首个 getter](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L34) 到[后加属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L430)。按 `name` 查找，再读 `ios` 或 `android` 与 `member`。`role` 用于导航。`warn` 表示顶层调用 `warnOnce`。共 8 个名称，包括上述平台示例中的前 5 个。其他警告与适用条件需在选中的模块中检查。

| 集合 | 数量 | 范围 |
| --- | --- | --- |
| `Components` | 38 | 常规画面入口 26 个、实验或不稳定画面入口 6 个、辅助项 5 个及 `EventEmitter`。`StatusBar` 影响系统区域。 |
| `APIs` | 60 | 仅在能改变画面、无障碍状态或下一步操作时跟踪环境、动画、输入和原生调用。系统对话框单独记录。 |
| [后加属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L422) | 2 | `Touchable` 保留在运行路径和兼容声明中。`__DEV__` 下读取 `InteractionManager` 会失败。默认声明均不包含这两个名称。 |
| [Flow](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js.flow#L25)、[默认 TypeScript](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/package.json#L33) | 339 | 各有 241 个类型导出和 98 个值或命名空间名称。导出名称、类别、来源模块字符串和本地名称一致。 |
| [`react-native-legacy-deep-imports`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/types_DEPRECATED/index.d.ts#L73) | 417 | 不重复的名称有 392 个。含值、类或命名空间声明的 85 个名称中，78 个也在上述 98 个名称内。保留重载和类型与值同名的声明。 |

[声明表](../evidence/react-native/0.89.1/entry/declarations.tsv)保留 3 种条件下的 1,095 次出现。`root` 定位导出，`source` 沿星号导出追到具名项或声明，包括[列表包](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/index.d.ts#L10)。`kind` 反映语法。命名空间在实际使用中可能仅提供类型。`module` 相对 `source`，点表示直接声明。仅用项目的官方工具链确定类型。

[模块表](../evidence/react-native/0.89.1/entry/modules.tsv)跟踪 2 个平台上有目标文件的 98 个顶层访问器及 [6 个 `Animated` getter](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/AnimatedExports.js#L32)。本地 [`unstable_batchedUpdates` 方法](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L374)和开发模式拒绝项没有目标文件。有目标文件的访问器包含 `Touchable`。208 个选择共指向 113 个不同文件。10 个顶层访问器因平台而选择不同文件。`unstable_VirtualView` 和 `VirtualViewMode` 共用文件。这些文件中 83 个 JSX 起始标签包含未激活分支。子项克隆和后续工厂也能在此处没有 JSX 标签时产生输出。


<a id="inputs"></a>

## 复核方法

采用 [dui `e4dcf1f07`](https://github.com/de-novo/dui/blob/e4dcf1f0724aed833ee3f2b32b38e95dbcced070/scripts/platforms/reference/pins.json#L287) 和 [`0.89` 系列](https://reactnative.dev/versions)。下列两个应用包报告的 Git 版本为 [`83347d9da`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/package.json#L29)。生成声明和兼容声明以发布包为准。核对注册表的 `dist.integrity` 和压缩文件的 SHA-256。

| 归档 | 前缀 | SHA-256 |
| --- | --- | --- |
| [`react-native@0.89.1`](https://registry.npmjs.org/react-native/-/react-native-0.89.1.tgz) | `rn/` | `283050926c8393ae21ce2479df2bde828c9dc51071c2c2a5d4295557c21573bc` |
| [`@react-native/virtualized-lists@0.89.1`](https://registry.npmjs.org/@react-native/virtualized-lists/-/virtualized-lists-0.89.1.tgz) | `lists/` | `60cfa879db4ed21db436d06f22de72725ad6de6f7fdfe97e788c2045a9e584ca` |
| [`flow-parser@0.336.0`](https://registry.npmjs.org/flow-parser/-/flow-parser-0.336.0.tgz) | `Flow` | `cc21cdb62e1cd6989ebd8adcf347456ba2a3da66a89aa131d67e0cbf3a039a95` |

1. [文件清单](../evidence/react-native/0.89.1/entry/files.tsv)覆盖顶层 `index.js` 与 `index.js.flow`、`Libraries`、`src`、`types_generated`、`types_DEPRECATED` 及列表包。收录以 `.js`、`.js.flow`、`.ts` 或 `.tsx` 结尾的文件。`lines` 按换行符分段，包含最后的空段。分别用[指定解析器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/package.json#L161)和 `@babel/parser 7.29.21` 仅读取 677 个 Flow 和 324 个 TypeScript 文件的语法。
2. 这些[平台文件](https://reactnative.dev/docs/platform-specific-code)按平台后缀、`.native.js`、`.js` 的顺序查找。备选文件见 `laterFiles`。`siblingDts` 在生成声明目录中先匹配含选定后缀的文件名，再尝试无后缀。横线表示此表无对应项。在选定项目中另行确认自定义 [Metro 解析](https://metrobundler.dev/docs/resolution)、条件、实际导入位置和原生可用性。
3. 分开记录[样式清单](https://github.com/de-novo/dui/blob/e4dcf1f0724aed833ee3f2b32b38e95dbcced070/rules/input/native-inputs/react-native.v1.json)、公开输入、实际挂载节点和绘制结果。私有子路径、第三方包与应用自定义封装不计入顶层统计。
