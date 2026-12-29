[English](../en/react-native-collection-cases.md) | 简体中文 | [한국어](../ko/react-native-collection-cases.md)

# React Native 分组、虚拟内容与图片

[组件路径](react-native-views.md#cases) · [分组](#section) · [布局](#rules) · [可见性](#virtual) · [占位空间](#collection) · [图片](#image)

下文为 `0.89.1` 的静态预测。每次变化都比较项目标识、实测几何、可见内容、无障碍子节点及稳定帧。区分未挂载数据与源证据缺失。设备及查看器比较为 `unverified`。

<a id="section"></a>

## RN39 · 空分组仍占用序列位置

分组 `A` 中使用键 `p` 和 `q`，`B` 中没有数据行。[`SectionList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/SectionList.js#L245) 提供数组访问，默认在 iOS 开启吸顶分组标题，在 Android 关闭。[`VirtualizedSectionList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedSectionList.js#L187) 为每组增加两个位置，展开后共 `6` 个。指定分组键和项目提取函数后，[键](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedSectionList.js#L277)依次为 `A:header`、`A:p`、`A:q`、`A:footer`、`B:header` 和 `B:footer`。未提供渲染函数时对应位置可能为空。

显式开启吸顶。没有列表标题时索引为 `[0,4]`。加入列表标题后预计为 `[1,5]`，再向 `A` 插入一项后为 `[1,6]`。重新排序后比较显式键与索引回退。跟踪用视图替代默认滚动容器的[嵌套列表分支](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L1537)。移除后复查[可见性](react-native-event-cases.md#window)与焦点。

<a id="rules"></a>

## RN40 · 百分比采用哪一个宽度

[`experimental_LayoutConformance`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/LayoutConformance/LayoutConformance.js#L20) 需要模式和子节点。容器使用 `display=contents`。每种模式中放入相同的相对定位父节点，实测宽度 `200`，无边框，左右内边距各 `20`。绝对定位子节点宽度为 `50%`，无外边距及最小、最大覆盖。确认父层形成包含块。

- [`compatibility`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/YogaLayoutableShadowNode.cpp#L590) 开启 `YGErrataAll`。可用内部宽度为 `160` 时，[绝对定位百分比计算](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/algorithm/AbsoluteLayout.cpp#L471)取 `160`，得到 `80`。
- [`strict`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/YogaLayoutableShadowNode.cpp#L576) 排除此位。按给定边框，实测宽度减去边框仍为 `200`，结果为 `100`。[自动最小尺寸开关](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsDefaults.h#L144)默认为 `false`，保留另一项[兼容规则](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/YGEnums.h#L70)。对此开关使用可收缩的文本子节点复查。比较嵌套覆盖前后的继承模式。


<a id="virtual"></a>

## RN41 · 隐藏项目保留的空间

使用 `unstable_VirtualView` 前检查[管理器配置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L56)。只有 `VirtualView` 存在且 `VirtualViewExperimental` 缺失时才选前者，其他组合选择后者。记录每次查询和加载结果。无法确认注册时在该处停止。

以实测 `120 × 36` 的[普通可见内容](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L163)开始。依次触发 [`Hidden`、`Prerender` 和 `Visible`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L119)。隐藏转换可移除子节点并合入目标矩形的[最小宽高](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L77)。检查返回 `null` 的自定义 `hiddenStyle`。预渲染通过过渡调度内容，显示直接设置内容状态。比较[事件模式、先前渲染状态](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L103)、[后续子节点](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L145)、焦点和局部状态丢失。仅有事件不能证明帧已提交。

<a id="collection"></a>

## RN42 · 估计余下的行或列

1. 将[常量加载时的窗口尺寸](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/FlingConstants.js#L13)固定为 `420 × 840`。使用稳定键，测试 `6`、`7`、`8`、`9` 个项目。[初始请求](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/VirtualCollectionView.js#L97)为 `7` 项，受集合大小限制。当有 `9` 项时，剩下 `2` 项在 `unstable_VirtualColumn` 中初始估计高度为 `240`，在 `unstable_VirtualRow` 中初始估计宽度为 `120`。比较原地旋转与重新加载模块。
2. 使用正重叠量 `120` 和实测步长 `50`。[列](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/column/VirtualColumnGenerator.js#L40)使用上边缘及高度，[行](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/row/VirtualRowGenerator.js#L40)使用左边缘及宽度。各自最多回看 `3` 个连续虚拟兄弟节点。[请求](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/VirtualCollectionView.js#L177)将 `2.4` 上取整为 `3`，再限制为余下的 `2` 项。检查[占位空间消失](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/VirtualCollectionView.js#L127)。
3. 比较无前一兄弟、实测步长为零、从右向左排列和目标类型异常。[元素检查](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/row/VirtualRowGenerator.js#L34)可能抛出异常。记录无效几何及实际错误。不可凭空添加项目补齐缺失观测。

<a id="image"></a>

## RN43 · 选择资源并保留说明文字

仅使用已记录资源。固定资源摘要、尺寸、密度、裁剪、加载状态及事件顺序。分开比较候选选择和解码结果。

| 变更 | 源码预测 | 检查 |
| --- | --- | --- |
| [设置 `source`、`src` 和 `srcSet`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageSourceUtils.js#L49) | 仅有 `2x` 时 `src` 以 `1x` 加入。显式 `1x` 会阻止追加。 | 依次移除 `srcSet` 和 `src`。检查结果顺序、未知密度和本地字节缺失。 |
| 数组仅含一个带尺寸的元素 | [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L201) 用唯一元素的尺寸初始化。[iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.ios.js#L164) 的数组分支使用基础和调用方样式。 | 对比单个对象、数组、显式样式和固有尺寸测量。无 `src` 且 `srcSet` 为空可能留下空数组，使 Android 读取首元素失败。 |
| [`ImageBackground`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageBackground.js#L84) | 父级样式决定外层视图尺寸。宽高在 `imageStyle` 之前传给图片。子节点排在图片之后。 | 父层宽度取 `180`，内部图片宽度取 `120`。比较失败和恢复期间的说明、裁切、裁剪区域及触摸目标。 |
