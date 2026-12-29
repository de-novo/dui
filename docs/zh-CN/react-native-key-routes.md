[English](../en/react-native-key-routes.md) | 简体中文 | [한국어](../ko/react-native-key-routes.md)

# React Native · 控件与原生键双向核对

[249 项检查](../evidence/react-native/0.89.1/key-routes/checks.tsv) · [宿主位置](../evidence/react-native/0.89.1/key-routes/hosts.tsv) · [原始键](../evidence/react-native/0.89.1/key-routes/reverse.tsv) · [源码位置](../evidence/react-native/0.89.1/key-routes/sites.tsv) · [文件哈希](../evidence/react-native/0.89.1/key-routes/sources.tsv) · [Fabric](react-native-fabric-props.md)

**从一次编辑开始。** [输入框封装层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L393-L410)收到 `onChange` 后用文本调用 `onChangeText`。若回调移除字段，封装层可能在记录最新原生文本与事件计数前退出。核对新所属对象的焦点和下一次编辑。只查找原始 `onChangeText` 标志会遗漏这条路径。

[dui `73000cd66`](https://github.com/de-novo/dui/tree/73000cd66617f20bdbfc3cfe11da1652d1ff1622) · React Native `0.89.1` · `@react-native/virtualized-lists 0.89.1` · `83347d9da` · [#2033](https://github.com/de-novo/dui/issues/2033)

## 逐一追踪 638 个名称

[名称索引](../evidence/react-native/0.89.1/fabric/names.tsv)包含 425 个原始名称。其中 389 个在公开输入、宿主或 SDK 样式声明中同名。在 [505 条字段记录](../evidence/react-native/0.89.1/fabric/fields.tsv)核对所属对象。其余 36 个原始名称与没有同名原始键的 213 项构成 249 项检查。区分大小写并保留原始 ID。控件、声明和原生字段的计数会重叠。

| `layer` | 键 | 首项检查 |
| --- | --- | --- |
| `host` | 80 | 79 个也有公开声明。这里的 `headers` 属于图像宿主。区分[宿主声明](../evidence/react-native/0.89.1/inputs/declarations.tsv)、活动目标、模板和监听器。 |
| `public` | 101 | 从[组件分支](../evidence/react-native/0.89.1/props/positions.tsv)追踪封装状态、列表子项、插槽、引用、回调和改名属性。仅持有引用不会改变画面。 |
| `style` · `rule` | 3 + 9 | [样式](react-native-styles.md#gaps)可能到达其他字段，也有仅在注册表出现的边框。保留封装输出或准入证据缺口。此次对照中 `borderInlineWidth` 与 `borderInlineColor` 两个名称没有包内字面位置。 |
| `member` | 20 | 检查 [iOS 读取](../evidence/react-native/0.89.1/ios/members.tsv)及 [Android 写入](../evidence/react-native/0.89.1/android/setters.tsv)。聚合、改名成员或派生值可以有多个输入。 |
| `raw` | 36 | 37 个所属对象组合中，34 个有构造和设置路径，2 个仅有构造路径，1 个仅有设置路径。解读默认值或重置前先确认准入。 |

用 `key` 关联位置、检查和双向表，通过路径查找文件表。1,269 个公开分支需回查原 `entry` 和 `branch`。70 条路径用于组织对照。`compare` 给出相关控件、可能接收方或反例，不赋予别名。`change` 和 `inspect` 是建议操作和观测。`token` 只表示所选文件中的字面线索，可能是绑定、注释或例子。对照了 2,066 条位置及链接范围使用的 104 个文件。

## 事件名称与实际传递

933 个宿主位置中，iOS 匹配 299 个属性、192 个监听器。Android 分别匹配 305 和 258 个。模板匹配可能没有配置字面位置。在该组的 51 个事件名称中，至少一个所属对象有监听器的情况分为两端都有 29 个，仅 Android 有 13 个，仅 iOS 有 3 个，两端都无 6 个。监听器声明仍需实际组件及已发出的事件。

6 项中，`onChangeText` 按上述编辑路径追踪。对 `onLongPress`、`onPressIn`、`onPressOut` 在 [Pressability](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L474-L491) 中比较进入、阈值、离开和取消。对 `onMouseEnter` 与 `onMouseLeave` 检查[悬停开关](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L559-L622)。指针分支使用指针事件，另一分支在移动端跳过这些鼠标处理程序。独立对照需要实际指向设备。

## 从输入开始对照

| 路径 | 对照 → 变更 → 检查 |
| --- | --- |
| [`Switch`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L183-L282) | 固定值为 false 后点击，再让父级接受新值并重复。分开记录事件、本地原生变化和纠正命令。稳定后测量轨道与滑块。 |
| [`View`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L65-L141) | 先传入冲突的辅助功能输入，再分别测试显式 false、空文本和省略。检查合并状态、标签目标和焦点。写入角色或状态后[派生特征](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/AccessibilityProps.cpp#L190-L253)可能改变。 |
| [`TextInput`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L919-L936) | 指定键盘类型并启用软输入后设置 [`inputMode=none`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L688-L711)。预期请求默认类型并禁用软输入。移除模式后检查原来的两个属性。[`rows`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L578-L600) 不为 null 或 undefined 时优先于行数。另行测量实际多行输入框。 |
| [`Image`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L258-L265) | 仅用本地输入，把等待中的图像换为已就绪图像，再送达过期完成事件。检查占位移除和当前资源标识。Android 同时设置[两个占位输入](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L184-L200)是拒绝案例。 |
| [`FlatList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L660-L704) | 保持项目键稳定。在首个可见项前插入并重排。检查保留状态、吸附位置、索引和焦点。区分[集合元数据](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L386-L398)、[可见子项范围](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/scroll/ReactScrollViewAccessibilityDelegate.kt#L54-L90)及[行列跨度](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/ReactAccessibilityDelegate.kt#L112-L131)。原生标签本身无法提供公开输入。 |
| [`transform`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L614-L659) | 旋转、平移并缩放非正方形子项。调换顺序后移除变换。确认 Android 重置路径恢复零平移、零旋转与单位缩放。区分[独立设置器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L542-L570)。对照下一次命中和绘制边界。 |

## 反查 36 个原始键

**27 个边框键。** 包括 12 个角曲线键和 15 个边样式、颜色或宽度键。所选静态配置没有同名属性或监听器。检查[组合构造](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewProps.cpp#L74-L148)、[设置器展开](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewProps.cpp#L431-L436)、[最终边](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewProps.cpp#L539-L553)及 [Yoga 宽度证据](react-native-fabric-defaults.md)。在两个方向对照一个获准的全局值和一条物理边。聚合成员同名不能证明额外样式名称可用。

**其余 9 个键。** 其中 5 个有匹配静态条目。保留活动字段解析器、构造与更新路径、显式重置。没有观测到操作的标志仍未验证。

| 原始输入 | 案例与边界 |
| --- | --- |
| `endDraggingSensitivityMultiplier` | [滚动输入](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1907-L1936) → [默认值 1](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/scrollview/BaseScrollViewProps.cpp#L84-L89)。[iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollViewComponentView.mm#L769-L781) 当前 y 为 40、建议 y 为 100、倍率为 0.5 时，预计请求 y 为 70。目标改为 0 跳过调整。仅改变 x 作为对照。与 1 之差的绝对值必须大于 0.0001。单独检查最终停留位置。 |
| `acceptDragAndDropTypes` | [封装层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L578-L600)移除实验前缀。比较允许的本地类型、另一类型和移除。区分平台传递，检查接受范围和编辑结果。 |
| `onChangeSync` · `onKeyPressSync` | iOS [直接事件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/RCTTextInputViewConfig.js#L85-L96)也有[属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/RCTTextInputViewConfig.js#L158-L166)。字段清单仅有构造记录。先比较一次编辑和一次按键的事件计数与所属对象，再判断是否为同步回调。 |
| `onShouldBlockNativeResponder` | 对照[响应者授予](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L474-L491)与 [Android 空设置器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L1031-L1036)。拖向可滚动父级，记录接收移动、取消和释放的所属对象。 |
| `onAccessibilityMagicTap` | [iOS 注册](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.ios.js#L171-L179)与[属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.ios.js#L385-L389)使用 `onMagicTap`。追踪[不同原始标志](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/AccessibilityProps.cpp#L151-L158)、[原生条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L1801-L1811)和[发出名称](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewEventEmitter.cpp#L27-L30)。注册到条件的连接尚未解决。用实际辅助功能环境验证操作传递。 |
| `shouldRasterize` | [静态键](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.ios.js#L219)与[构造函数](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewProps.cpp#L279-L286)使用 `shouldRasterizeIOS`。[设置器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewProps.cpp#L370-L381)指向无后缀字段。固定显示比例后比较挂载、更新、移除和复用。画面不变时也先查[图层状态](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L418-L422)。活动更新路径仍未验证。 |
| `fontSizeMultiplier` · `minimumFontSize` | 环境变化后检查[段落](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/text/ParagraphShadowNode.cpp#L130-L142)与[输入框](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/textinput/BaseTextInputProps.cpp#L224-L233)的有效比例。在 [iOS 适配分支](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/textlayoutmanager/platform/ios/react/renderer/textlayoutmanager/RCTTextLayoutManager.mm#L446-L466)中，最大 20、最小比例 0.1 时，预计下界为 4。显式绝对下界 8 优先。两者都没有时从 4 开始。区分建议下界和最终字形大小。 |

使用本地数据。对照首帧、下一操作、仅改变主题和仅改变文字缩放。分开声明、受限宿主观测、模型转换、布局、绘制与独立基准。本次未运行宿主、设备或模拟器。支持状态不变。
