[English](../en/react-native-android-cases.md) | 简体中文 | [한국어](../ko/react-native-android-cases.md)

# Android 更新与复用场景

[UI 地图](react-native-ui.md) · [Android 管理器](react-native-android-writes.md) · [移除和复用](react-native-android-resets.md) · [案例](react-native-android-cases.md)

这是 RN `0.89.1` 检查提案。先看[宿主限制](react-native-host.md)和[共享模型缺口](react-native-model.md)。记录构建、开关、API、密度、字号倍率、区域、主题、表面、挂载对象与帧。保留公开输入 → 到达的差异 → 方法和状态 → 测量结果和下一动作。分开模型字段、共享几何以及两条 GPUI 绘制路径。逐一对比相同版本独立取得的 Android 视图及无障碍树、事件轨迹和像素。没有基准的比较项标为 `unverified`。尚未执行。

<a id="rn147"></a>

## RN147 · 背面、阴影与层叠顺序

重叠两个目标。将 `opacity` 设为 `0.4`，`backfaceVisibility` 设为 `hidden`，单轴依次旋转 `-90`、`0`、`89`、`90` 度。[视图路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/view/ReactViewManager.kt#L453)在变换后重算[条件透明度](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/view/ReactViewGroup.kt#L1045)。原生 X 和 Y 角度均在 `[-90, 90)` 才取正面透明度。保存矩阵分解后的实际旋转。依次删除透明度与变换。对比新视图并独立检查命中顺序。

让[高度](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L302)跨过零点，再在静态和相对定位下修改 `zIndex`。[空 Java 方法](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L320)和 [C++ 排序](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ConcreteViewShadowNode.h#L108)并存，静态定位的顺序索引为 `0`。另查[抽屉重写](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/drawer/ReactDrawerLayoutManager.kt#L145)。

<a id="rn148"></a>

## RN148 · 边框换边

在 `120 × 60` 盒子上设置统一半径、不同的左右角、上起点和起点起点。从优先级最高处逐项删除。[左上角](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/style/BorderRadiusStyle.kt#L157)在 LTR 下依次取起点起点 → 上起点 → 左上 → 统一值。RTL 下取起点终点 → 上终点 → [交换时右上，未交换时左上](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/style/BorderRadiusStyle.kt#L178) → 统一值。测试 `0`、`50%` 和超大半径。调整尺寸，记录双轴并比较被裁剪的子项。

宽度为正，每边颜色不同。只改左侧再删除，反转初始写入顺序，在文本输入及三个滚动管理器上重复。对比[分组参数](../evidence/react-native/0.89.1/android/groups.tsv)、[绘制输入](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BackgroundStyleApplicator.kt#L179)及边缘像素。模型仅将观测到的边记为已解析值。

<a id="rn149"></a>

## RN149 · 移除状态和键盘焦点

为有具名动作且已选择、展开、禁用的行请求焦点。比较字段改为假、空对象和移除整个状态。[空状态](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L399)走[禁用清理](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L455)后返回。映射缺少选中键会取消选择，展开单独判断是否有键。[空动作](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L497)会提前返回。记录启用状态、标签、暴露的节点、朗读内容和动作是否仍可用。仅凭标签无法确定读屏结果。

切换[可聚焦性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/view/ReactViewManager.kt#L423)，将[向左](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/view/ReactViewManager.kt#L261)和向右指向不同邻项，再复用为普通行。[基础重置列表](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L155)包含右侧，未见左侧。报告残留前用同一对象和新对象比较双向移动。

<a id="rn150"></a>

## RN150 · 延迟编辑和字体变化

从受控值及非空选区开始。插入组合字符，删除，再在最新更新前送入较早更新。[选区](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L509)和[文本](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L780)使用原生事件计数。分别检查小于、等于和大于。指定两端时检查是否限制在当前文本长度内。相同文本在掩码输入中可能提前返回。使用合成内容记录范围和长度，不记录真实机密。

分别更改[多行与安全开关](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactTextInputManager.kt#L688)，然后同时修改键盘类型和字体轴。[提交](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactTextInputManager.kt#L906)先协调大写，再应用暂存输入类型，最后更新字体。检查[输入类型变化](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L603)后的选区。将 `lineHeight` 设为 `20.75` 后移除。[`AW186`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactTextInputManager.kt#L224)标记 `defaultFloat`，但[整数路径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/ViewManagersPropertyCache.kt#L139)可能取 `20` 和 `defaultInt` 的 `0`。[声明常量](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/ViewDefaults.kt#L12)也是 `0`。[文本属性](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L392)又接收浮点值。比较放大、[关闭及限制缩放](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextAttributes.kt#L65)之后的基线、裁剪和光标。

<a id="rn151"></a>

## RN151 · 可选择段落和预排段落

切换含行内图片和链接的段落是否可选。同时改变 [`userSelect`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L199) 与 `selectable`。跟踪[宿主选择](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L304)和[注册开关](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L99)。[Kotlin 默认值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/internal/featureflags/ReactNativeFeatureFlagsDefaults.kt#L124)启用预排文本。[对应方法](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/PreparedLayoutTextViewManager.kt#L128)检查选择是否关闭。不能把可选择段落强送到该方法充当有效公开路径。

逐项改变宽度、缩放、暗色主题和块颜色。比较[预排数据](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/PreparedLayoutTextViewManager.kt#L75)与[普通文本状态](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/ReactTextViewManager.kt#L134)。检查行数、基线、行内边界、链接目标、选区高亮及需要复核的两个分组索引。新状态出现旧字形或旧链接目标即为不一致。

<a id="rn152"></a>

## RN152 · 保持同一行可见

滚动嵌套列表，聚焦一行，在前面添加同级项，调整字号倍率，再滚远并返回。记录稳定条目键、偏移、视口、裁剪与挂接子集、首个可见行和命中项。[横向选择](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1788)会改变宿主。[纵向管理器方法](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/scroll/ReactScrollViewManager.kt#L431)为空。[嵌套管理器开关](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/internal/featureflags/ReactNativeFeatureFlagsDefaults.kt#L204)默认关闭。单独改变[嵌套手势参与](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/scroll/ReactScrollViewManager.kt#L203)。

将 `snapToInterval` 设为 `10.25`，密度为 `2`。[管理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/scroll/ReactScrollViewManager.kt#L113)截断为 `20` 像素。另行比较实际停靠偏移。切换[裁剪](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/scroll/ReactScrollViewManager.kt#L150)并移除[位置保持](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/scroll/ReactScrollViewManager.kt#L387)。分离的行不能计为已删除的路由。

<a id="rn153"></a>

## RN153 · 请求关闭后仍在显示

在已聚焦的控件上方打开模态框。[可见性默认值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L238)为真。Android 的 [JS 条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L275)决定是否渲染，[`setVisible`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/modal/ReactModalHostManager.kt#L68)为空。记录对话框窗口和下层表面。依次切换[透明度](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/modal/ReactModalHostView.kt#L412)和[动画类型](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/modal/ReactModalHostView.kt#L98)。在[显示或更新](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/modal/ReactModalHostView.kt#L257)时比较背景调暗、边衬、对话框标识及焦点。

发送[返回](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/modal/ReactModalHostView.kt#L299)。第一次处理保持 `visible` 为真，第二次改为假并重开。比较请求次数、移除、焦点恢复和下次触摸目标。回调无法单独证明关闭。未观测的窗口单列为缺口。
