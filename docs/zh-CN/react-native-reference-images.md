[English](../en/react-native-reference-images.md) | 简体中文 | [한국어](../ko/react-native-reference-images.md)

# React Native 图像输入与已存结果

[原始参考](react-native-reference.md) · [文件摘要](../evidence/react-native/0.89.1/reference/png.tsv) · [测量区域](../evidence/react-native/0.89.1/reference/images.tsv) · [图像 API](https://reactnative.dev/docs/image)

`rgba` 按字节精确选择，`!` 表示排除。包含 `fromY`，不含 `untilY`。边框包围所选像素。`rectValues` 和矩形摘要覆盖框内所有像素。未请求网络图像、应用启动、模糊操作或颜色转换。

<a id="rn100"></a>

## RN100 · 分离预取与模糊结果

1. [示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L973)在挂载期间保留依赖时钟的远程 URI。两项状态均从等待开始。预取完成才挂载图像，拒绝则不显示。清理后迟到的预取结果不再更新该所有者。[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/image/ImageLoaderModule.kt#L302)请求磁盘预取。后续加载与错误是独立信号。固定字节和时钟，检查冷缓存、命中、缺失、迟到与源替换。保持实时网络关闭。
2. [请求半径](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1002)为 `15`。[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageView.kt#L207)转换为像素、截去小数，再整除 `2`。零移除此处理。建议密度 `1` 和 `3` 分别得到 `7` 和 `22`。检查[处理器接入](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageView.kt#L471)。[iOS Fabric](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L175)在半径超过极小正值时异步处理。[图像比例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/RCTImageBlurUtils.mm#L52)影响卷积核。完成前替换来源，检查最后显示的图像。
3. [截图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/image-blur-prefetch-android.png)中横向 `[4,68)`、纵向 `[23,87)` 的非白区域含 `2059` 种 RGBA 值。无相同 URI 的未模糊对照。模糊程度与成因为 `unverified`。固定[尺寸](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1072)、裁剪、解码器与缓存状态，比较相同字节下省略、零和正值半径。

<a id="rn101"></a>

## RN101 · 透明源与不透明合成

[本地资源](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L32)为 `1280` × `625`。有 `320177` 个全透明、`5113` 个半透明、`474710` 个不透明样本。[示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1028)在[纯灰背景](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1326)上绘制。样式名容易让人想到棋盘，实际声明为 `#cccccc`，内边距 `4`。自 `(0,31)` 起 `80` × `80` 区域中 `3331` 个像素符合该灰色。存储输出像素均不透明。

保留源透明通道、[缩放选择](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L304)、裁剪与实际背景。用另一背景及无图对照检查透明和部分覆盖的边缘。无法仅凭已存合成恢复任意像素的初始透明度。

<a id="rn102"></a>

## RN102 · 加载后颜色区别仍可能消失

- [内嵌源](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L52)有 `17` 种 RGBA 值、ICC 名称 `kCGColorSpaceDisplayP3` 及 `cICP` 字节 `12,13,0,1`。[已存截图](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/image-wide-gamut-android.png)横向 `[86,150)`、纵向 `[183,247)` 的 `4096` 个样本全为 `#ff0000ff`。截图无 `iCCP` 和 `cICP`。这些事实无法定位损失阶段。[相邻图像](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1041)来源不同，不能作为同内容颜色对照。
- [Android 广色域](https://developer.android.com/training/wide-color-gamut)取决于能力与窗口配置。[活动声明](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/src/main/AndroidManifest.xml#L67)此处无显式广色域请求。先检查合并清单、实际窗口、解码位图、目标格式、显示设备、截图 API 及输出配置，再判定原因。[加载断言](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/image-wide-gamut.yml#L31)不比较颜色。使用内容等效且标明色域的源，保留未转换样本，再在指定色域内比较。

<a id="rn103"></a>

## RN103 · 数据缺失与迟到的完成

[`blurRadius`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L191)是组件输入。[固定的 dui 样式登记表](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/rules/input/native.v1.json#L22673)包含图像缩放及着色映射，但无此属性的 React Native 直接条目。不能假定通用滤镜等同于图像专用效果，或 RGBA 数值能保存颜色配置。分别追踪来源、解码资源标识、透明约定、颜色信息、效果阶段、所属状态和缺失证据。

比较初始占位、完成、错误、源替换与卸载。在后续隔离检查中让旧结果晚于新结果到达。保留所选状态的边界并拒绝过期验证。资源缺失时标明缺口。无法绘制时报 `unrenderable` 及原因。缺少独立比较时保留 `unverified`。
