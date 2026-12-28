[English](../en/react-native-model.md) | 简体中文 | [한국어](../ko/react-native-model.md)

# React Native 输入与共享模型

[UI 地图](react-native-ui.md) · [样式输入](react-native-styles.md) · [转换](react-native-model.md) · [验证范围](react-native-model-proof.md) · [场景](react-native-model-cases.md)

先看 `ImageStyle.overlayColor`。SDK 有声明，[注册写入](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22711)指向 `cornerFillColor`，也有[绘制代码](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/corner_fill.rs#L40)。[矩阵](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/support-matrix.v1.json#L81472)中该属性没有支持的示例。尚无从实际应用到查看器的连续观测。dui `6097c97309634a3e3ff09743d3a845bd0f4aae17` 的全部 [`96` 个目标](../evidence/react-native/0.89.1/model/destinations.tsv)与 [`0.89.1` SDK](react-native-entry.md#inputs) 都需要区分这些阶段。

<a id="chain"></a>

## 当前链路的边界

1. [CLI 源码发现](react-native-screen.md#probe)选择并归档声明。[原生分支](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui/src/screen_map.rs#L29)调用 [JS 路由发现](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui/src/native_map.rs#L122)。[空单元列表](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui/src/native_map.rs#L258)没有已挂载控件、有效样式或原生测量。在核查的工作区其他包清单中未发现对 `dui-native-map` 的 Cargo 依赖。
2. [离线构建目标](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/package.json#L78)提供独立 [Wasm 工具](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/examples/native-map-tools.rs#L1)。[Node 输入](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/native-map/inputs.mts#L1)与[桥接层](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/native-map/rust.mts#L50)可将已准备事实传给 Rust。[RN 区域](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/areas/react_native.rs#L5)注册宽高比与字体轴读取器，其他读取器共享。需分别证明应用提取、工具调用、字段写入以及错误保留。
3. [内容规则](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/content.v1.json#L1113)识别子项及含 `src`、`uri` 的图像来源。此处 `alt`、`width`、`height` 显式为空仍需另保语义和布局含义。[视图默认值](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/content/react-native-layout.v1.json#L17)要求无序的已解析样式和 `9` 个模型默认项。核对实际优先级与父级约束。[Yoga 配对场景](react-native-layout-evidence.md#counts)仅验证部分几何。
4. [共享布局](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/layout.rs#L95)接收模型及字体环境，[共享绘制](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/paint_tree.rs#L493)接收已定位几何。使用同一份归档模型、资源和环境核查[桌面卡片](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/apps/desktop/src/model_card.rs#L20)和 [Wasm 查看器](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/bin/dui-render-gpui-web.rs#L536)。该 RN 界面的运行连接、缺失原因及实际结果为 `unverified`。

<a id="readers"></a>

## 保留作用域读取样式

按[接收位置](../evidence/react-native/0.89.1/style/receivers.tsv) → [路径](../evidence/react-native/0.89.1/style/inventory.tsv) → [写入](../evidence/react-native/0.89.1/style/writes.tsv) → [读取器](../evidence/react-native/0.89.1/model/readers.tsv) → [目标候选](../evidence/react-native/0.89.1/style/links.tsv)连接，不跨表相加。`159` 个直接路径有 `20` 类 `240` 次写入，含仅注册表路径的 `30` 次写入。加上 `34` 个可能镜像目标和 `4` 个别名目标，得到 `278` 个输入属性对。SDK 共有 `154` 条路径的 `244` 对。全部 `96` 个属性都至少有这样一对。

| 读取器分类 | 要保留的边界 |
| --- | --- |
| `fixed`、`key` | 这 `49` 项[固定值](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/convert.rs#L102)写入有默认标记。[精确键](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/convert.rs#L87)可用无单位字符串、数值、布尔值、空值及特例数值 `0 dp`。[未匹配关键字](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/kinds.rs#L249)需保留原因。 |
| `value` | 核对[单位及符号](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/kinds.rs#L45)与[允许列表](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/kinds.rs#L76)。区分零和省略。分别检查不透明度 `[0,1]`、非负数与无单位整数顺序。[已解析 RGBA](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/color.rs#L41)要求 `4` 个 `[0,255]` 整数通道。[字体名](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/kinds.rs#L188)有内容限制和 `256` 个 UTF-16 单位上限。另核对[比例与轴](react-native-paint-cases.md)。 |
| `compound` | [弹性分配](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/shapes.rs#L323)取决于符号。正数时基准为零 dp，否则为 `auto`。保留显式覆盖。[变换](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/react_native.rs#L7)、[滤镜和阴影](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/paint.rs#L165)需要完整的顺序值、单位和失败位置。 |
| `group` | 区分[文本阴影部件](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/declarations/shadows.rs#L108)与[视图阴影表面条件](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/groups.rs#L185)。该读取器要求可见视图阴影有对应的不透明背景输入。结合其他同组输入检查[字体特性](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/groups/text.rs#L13)及[背景层](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/groups/layers.rs#L62)。 |

<a id="keys"></a>

## 哪些精确键关联到已有示例

[键表](../evidence/react-native/0.89.1/model/keys.tsv)把字面量和布尔 [SDK 选项](../evidence/react-native/0.89.1/style/tokens.tsv)与 `keyword`、`length` 写入的注册项及跳过项比对。联用 `path`、`write` 和 `key`。`225` 行覆盖 `81` 条路径。多轴、多角重复写入以及数字和字符串字重的同名键使总数不同于声明计数。开放值及其他读取器另查[值清单](react-native-values.md)。

- `189` 行匹配规则键，其中 `188` 行可对应同名或数字示例类别，主证据来自 Chrome 的有 `182` 行，原生宿主 `6` 行。其余[组合文字修饰](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22948)没有精确匹配的单个示例名称。类别匹配不能证明具体数字、接收者、状态或平台。
- `34` 行没有精确键，`2` 行跳过。`27` 个不同的缺失对包括 `repeat`、`9` 个字重以及 `17` 条含 `auto` 的尺寸路径。单独保留 `2` 个主动跳过项。反向看，[`flexBasis`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L592)有开放字符串声明，因此 `auto` 有规则键而无单列的 SDK 字面量。此处 `sdkTypes` 的横线仍保留字符串可能性。
