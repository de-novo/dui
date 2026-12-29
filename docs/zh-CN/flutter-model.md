[English](../en/flutter-model.md) | 简体中文 | [한국어](../ko/flutter-model.md)

# Flutter 输入与公共模型

[追踪界面差异及依据](flutter-paint-evidence.md) · [界面场景](flutter-paint-cases.md)

将登记目标计为已复现前，先核对[样例证据](flutter-fixtures.md)及[样式样本与移除对照](flutter-fixture-style.md)。

[63b769c91](https://github.com/de-novo/dui/tree/63b769c91f46447a412049166a4da6426f56e856) 的[源码模型](source-model.md)含 553 个样式属性。Flutter 可直接到达 200 个。其中仅 27 个至少有一个模型单元具备正向 Flutter 宿主对比。对比缺少与来源输入的关联，这 27 个仍需所选应用和状态的证据。

结合[声明标识](flutter-declarations.md)、[候选缺失](flutter-style-gaps.md)、[值转换](flutter-conversion.md)和[跟踪实例](flutter-traces.md)阅读。计数来自固定文件静态核对。本次未执行应用、渲染器或对比工具。


## 优先核查项

| 信号 | 属性 | 下一步证据 |
| --- | --- | --- |
| 无已支持的具体 GPUI 示例 | 5 | 先核实下方行撑、光标和手柄场景。 |
| 有支持与不支持示例 | 38 | 按具体值形式与状态核查布局和绘制。 |
| 所录具体示例均支持 | 157 | 核查省略、其他状态与生产路径关联。其他取值支持未知。 |

| 属性 | 定义 | 路径 | 未支持单元 | 首项核查 |
| --- | --- | --- | --- | --- |
| `lineStrutFontWeight` | `widgets.Text.strutStyle` | 9 | 4 | 固定字体仅改行撑字重 |
| `lineStrutFontStyle` | `widgets.Text.strutStyle` | 9 | 5 | 强制与非强制行撑高度下比较常规和斜体 |
| `caretCornerRadius` | `material.TextField.cursorRadius` | 6 | 35 | 两种密度下直角、圆角与裁剪 |
| `selectionHandles` | `widgets.EditableText.showSelectionHandles` | 1 | 5 | 折叠、范围选择和隐藏手柄 |
| `selectionHandleColor` | `material.TextSelectionThemeData.selectionHandleColor` | 3 | 5 | 可见手柄上的主题与显式颜色 |

## 双向复核


1. 取[基础定义](../../rules/input/native.v1.json)的 `Flutter/` 和[原生输入](../../rules/input/native-inputs/flutter.v1.json)的 Flutter 块。展开每个 `inputs` 数组并检查集合内外唯一性。此处 Flutter 定义、别名组和组合均未添加 `directAlso`。
2. 按[矩阵选择](../../tools/check/src/matrix/sources.rs)处理。有 `writes` 即使用，包括空数组。没有则取单项写入。加入 `list`。按基础写入解析每个非空 `by.cases`，包含 `also`。仅 `mirrored` 显式为真或 `swapped` 才加入对侧。即使存在条件分支，每种写法对每个属性只计一次。
3. 以别名 `as` 连接定义，保留接收类型、`on` 目标和 `state` 条件。反向展开[矩阵](../../rules/support-matrix.v1.json) `modelProperties[].sourceInputs.Flutter`。独立展开的两组完全匹配全部 8,474 个输入与属性对。按[模式](../../schemas/source-model.v1.schema.json)核查属性顺序。

| 组别 | 关联 | 无写入 | 其他 | 合计 |
| --- | --- | --- | --- | --- |
| 基础定义 | 360 | 6 | 0 | 366 |
| 别名 | 2,208 | 43 | 0 | 2,251 |
| 组合 | 0 | 0 | 218 | 218 |
| 已注册 | 2,568 | 49 | 218 | 2,835 |
| 直接转换之外的判定 | 0 | 0 | 905 | 905 |
| 全部写法 | 2,568 | 49 | 1,123 | 3,740 |

360 个关联定义产生 651 个独立的定义与属性对。展开别名后 1,424 种关联写法有一个可能目标，1,144 种有多个。如 `widgets.Text.style` 有 19 个目标。核实实际存在字段。复核集合哈希时移除 `Flutter/`，按写法再按属性以码点排序。字段以制表符分隔，每对以 LF 结尾。无表头 UTF-8 字节的 SHA-256 为 `928958d5e400718e2226ebb1170590131d65603ad5dedfc8b4a991a059f3e030`。

- 566 个别名组引用 202 个 Flutter 定义。1,308 种别名写法无选择器，674 种仅 `on`，136 种仅 `state`，133 种两者兼有。实例选择与覆盖时保留各项条件。
- 85 个组合组引用 63 种类型。先解析成员、覆盖和回退再计效果。49 种无写入写法需匹配各自 `noEffect` 值。未列变体仍待核实。
- 将 905 个判定按完整 ID 与[其他消费处](../../tools/check/src/matrix/consumers.rs)取交集。216 个有[周边条件](../../rules/input/native-surroundings.v1.json)操作，2 个有 `ShaderMask` 和 `RenderShaderMask` 的[绘制](../../rules/input/drawing.v1.json)操作。这 218 个判定与 218 个组合互不重叠。其余 687 个中有 275 个非视觉、131 个元素、120 个组件、85 个上下文、75 个周边和 1 个资源判定。保留各自记录的理由。


## 渲染器和独立对照


对 200 个属性，[GPUI 单元](../../rules/render/gpui.json)在全部来源上共有 3,271 个支持示例和 164 个不支持的具体示例。后者含 154 个缺少官方证据及 10 个具体占位。排除 200 个 `=unresolved` 标记。支持的 569 个原生宿主单元含其他工具包。这些数字无法确认 Flutter 合格。

仅检查 Flutter 时，按[证据规则](../../tools/check/src/matrix/evidence.rs)读取[宿主判定](../../adapters/render-gpui/fixtures/platform-verdicts.json)。使用包含空格的完整单元。保留原始记录并检查已有系列，再为每个平台和单元取最强结果。依次为直接、等效、不等、无可见作用。等效比较复用已有图片。

| 变体 | 直接 | 等效 | 无可见作用 | 不等 | 合计 |
| --- | --- | --- | --- | --- | --- |
| `flutter` | 3 | 4 | 1 | 0 | 8 |
| `flutter-caret` | 0 | 10 | 0 | 0 | 10 |
| `flutter-focus` | 1 | 43 | 0 | 0 | 44 |
| `flutter-layers` | 13 | 0 | 0 | 0 | 13 |
| `flutter-styles` | 28 | 309 | 10 | 0 | 347 |
| `flutter-styles@metrics` | 0 | 90 | 0 | 0 | 90 |
| `flutter-text-mask` | 1 | 0 | 3 | 0 | 4 |
| `flutter-text-mask@2x` | 1 | 0 | 3 | 0 | 4 |
| 原始 | 47 | 456 | 17 | 0 | 520 |
| 唯一 | 45 | 455 | 9 | 0 | 509 |
| 直接属性集合内 | 44 | 431 | 8 | 0 | 483 |

509 个唯一单元覆盖 32 个属性。200 个之外的 `scrollbarThickness` 有 1 个直接、24 个等效，`pixelSnapping` 有 1 个无可见作用。200 个中有记录的属性为 30 个，其中 3 个只有不可见变化。其余 170 个需独立宿主观测，否则保持未验证。

## 属性查询


全部写法可在[矩阵](support-matrix.md)按属性查询。`G` 代表几何影响，`I` 代表继承。200 个中 82 个仅 `G`，28 个仅 `I`，21 个二者兼具，69 个均无。定义与路径统计潜在生产者。GPUI 按支持 / 未支持显示所有来源的具体示例。Flutter 按直接 / 等效 / 无可见作用显示唯一宿主单元。未记录不等判定。破折号表示缺乏证据。

### 无正向示例

| 属性 | `G I` | 定义 | 路径 | GPUI | Flutter |
| --- | --- | --- | --- | --- | --- |
| `caretCornerRadius` | `-I` | 1 | 6 | 0/35 | 0/0/1 |
| `lineStrutFontStyle` | `G-` | 1 | 9 | 0/5 | 0/0/1 |
| `lineStrutFontWeight` | `G-` | 1 | 9 | 0/4 | 0/0/1 |
| `selectionHandleColor` | `-I` | 1 | 3 | 0/5 | — |
| `selectionHandles` | `-I` | 1 | 1 | 0/5 | — |

### 混合示例

| 属性 | `G I` | 定义 | 路径 | GPUI | Flutter |
| --- | --- | --- | --- | --- | --- |
| `anchorPlacement` | `G-` | 6 | 6 | 9/1 | — |
| `backdropBlur` | `--` | 3 | 9 | 46/1 | — |
| `blendMode` | `--` | 1 | 5 | 19/14 | 13/0/0 |
| `borderBottomWidth` | `G-` | 2 | 8 | 35/1 | — |
| `borderLeftWidth` | `G-` | 1 | 5 | 35/1 | — |
| `borderRightWidth` | `G-` | 1 | 5 | 35/1 | — |
| `borderTopWidth` | `G-` | 1 | 5 | 35/1 | — |
| `borderWidth` | `G-` | 1 | 2 | 35/1 | — |
| `caretColor` | `-I` | 6 | 14 | 3/2 | 1/2/0 |
| `caretHeight` | `-I` | 1 | 7 | 35/1 | 1/33/1 |
| `caretLayer` | `-I` | 2 | 2 | 3/2 | 1/2/1 |
| `caretWidth` | `-I` | 1 | 6 | 35/1 | 1/34/0 |
| `contentTintColor` | `--` | 1 | 6 | 3/2 | — |
| `controlThumbColor` | `--` | 1 | 13 | 1/3 | — |
| `controlTrackColor` | `--` | 1 | 19 | 1/3 | — |
| `elevation` | `--` | 3 | 104 | 6/29 | — |
| `elevationLight` | `-I` | 1 | 101 | 3/2 | — |
| `fontMetricsRounding` | `GI` | 4 | 176 | 4/3 | 1/2/1 |
| `imageSampling` | `-I` | 1 | 15 | 5/2 | — |
| `initialScrollOffsetX` | `G-` | 1 | 2 | 36/1 | — |
| `initialScrollOffsetY` | `G-` | 1 | 2 | 36/1 | — |
| `layoutQuarterTurns` | `G-` | 2 | 2 | 2/1 | 1/1/0 |
| `leadingDistribution` | `GI` | 4 | 175 | 3/1 | — |
| `lineStrutLeading` | `G-` | 1 | 9 | 3/1 | — |
| `lineStrutLeadingDistribution` | `G-` | 1 | 9 | 4/1 | — |
| `lineStrutLineHeight` | `G-` | 1 | 9 | 4/1 | — |
| `scrollbarPlacement` | `G-` | 3 | 3 | 3/6 | 1/2/1 |
| `selectionHighlightHeight` | `-I` | 1 | 6 | 7/2 | 5/2/1 |
| `selectionHighlightWidth` | `-I` | 1 | 6 | 4/1 | 2/2/0 |
| `shadowBlur` | `--` | 1 | 1 | 35/1 | — |
| `shadowSpread` | `--` | 1 | 1 | 35/1 | — |
| `shadowX` | `--` | 1 | 1 | 35/1 | — |
| `shadowY` | `--` | 1 | 1 | 35/1 | — |
| `textBoxEdge` | `GI` | 1 | 10 | 9/14 | — |
| `textScale` | `GI` | 1 | 21 | 4/1 | 1/2/0 |
| `tickMarks` | `--` | 2 | 2 | 2/2 | — |
| `wheelCurvature` | `--` | 4 | 4 | 3/1 | 1/2/0 |
| `wheelOffAxis` | `--` | 4 | 4 | 2/1 | 1/1/0 |

### 所录具体示例均支持

| 属性 | `G I` | 定义 | 路径 | GPUI | Flutter |
| --- | --- | --- | --- | --- | --- |
| `accentColor` | `-I` | 1 | 28 | 5/0 | — |
| `alignContent` | `G-` | 2 | 5 | 10/0 | — |
| `alignItems` | `G-` | 9 | 47 | 7/0 | — |
| `alignSelf` | `G-` | 1 | 4 | 9/0 | — |
| `aspectRatio` | `G-` | 2 | 4 | 4/0 | — |
| `background` | `--` | 12 | 586 | 3/0 | — |
| `blockEllipsis` | `-I` | 1 | 7 | 4/0 | — |
| `borderBottomColor` | `--` | 1 | 5 | 3/0 | — |
| `borderBottomLeftRadius` | `--` | 7 | 142 | 36/0 | — |
| `borderBottomRightRadius` | `--` | 7 | 142 | 36/0 | — |
| `borderBottomStyle` | `G-` | 1 | 5 | 12/0 | — |
| `borderColor` | `--` | 1 | 8 | 3/0 | — |
| `borderLeftColor` | `--` | 1 | 5 | 3/0 | — |
| `borderLeftStyle` | `G-` | 1 | 5 | 12/0 | — |
| `borderRightColor` | `--` | 1 | 5 | 3/0 | — |
| `borderRightStyle` | `G-` | 1 | 5 | 12/0 | — |
| `borderStyle` | `G-` | 2 | 4 | 12/0 | — |
| `borderTopColor` | `--` | 1 | 5 | 3/0 | — |
| `borderTopLeftRadius` | `--` | 7 | 142 | 36/0 | — |
| `borderTopRightRadius` | `--` | 7 | 142 | 36/0 | — |
| `borderTopStyle` | `G-` | 1 | 5 | 12/0 | — |
| `bottom` | `G-` | 1 | 6 | 37/0 | — |
| `boxShadow` | `--` | 4 | 30 | 3/0 | — |
| `boxShape` | `--` | 1 | 1 | 10/0 | — |
| `boxSizing` | `G-` | 1 | 53 | 4/0 | — |
| `caretOffsetX` | `-I` | 2 | 2 | 35/0 | 1/34/0 |
| `caretOffsetY` | `-I` | 2 | 2 | 35/0 | 1/34/0 |
| `clipShape` | `--` | 4 | 11 | 10/0 | — |
| `color` | `-I` | 5 | 290 | 3/0 | — |
| `colorScheme` | `--` | 1 | 7 | 5/0 | — |
| `columnDividerColor` | `--` | 1 | 3 | 4/0 | — |
| `columnDividerStyle` | `--` | 1 | 3 | 12/0 | — |
| `columnDividerWidth` | `--` | 1 | 3 | 35/0 | — |
| `columnGap` | `G-` | 5 | 20 | 36/0 | — |
| `contentLanguage` | `GI` | 4 | 182 | 4/0 | — |
| `contentMirroring` | `--` | 1 | 7 | 4/0 | — |
| `contentTintMode` | `--` | 1 | 5 | 8/0 | — |
| `cornerBottomLeftShape` | `--` | 2 | 87 | 6/0 | — |
| `cornerBottomRightShape` | `--` | 2 | 87 | 6/0 | — |
| `cornerTopLeftShape` | `--` | 2 | 87 | 6/0 | — |
| `cornerTopRightShape` | `--` | 2 | 87 | 6/0 | — |
| `direction` | `G-` | 11 | 83 | 7/0 | — |
| `display` | `G-` | 9 | 63 | 25/0 | — |
| `edgeCutoutMargin` | `--` | 1 | 1 | 35/0 | — |
| `edgeRendering` | `-I` | 1 | 7 | 6/0 | — |
| `elevationAmbientColor` | `--` | 1 | 54 | 3/0 | — |
| `elevationSpotColor` | `--` | 1 | 54 | 3/0 | — |
| `fillLayers` | `--` | 9 | 11 | 3/0 | — |
| `fillRule` | `-I` | 1 | 1 | 4/0 | — |
| `filter` | `G-` | 2 | 11 | 13/0 | — |
| `firstBaselineOffset` | `G-` | 1 | 2 | 36/0 | — |
| `flexBasis` | `G-` | 4 | 7 | 41/0 | — |
| `fontFamily` | `GI` | 4 | 169 | 3/0 | — |
| `fontFeatures` | `GI` | 3 | 165 | 3/0 | — |
| `fontSize` | `GI` | 4 | 182 | 47/0 | — |
| `fontStyle` | `GI` | 3 | 165 | 4/0 | — |
| `fontVariationAxes` | `GI` | 7 | 173 | 3/0 | — |
| `fontWeight` | `GI` | 5 | 171 | 3/0 | — |
| `foregroundLayers` | `--` | 1 | 2 | 5/0 | — |
| `gap` | `G-` | 1 | 3 | 36/0 | — |
| `gridAutoColumns` | `G-` | 1 | 3 | 9/0 | — |
| `gridTemplateColumns` | `G-` | 2 | 3 | 9/0 | — |
| `gridTemplateRows` | `G-` | 1 | 1 | 9/0 | — |
| `grow` | `G-` | 5 | 8 | 3/0 | — |
| `height` | `G-` | 28 | 195 | 41/0 | — |
| `heightStep` | `G-` | 2 | 2 | 35/0 | 1/34/0 |
| `hyphenation` | `GI` | 1 | 4 | 5/0 | — |
| `imageResolution` | `G-` | 6 | 6 | 3/0 | 1/2/0 |
| `imageSlice` | `--` | 1 | 1 | 3/0 | — |
| `inlineTruncation` | `--` | 2 | 8 | 4/0 | — |
| `justifyContent` | `G-` | 9 | 48 | 9/0 | — |
| `justifyItems` | `G-` | 1 | 3 | 7/0 | — |
| `justifySelf` | `G-` | 1 | 3 | 9/0 | — |
| `left` | `G-` | 15 | 28 | 37/0 | — |
| `lensFocusOffsetX` | `--` | 3 | 3 | 35/0 | 1/34/0 |
| `lensFocusOffsetY` | `--` | 3 | 3 | 35/0 | 1/34/0 |
| `lensMagnification` | `--` | 10 | 10 | 3/0 | — |
| `letterSpacing` | `GI` | 3 | 168 | 37/0 | — |
| `lineHeight` | `GI` | 4 | 181 | 38/0 | — |
| `lineStrutFontFamily` | `G-` | 1 | 9 | 5/0 | — |
| `lineStrutFontSize` | `G-` | 1 | 9 | 36/0 | — |
| `lineStrutMode` | `G-` | 1 | 9 | 4/0 | — |
| `marginBottom` | `G-` | 4 | 30 | 37/0 | — |
| `marginEnd` | `G-` | 3 | 30 | 37/0 | — |
| `marginStart` | `G-` | 3 | 32 | 37/0 | — |
| `marginTop` | `G-` | 5 | 31 | 37/0 | — |
| `maxHeight` | `G-` | 11 | 69 | 42/0 | — |
| `maxLines` | `G-` | 1 | 22 | 4/0 | — |
| `maxWidth` | `G-` | 9 | 63 | 42/0 | — |
| `minHeight` | `G-` | 11 | 94 | 41/0 | — |
| `minInteractiveSize` | `G-` | 1 | 13 | 35/0 | — |
| `minLines` | `G-` | 1 | 5 | 3/0 | — |
| `minWidth` | `G-` | 12 | 89 | 41/0 | — |
| `opacity` | `--` | 3 | 21 | 3/0 | — |
| `order` | `G-` | 1 | 6 | 3/0 | — |
| `outlineColor` | `--` | 6 | 145 | 3/0 | — |
| `outlineOffset` | `--` | 6 | 141 | 36/0 | — |
| `outlineStyle` | `--` | 6 | 145 | 12/0 | — |
| `outlineWidth` | `--` | 6 | 141 | 35/0 | — |
| `overflowX` | `G-` | 8 | 100 | 7/0 | — |
| `overflowY` | `G-` | 9 | 102 | 7/0 | — |
| `paddingBottom` | `G-` | 3 | 140 | 36/0 | — |
| `paddingEnd` | `G-` | 3 | 145 | 36/0 | — |
| `paddingStart` | `G-` | 4 | 148 | 36/0 | — |
| `paddingTop` | `G-` | 3 | 140 | 36/0 | — |
| `paragraphSpacing` | `GI` | 1 | 2 | 35/0 | — |
| `placementFallbacks` | `G-` | 3 | 4 | 27/0 | — |
| `placementVisibility` | `G-` | 6 | 11 | 6/0 | — |
| `position` | `G-` | 15 | 42 | 7/0 | — |
| `replacedContentFit` | `--` | 1 | 5 | 9/0 | — |
| `replacedContentPosition` | `--` | 1 | 6 | 6/0 | — |
| `right` | `G-` | 7 | 13 | 37/0 | — |
| `rowDividerColor` | `--` | 1 | 3 | 4/0 | — |
| `rowDividerStyle` | `--` | 1 | 3 | 12/0 | — |
| `rowDividerWidth` | `--` | 1 | 3 | 35/0 | — |
| `rowGap` | `G-` | 5 | 12 | 36/0 | — |
| `scrollbarInsetBottom` | `--` | 6 | 8 | 35/0 | 1/34/0 |
| `scrollbarInsetEnd` | `--` | 6 | 8 | 35/0 | 1/34/0 |
| `scrollbarInsetStart` | `--` | 6 | 8 | 35/0 | 1/34/0 |
| `scrollbarInsetTop` | `--` | 6 | 8 | 35/0 | 1/34/0 |
| `scrollbarWidth` | `G-` | 2 | 21 | 5/0 | — |
| `shadowColor` | `--` | 1 | 1 | 3/0 | — |
| `shrink` | `G-` | 1 | 1 | 3/0 | — |
| `strokeAlignment` | `--` | 2 | 2 | 3/0 | — |
| `strokeLineCap` | `-I` | 1 | 3 | 5/0 | — |
| `strokeLineJoin` | `-I` | 1 | 1 | 5/0 | — |
| `strokeMiterlimit` | `-I` | 1 | 1 | 3/0 | — |
| `strokePaint` | `-I` | 1 | 4 | 5/0 | — |
| `strokeWidth` | `-I` | 1 | 5 | 36/0 | — |
| `subtreeFit` | `G-` | 1 | 2 | 10/0 | — |
| `textAlign` | `GI` | 3 | 18 | 11/0 | — |
| `textBoxTrim` | `G-` | 1 | 10 | 6/0 | — |
| `textDecorationColor` | `--` | 3 | 165 | 3/0 | — |
| `textDecorationLine` | `--` | 3 | 165 | 6/0 | — |
| `textDecorationStyle` | `--` | 3 | 165 | 7/0 | — |
| `textDecorationThickness` | `--` | 3 | 165 | 38/0 | — |
| `textFillColor` | `-I` | 1 | 1 | 4/0 | — |
| `textMask` | `GI` | 2 | 9 | 7/0 | 1/0/0 |
| `textShadow` | `-I` | 3 | 167 | 3/0 | — |
| `textStrokeColor` | `-I` | 1 | 1 | 4/0 | — |
| `textStrokeWidth` | `-I` | 1 | 1 | 35/0 | — |
| `textWidthBasis` | `GI` | 1 | 9 | 4/0 | — |
| `top` | `G-` | 14 | 30 | 37/0 | — |
| `transform` | `G-` | 8 | 23 | 6/0 | — |
| `transformOriginX` | `G-` | 3 | 15 | 36/0 | — |
| `transformOriginY` | `G-` | 3 | 15 | 36/0 | — |
| `verticalAlign` | `G-` | 2 | 2 | 47/0 | — |
| `visibility` | `-I` | 1 | 2 | 5/0 | — |
| `wheelCompactness` | `--` | 4 | 4 | 3/0 | 1/2/0 |
| `wheelPerspective` | `--` | 3 | 3 | 3/0 | 1/2/0 |
| `whiteSpace` | `GI` | 1 | 6 | 8/0 | — |
| `width` | `G-` | 24 | 165 | 41/0 | — |
| `widthStep` | `G-` | 2 | 2 | 35/0 | 1/34/0 |
| `wordSpacing` | `GI` | 3 | 168 | 37/0 | — |
| `wrap` | `G-` | 1 | 2 | 7/0 | — |
| `writingDirection` | `GI` | 1 | 21 | 4/0 | — |
| `zIndex` | `--` | 4 | 4 | 4/0 | — |
