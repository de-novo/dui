[English](../en/flutter-traces.md) | 简体中文 | [한국어](../ko/flutter-traces.md)

# Flutter 证据跟踪实例

完整项目对照计划见 [Compass 控件](flutter-search-model.md)和[场景](flutter-search-scenarios.md)。

按[模型基准](flutter-model.md)核对 [#2033](https://github.com/de-novo/dui/issues/2033) 的四种对比。以下为 [#2038](https://github.com/de-novo/dui/issues/2038) 的拟议核查。[路由发现和转换](flutter-migration.md)路径仍分离。以下结果未确认交付的 Flutter 运行时。

每例记录项目与 SDK 版本、宿主、构建模式、所选界面、源码范围、声明和实例 ID、部件、状态、事件顺序、约束、密度、方向、区域、主题、文字缩放函数、字体文件、时钟、值与单位、附加输入、生效来源、模型版本与参照标识。SDK 参照应独立于转换输入。控制条件改变则原对比失效。


<a id="case-t01"></a>

## T01 · 表现与移除

| 步骤 | 证据与拒绝条件 |
| --- | --- |
| 声明 | [TextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L291)省略宽度或给 6、10。固定选择、焦点、闪烁相位、空文本、字体、方向和密度。分别改为禁用、深色和大字。 |
| 观测 | 比较参数、[转交值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1727)、[EditableText](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L904)及布局后的光标矩形。组件默认 2.0，直接[渲染对象](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L317)默认 1.0。分开记录。 |
| 转换 | 从 `material.TextField.cursorWidth` 经 `dp` 跟踪至文本部件 `caretWidth`。保留 Flutter 逻辑值和单位转换。缺失或未知单位保持未解析。对照共享定义的其他[路径](flutter-model.md)各自默认值。 |
| 布局与绘制 | 先比较布局行、基线、度量、内容边界和方向。[控件文本](../../adapters/render-gpui/src/shared/control_text.rs)给出首行位置。[光标绘制](../../adapters/render-gpui/src/shared/caret.rs)检查标签与焦点标记并用模型宽度。再对照非空字段、行中光标与 RTL。 |
| 验证 | [此前对比](../../.github/pr-evidence/flutter-caret-proof/README.md)记录了 390 × 844 与 1440 × 920 下 1× 和 2× 的相符对照。保留组件外观仅移除指定宽度再测。裸字段移除测试不同默认值。半径与图层仍未验证。 |
| 冲突 | 创建与更新时分别给 −2。[API 说明](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L1690)允许负值反向。[构造器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L349)断言非负，[写入成员](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1083)无该断言，`dp` 拒绝负值。分开测调试和发布模式。不可取绝对值。 |

<a id="case-t02"></a>

## T02 · 回读与布局

| 步骤 | 证据与拒绝条件 |
| --- | --- |
| 声明 | 选择初始项 2 的 [CarouselController](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1900)。固定权重 [1,6,1]、项数及宽度。分别改变 `consumeMaxWeight` 和无限模式。 |
| 观测 | 记录连接前、首次布局后、滚动后、调整大小和断开后的位置。只在单一位置连接时[读取](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1910)。零个或多个位置为调试拒绝情况。保留[权重校正与环绕](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1710)。 |
| 转换 | [轮播处理器](../../crates/dui-native-map/examples/bridge/around/scroll/viewport.rs)要求视口和权重或范围。有初始项或首项时可允许缺偏移。分开保留初始声明、观测索引与实测偏移。保留两端部分可见项及每个实例。 |
| 布局与验证 | 将[滚动场景](flutter-scroll.md)与 C48 对照独立取得的索引、矩形、可见比例及命中目标。滚动后移除实测偏移。合理的初始画面无法验证当前位置。 |

<a id="case-t03"></a>

## T03 · 受控交互

| 步骤 | 证据与拒绝条件 |
| --- | --- |
| 声明 | [Slider](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L177)范围 [0,1]，值 0.5，分为 4 段。每次只改回调、范围、父级写回或主题。包含有效值下的相等端点。 |
| 观测 | 分别拖动、取消和释放。检查[变更过滤](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L717)、起止回调、重建前、写回后及稳定后值。[_enabled 读取](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L666)检查回调存在，[Material 渲染输入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L993)还要求 `max > min`。分别核实外观和实际启用行为。 |
| 转换 | [绑定](../../rules/controls/bindings.v1.json)将空 `onChanged` 关联为禁用。保留相应部件的生效范围与状态。按 [K01](flutter-conversion.md) 可有 5 个刻度。`thumbColor` 可经共享定义到达 `controlThumbColor`。样式路径无法证明回调回放。 |
| 验证 | 比较滑块中心、刻度可见性、[增减操作](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L1957)与事件序列。同一手势后不写回父级。将持久值与暂时绘制位置分别核实。在窄宽度和 RTL 下重复。 |

<a id="case-t04"></a>

## T04 · 无障碍动作

| 步骤 | 证据与拒绝条件 |
| --- | --- |
| 声明 | 给 [Semantics](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7871) 标签、按钮标志和计数 `onTap`。比较独立指针回调、省略语义回调、合并后代、排除及禁用控件。 |
| 观测 | 启用语义。记录[渲染标注](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7916)、最终暴露节点、角色、标志、动作掩码、矩形、焦点及顺序。按[节点 ID 点击](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5327)后单独执行指针输入。重建后重新定位节点。 |
| 转换 | 保留视觉节点与[语义节点](flutter-semantics.md)的多对多关联。区分缺失、假及真。仅视觉 `button` 角色无法表达合并节点的动作对象和标签归属。 |
| 验证 | 按原语义树比较各动作、回调次数及结果状态。允许像素不变。按系统另查无障碍桥接、焦点遍历与朗读。未观测的系统行为未确认。 |

## 判定实例前的决策


- [NativeFact](../../crates/dui-native-map/src/foundation/fact.rs)有 `platform`、`path`、`value`、`unit`、`from` 和 `problem`。确定如何在外层记录保存实例、部件、顺序、状态、来源和帧。宿主结果归于源 ID 前须显式关联。
- [模式](../../schemas/source-model.v1.schema.json)有 10 个 `elementRole` 选项和 11 个 `control.state` 项。分开视觉角色和暴露语义。决定如何保留有序动作、遍历、角色变化、回调效果与前后状态。
- 保留未知输入、已判定排除、缺少上下文、命名值、未解析值和读取失败的[转换理由](../../crates/dui-native-map/src/foundation/reason.rs)。已知属性未解析值与无法表达的生效值分开。按[路线图](roadmap.md)后者应存入 `unmodeledStyle`，但当前模式要求 `cssProperty`。需决定如何表示原生来源，避免虚构 CSS 或应用原文。
- 无法观测的行为记为未确认，缺参照记为 `unverified`。渲染器缺概念则报告不支持。不可绘制的场景记 `unrenderable` 及原因。即使后续截图相符也保留准确阶段和负向用例。
