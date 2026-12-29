[English](../en/react-native-model-cases.md) | 简体中文 | [한국어](../ko/react-native-model-cases.md)

# React Native 转换及证据场景

[UI 地图](react-native-ui.md) · [样式输入](react-native-styles.md) · [转换](react-native-model.md) · [验证范围](react-native-model-proof.md) · [场景](react-native-model-cases.md)

全部场景为建议，状态为 `unverified`。区分声明输入、解析值、转换、版本模型、布局、已绘部件与独立系统比较。仅配对构建、资源、字体、状态、缩放、方向和事件顺序一致的记录。各比较沿用[首屏检查](react-native-screen-cases.md)。

<a id="rn115"></a>

## RN115 · 圆角图像外围填充

[`overlayColor`](https://reactnative.dev/docs/image-style-props) 为 Android 专有输入。在对比背景上固定小幅不透明本地图像。半径 `0` 和 `12` 分别搭配省略、透明黑、不透明红与置空重设。[管理器](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageManager.kt#L181)处理空值。归因前先查[圆角参数](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageView.kt#L442)。区分无参数、透明标记值与生效覆盖。

追踪 [`cornerFillColor`](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22711) 的[绘制顺序](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/box_paint.rs#L54)、[设备缩放内缩](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/corner_fill.rs#L24)及[空区域或直角退出](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/corner_fill.rs#L46)。在 `1×` 和 `2×` 下对比角部蒙版、抗锯齿边缘、中央和外部。[颜色单元](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L60814)缺少官方比较。iOS 省略单独记录。

<a id="rn116"></a>

## RN116 · 着色、适配与重复

选有透明孔洞、多色的非正方形图像。固定适配方式，切换着色后清除。追踪 [Android 颜色滤镜](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageManager.kt#L243)、[模型着色](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22728)及[像素调整](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/image_content.rs#L127)。检查透明度和未着色部分。单个[颜色示例支持](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L38348)无法确定清除效果、模板处理或实际来源解码器。

着色不变，比较 [`objectFit` 与 `resizeMode` 冲突](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L303)，再移除高优先选项。追踪 `repeat` 的 [Android 平铺](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ImageResizeMode.kt#L69)。[适配规则](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22716)里无此键。确认后记录缺失的平铺原点、缩放与裁切。替换为 `cover` 会隐藏缺口。

<a id="rn117"></a>

## RN117 · 段落留白和基线

对 [`includeFontPadding`](https://reactnative.dev/docs/text-style-props)比较省略、真、假、重设、固定行高与回退字形。Android 的[视图默认值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/ReactTextViewManager.kt#L425)和[段落默认值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L115)均为真。检查[实际段落键](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1250)、[布局调用](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1047)及 [`fontExtentPadding`](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22899)。用两档字号记录顶部、第一基线、最终下行部和高度。

即便[共享字体度量要求](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-layout/src/engine/text_rules.rs#L1307)已有[矩阵支持项](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L39781)也要核查。缺少字形范围可能阻止布局。保留原因与选中字体。独立检查 iOS 文字度量，不强加 Android 留白。

<a id="rn118"></a>

## RN118 · 高度和光源耦合

在 Android 上叠放同级节点，对比 [`elevation`](https://reactnative.dev/docs/view-style-props) 为 `0`、`1`、`6` 的结果。在窗口中移动同一布局框并切换祖先裁切。记录[像素换算与正值边界](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L302)、阴影范围、遮挡和触摸顺序。另记显式堆叠顺序。

[规则](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L24020)写入 dp 值并把 `elevationLight` 默认为 `window`。[长度示例](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L38120)有证据。[光源示例](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L38316)虽有[专用代码](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/light_shadow.rs#L34)却缺官方比较。组合需要自己的平台基准。另测光源缺失和显式零高度。

<a id="rn119"></a>

## RN119 · 组合文字修饰与字重

先看 [`underline line-through`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L1049)。[写入规则](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22948)保留组合名称。对比[单线名称](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L7780)及[双线绘制测试](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/decoration.rs#L1033)。检查两条线的位置、粗细、颜色、样式、字形相交和裁切。区分矩阵名称缺失与绘制失败。

在[字重表](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22880)里对比数字 `700`、字符串 `"700"` 和 `bold`。均可到达[数字类别](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L6800)。分开核对实际字形、回退与宽度。用 `semibold` 作缺键对照。赋予替代字重前要求平台确认的事实。

<a id="rn120"></a>

## RN120 · 逐阶段保留损失

在[第一个开关](react-native-switch.md)中分别追踪行的弹性输入、可见标签、颜色、滑块、持有者和操作。在方向缺失、单位不兼容、元组异常与原生测量缺失时检查[接收者查找](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/mod.rs#L224)和[拒绝处理](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/declarations/rejected.rs#L55)。新建样例前先查[已有反例输入](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/scripts/platforms/convert.test.mjs#L405)。

来源缺失保持未知，未决胜出值需有原因。词汇外已确认的胜出值归入 `unmodeledStyle`。状态转换、无障碍操作或固有测量丢失分别记录。确认的绘制失败标 `unrenderable` 并给出原因。即便查看器已生成像素，缺独立比较仍为 `unverified`。
