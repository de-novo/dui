[English](../en/react-native-model-proof.md) | 简体中文 | [한국어](../ko/react-native-model-proof.md)

# React Native 相关共享示例的验证范围

[UI 地图](react-native-ui.md) · [样式输入](react-native-styles.md) · [转换](react-native-model.md) · [验证范围](react-native-model-proof.md) · [场景](react-native-model-cases.md)

[转换基准版本](react-native-model.md)的共享[模型架构](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/schemas/source-model.v1.schema.json)与[支持矩阵](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/support-matrix.v1.json)中 `553` 个属性名相符。其中 `96` 个列出 RN 输入，`61` 个影响几何，`16` 个继承，`13` 个两者都有。几何标记表示共享布局依赖，不能证明某个 RN 布局框。

<a id="primary"></a>

## 每个模型示例只计一次

按 `style.` 和 `=` 之间的属性归类 [GPUI 示例](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L10)，按[目标](../evidence/react-native/0.89.1/model/destinations.tsv)核对[主证据](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/matrix/evidence.rs#L38)。统计这些属性的全部 `1971` 项示例，含 RN 输入里没有的模型值。**不能以此为分母计算应用支持率。**

| 主分类 | 数量 | 含义 |
| --- | --- | --- |
| `chrome` | 1804 | 有匹配的模型样例比较记录。 |
| `nativeHost` | 14 | 测量样例 `11` 项及独立控件 `3` 项。需考虑宿主环境。 |
| `unresolved` | 96 | 每个属性一个未决值，已计入占位项。 |
| `concretePlaceholder` | 5 | [百分比边框宽度](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L14773)整体与各边。判为 RN 缺口前先核对 SDK 类型。 |
| `noOfficialProof` | 52 | `elevation` 29, `blendMode` 14, `cornerFillColor` 5, `elevationLight` 2, `contentTintColor` 2. |

已存表中支持的示例 `1818` 项，其余 `153` 项。`96` 个属性中 `95` 个至少有一个受支持的例子。`cornerFillColor` 有 `5` 项无官方证据，另有未决项。[缺证的 `14` 个混合名称](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L34701)均不在[已映射的 `17` 个混合值](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L24860)中。各单位与条件写入也要做相同的可达性检查。

<a id="hosts"></a>

## 核对宿主并避免重复计数

[宿主表](../evidence/react-native/0.89.1/model/hosts.tsv)保留 `29` 个完整单元名、`13` 个变体、`11` 个宿主名下的 `70` 项比较。原始结果为直接 `41`、等价 `17`、无可见效果 `12`。`15` 个宿主与单元对的[必需序列](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/column/mod.rs#L53)含 `60` 项相等记录。无序列就无此缩放证据。序列检查后按[判定优先级](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/matrix/evidence.rs#L91)为各[平台与完整单元](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/matrix/evidence.rs#L222)取最高结果。

| 矩阵分类 | 直接 | 等价 | 不相等 | 无可见效果 |
| --- | --- | --- | --- | --- |
| Android | 3 | 4 | 0 | 0 |
| iOS | 1 | 2 | 0 | 1 |
| Flutter | 13 | 0 | 0 | 0 |
| macOS | 16 | 3 | 0 | 0 |

`43` 个平台单元结果描述其他宿主输入。[Android](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/fixtures/platform-verdicts.json#L4)含 layoutlib。[iOS 分类](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/matrix/evidence.rs#L144)在着色场景中合并[模拟器](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/fixtures/platform-verdicts.json#L194)与 [Mac Catalyst](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/fixtures/platform-verdicts.json#L283)。两者都没有观测 RN 应用。直接比较要求移除值后产生可见变化。等价结果借用画面相同的其他示例。保留原宿主、值和比较类别。

<a id="recheck"></a>

## 复核来源

[样例摘要](../evidence/react-native/0.89.1/model/fixtures.tsv)覆盖与 Git 对象核对的 `1557` 个文件、`44061510` 字节。按 `#` 拆分引用，各组每条路径只计一次。按字典顺序排序唯一仓库路径。拼接每条路径、制表符、原始字节的小写 SHA-256 及 LF，按 UTF-8 求哈希。片段标识与嵌套单元键核对。

独立样例 `1522` 个，`31` 组中的条目 `282` 个，均为 `dui-render-web-fixture` `0.2.0` 模型。相应[画面键](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/column/mod.rs#L296)均有[已存相等记录](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/fixtures/picture-verdicts.json#L2)。独立原生结果可能优先。只读画面文件会漏掉[前置条件](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/column/mod.rs#L275)。此次仅核对数据和源码，未执行生成 UI 或判定的工具。
