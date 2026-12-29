[English](../en/react-native-ios-writes.md) | 简体中文 | [한국어](../ko/react-native-ios-writes.md)

# iOS Fabric 视图读取的值

[UI 地图](react-native-ui.md) · [iOS 更新](react-native-ios-writes.md) · [复用](react-native-ios-reuse.md) · [案例](react-native-ios-cases.md)

输入字符串不变时，[字号类别回调](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L153)也会重新计算文本属性。图片加载事件之后，[模糊处理](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L175)仍可稍后改变图片。分时记录宿主对象、状态和显示帧。

对照 [RN `0.89.1`](react-native-entry.md) `83347d9dad0e9049beaa0ed77826832534af0bc2` 与 [dui](https://github.com/de-novo/dui/tree/b859a603d519e9bee426ab182a18c55468558feb/docs) `b859a603d519e9bee426ab182a18c55468558feb` 的源码。术语参照[渲染流程](https://reactnative.dev/architecture/render-pipeline)。未运行应用、iOS 构建、生成器、UIKit 宿主或捕获。沿用[工具限制](react-native-host.md)和[首屏条件](react-native-screen.md)。

## 先确定视图

- 关联[原生名称](../evidence/react-native/0.89.1/native/bindings.tsv)、[21 处注册](../evidence/react-native/0.89.1/native/ios.tsv)和[视图方法](../evidence/react-native/0.89.1/ios/views.tsv)。插件 15 行和工厂 3 行中，[段落](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewFactory.mm#L99)在两侧对应同一实现。[可选段落](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTComponentViewFactory.mm#L51)继承它。共 17 个不同类，公共 `UIView` 分类单列。

- `LayoutConformance` 保留为描述符，[`RawText` 和 `Text`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L123)保留为补充注册。布局影响或行内区段可以没有额外视图。根、调试覆盖层、未实现视图和原始文本没有选定的移动包装组件。[占位标签](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/UnimplementedView/RCTUnimplementedViewComponentView.mm#L62)不能代表所缺组件。

- 这些实现排除电视专用方法后有 [330 个方法](../evidence/react-native/0.89.1/ios/methods.tsv)，实例方法 307 个，类方法 23 个，共 200 种选择器。`core` 突出标记 23 种首段选择器的 100 处实现。先查最近实现。包含[分类默认行为](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/UIView+ComponentViewProtocol.mm#L63)、命令、挂载、裁剪、环境特征与显示内容访问。`superCall` 标出显式调用相同首段选择器的父类位置。在正文核对顺序和条件。`-` 表示范围内缺少记录或调用。

## 按顺序检查更新

1. [创建](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L56)取得对象。[插入](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L74)依次提供属性、事件发射器、状态和布局，统一完成后再挂到父级。插入时传入的旧值为空，复用对象仍可与[自身保存的属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L352)比较。

2. [更新](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L112)分别比较四项输入。变化掩码非空才完成更新。位置移动、过期状态与属性改变的原因各异。[直接更新](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L285)另行克隆属性、协调动画所有权并[写入图层](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L317)。稍后核对实际显示帧。

3. [移除](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L94)分离子项。[删除](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/RCTMountingManager.mm#L62)将条目交回注册表。判断另一项的状态是否残留前，先对比对象标识和[复用条件](react-native-ios-reuse.md)。

## 复核查询

[引用位置](../evidence/react-native/0.89.1/ios/reads.tsv)覆盖注册实现文件及其局部辅助函数中，通过属性变量、存储指针和行内转换显式访问的成员。每个表达式记录一次并保留起始列。[滚动映射](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollViewComponentView.mm#L365)按调用位置计一次。排除注释、字符串、宏定义、仅获取指针的调用和三处电视独有的焦点引用。保留其余编译条件。不覆盖任意别名、外部辅助函数内部、生成代码或 UIKit 隐式读取。名为 `newTextInputProps` 的变量也可能引用[已保存的属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L159)。

- 427 个成员表达式、20 个宏调用、19 个直接方法调用共 466 处。[成员](../evidence/react-native/0.89.1/ios/members.tsv)归并为 171 对类和路径、165 种名称。`horizontal` 和 `centerContent` 既有宏也有显式读取，两者都要查。七对方法不分配属性键。

- 对 18 个[所选宿主配置](../evidence/react-native/0.89.1/inputs/config.tsv)分别合并[位置](../evidence/react-native/0.89.1/inputs/placements.tsv)、[公共及本地键](../evidence/react-native/0.89.1/inputs/static.tsv)、[模板键](../evidence/react-native/0.89.1/inputs/codegen.tsv)、监听器名称和本类或父类引用。按首个成员匹配，`traits` 用末端设置名。不推断别名。嵌套样式键可能无法匹配顶层声明。

- 在[路径](../evidence/react-native/0.89.1/ios/paths.tsv)中按 `host` + `key` 查询，再从 `local` 和 `parent` 经成员表追踪引用 ID。4,940 行中有 1,832 个声明位置、3,778 个属性名称及 967 个监听器名称，彼此重合。两个开放输入形状对应的 620 行都没有封闭的声明列表。直接查阅[输入配置](react-native-view-config.md)。

| 名称对比 | 行数 | 解读 |
| --- | --- | --- |
| `local` | 182 | 类内候选。检查赋值、条件和接收对象。 |
| `parent` | 741 | 包含继承的段落行为和通用视图样式。核查父类调用。 |
| `both` | 3 | `RCTText.accessible`、`InputAccessory.backgroundColor`、`VirtualView.nativeId`。检查实际使用的子视图或辅助函数。 |
| `no-name` | 3,265 | 判定无效前核查改名、C++ 分组、状态、布局、命令与事件。 |
| `no-class` | 749 | `LayoutConformance`、`RCTVirtualText`、`VirtualViewExperimental`。前两者有描述符依据，最后一项在此表未解决。 |

一个名称差异会直接影响判断。单行输入的 `autoCapitalize` 在 C++ 中对应 [`traits.autocapitalizationType`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/textinput/platform/ios/react/renderer/components/iostextinput/propsConversions.h#L27)，再到 [UIKit 设置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L215)。表中保留两个名称并将转换附在跟踪记录上。在所选构建中确认。

只有 632 行同时具有属性名称和匹配成员。该数字用于查询。在获得独立依据前 `observed` 为 `unverified`。Android [设置方法候选](react-native-android-writes.md)的分母不同。
