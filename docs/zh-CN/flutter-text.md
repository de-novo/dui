[English](../en/flutter-text.md) | 简体中文 | [한국어](../ko/flutter-text.md)

# Flutter 文本、字体与行指标

结合下列源码核对补充[布局基准](flutter-layout.md)、[状态用例](flutter-state.md)与[编辑用例](flutter-input.md)。记录文本段、解析样式、语言、基础方向、字体资源、各使用字号的缩放结果、可用宽度、占位尺寸和选区。分开内容、实测行、绘制及无障碍标签。此次未测量字体或文本。

## 追踪来源

逐个默认构造函数对照调用名称与[注册接收写法](flutter-declarations.md)。名称命中可能对应组合、原因、读取或写入。未命中的输入也可能走其他路径。另查[内容表](../../rules/input/content.v1.json)、祖先、文本段与文字环境。

| 类型 | 输入 | 名称匹配 | 其他名称 |
| --- | --- | --- | --- |
| [`widgets.Text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L497) | 18 | 15 | `key`, `semanticsLabel`, `semanticsIdentifier` |
| [`widgets.RichText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6514) | 16 | 13 | `key`, `text`, `selectionRegistrar` |
| [`painting.TextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L468) | 26 | 24 | `inherit`, `package` |
| [`painting.StrutStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L291) | 11 | 8 | `leading`, `debugLabel`, `package` |
| [`painting.TextPainter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L620) | 12 | 11 | `text` |
| [`painting.TextSpan`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_span.dart#L74) | 11 | 1 | `text`, `children`, `style`, `recognizer`, `mouseCursor`, `onEnter`, `onExit`, `semanticsLabel`, `semanticsIdentifier`, `spellOut` |
| [`widgets.WidgetSpan`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L71) | 4 | 0 | `child`, `alignment`, `baseline`, `style` |
| [`painting.PlaceholderDimensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L75) | 4 | 3 | `baselineOffset` |

