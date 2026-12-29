[English](../en/react-native-layout-evidence.md) | 简体中文 | [한국어](../ko/react-native-layout-evidence.md)

# React Native 布局记录能说明什么

[UI 地图](react-native-ui.md) · [统计](#counts) · [输入到模型](#model) · [像素](#pixels) · [复核](#repeat) · [后续比较](react-native-layout-cases.md)

已保存的 [Yoga](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/yoga-viewports.json) 与 [GPUI](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/gpui.json) 文件中，2,192 个坐标的差值均在 `0.001` 逻辑点以内。起点是已解析的 `View` 树。应用执行、动态状态、原生文本、屏幕密度、平台绘制及两个查看器端到端一致性仍为 `unverified`。

<a id="counts"></a>

## 仅对照成对记录

| 逻辑视口 | 完整树 | 删除对照 | Yoga 框 | GPUI 框 | 数值不同的坐标 | 超出容差 |
| --- | --- | --- | --- | --- | --- | --- |
| 192 × 120 | 20 | 20 | 128 | — | — | — |
| 255 × 173 | 20 | 20 | 128 | — | — | — |
| 390 × 844 | 24 | 44 | 274 | 274 | 66 | 0 |
| 1440 × 920 | 24 | 44 | 274 | 274 | 17 | 0 |

- [树台账](../evidence/react-native/0.89.1/layout/trees.tsv)。136 棵成对树中，29 棵存在非零十进制差异，涉及 548 个框中的 73 个、83 个坐标。保存数值的最大绝对差为 `0.0000610351564`，位于 `grow-1440` 的 `2` 号框宽度。Yoga 为 `934.3333129882812`，GPUI 为 `934.3333740234376`。原工具[使用浮点数且容差包含边界](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/examples/react_native_yoga/replay.rs#L8)。本次直接对比文件中的十进制数。
- [单键删除对照](../evidence/react-native/0.89.1/layout/controls.tsv)。两个大视口共 88 次独立删除，均改变布局。各自与完整树比较后，两份记录变化的位置一致，涉及 204 个框中的 306 个坐标位置。每组最大变化的最小值为 `5.5`。[小尺寸 Yoga 文件](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/yoga.json)另有 40 次有效删除，涉及 69 个框中的 89 个位置。没有对应 GPUI 文件的单元格留空。
- 按前序从 `0` 编号。`2.w` 表示第三个框的宽度。`controls` 中有符号差值为删除后减去原值。按 Yoga 绝对变化最大的首个坐标选取峰值，两个 GPUI 值也用该坐标。`gpuiMaxDelta` 是独立计算的 GPUI 最大绝对变化。变化超过 `0.001` 才计作位置改变。

<a id="model"></a>

## 从输入追踪到模型

[原始输入](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json)包含 20 个案例。[视口输入](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/viewports.json)增加 4 个，并把 `zero-shrink`、`negative-flex`、`wrap`、`wrap-center` 和 `minimum` 放入 `192 × 120` 容器。这 5 种情况因外层视图而改变前序编号。对照表指针以包装前的输入为准。解释桌面宽度时应保留这一约束。

[输入表](../evidence/react-native/0.89.1/layout/inputs.tsv)包含 [SDK 与注册表](react-native-styles.md#gaps)共有的 42 个 `ViewStyle` 路径。视口案例对其中 41 个至少删除一次。`flex`、`flexBasis` 和 `flexShrink` 各有两个删除位置，每种宽度共 44 次。[宿主](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/measure.mm#L47)跳过 `backgroundColor`。小尺寸组删除 17 个不同的名称。分别统计路径、测量组合与属性候选项。


仅 [RTL 原例](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390.json)和删除[起始外边距](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390-without-marginStart.json)、[上外边距](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390-without-marginTop.json)的对照保留了 v1 模型。[声明顺序](../evidence/react-native/0.89.1/layout/writes.tsv)覆盖 21 个节点、403 次写入及 24 个属性名称。其中 189 次来自 `View` 默认值，214 次来自 19 个输入路径。88 次写入后同一节点还有同名属性。`lastInNode` 只记录数组位置。通过坐标核实生效的布局。[合成源码范围](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/examples/react_native_yoga.rs#L248)覆盖展开输入的全部 46,777 字节，无法定位原始 JSX。

<a id="pixels"></a>

## RN44 · 一个外边距与两项独立检查

[RTL 输入](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/viewports.json#L5)的首个青绿色子节点在保存的完整模型中，`marginStart` 顺序为 `3 → 16 → 44`，`marginTop` 为 `3 → 18 → 32`。每次仅去掉一个声明。检查回退值及相对原图的变化。变化像素统计整张图的全部颜色。

| 宽度 | 已存 GPUI 图片 | 子节点 x、y、w、h 取舍后 | 变化像素 |
| --- | --- | --- | --- |
| 390 | [完整](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390.png) | 48, 80, 234, 247.04 | — |
| 390 | [− `marginStart`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390-without-marginStart.png) | 48, 80, 262, 247.04 | 14,226 |
| 390 | [− `marginTop`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390-without-marginTop.png) | 48, 66, 234, 247.04 | 21,532 |
| 1440 | [完整](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-1440.png) | 48, 80, 1284, 271.36 | — |
| 1440 | [− `marginStart`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-1440-without-marginStart.png) | 48, 80, 1312, 271.36 | 15,714 |
| 1440 | [− `marginTop`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-1440-without-marginTop.png) | 48, 66, 1284, 271.36 | 118,436 |

[像素边界](../evidence/react-native/0.89.1/layout/pixels.tsv)使用 6 张 PNG 各自的 7 种不透明颜色，共 4,961,880 个像素。左上取首个占用像素，右下取最后一个占用像素之后的首个坐标。在此比例下与 GPUI 逻辑边界的最大绝对差小于 `0.4`。重叠可能遮住颜色的真实范围。此检查仅适用于这些纯色矩形的可见极值。Yoga 没有参考像素。


<a id="repeat"></a>

## 不运行应用复核已保存文件

1. 比较[文件摘要 21 项](../evidence/react-native/0.89.1/layout/files.tsv)在[原变更](https://github.com/de-novo/dui/commit/5c8189596309da6fb143dc168521ca111d908bd8)和[复核基准](https://github.com/de-novo/dui/commit/276b5f5fdc7fc89ec589807db3dc2df2c50610e2)中的值，全部一致。对照三个模型文档检查[展开输入](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/resolved-views.json)的摘要。按[尺寸与包装规则](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/examples/react_native_yoga.rs#L29)及单个删除的 JSON 指针核对每棵完整树与对照树。
2. 先配对树键和前序数量，再比较绝对 x、y、宽度和高度。[测量程序](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/measure.mm#L85)设置 `YGErrataAll` 和点比例 `0`。分别查看 [Fabric 默认配置](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/YogaLayoutableShadowNode.cpp#L677)、[Yoga 配置](https://www.yogalayout.dev/docs/getting-started/configuring-yoga)和[设备取整](https://reactnative.dev/docs/pixelratio)。后续[覆盖模式](react-native-collection-cases.md#rules)将改变实验条件。
3. 将保留的图片解码为 RGBA，交叉核对颜色计数与变化像素。本次使用 ImageMagick 和 FFmpeg。[原报告](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/README.md)记录了反序 PNG 136 张一致及本地转换器回归实验。该目录缺少完整图片对与当次日志。[工作区测试](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/tests/react_native_yoga.rs#L10)仅读取较窄视口的 3 个 RTL 文档。本次只读取文件，未重跑[宿主或绘制工具](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/README.md)、反序路径或产品测试。
