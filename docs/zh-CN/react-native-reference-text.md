[English](../en/react-native-reference-text.md) | 简体中文 | [한국어](../ko/react-native-reference-text.md)

# 换行时的 React Native 文本宽度

[文件与坐标](react-native-reference.md#read) · [测量区域](../evidence/react-native/0.89.1/reference/text.tsv) · [布局证据](react-native-layout-evidence.md)

<a id="rn97"></a>

## RN97 · 测量可见变化

[示例](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Text/TextWidthModeExample.js#L23)将相同顺序的文本放进独立横向滚动视图。上排请求 `auto`，下排请求 `longest-line`。[样式](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Text/TextWidthModeExample.js#L68)声明单项最大宽度 `120`、间距 `16`、允许收缩、字号 `12` 及背景 `#ff8a80`。这些是声明输入。下表使用已存物理像素。

| 截图与行 | 第一项可见宽 | 第二项横区间 | 第二项可见宽 | 第三项可见宽 | 间距 |
| --- | --- | --- | --- | --- | --- |
| [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/text-width-mode-ios.png) `auto` | 323 | [371, 731) | 360 | 181 | 48 |
| iOS `longest-line` | 323 | [371, 674) | 303 | 238 | 48 |
| [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/text-width-mode-android.png) `auto` | 103 | [119, 238) | 119 | — | 16 |
| Android `longest-line` | 103 | [119, 213) | 94 | 9 | 16 |

- 选择完全匹配的不透明背景像素，找出连续占用行，再求各带内占用列及每项占用行。字形会遮住背景，须区分样本数与矩形面积。投影得到 `11` 个区域。Android 上排第三项无可见样本，不能推断实际尺寸。
- iOS 第二项可见背景缩窄 `57` 像素，第三项起点也提前 `57` 像素。Android 第二项可见宽度相差 `25` 像素。上排区间触及右边界。两个系统的下排第二项都触及底边。不可由裁切边缘推导全宽、下伸长度、字形度量、密度或应用裁切。

<a id="rn98"></a>

## RN98 · 核对原生判定

[段落转换](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/attributedstring/conversions.h#L1145)读取 `experimental_textWidthMode`。[初始值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/attributedstring/ParagraphAttributes.h#L52)为 `Auto`。[无效值](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/attributedstring/conversions.h#L214)经过诊断及预期检查，若继续执行则回退自动宽度。分别保留无效输入与错误。

- [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/textlayoutmanager/platform/ios/react/renderer/textlayoutmanager/RCTTextLayoutManager.mm#L560)区分仍有后续文本的软换行与显式换行。测量已用边界，自动宽度且软换行时取[容器宽度](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/textlayoutmanager/platform/ios/react/renderer/textlayoutmanager/RCTTextLayoutManager.mm#L592)。单独检查行数上限与末尾空行。
- [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1338)在 `AT_MOST` 和 `longest-line` 下尝试更窄的布局。[限制计入行数并特殊处理以换行符结束的行](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1779)。最长测量宽度向上取整，至少 `1` 像素。候选宽度必须更小。[接纳条件](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextLayoutManager.kt#L1363)比较计入的行数。相同行数无法证明断行位置相同。

比较省略与显式默认、固定与上限约束、硬与软换行、行数上限、省略、方向反转、自定义字体加载和字体放大。固定两个滚动视图的偏移。在同一系统上记录各行范围、基线、前进宽度、内容边界与全宽对照。

<a id="rn99"></a>

## RN99 · 跟踪共享模型

1. [登记转换](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/rules/input/native.v1.json#L22738)将 `auto` 映射为 `available` 并保留 `longest-line` 写入 [`textWidthBasis`](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-core/src/source_model/simple.rs#L597)。保留来源存在性与最终生效值。检查所选状态是否实际产生该写入。
2. 检查[叶自动尺寸](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/tree_build/leaf.rs#L422)、[行范围](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/hugging_text.rs#L63)、[行、增长与显式宽度条件](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/hugging_text.rs#L94)及[附加布局](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/native_sizes.rs#L231)。对显式宽度及增长分别重试。[已有测试](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/crates/dui-layout/src/engine/tests/text_rules_layout.rs#L1002)涉及共用规则。Android 行数条件需独立比较。
3. [GPUI](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/adapters/render-gpui/src/shared/layout_placed.rs#L184)将此属性归入已放置几何。在两个查看器比较相同版本化模型。除文本外还检查下一项起点与滚动范围。[已存 Yoga 盒子](react-native-layout-evidence.md)无法证明文本结果。本例模型输出、查看器帧及原生一致性为 `unverified`。