1. [`Text` 构建](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L723)选择纯文本或富文本段。继承样式与最近的 `DefaultTextStyle` 合并，显式 `inherit = false` 跳过该合并。合并后检查粗体与[间距覆盖](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L1445)。此路径只递归到类型恰为 `TextSpan` 的子项，保留其他内联子项。该构建读取行高、字距和词距覆盖。段间距覆盖需单独的使用证据。
2. 依次解析显式 [`TextScaler`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L20)、旧式显式线性因子及周边缩放函数。遵守构造函数同时传入时的限制。[非线性缩放](https://docs.flutter.dev/release/breaking-changes/deprecate-textscalefactor)应按实际使用的各字号测量。不得以一个观察比率替代所有文本段。
3. 此处溢出优先级为组件、生效样式和默认文本样式。直接构造的 [`RichText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6514) 默认起始对齐、换行、裁切、父宽基准、手动连字符且不缩放。[`RenderParagraph`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L913) 在换行或省略时使用宽度上限。其他情况下断行可能使用无界宽度而返回盒仍受约束。
4. [`TextPainter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1270) 布局前需要文本与方向。宽度有序且不能为 NaN。指定行数上限须为正，[省略设置器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L975)断言禁止空字符串。读取实际[行指标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1843)、[选区框](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1712)及[偏移对应的逻辑位置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1760)。仅有首选行高无法替代这些观察。

## 样式与指标

| 类型 | 取值 |
| --- | --- |
| `dart:ui.TextAlign` | `left`, `right`, `center`, `justify`, `start`, `end` |
| `dart:ui.TextDirection` | `rtl`, `ltr` |
| `dart:ui.TextBaseline` | `alphabetic`, `ideographic` |
| `dart:ui.FontStyle` | `normal`, `italic` |
| `dart:ui.TextLeadingDistribution` | `proportional`, `even` |
| `dart:ui.TextDecorationStyle` | `solid`, `double`, `dotted`, `dashed`, `wavy` |
| `dart:ui.PlaceholderAlignment` | `baseline`, `aboveBaseline`, `belowBaseline`, `top`, `bottom`, `middle` |
| `dart:ui.Hyphens` | `manual`, `hidden` |
| `painting.TextWidthBasis` | `parent`, `longestLine` |
| `painting.TextOverflow` | `clip`, `fade`, `ellipsis`, `visible` |

[`TextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L482) 默认继承。其余 25 项没有非空调用默认值。保留省略状态，直到确定继承、包解析和绘制决策。

| 输入 | 局部或继承默认值 | 核对 |
| --- | --- | --- |
| `inherit`, `debugLabel` | `true`, `null` | 前者控制合并，后者帮助追踪样式来源。 |
| `fontFamily`, `fontFamilyFallback`, `package`, `locale` | `null` | 保留包限定、字体顺序、区域和逐字形实际回退。 |
| `fontSize`, `fontWeight`, `fontStyle`, `fontFeatures`, `fontVariations` | `null` | 区分选定字面、可变设置、启用特性和缩放后字号。 |
| `letterSpacing`, `wordSpacing`, `textBaseline`, `height`, `leadingDistribution` | `null` | 分开观察前进宽、基线、行框与行间空白。高度断言拒绝 NaN。 |
| `color`, `foreground`, `backgroundColor`, `background` | `null` | 各颜色与相应画笔互斥。解析前核对继承画笔。 |
| `shadows`, `decoration`, `decorationColor`, `decorationStyle`, `decorationThickness`, `overflow` | `null` | 保留阴影顺序、下划线与删除线细节、墨迹边界和溢出行为。 |

- [`StrutStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L300) 有 11 个可选输入。检查字体、回退、包、字号、字重、样式、高度、行距、分配、强制高度和调试标签。调试时指定字号须为正，行距非负，包需有字体或回退。存在较高字形或内联组件时，对比行最小指标与强制高度。
- [`TextHeightBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1487) 默认对首行上伸和末行下伸应用高度，按比例分配。核对实际基线、未缩放上伸、下伸和首尾行变化。`height = 1` 未必复现字体自然行高。
- [`WidgetSpan`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L71) 需要子项，默认底部对齐。3 种基线相关对齐需要基线。将[占位尺寸](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L1112)按顺序匹配内联子项。纯文本绘制不能虚构子项几何。

## 字体输入与转换限制

[`FontFeature`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L203) 的 28 个和 [`FontVariation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1029) 的 6 个构造函数名称均出现在对应的 [Rust 归一化](../../crates/dui-native-map/src/flutter/font_settings.rs)中。分开检查分支行为与字体支持。已识别标签在选定字体中可能无效。

| 类型 | 构造函数 | 取值域或分支 |
| --- | --- | --- |
| `FontWeight` | [`new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L62) | 整数 1–1000。`normal = 400` 和 `bold = 700`。具名整百值为子集。 |
| `FontFeature` | `new`, `enable`, `disable` | 标签长度 4，通用值非负，默认 1。检查启用 1 与禁用 0。 |
| `FontFeature` | `characterVariant`, `stylisticSet` | 索引分别为 1–99 和 1–20。核对补零与两端。 |
| `FontFeature` | `alternative`, `notationalForms`, `swash`, `localeAware` | 显式替代、默认 1 的可选值或默认启用的区域开关。单测负替代值。 |
| `FontFeature` | `alternativeFractions`, `contextualAlternates`, `caseSensitiveForms`, `denominator`, `fractions`, `historicalForms`, `historicalLigatures`, `liningFigures`, `numerators`, `oldstyleFigures`, `ordinalForms`, `proportionalFigures`, `randomize`, `stylisticAlternates`, `scientificInferiors`, `subscripts`, `superscripts`, `tabularFigures`, `slashedZero` | 固定标签。用支持字体核对实际字形替换或前进宽度。 |
| `FontVariation` | `new` | 轴长度 4，`[−32768, 32768)`。字体实际轴范围另计。 |
| `FontVariation` | `italic`, `opticalSize`, `slant`, `width`, `weight` | `[0, 1]` · `> 0` · `(−90, 90)` · `≥ 0` · `[1, 1000]` |

Rust 归一化接受 32–126 范围的 4 个可打印 ASCII 字节以及不超过 2147483647 的非负整数特性值。SDK 构造长度检查、[调试编码检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L985)和 Rust 校验边界不同。归一化将标签写入映射，重复键仅留最后一值。保留原始顺序后与引擎行为比较。确认[实际字体资源](https://docs.flutter.dev/cookbook/design/fonts)可用。

## 独立测量

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| G21 | 原字号 12、16 和 32 下比较线性 1.5 与观察到的非线性设置。 | 线性预期 18、24 和 48。单独记录非线性输出，重新测量换行与基线。 <a id="case-g21"></a> |
| G22 | 在相同默认样式下放置 `Text` 和 `RichText`。依次移除显式缩放及继承。 | 核对内外文本段实际大小与样式，区分继承解析与直接构造默认值。 <a id="case-g22"></a> |
| G23 | 缩窄韩文、阿拉伯文和表情混合段落至首次折行前后。分别更改基础方向、字体顺序及区域。 | 记录视觉分段和逻辑源范围。核对换行、上伸、下伸、基线、缺字及选区几何。 <a id="case-g23"></a> |
| G24 | 把 `maxLines` 设为 1、2 及空。切换换行并比较全部溢出策略。 | 比较行数、可见源终点、`didExceedMaxLines`、渐隐或省略及最终裁切。启用断言测试 0。 <a id="case-g24"></a> |
| G25 | 在较小行内插入高 24 的内联组件。改变基线模式并强制行支撑高度。 | 核对占位索引、子项缩放及偏移、行顶和行底、溢出及命中区。以缺少必需基线作反例。 <a id="case-g25"></a> |
| G26 | 依次更改行高、字距、词距和段距覆盖，再用自定义文本段复测。 | 检查实际使用值和受影响子树。对照未更改的相邻段落，找出外泄或未使用的覆盖。 <a id="case-g26"></a> |
| G27 | 比较自定义字重 450、`w400` 与冲突的 `wght` 轴。移除可变字体复测。 | 记录字体标识、报告字重、可变轴和实际字形前进宽。无证据时回退字体保持未知。 <a id="case-g27"></a> |
| G28 | 尝试重复 `tnum` 键、3 字符标签、未知 4 字符标签及非 ASCII 标签。 | 区分断言、转换拒绝、未知标签被接受、字体效果与可见缺口。保留不支持输入，不应用原始文本。 <a id="case-g28"></a> |
| G29 | 固定绘制文本与字体，只改变语音标签和拼读标志。 | 要求布局一致并独立确认语义差异。设备发音需要单独证据。 <a id="case-g29"></a> |
| G30 | 固定样式、区域和文本，移除一项必需资源。 | 区分已知回退、缺失字形、缺失字体指标和不可渲染文本。替代方框不能验证原始文本段。 <a id="case-g30"></a> |

将解析输入与 [DUI 文本准备](../../crates/dui-native-map/src/flutter/text_style.rs)核对，再验证共享布局中的[行支撑](../../crates/dui-layout/src/engine/line_strut.rs)、[行限制](../../crates/dui-layout/src/engine/line_clamp.rs)和[选区](../../crates/dui-layout/src/engine/text_selection.rs)。核对几何后再检查最终字形与装饰。参考数据附字体信息、回退可用性与引擎版本。
