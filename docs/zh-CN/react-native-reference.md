[English](../en/react-native-reference.md) | 简体中文 | [한국어](../ko/react-native-reference.md)

# React Native 已存参考截图

[UI 地图](react-native-ui.md) · [检查请求区别](react-native-visual-tests.md#requests) · [文本宽度](react-native-reference-text.md) · [图像效果](react-native-reference-images.md)

固定的 [RNTester 源码](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L3)包含[功能检查](react-native-visual-tests.md)用的 `4` 个 PNG，共 `605338` 像素。可检查字节、尺寸与可见标记。原始构建、设备、字体、准确截图版本及与当前启动的一致性为 `unverified`。未运行应用、流程、模拟器或查看器。

| 已存截图 | 像素尺寸 | 检查项 | 未确定 |
| --- | --- | --- | --- |
| [文本，iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/text-width-mode-ios.png) | 960 × 489 | 下排第二个背景变窄。 | 第三项全貌与底部边界。 |
| [文本，Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/text-width-mode-android.png) | 238 × 172 | 下排第三个背景进入截图。 | 上排完整宽度与第三项。 |
| [预取，Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/image-blur-prefetch-android.png) | 238 × 110 | 成功标签及非白图像区域。 | 获取的字节、缓存命中及未模糊对照。 |
| [颜色，Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/image-wide-gamut-android.png) | 238 × 289 | 灰底不透明合成与均匀红块。 | 原显示色域及差异消失的阶段。 |

<a id="read"></a>

## 复核文件

1. [文件表](../evidence/react-native/0.89.1/reference/png.tsv)中的 `tester/` 是 `83347d9dad0e9049beaa0ed77826832534af0bc2` 的 `packages/rn-tester/`。`crop` 表示已存截图，`input` 表示打包或内嵌图。内嵌摘要覆盖去除数据 URL 前缀后解码的文件字节。不取远程源。dui 比较版本为 `b12b2fe853588a214c1574288ebd37ba506077f3`。
2. 按 [PNG 规范](https://www.w3.org/TR/png-3/)检查签名、块边界与校验值，记录块名集合。以 SHA-256 分别校验源文件、存在时解压的 ICC 配置及解码的 RGBA 行。保持尺寸，从上到下，每通道 `8` 位，非预乘透明度，未请求颜色转换。FFmpeg 与 ImageMagick 对 `6` 个文件的 RGBA 字节完全一致。这仅验证样本解码。
3. 像素坐标从左上起。包含 `x0`、`y0`，排除 `x1`、`y1`。记录与截图边缘的接触。新比较应分别保留完整界面、截图原点、状态和导航栏、视口、设备比例、字体缩放、环境和状态。先在同一系统内比较，再解释系统间差异。
