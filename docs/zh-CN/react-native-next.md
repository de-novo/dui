[English](../en/react-native-next.md) | 简体中文 | [한국어](../ko/react-native-next.md)

# React Native 首屏及待决事项

[UI 地图](react-native-ui.md) · [170 个场景](react-native-scenarios.md) · [构建输入](react-native-screen.md#pins) · [对照](#compare) · [缺口](#gaps) · [待决事项](#decisions)

**先确认 dui 能否准确识别同一画面。** [#2241](https://github.com/de-novo/dui/issues/2241) 的候选是 [RNTester 开关](react-native-switch.md#ownership)。按现有发现规则对照 287 个源码文件，没有匹配项。本次分析未运行应用、宿主或查看器。真实应用、原生帧及完整查看路径仍为 `unverified`。


<a id="first"></a>

## 从一行及其相邻行入手

以 [dui `3044c08e5b4fdb53ceb48845a03d260016adb473`](https://github.com/de-novo/dui/tree/3044c08e5b4fdb53ceb48845a03d260016adb473) 和 [RN `0.89.1` 的 `83347d9dad0e9049beaa0ed77826832534af0bc2`](https://github.com/react/react-native/tree/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester) 为准。[49 份源码摘要](../evidence/react-native/0.89.1/screen/inputs.tsv)仍匹配，包括 6 个 dui 文件。[技术栈记录](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/stacks.toml#L154)仍为 `experimental`，基准是 `0.79.0`。iOS 的[锁文件与包](react-native-screen.md#pins)分别为 `0.89.0` 和 `0.89.1`。配对前记录实际构建依赖、系统、变体、选用资源与源码映射。

后续[命令行探测](react-native-screen.md#probe)在固定根目录执行 `dui map packages/rn-tester`。[导航过滤器](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/adapters/native-map/discover-js.mjs#L1371)未匹配[例子目录的 237 个文件、JS 目录其余 36 个及其他位置的 14 个](../evidence/react-native/0.89.1/screen/discovery.tsv)。若所选分支结束时[没有声明](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/adapters/native-map/discover-js.mjs#L1955)，在此止步。深层链接可定位拟用的参照画面。关联录制所需的[画面 ID](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/crates/dui/src/native_capture.rs#L136)须另行确认。

目标为 `rntester://example/SwitchExample/basic`。将 `on-off-initial-off` 记作 A，`on-off-initial-on` 记作 B。全程保持这两个实例。[场景定义](react-native-screen-cases.md#series)给出预期结果。

| 试验 | A、B 预期标签 | 首先对照 |
| --- | --- | --- |
| 冷启动 | `Off, On` | A 请求 `purple`。记录 B 的实际轨道、滑块及两个标签边界。 |
| [点按 A](react-native-screen-cases.md#rn105) | `On, On` | A 请求 `yellow`。核对新标签、滑块终点、提交值及未变的 B。 |
| 点按 B | `On, Off` | 确认只有 B 变化。保留事件顺序、焦点、可用操作及平台所选颜色。 |
| [主题](react-native-screen-cases.md#rn110)和[大字号](react-native-screen-cases.md#rn111) | `On, Off` | 分别改变，核对继承颜色、行尾、裁剪和下次命中，再恢复环境。 |
| 依次点按 A 和 B | `Off, Off` → `Off, On` | 将最后一帧与全新加载对照。单独检查保留的焦点。 |


<a id="compare"></a>

## 可复用的证据

| 阶段 | Flutter [#2038](https://github.com/de-novo/dui/issues/2038) | React Native iOS | React Native Android |
| --- | --- | --- | --- |
| [构建](flutter-builds.md) | 固定 Dart、引擎、模式、字体和资源。 | [Xcode](react-native-builds.md#ios) 目标、解析的依赖、包、映射、资源与应用。 | [Gradle](react-native-builds.md#android) 变体、Metro 包、Hermes 模式、映射、资源与安装包。 |
| [无需模拟器的候选](https://github.com/de-novo/dui/issues/1495) | [组件测试](flutter-host.md)推进所选测试代码。区分测试绑定和应用来源。 | [Fantom](react-native-host.md#fantom)可执行部分 Fabric 测试。UIKit 绘制和系统键盘仍待验证。 | [Yoga](react-native-layout-evidence.md#counts)可比对两端已解析的框。Android 主题内距、字形及原生输入仍需独立证据。 |
| 首次操作 | 在 [Compass](flutter-next.md#first-screen) 中变更人数并进入卡片。 | 核对点按前后的 [`value`、着色及复用](react-native-ios-cases.md#rn159)。 | 核对同一控件的 [`on`、`enabled` 及当前轨道](react-native-input-cases.md#rn145)。 |
| 独立基准 | 将[树、语义和绘制](flutter-observations.md)与同状态应用对照。 | 记录原生帧、标签度量、焦点顺序、颜色及已接受操作。 | 记录原生帧、密度、主题、文字测量、命中目标及已接受操作。 |

两个 RN 目标都要区分 Fantom 和 Yoga 的角色。用固定时钟、随机种子、受控输入、禁用实时网络、内存上限和全流程时限核对[隔离条件](react-native-host.md#limits)。仍需开发者实际构建的执行记录。保留[静态发现](react-native-host.md#dui)标记。默认路径不启动浏览器、仿真器或模拟器。启动失败、停滞、超时、服务缺失或结果过期时保留最后确认的阶段和原因。


<a id="gaps"></a>

## 查找最早缺失的事实

按阶段读数。把声明、位置、生效注册、组合键及已有示例相加会重复计数。[#2033](https://github.com/de-novo/dui/issues/2033) 将 SDK 清单与转换器分开核对。

| 起点 | 记录范围 | 仍可能遗漏的事实 |
| --- | --- | --- |
| [公开输入](react-native-props.md) | 常规 26 项、预览 6 项，组件与字段组合 3275 个。[592 条声明与 2308 个备选值](react-native-values.md#domains)。 | 同名声明可相互遮蔽。区分条件必填、省略、显式 null、空内容与取值边界。 |
| [样式](react-native-styles.md#gaps) | SDK 路径 157 条、注册输入 163 项、共有路径 154 条、仅 SDK 有 3 条、仅注册表有 9 条。 | 检查 `pointerEvents`、`userSelect`、`cursor` 的[传递路径](react-native-style-admission.md)。对照移除和重新挂载。额外边框保留在嵌套样式表之外。 |
| [宿主](react-native-host-inputs.md#lookup) | 注册 28 项、声明 397 条、宿主与字段位置 3004 个。[Fabric](react-native-fabric-props.md) 有 505 个所属类与键组合。 | 包装层可消费、改名或构造输入。分别追踪所选系统、节点、旧值、重置和事件。 |
| [原生写入](react-native-android-writes.md)与[读取](react-native-ios-writes.md) | Android 所属类与键 436 行，iOS 类与成员 171 对。 | [边框各边](react-native-android-cases.md#rn148)可能写入同一目标。[图片模糊](react-native-ios-cases.md#rn160)可能在复用后才完成。核对当前帧的归属。 |
| [官方示例](react-native-catalog.md#totals) | 166 条注册中有 138 条属于 UI，含 1206 个示例位置。 | 核对路由、开关及实际选择。[截图请求](react-native-visual-tests.md)可能错过按下帧。 |


[名称](../evidence/react-native/0.89.1/fabric/names.tsv)不一致时按传递路径确定下一步。638 个名称中，425 个有同名原始键。其余 213 个按以下顺序归类。

1. **80 个有宿主声明**，其中 51 个为事件。核对[监听注册](react-native-view-config.md#cross)。对 `id` 和无障碍输入，沿[视图规范化](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L66)追踪到 `nativeID` 和合并后的状态。
2. **另有 101 个有公开声明**。先查 JS 所属对象、子节点、列表窗口或回调。[输入框](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L581)将 `experimental_acceptDragAndDropTypes` 作为 `acceptDragAndDropTypes` 传递。[滚动](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1935)去掉 `experimental_endDraggingSensitivityMultiplier` 的前缀。
3. **其余 32 个**需查样式预处理、聚合成员和原生设置函数。反向检查时，36 个原始键没有同名公开、宿主或 SDK 样式输入。其中 27 个以 `border` 开头。判定缺失功能前查看[实际作用位置](react-native-fabric-defaults.md)。

<a id="model"></a>

## 分别核对转换与绘制

[模型示例](react-native-model-proof.md)基于 [`6097c9730`](https://github.com/de-novo/dui/tree/6097c97309634a3e3ff09743d3a845bd0f4aae17)。交接版本中，[96 个属性记录](../evidence/react-native/0.89.1/model/destinations.tsv)仍指向相同的 1971 个示例单元。已有支持标记 1818 个。另 153 个含未解析值 96 个、具体值占位 5 个、缺少官方证据 52 个。这不足以判定 RN 画面支持。[圆角图片外部填充](react-native-model-cases.md#rn115)需分别核对输入、解析绘制值及像素。

此后模式加入[占位条件](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/schemas/source-model.v1.schema.json#L6329)、[填充内联图片数据](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/schemas/source-model.v1.schema.json#L10078)和[历史步骤](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/schemas/source-model.v1.schema.json#L444)。复用前核对 RN 输入、资源字节、路由归属及使用位置。缺少观测标 `unverified`，已确定但无法表达的样式保留于 `unmodeledStyle`，绘制限制标 `unrenderable` 并记录原因。


[216 棵已有树](../evidence/react-native/0.89.1/layout/trees.tsv)中有 136 棵同时有 Yoga 和 GPUI 记录。548 个框的 2192 个坐标中有 83 个不同。最大绝对差 `0.0000610351564` 在该检查的 `0.001` 容差内。另 80 棵树只有 Yoga 证据。在 [GPUI 两个入口](https://github.com/de-novo/dui/issues/2039)分别以 390 × 844 和 1440 × 920 核对文字、裁剪、资源、焦点和像素。裁剪前保留各系统基准及两份查看器原始帧。

<a id="decisions"></a>

## 实施前待决事项

| 问题 | 建议 | 调整建议的依据 |
| --- | --- | --- |
| 发现结果为空时保留 RNTester 吗？ | 保留作状态对照。先证实源码、已挂载路由和实例的一般关联。 | 实际 CLI 在全新运行和保存后均能识别同一实例。仅标题、网址或导入截图不足。 |
| 哪种宿主可替换标记的预览？ | 固定构建并用受限官方宿主试验前保留预览。 | 初始帧、操作与后续状态可复现且与独立基准一致。用[服务缺失和过期输出](react-native-screen-cases.md#rn113)作反例。 |
| 优先更改模型的哪一部分？ | 用 [RN120](react-native-model-cases.md#rn120) 跟踪首个可见差异。分开记录状态、语义、单位、资源标识、边界和来源。 | 根据已观测输入确定损失在转换、共用布局还是绘制。只为确认的表达缺口添加共用概念。 |

按[视觉支持顺序](roadmap.md#visual-priority)推进。Web v0.0.1 → Flutter v0.0.2 → React Native v0.0.3 → iOS v0.0.4 → Android v0.0.5。到 RN 阶段先集成并复核首个操作，再扩展序列。用同一版本回归前序平台。[Flutter 完整判定](https://github.com/de-novo/dui/issues/2048)与[发布批准](roadmap.md#release-gate)独立。发布仍暂停。每个平台的视觉工作完成后，[每个框架用两个不同的流行开源项目演示](https://github.com/de-novo/dui/issues/2247)，不计入支持判定。
