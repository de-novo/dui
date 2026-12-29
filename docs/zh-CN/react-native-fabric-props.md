[English](../en/react-native-fabric-props.md) | 简体中文 | [한국어](../ko/react-native-fabric-props.md)

# 从移动端属性到 Fabric 字段

[UI 地图](react-native-ui.md) · [Fabric 字段](react-native-fabric-props.md) · [值与重置](react-native-fabric-defaults.md) · [案例](react-native-fabric-cases.md) · [未匹配名称](react-native-key-routes.md)

以 Android 的 `includeFontPadding` 为例。同一个输入框中，同名字段可有 2 个默认值。依次比较[段落和输入框字段](react-native-fabric-defaults.md#padding)、序列化差异、挂载后的内边距及文字基线，才能定位行位置变化的原因。

## 查找字段

1. 在[名称表](../evidence/react-native/0.89.1/fabric/names.tsv)中按原名找到 `fields` 下的 `FC`。确定节点前保留每个所属类。`numberOfLines` 的 `FC019` 与 `FC183` 可同时影响 Android 输入框，`FC120` 属于段落。
2. 用[注册表](../evidence/react-native/0.89.1/native/bindings.tsv)的 `descriptor` 查找[节点](../evidence/react-native/0.89.1/fabric/nodes.tsv)，按 `FN` 编号查[路径](../evidence/react-native/0.89.1/fabric/paths.tsv)。按 `hierarchy` 展开构造函数的[类型](../evidence/react-native/0.89.1/fabric/types.tsv)，按 `dispatch` 展开显式设置调用。先选路径再跟随 `alias`。类型别名不增加字段。
3. 在[字段表](../evidence/react-native/0.89.1/fabric/fields.tsv)中核对 `owner`、`sourceScope` 和 `key`。检查 `declaration` 及所选分支。独立记录 [Android 写入](react-native-android-writes.md)或 [iOS 读取](react-native-ios-writes.md)。按[渲染流程](https://reactnative.dev/architecture/render-pipeline)区分布局、挂载和可见帧。

## 名称可比范围

双向索引保留 638 个名称。425 个原始键中，355 个只见于一个类，61 个见于 2 个类，8 个见于 3 个类，`removeClippedSubviews` 见于 4 个类。另有 213 个名称未在扫描范围内直接匹配原始键。下表各行有重叠，各列按路径末尾的名称去重。

| 来源 | 名称 | 原始键同名 | 未直接匹配 |
| --- | --- | --- | --- |
| [公开属性](../evidence/react-native/0.89.1/props/owners.tsv) | 408 | 228 | 180 |
| [宿主声明](../evidence/react-native/0.89.1/inputs/declarations.tsv) | 323 | 243 | 80 |
| [SDK 样式名称](../evidence/react-native/0.89.1/style/inventory.tsv) | 156 | 153 | 3 |
| [Android 注解](../evidence/react-native/0.89.1/android/setters.tsv) | 253 | 239 | 14 |
| [Android 基类委托](../evidence/react-native/0.89.1/android/base.tsv) | 53 | 46 | 7 |
| [iOS 成员查找名](../evidence/react-native/0.89.1/ios/members.tsv) | 147 | 134 | 13 |

`roles` 汇合公开与宿主分类。`stylePaths` 保留 157 条 SDK 路径中 `overflow` 的两个作用域。`registryPaths` 跟随[样式别名](react-native-styles.md)，`candidates` 通过 `allPaths` 对应 [96 个模型属性](../evidence/react-native/0.89.1/style/properties.tsv)。使用前核实[实际转换](react-native-model.md)。包括展开的边框名称在内，36 个原始键未匹配公开属性、宿主输入或 SDK 样式。


在 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.ios.js#L193) 和 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L303) 检查图片的 `objectFit` 如何变为 `resizeMode`。[文本](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L198)把 `userSelect` 处理为 `selectable`，把 `verticalAlign` 处理为 `textAlignVertical`。[输入框](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L549)有单独的对齐步骤。对注册表独有的 9 条边框路径，先检查样式准入与解析后的边。未观测的边保持未解析。

## 节点可引用的类型

28 条注册中有 27 条对应这里的 25 个描述符名称。两个滚动注册共用一个名称，单行与多行输入也共用一个名称。没有找到与 `VirtualViewExperimental` 对应的节点。28 个节点声明中的另 3 个是 `RawText`、`RootView` 和 `UnimplementedView`。保留内部节点以跟踪文字、根约束和占位显示。调试浮层仅列入清单。

50 条路径展开头文件选择。`android` 使用 Android 头文件，`cxx` 使用 iOS 比对所需的通用 C++ 别名。节点遵循源码目录的平台限制。即使[注册或挂载](react-native-views.md)排除了某个系统，共用和生成头文件仍列出两种替换。使用前核实实际构建目标、包含的头文件、注册及挂载类。

[横向内容](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/scrollview/platform/android/react/renderer/components/scrollview/AndroidHorizontalScrollContentViewShadowNode.h#L21)沿用 `ViewProps`。生成的 `AndroidHorizontalScrollContentViewProps` 和 `VirtualViewExperimentalProps` 未出现在这些节点层级中。[可选择文本](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/text/SelectableParagraphShadowNode.h#L19)沿用 `ParagraphShadowNode`。每个类与名称组合计一次。`repeatedCtor` 和 `repeatedSetter` 标出多层同名键。列表仅表示成员关系，不表示求值顺序。

## 复核清单

使用 dui `924afe703ff0d9ac8cea316a573d6d3998a88469` 和 RN `83347d9dad0e9049beaa0ed77826832534af0bc2`。将 [react-native@0.89.1](https://registry.npmjs.org/react-native/-/react-native-0.89.1.tgz) 解开为 `rn/`。SHA-256 为 `283050926c8393ae21ce2479df2bde828c9dc51071c2c2a5d4295557c21573bc`。类型、字段和节点表引用的 97 个文件中，93 个与该提交逐字节相同。另 4 个只在发行包的 `React/FBReactNativeSpec/react/renderer/components/FBReactNativeSpec/` 下。使用其中的 `Props.h`、`Props.cpp`、`ShadowNodes.h` 和 `ShadowNodes.cpp`。单独核对项目的[实际生成结果](https://reactnative.dev/docs/the-new-architecture/using-codegen)。

从[核心](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/core/Props.h#L60)和组件 `*Props.h` 开始。排除测试、电视、旧版互操作和[转发头文件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/rncore/Props.h)。计入 27 条手写类型记录和 15 个生成类。跟踪移动端 `*ShadowNode.h` 及生成别名，排除抽象辅助类。去除注释、展开组合名称，分别比对键查找、初始值和设置函数。只做词法核对。未进行预处理、类型检查、执行、绘制或支持判定。
