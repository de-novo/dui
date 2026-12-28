# dui 源码模型
> 2026-12-27 英文版补充了无文本叶节点的基线和兄弟节点的基线对齐规则。本译文尚未同步。
> 2026-12-26 英文版补充了闭合虚线的接缝、Android 滚动条的默认厚度和边缘渐变的裁剪规则。本译文尚未同步。
> 2026-12-26 英文版新增了 `truncationPosition` 的 `middle-balanced` 值，说明 macOS `CATextLayer` 如何为省略号两侧分配相等的宽度。本译文尚未同步。
> 2026-12-26：英文版补充了 Flutter 行高支柱的字体名称、字重、倾斜样式及整行取整规则。本译文尚未同步。
> 2026-12-26：英文版补充了 Flutter 图层的 `blendMode` 与单条绘制命令的 `DrawBlend` 各自的生效时机。本译文尚未同步。
> 2026-12-26：英文版新增了以边框盒为图层范围的合成方式 `opacityCompositing: bounded-group`。本译文尚未同步。
> 2026-12-26：英文版已将原生控件规则和样式处理的链接更新为对应的 Rust 模块。本译文尚未同步。
> 2026-12-26：英文版新增了 `textDecorationThickness` 的 `auto` 和 `from-font` 关键字及无法读取字体度量时的处理规则。本译文尚未同步。
> 2026-12-26：英文版新增了 GTK 将保留的后缀对齐到行尾的 `truncationPosition` 值 `start-flush` 和 `middle-flush`，并说明了 GPUI 前景边框与兄弟元素的绘制顺序、分轴裁剪和重叠比较方法。英文版还说明了行高取整对盒子尺寸单位 `lh` 的影响。本译文尚未同步。
> 2026-12-26：英文版新增了 Flutter 行高和基线的 `fontMetricsRounding: line-from-bottom` 取整规则及测量用例。本译文尚未同步。
> 2026-12-26：英文版新增了 `invisibleCharacterMarks` 的 `separators` 和 `ignorables` 以及 GTK 和 TextKit 的测量结果。本译文尚未同步。
> 2026-12-26：英文版新增了在内容上方绘制边框的 `foregroundLayers: border` 值。本译文尚未同步。
> 2026-12-25：英文版新增了保存后以上一张画面的容器尺寸开始计算样式的规则（`container-sizes`）。本译文尚未同步。
> 2026-12-25：英文版新增规则：由运行中的服务器提供的页面，其 `servedRoot` 为该服务器的根地址。本译文尚未同步。
> 2026-12-25：英文版新增了规则：内联背景图片未写明的尺寸、位置和重复方式取自样式表。本译文尚未同步。
> 2026-12-25：英文版新增了图形内文字颜色的继承记录，以及声明为 `currentcolor` 的填充和描边的 `provenance`（`current-color`）规则。本译文尚未同步。
> 2026-12-25：英文版新增规则：页面通过 `error` 和 `unhandledrejection` 事件得知自身的错误；事件被页面取消的错误列入 `loggedErrors`。本译文尚未同步。
> 2026-12-25 路径读取和几何运算已移至 `crates/dui-native-map/src/drawing/path.rs` 和 `crates/dui-native-map/src/drawing/geometry.rs`。
> 2026-12-25 圆角超椭圆的指数表位于 `rules/superellipse.v1.json`。
> 2026-12-25：英文版新增了规则：执行页面时，框架若指向同一应用的界面，则执行该界面并存入 `embeddedDocument`。本译文尚未同步。
> 2026-12-25：英文版新增了按各属性实测的关键词和长度判定 `@supports` 条件的规则。本翻译尚未同步。
> 2026-12-25：英文版新增了后续执行何时为最后一次的条件，以及沿用上一次布局的规则（`layoutOfRound`）。本译文尚未同步。
> 2026-12-25：英文版新增保存后以先前布局答案开始执行的规则（`layoutBridge.startingAnswers`）说明。本译文尚未同步。
> 2026-12-25：英文版新增了在其他地址结束的画面（`endsAt`）的规则和显示方式。本译文尚未同步。
> 2026-12-25：英文版新增了由应用自己的登录表单生成会话的规则，以及保存之后重新打开画面的规则。本译文尚未同步。
> 2026-12-25：英文版新增了书写响应的字段（`status`、`headers` 等）、无人应答的请求的规则，以及画面的加载中、出错和空状态（`execution.requests`、`<state>@loading` 等）。本译文尚未同步。
> 2026-12-25：英文版新增规则：默认状态不绘制任何内容时，卡片显示第一个能绘制的其他状态及其名称（`shownState`）。本译文尚未同步。
> 2026-12-25：英文版改为不再为内容未知的存储键填入虚构文本，而是以 `needsSession` 报告，并新增用示例会话显示登录后画面的 `<state>@session` 状态。本译文尚未同步。
> 2026-12-25：英文版的 `highlight` 新增了 `placeholder`（CSS `::placeholder`），用于空输入框的占位文字。本译文尚未同步。
> 2026-12-24：英文版外观表的部件新增 `fills`，按比例把插槽中的图片放进一个框；`times` 可为多个数的列表并取其乘积；`hands` 也传给普通视图内的控件。本译文尚未同步。
> 2026-12-24：英文版的平台控件一节新增了应用给控件某一部分（如滑块的滑柄、标签片的文字）的样式 `parts`、部分名称表、优先顺序以及外观条件 `part:`。本译文尚未同步。
> 2026-12-24：英文版的 `fontMetricsRounding` 新增取值 `line`（Flutter）：取整的是加上行距后的行，而不是字体本身。本译文尚未同步。
> 2026-12-24：英文版 §5 新增 `selectionHandles` 和 `selectionHandleColor`。本译文尚未同步。
> 2026-12-24：英文版新增了应用绘入的 Compose 位图（`ImageBitmap`、`GraphicsLayer.toImageBitmap`、`decodeToImageBitmap`）转换为图片的规则及其宿主证明。本译文尚未同步。
> 2026-12-24：英文版的 `fontOpticalSize` 新增说明：该值也作用于系统字体的 `opsz` 轴及其范围，以及没有字体文件的渲染器如何报告。本译文尚未同步。
> 2026-12-24：英文版新增 `fontAscentOverride` 和 `fontDescentOverride`：以字号的比例替换字体的上升和下降高度；以及去掉字体自带字距的 `fontTracking`。本译文尚未同步。
> 2026-12-25：英文版新增了逐个单独解析样式表的规则，以及像浏览器一样丢弃块内既非声明也非规则的文本直到分号的规则（`invalid-css-declaration`）。本译文尚未同步。
> 2026-12-25：英文版新增 `fontVariantCaps` 一行（CSS `font-variant-caps` 请求的大写形式；字体没有时合成较小的大写字母）。本译文尚未同步。
> 2026-12-24：英文版新增了SVG 的 SMIL 动画（`animate`、`set`、`animateTransform`、`animateMotion`）转换为 `@keyframes` 规则和动画的规则。本译文尚未同步。
> 2026-12-24：英文版的 `pixelSnapping` 新增取值 `text-nearest-point` 和 `round-half-down`，`tableLayout: grow` 新增按整点分配剩余宽度的规则。本译文尚未同步。
> 2026-12-24：英文版新增了比盒子更长的行的起始位置 `overlongLineAlign`，以及没有省略号时末行延伸到盒子之外的 `truncationPosition: end-filled` 规则。本译文尚未同步。
> 2026-12-24：英文版新增了 `textFitStep` 的 `auto` 所尝试的字号（0.25 像素的整数倍）、按每个尝试的字号重新测量文字宽度的规则，以及 `alignContent` 也会移动块自身文字的说明。本译文尚未同步。
> 2026-12-24：英文版新增 `animations` 的 `speed`、样式属性 `activityOffset`，以及 `marquee` 和无值 `progress` 的动作说明。本译文尚未同步。
> 2026-12-24：英文版新增了保存框架内文档的 `embeddedDocument` 的说明。本译文尚未同步。
> 2026-12-24：英文版新增 Core Graphics 缩小图片方式（`stepped`）的实测说明，以及 GTK 的自动文字渲染等同于 `glyphHinting: slight` 的说明。本译文尚未同步。
> 2026-12-24：英文版新增 `baselineChild` 的取值 `none`、`baselineGroupPosition` 与 `caretAspectRatio` 的整像素规则，以及 `glyphHinting`、`textBackgroundHeight` 的 GTK 4.24 实测说明。本译文尚未同步。
> 2026-12-24：英文版新增 iPhone 的系统材质（`surfaceMaterialSystem: ios`）及其亮度曲线和模糊值的表格，以及材质上内容颜色（`contentVibrancy`，包括 iOS 26 玻璃上的 `glass-label`）的规则和表格。本译文尚未同步。
> 2026-12-24：英文版新增了外观表的 `selection`（选中文字的样式）和滚动起始位置 `initialScrollOffsetX`、`initialScrollOffsetY`，`initialScrollTarget` 的 `into-view`，`listMarkerFormat` 的起始编号，以及把原生合成运算限制在图形之内的规则和 Apple 的绘图调用，以及 `imageSlice` 的 `repeatStart` 和 `repeatEnd`。本译文尚未同步。
> 2026-12-24：英文版的平台控件一节新增了 macOS 应用强调色（`NSAccentColorName`、`tint`、`accentColor`）分别作用于哪些控件的规则。本译文尚未同步。
> 2026-12-24：英文版的平台控件一节新增了 iOS 应用色调（`tintColor`、`tint`）传到内部控件的规则。本译文尚未同步。
> 2026-12-24：英文版细化了 `pixelSnapping`（`text-point` 的基线）和 `caretAspectRatio` 的说明。本译文尚未同步。
> 2026-12-24：英文版更新了 `leadingDistribution`、`textScale`（数字）、`lineHeightMode`（`between`）和 `selectionHighlightHeight` 的说明。本译文尚未同步。
> 2026-12-24：英文版的 `pixelSnapping` 新增 `text-point` 和 `text-pixel` 两个值。本译文尚未同步。
> 2026-12-24：英文版的盒子变化（`geometry`）新增 `clipsFading`：在不透明度低于 1 期间按变化中的盒子裁剪内容。本译文尚未同步。
> 2026-12-24：英文版的 `edgeConstraint` 新增 `last-baseline`、按规则给定的宽度重新测量高度，以及随子元素增长的父元素。本译文尚未同步。
> 2026-12-24：英文版新增了遮盖文字的宽度规则与 `contentPrivacy`、填满最后一行的 `truncationPosition: end-filled`，以及样式 `controlSize` 成为平台控件尺寸的规则。本译文尚未同步。
> 2026-12-24：英文版新增了滚动起始位置 `initialScrollOffsetX`、`initialScrollOffsetY`，以及 `initialScrollTarget` 的 `into-view`。本译文尚未同步。
> 2026-12-24：英文版的平台控件表新增了 `colors`（按外观的令牌名记录应用主题的颜色）以及填写这些颜色的转换器说明。此译文尚未同步。
> 2026-12-24：英文版新增了由应用自行放置的文字（TextKit、`TextRenderer`）以及应用预先绘制的图片的 `pixelsPerUnit`。本译文尚未同步。
> 2026-12-24：英文版的 `wrapShape` 图片 alpha 现在也从 WebP（未旋转；动画取第一帧）和 GIF（透明逻辑画面上的第一帧）读取。本译文尚未同步。
> 2026-12-24：英文版的 `wrapShape` 图片 alpha 新增 JPEG（整体不透明），并写明 GIF、WebP、SVG 图片没有 alpha 而被报告的原因。本译文尚未同步。
> 2026-12-24：英文版说明 `embeddedContentSizing`（frame-sizing）不影响布局：Chrome 161 不会按此值调整框架大小。本译文尚未同步。
> 2026-12-24：英文版的 `wrapShape` 新增由图片或渐变的 alpha 构成的 `image` 值，以及生产者写在 `asset` 引用上的 `alpha`。此译文尚未同步。
> 2026-12-24：英文版玻璃一节新增了只改变亮度而保留色彩的计算（Display P3）、大块玻璃叠加的周围宽模糊，以及重新测量的阴影数值。本译文尚未同步。
> 2026-12-24：英文版新增了按 SwiftUI 给出的曲线绘制 Apple 连续圆角（`continuous`）的说明。本译文尚未同步。
> 2026-12-24：英文版新增了相近玻璃表面相连距离的角度规则及其测量范围。本译文尚未同步。
> 2026-12-24：英文版的网格渐变 `smoothLevel` 新增了斜率不超过该点旁较小步长三倍的规则。本译文尚未同步。
> 2026-12-24：英文版新增了日文和韩文按短语换行的 `wordBreak: auto-phrase`，以及带 `opacity` 的盒子的阴影位于整个组后面的规则（`elevationUnderBox`），以及系统材质 `surfaceMaterial` 与 `materialActivity` 的测量值，还有玻璃材质（`glass`、`glass-clear`）及其色调与合并的测量值。本译文尚未同步。
> 2026-12-24：英文版新增了背景图片层的 `resolution`、`filter` 和尺寸 `scaleDown`，网格渐变 `meshGradient`、`boxShape` 的盒子路径，以及可拉伸的字形 `stretch`。本译文尚未同步。
> 2026-12-24：英文版新增相邻玻璃相连的规则（`materialUnionDistance`）以及 `materialUnion` 所绘形状的说明。本译文尚未同步。

> 2026-12-24：英文版的图片填充新增了只用图片一部分作为图块的 `part`。本译文尚未同步。
> 2026-12-24：英文版的粒子（`particles`）新增了图片、叠加的光、深度、绘制顺序以及粒子放出的粒子。本译文尚未同步。
> 2026-12-24：英文版新增了外观的数值 `start-rest`、`whole-名称` 和相除的 `名称/名称`，以及弧线的方形端点 `square`。本译文尚未同步。

> 2026-12-24：英文版的 `executedDocument.determinism` 新增 `unseeded`：列出种子无法覆盖、结果仍为随机的操作（页面与服务器渲染）。存在该字段时会附加 `random-values-unseeded` 诊断，界面保持未验证。本译文尚未同步。
> 2026-12-24：英文版新增了表示公式层级的 `mathDepth`，以及 `fontSize` 的 `math`、`textTransform` 的 `math-auto`、`display` 的 `math` 和 `block math`，并修改了“不布局公式”的说明。本翻译尚未同步。

> 2026-12-24：英文版的 `opacityCompositing` 新增了阴影单独淡化的 `shadow-apart`，§6 的表格新增了决定内容裁剪边缘圆角的 `overflowClipRadius`。本译文尚未同步。
> 2026-12-24：英文版新增了填充 `ripple`：从按下处扩散的光及其边缘的闪光。本译文尚未同步。
> 2026-12-24：英文版的 `topLayerScope` 新增说明：Web 渲染器隔离该方框，并把其中的 `painted` 方框提升到其层叠上下文的最上方绘制。此译文尚未同步。
> 2026-12-24：英文版的变换 `perspective` 新增了 `longerSides`，以盒子较长边的倍数表示距离。本译文尚未同步。
> 2026-12-24：英文版中外观的部件可以带有自行运动的 `moves`（例如未知进度的进度条），以及带渐变和阴影的图形 `drawing`。本译文尚未同步。
> 2026-12-23：英文版新增了去掉行首行尾字距的 `letterSpacingEdges`，以及 `pathTrimOffset` 越过轮廓终点后从起点继续的规则。本译文尚未同步。
> 2026-12-23：英文版的 `backdropBlur` 除长度外还可以是 `filters` 列表（`backdrop-filter: saturate(180%) blur(20px)`）。本译文尚未同步。
> 2026-12-24：英文版中外观的部件可以带有自行运动的 `moves`（例如未知进度的进度条）。本译文尚未同步。
> 2026-12-23：英文版新增了半透明盒子下方的阴影 `elevationUnderBox`、把字形宽度取整到设备像素的 `glyphAdvanceRounding`、把整段文本宽度向上取整的 `textWidthRounding`，以及文本背景、`glyphPlacement` 和 `rowStripeColor` 的详细规则。本译文尚未同步。
> 2026-12-23：英文版的 `geometry` 新增了以完整尺寸布局内容并按方框尺寸缩放绘制的 `scaled`，让周围方框始终看到最终尺寸的 `keepsPlace`，裁剪方框的圆角 `clipRadii`，在周围方框变化时保持最终位置或尺寸的 `holds`，立即带动方框的节点 `movesWith`，同时裁剪该方框的节点 `clipWithin`，以及内容始终按最终尺寸布局的 `keepsContent`；`topLayer` 新增了保留布局位置、只在屏幕上层绘制的 `painted`；并新增了在自身末尾绘制这类方框的 `topLayerScope`，以及在 `filter` 中把方框边缘像素向外重复的 `edgeExtend`。本译文尚未同步。
> 2026-12-23：英文版补充了 `listMarkerFormat`、`symbolScale`、`symbolColorRenderingMode`、`shadowOutline`、`imageMinification`、`imageMinificationBias`、`edgeAntialiasing`、`rowStripeColor`、`borderDashLength` 与 `fontLeading` 的绘制说明。本译文尚未同步。
> 2026-12-23：英文版中控件的 `hands` 现在也可以把固定的数字交给内部控件。本译文尚未同步。
> 2026-12-23：英文版新增了 `gridAutoFlow` 的 `row-lanes` 与 `column-lanes`（交错网格）、`verticalAlign`、`wordBreak` 与 `replacedContentFit` 的新取值、`blurRamp` 的语法、滤镜 `colorMatrix` 与 `alphaThreshold`，以及 `baselineChild` 对网格行的说明。本译文尚未同步。
> 2026-12-23：英文版新增了移动方框的弯曲路径 `geometry.path`（`quarterEllipse`、`circleArc`、`limitedArc`、`pattern`、`stretch` 以及 `points`），以及按容器尺寸百分比移动的变换 `translateInContainer`。本译文尚未同步。
> 2026-12-23：英文版的 `geometry` 新增了以完整尺寸布局内容并按方框尺寸缩放绘制的 `scaled`，让周围方框始终看到最终尺寸的 `keepsPlace`，裁剪方框的圆角 `clipRadii`，在周围方框变化时保持最终位置或尺寸的 `holds`，以及立即带动方框的节点 `movesWith`；`topLayer` 新增了保留布局位置、只在屏幕上层绘制的 `painted`。本译文尚未同步。
> 2026-12-23：英文版新增了移动方框的弯曲路径 `geometry.path`（`quarterEllipse`、`circleArc`、`limitedArc`、`pattern`、`stretch` 以及 `points`），以及按容器尺寸百分比移动的变换 `translateInContainer`，以及在滚动尽头拉伸内容的滤镜函数 `edgeStretch`。本译文尚未同步。
> 2026-12-23：英文版的绘图（Drawings）一节新增了绘制元素自身内容的 `content` 命令、图片的 `anchor`、`sourceRect` 与 `interpolation`、图层的 `projection`、线性光 `colorSpace`、图片填充与合成填充、`shadow` 与 `alphaThreshold` 滤镜、模糊的 `past`、`modulate` 混合，以及汇总各平台实测规则的“Measured rules of native drawings”一节。本译文尚未同步。
> 2026-12-23：英文版的外观表新增了 `slot:each:`、可列出多个数字的 `has:a|b`、重复 `each:NAME` 与滑块刻度（`mark-after-N`、`mark-before-N`）、数字 `each`、`whole`、`hue`、`saturation`、`brightness`、`"as": "hue"`、`"floor"` 、数字 `opacity`、`wheel-left`、`wheel-right`、`wheel-top`、`wheel-bottom`、直接写出数值的 `less:brightness=0.5` 以及文本中的 `{accent}` 和 `{opacity}`。本译文尚未同步。
> 2026-12-23：英文版外观表的条件新增了查看应用所给颜色的 `accent:`。本译文尚未同步。
> 2026-12-23：英文版为 `pixelSnapping` 新增了取值 `half-down` 以及各取值含义的说明。本译文尚未同步。
> 2026-12-23：英文版新增了字体来源 `unavailable`（归档中未附带的项目字体文件）。本译文尚未同步。

> 2026-12-23：英文版外观表新增了形状之间的 `morph`、弧线的 `wave`，以及重复条件 `current:`、`before:`、`after:`、`below:`、`at:`、`weekday:`。本译文尚未同步。
> 2026-12-23：英文版新增投射高度阴影的光源 `elevationLight`（`levels`、`window`、`overhead`），以及说明其定义、官方来源和测量结果的“Elevation shadows”一节。本译文尚未同步。
> 2026-12-23：英文版外观表新增了 `use` 的 `inherit` 与 `shared` 说明：内层控件沿用外层控件的状态与数字。本译文尚未同步。
> 2026-12-23：英文版外观表新增了形状之间的 `morph`、弧线的 `wave`，以及重复条件 `current:`、`before:`、`after:`、`below:`、`at:`、`column:`。本译文尚未同步。
> 2026-12-23：英文版外观表的 `above:` 条件可以使用另一个数字的名称，长度的 `times` 增加了 `neutral`、`rest` 和 `neutral-rest`。本译文尚未同步。
> 2026-12-23：英文版外观表的条件新增 `current:number`、`before:number`、`after:number` 和多个 `index-2`，长度可以省略 `times`。本译文尚未同步。
> 2026-12-23：英文版新增了选中文本的输入状态 `textSelection`（文本节点与 UTF-8 字节偏移）以及只作用于选中文字的样式条件 `highlight: "selection"`（CSS `::selection`）的说明。本译文尚未同步。
> 2026-12-23：英文版外观表新增条件 `more`、`is`、`before`、`after`、`column`、`below`、`less`、`reaches`、`item`、`previous`，部件的 `copies`，数字 `units`、`level`，以及传给内部控件的 `hands`。本译文尚未同步。
> 2026-12-23：英文版外观表的颜色值新增将一种颜色叠在另一种之上的 `over`。本译文尚未同步。
> 2026-12-23：英文版外观列表新增扩展 `material3` 的 `flutter` 外观。本译文尚未同步。
> 2026-12-23：英文版 §5 新增控件的最小交互尺寸 `minInteractiveSize`。本译文尚未同步。
> 2026-12-23：英文版新增了 Flutter `StrutStyle` 的行支柱（line strut）属性 `lineStrutFontFamily`、`lineStrutFontSize`、`lineStrutFontWeight`、`lineStrutFontStyle`、`lineStrutLineHeight`、`lineStrutLeading`、`lineStrutLeadingDistribution` 和 `lineStrutMode`。本译文尚未同步。
> 2026-12-23：英文版新增了按字体自身常规行高倍数计算的 `lineHeightMultiple`（`NSParagraphStyle.lineHeightMultiple`）。本译文尚未同步。
> 2026-12-23：英文版的绘图（Drawings）一节新增了 GPUI 用 SVG 滤镜绘制 `lighter`、`xor`、`source-atop`、`destination-atop` 合成的规则，以及带顶点颜色的三角网格（`drawVertices`，`vertices` 事实）以及 UIKit `UIRectFrame` 的转换规则。本译文尚未同步。
> 2026-12-23：英文版的静态 HTML 说明新增：`dialog` 内的 `dialog` 也是独立画面；无法读取的样式表（`@import` 的文件不存在，或地址不是 HTTP、HTTPS）会连同原因列为未读，站点其余部分仍会映射。本译文尚未同步。
> 2026-12-23：英文版新增了百分比与长度相加的网格轨道如何确定尺寸的规则。此译文尚未同步。
> 2026-12-23：英文版的 `clipShape` 新增了按盒子比例的路径 `boxPath`（CSS `shape()`）。本译文尚未同步。
> 2026-12-23：英文版新增了 SwiftUI `lineHeight(_:)` 的行高映射（“Platform mapping for line heights”）。本译文尚未同步。
> 2026-12-23：英文版改为规定：图标字形的 `families` 只有在 `asset` 携带字体文件时才可以为空。本译文尚未同步。
> 2026-12-23：英文版新增了 `compose` 外观，以及应用声明的宽度或高度取代外观在该方向上的最小尺寸的规则。本译文尚未同步。
> 2026-12-23：英文版外观表新增 `uikit` 外观、只允许一层的 `extends` 及将借用条目写入 `open` 的规则，以及 `system` 字段。本译文尚未同步。
> 2026-12-23：英文版 `pathMarkerStart`、`pathMarkerMid`、`pathMarkerEnd` 一行新增了继承、弧上中间标记的差异以及上下文绘制（context paint）的说明。本译文尚未同步。
> 2026-12-23：英文版的绘图（Drawings）一节新增了用模型的裁剪写出路径外侧裁剪（`ClipOp.Difference`、SwiftUI `inverse`）的规则。本译文尚未同步。
> 2026-12-23：英文版的绘图（Drawings）一节新增了渐变在两端之外的延续方式（`spread`：`pad`、`repeat`、`reflect`）及其转换规则。本译文尚未同步。
> 2026-12-23：英文版新增了在一条边上切出圆形缺口的 `edgeCutoutEdge`、`edgeCutoutCenter`、`edgeCutoutRadius`、`edgeCutoutMargin`、`edgeCutoutFilletRadius`、`edgeCutoutOffset` 及布局结果 `edgeCutout` 的说明。本译文尚未同步。
> 2026-12-23：英文版新增了 `scrollEdgeEffect: soft`（Android 渐隐边缘）及布局结果 `edgeFade` 的说明。本译文尚未同步。
> 2026-12-24：英文版的外观表新增了条件中的 `or`、长度的 `most` 与 `least` 上下限、把当前状态不显示的插槽保留为隐藏部分的规则，以及数字 `density-horizontal` 与 `density-vertical`。
> 2026-12-23：英文版新增了布局与绘制如何应用 `subtreeFit`、`opacityCompositing`、`contentMirroring` 的段落。本译文尚未同步。
> 2026-12-23：英文版平台控件新增 `appkit` 外观和非活动窗口状态 `inactive`。本译文尚未同步。
> 2026-12-23：英文版的绘图（Drawings）一节新增了图层滤镜（`blur`、`offset`、`colorMatrix`）及其转换规则，以及绘制的模糊遮罩滤镜的说明。本译文尚未同步。
> 2026-12-23：英文版的绘图（Drawings）一节新增说明：网页画布记录器会记录 `globalCompositeOperation` 与阴影属性，无法转换为绘图的帧会在 `data-dui-canvas-reason` 中留下原因。本译文尚未同步。
> 2026-12-23：英文版的绘图（Drawings）一节新增了 GPUI 按 HTML 画布阴影规则绘制绘制阴影的说明。本译文尚未同步。
> 2026-12-23：英文版的绘图（Drawings）一节新增了按点模式绘制的点（`points`）与重放的 Compose 图形层（`drawLayer`）的转换规则。本译文尚未同步。
> 2026-12-24：英文版新增了 `repeatedCopies` 各副本动效依次延迟的时间 `repeatedCopyDelay`，以及存放内容不同的副本的元素 `dui:copy`。本译文尚未同步。
> 2026-12-23：英文版新增了 `repeatedCopies` 的所有副本所乘的颜色 `repeatedCopyColor`。本译文尚未同步。
> 2026-12-23：英文版的展开（expansion）说明新增了在 Chrome 161 中测得的 `:target-current` 判定规则。本译文尚未同步。
> 2026-12-23：英文版新增了 `repeatedCopies` 的副本步进属性 `repeatedCopyOffsetX`、`repeatedCopyOffsetY`、`repeatedCopyScale`、`repeatedCopyTurn`、`repeatedCopyRedStep`、`repeatedCopyGreenStep`、`repeatedCopyBlueStep`、`repeatedCopyOpacityStep`。本译文尚未同步。
> 2026-12-23：英文版中 `fontPalette` 现在也接受 `@font-palette-values` 规则的名称，`fontPaletteValues` 新增了已解析颜色的 `overrides`，GPUI 绘制部分改为说明会绘制页面字体。本译文尚未同步。
> 2026-12-23：英文版 §9 的曲线列表新增了围绕终点逐渐衰减的摆动 `elastic`（`period`）。本译文尚未同步。
> 2026-12-23：英文版新增了一节，说明填充图层、形状、阴影、滤镜、虚线、九宫格和网格轨道可以使用把多个单位相加的长度 `{"sum": […]}`（length sum）。本译文尚未同步。
> 2026-12-23：英文版新增了 `dui expand --at-time MS,MS,…`（一次把多个时刻输出到文件夹）的说明。本译文尚未同步。
> 2026-12-23：英文版新增了圆角的垂直半径属性 `borderTopLeftRadiusY`、`borderTopRightRadiusY`、`borderBottomRightRadiusY`、`borderBottomLeftRadiusY`。本译文尚未同步。
> 2026-12-23：英文版 §5 新增 `hyphenationLimits`、`fixedGlyphAdvance`、`tallScriptGlyphVariant`、`textDecorationSkipSpaces`，并更新了自动断字及不支持的语言、无空格文字的换行、文本适配/间距/截断、注音（ruby）、`lineSpacing` 百分比基准以及页面字体报告的说明。本译文尚未同步。
> 2026-12-24：英文版的绘图（Drawings）新增了在三角形各顶点带颜色的填充 `mesh`，以及 SwiftUI 网格渐变的测量规则。本译文尚未同步。
> 2026-12-24：英文版的绘图（Drawings）新增了运行应用着色器得到的图片（`execution`、`replacesElement`），以及用编译器的符号在应用代码中查找着色器调用的方法。本译文尚未同步。

> 2026-12-24：英文版新增了运行 `NSCIImageRep` 的 Core Image 滤镜得到的图片（`filter`、`inputs`、`fromOrigin`），以及 Core Graphics 的放大方式（`interpolation` 的 `stepped`）。本译文尚未同步。
> 2026-12-23：英文版为字体面新增了 `order`、`settings`、`local()` 与 `tech()` 来源、字体集合文件（`ttc`、`otc`）和 `fontPaletteValues`。本译文尚未同步。
> 2026-12-23：英文版从布局尚未应用的样式示例中删去了 `initialLetterSize`（现在按首字下沉布局）。本译文尚未同步。
> 2026-12-23：英文版的绘图（Drawings）一节新增了由路径计算出的路径（布尔组合、反向、裁剪、展平、描边轮廓、另一区域内外的线条）的绘制规则，以及矢量图像路径裁剪的规则。本译文尚未同步。
> 2026-12-23：英文版的绘图命令新增了由平台排版的段落 `textBox`、dui-layout 的断行规则，以及 Chrome 161 实测的画布文字基线落在整像素上的规则。本译文尚未同步。
> 2026-12-23：英文版的绘图（Drawings）一节新增了 SVG 2 路径数据（路径字符串与 Compose `PathNode`）、矢量图像 `vectorImage`（Compose `ImageVector`、Android `VectorDrawable`），以及 GPUI 用 alpha 蒙版绘制的 Porter-Duff 运算符规则。本译文尚未同步。
> 2026-12-23：英文版新增了样式属性 `pathData`（CSS `d`）、`vectorViewBox`、`strokeAlignment`、`strokeWaveAmplitude`、`strokeWaveLength`，说明其他平台的线条标记即 `pathMarker*`，并新增 GPUI 内联 SVG 将单侧描边、波浪描边和固定描边与填充分开绘制的规则。本译文尚未同步。
> 2026-12-23：英文版中 `edgeConstraint` 的取值语法（线性规则、优先级、链）已更改。本译文尚未同步。
> 2026-12-23：英文版新增了 `glyphScaleX`、`glyphSkewX`、`textWidthBasis`、`fontExtentPadding`、`truncationTightening` 的布局说明，以及中间截断先放尾部的规则。本译文尚未同步。
> 2026-12-23：英文版新增不可见字符标记属性 `invisibleCharacterMarks`。本译文尚未同步。
> 2026-12-23：英文版新增段落显式制表位属性 `tabStops`。本译文尚未同步。
> 2026-12-23：英文版新增列表标记形状属性 `listMarkerGap`、`listMarkerSize`。本译文尚未同步。
> 2026-12-23：英文版新增样式属性 `hangingPunctuation`、`lineGridSnap`、`avoidLineBreakInside`。本译文尚未同步。
> 2026-12-23：英文版新增说明：竖排书写模式中 `paddingStart`、`paddingEnd`（以及外边距对）仍表示左右两边。本译文尚未同步。
> 2026-12-23：英文版新增说明：行内声明在样式表层叠之前移到真实的边；同一边上的 `!important` 行内声明；样式对象数字转换为 `px`；`dir` 值不去除空白地比较；按 `input` 类型处理 `dir=auto`；挂载在文档中的组件继承的方向；HTML 用户代理规则给出的 `bidiMode`；以及静态位置规则的变化。本译文尚未同步。
> 2026-12-22：英文版新增了 `-webkit-border-*-spacing`、`-webkit-transform-origin-x|y|z` 的层叠处理，以及 `contain-intrinsic-inline-size`、`contain-intrinsic-block-size` 的映射说明。本译文尚未同步。
> 2026-12-22：英文版新增了 `writingMode` 属性，并改为先按元素计算 `direction` 和 `writing-mode`（包括 HTML `dir`、`dir=auto` 和 `<bdi>`），再按该方向把逻辑属性映射到物理边。本译文尚未同步。
> 2026-12-23：英文版新增了 `boxShape`（border-shape）属性。本译文尚未同步。
> 2026-12-23：英文版新增了 `foregroundLayers` 属性。本译文尚未同步。
> 2026-12-23：英文版新增了 `imageSlice` 属性及其值。本译文尚未同步。
> 2026-12-23：英文版新增了 `imageResolution` 属性。本译文尚未同步。
> 2026-12-23：英文版新增了 `imageCrop`（`object-view-box`）属性。本译文尚未同步。
> 2026-12-23：英文版新增了从 `servedRoot` 读取已执行页面的 CSS 图像（列表标记图像、`content: url()` 盒子的 `img`）并生成资源的规则。本译文尚未同步。
> 2026-12-23：英文版修改了只有标点的首字母规则（仅当同一行后面还有行内文本时才成立），并规定在值未知的内容处停止的首字母查找记入 `unresolvedStyle`。本译文尚未同步。
> 2026-12-23：英文版 §5 新增 `caretColor`、`caretShape`、`caretWidth`、`caretHeight`、`caretCornerRadius`、`selectionHighlightHeight`、`selectionHighlightWidth`、`tickMarks`、`tickMarkSide` 与 `outlineStyle: auto`，并说明把 `role` 读作同义 HTML 元素、用插槽初始值判定 `when.expr` 的规则。本译文尚未同步。
> 2026-12-23：英文版 §5 新增图标（`symbol`）与粒子（`particles`）一节。本译文尚未同步。
> 2026-12-23：英文版新增平台控件一节，说明元素的 `control` 字段、外观表（`rules/controls/<look>.v1.json`）的结构与条件、取值写法，以及把控件展开为普通盒子的规则。本译文尚未同步。
> 2026-12-23：英文版 §9 新增绘制某一时刻画面的方法（`dui expand --at-time`、`--from-state`、`--start`、`--progress`）、状态变化时节点的配对规则、`animations` 的 `startMs` 与 `keyframes`，以及脚本效果（`Element.animate()`）。本译文尚未同步。
> 2026-12-23：英文版新增动效的统一模型（`animations`：时间线、关键帧、曲线、盒子变化）、按时间计算取值的采样器说明（§9），以及 `builtCssCascade.keyframes[].frames`。本译文尚未同步。
> 2026-12-23：英文版更新了换行规则（UAX #14）、`textLines` 的 `rightToLeft`、下划线的自动粗细与位置、字号关键字，以及以 macOS Chrome 为准的字体选择说明。本译文尚未同步。
> 2026-12-23：英文版的多栏布局说明新增了以下规则：百分比与自动外边距按栏宽解析，`overflow: hidden` 的盒子不分割，平衡高度增大到不再违反孤行与寡行限制，强制分栏后保留上外边距，最后的下外边距计入平衡高度。本译文尚未同步。
> 2026-12-22：英文版新增了 `content: url()` 图像成为生成盒的 `img` 子元素的规则，以及标记图像的 `fromContent` 字段。本译文尚未同步。
> 2026-12-22：英文版新增了 `generatedBoxes.firstLetter` 与 `generatedBoxes.firstLine`（`::first-letter`、`::first-line`）。本译文尚未同步。
> 2026-12-22：英文版新增了 `wrapShape`（CSS `shape-outside`）属性。本译文尚未同步。
> 2026-12-22：英文版重写了多列布局的说明：行与块在列间的分段、`breakBefore`/`breakAfter: column`、孤行与寡行、Chrome 式的平衡、`columnHeight` 与 `columnWrap` 的列行、`column-span: all`、`boxDecorationBreak: clone`，以及仍未解决的情况。本译文尚未同步。
> 2026-12-23：英文版新增了 GPUI 内联 SVG 中以 `fillBox`、`strokeBox` 为参照的变换、`strokeScaling: fixed`、线性光渐变、来自页面的文本方向，以及 HTML 文本 `paintOrder` 的绘制规则。本译文尚未同步。
> 2026-12-23：英文版为元素新增了 `drawing`（用有序的绘制命令列表表示画布等以命令绘制的图形）。本译文尚未同步。
> 2026-12-23：英文版新增了已结束动画下普通内联声明的处理、大写 `@KEYFRAMES` 的记录、关键帧声明的校验、样式声明的 `inherited` 来源（provenance），以及 `use` 引用的嵌套 `svg` 和 `symbol` 的变换与尺寸规则。本译文尚未同步。
> 2026-12-23：英文版新增了输入状态环境的 `safeArea`（安全区域内边距）以及 `env(safe-area-inset-*)` 替换的说明。本译文尚未同步。
> 2026-12-23：英文版新增了样式属性 `anchorPlacement`, `edgeConstraint`, `safeAreaInsets`, `slotPlacement`, `wheelOffAxis`, `wheelCompactness`, `wheelPerspective`, `depthAlignment`, `fittingAlternative`, `maxItemsPerLine`, `scrollMarkers`, `scrollbarPlacement`, `scrollbarInsetTop`, `scrollbarInsetBottom`, `scrollbarInsetStart`, `scrollbarInsetEnd`, `opticalInsetTop`, `opticalInsetBottom`, `opticalInsetStart`, `opticalInsetEnd`, `pixelSnapping`, `popoverArrowEdge`, `wheelCurvature`, `masonryTolerance`, `repeatedCopies`, `lensMagnification`。本译文尚未同步。
> 2026-12-23：英文版 `marginTrim` 的说明新增了只有块容器裁剪外边距的内容。本译文尚未同步。
> 2026-12-23：英文版新增了 `dialog:modal` 的 `visibility: visible`，以及 `willChange` 的别名（`-webkit-*`、`offset`、`mask-image` 等）和 `view-transition-name`、`-webkit-box-reflect` 条目。本译文尚未同步。
> 2026-12-22：英文版新增了 `topLayer` 属性、`dialog` 的用户代理样式、`:modal` 以及执行记录的 `data-dui-dialog-modal` 的说明。本译文尚未同步。
> 2026-12-22：英文版新增了 `anchorName`、`anchorScope`、`placementAnchor`、`placementArea`、`placementFallbacks`、`placementFallbackOrder` 属性、`anchor` 计算节点，以及 `alignSelf` 与 `justifySelf` 的 `anchorCenter` 取值。本译文尚未同步。
> 2026-12-22：英文版新增了 `initialScrollTarget`、`initialScrollPosition`、`scrollSnapType`、`scrollSnapAlign`、`scrollPadding*`、`scrollMargin*`、`scrollMarkerGroup` 属性。本译文尚未同步。
> 2026-12-22：英文版新增了 `willChange` 属性。本译文尚未同步。
> 2026-12-23：英文版新增了样式属性 `shadowBlurStyle`、`grainTexture`、`materialUnion`、`surfaceLighting` 和 `shaderEffect`。本译文尚未同步。
> 2026-12-22：英文版新增文档根 `html` 的滤镜例外、`backdrop-filter` 和无法读取的滤镜的包含块规则、变换或滤镜祖先内 fixed 盒子的未解决记录，以及 `-webkit-box-reflect` 无效值规则。本译文尚未同步。
> 2026-12-22：英文版新增蒙版边框 `maskBorder`（`-webkit-mask-box-image`）和倒影 `reflection`（`-webkit-box-reflect`）属性以及 `reflection` 值。本译文尚未同步。
> 2026-12-23：英文版新增了关键帧字段 `webkitPrefixed`、已结束动画取值的新规则（无前缀 `@keyframes` 优先、中间块精简、important 规则优先、逻辑属性对应项保持未确定、填充的 `transform: none` 视为恒等变换、`currentcolor` 与内联值的处理），以及 GPUI 内联 SVG 的变换规则（按书写顺序的矩阵、外层 `svg` 为 CSS 盒子、嵌套 `svg` 用分组、`display` 与 `overflow`、报告指向其他图形的引用）。本译文尚未同步。
> 2026-12-22：英文版新增了 `pathMarkerStart`/`pathMarkerMid`/`pathMarkerEnd` 属性，以及 GPUI 内联 SVG 的 CSS 变换原点组合、标记、嵌套 `svg` 几何、以虚线绘制的轮廓裁剪，和省略并报告无法表达的元素的规则。此译文尚未同步。
> 2026-12-22：英文版新增 `builtCssCascade.keyframes[].frames`（关键帧块的偏移与声明）字段，以及 settled 展开在动画结束并以 forwards 填充时采用最后关键帧值的条件（方向、迭代次数、缓动端点、important 优先、适用属性列表）。本译文尚未同步。
> 2026-12-22：英文版的 `display` 取值新增 `inline-table`、`table-column` 和 `table-column-group`，并说明表格布局适用于包含合并单元格在内的所有结构。本译文尚未同步。
> 2026-12-22：英文版更新了 `min-width: fit-content` 的说明：近似布局现在会测量内容来应用该值。本译文尚未同步。
> 2026-12-22：英文版样式表新增了 CSS Motion Path 属性（`offsetPath`、`offsetDistance`、`offsetRotateMode`、`offsetRotateAngle`、`offsetAnchorX/Y`、`offsetPositionX/Y`）、`path` 与 `ray` 裁剪形状，以及变换列表中的 `offset` 标记运算。本译文尚未同步。
> 2026-12-22：英文版样式表新增了变换操作（skew、`matrix`、`rotate3d`、`perspective`、`matrix3d`、3D 平移和缩放）以及 `transformOriginZ`。本译文尚未同步。
> 2026-12-22：英文版新增共享布局应用的行顺序与位置规则（UAX #9 双向顺序、行内块的基线与 `baselineSource`、`firstBaselineOffset` 与 `lastBaselineOffset`、`truncationPosition` 的 `start` 与 `middle`、着重号的行空间、行内文本之后绝对定位盒子的静态位置）的说明。本译文尚未同步。
> 2026-12-22：英文版新增了保存 `::before` 和 `::after` 所生成盒子的 `generatedBoxes` 以及读取器特性 `GeneratedBoxes`。本译文尚未同步。
> 2026-12-22：英文版新增蒙版图层（`maskLayers`）与滤镜列表（`filter`）一节，说明蒙版模式与合成运算符、`-webkit-mask-*` 别名、填充图层的 `blendMode` 以及 Filter Effects 1 函数的取值。本译文尚未同步。
> 2026-12-22：英文版的 `cornerTopLeftShape` 条目新增说明：逻辑角形状属性只在已证明的书写模式下与对应的物理角竞争。本译文尚未同步。
> 2026-12-22：英文版新增共享布局计算的字号规则（绝对字号关键字表、仅 `monospace` 时的 13px 默认值与字号换算、`larger`/`smaller`/`math`、字体属性中的容器查询单位、字距与词距百分比、`lineHeight` 中的 `lh`、低于字形的行框）。此译文尚未同步。
> 2026-12-22：英文版的长度单位新增根字体单位 `rex`、`rch`、`rcap`、`ric`。此译文尚未同步。
> 2026-12-22：英文版新增 GPUI 绘制器的字体选择规则（macOS Chrome 对通用字体名的解析、整个文档只有一个 `glyphSmoothing` 值）。此译文尚未同步。
> 2026-12-22：英文版样式表新增 `fontSizeAdjust` 与 `fontSizeAdjustMetric`。此译文尚未同步。
> 2026-12-22：英文版新增了 GPUI 绘制器报告无法绘制 `<ruby>` 和 `<math>` 及其原因的段落。本译文尚未同步。
> 2026-12-22：英文版新增了 `borderImage` 属性、九宫格值 `nineSlice` 和边框图像的平台映射一节，并将 GPUI 轮廓映射更新为绘制所有线型。本译文尚未同步。
> 2026-12-22：英文版的分层填充一节新增了渐变的角方向、显式半径、中点提示、插值色彩空间，以及各个 `background-*` 属性的合成规则和 GPUI 对 `space`/`round` 重复的支持。本译文尚未同步。
> 2026-12-22: 对 Web 模型，`dui expand --all-screens` 默认尝试离线无浏览器执行。`--no-execute` 选择静态展开，单屏检查仍需 `--execute` 才执行。静态回退只显示固定原因类别，不公开原始错误。
> 2026-12-22: 英文版已将 Chromium 支持数据更新为 `chromium-support-v1.2026-12-23`，并添加了 `(color:lab(0% 0 0))` 的实测结果。
> 2026-12-21: 英文版新增静态 CSS 的 `defaultHost` 规则，仅在确认所有覆盖属性均未定义或为假时使用。
> 2026-12-21: 英文版新增静态模型的 `selectionDisplay` 规则，区分选中项文本和空选择的占位文本。
> 2026-12-21: 英文版新增透明的 `forceMountProvider` 角色，传递强制挂载设置，同时保留所有子节点。
> 2026-12-21：英文版新增 SvelteKit/Angular 框架路由清单静态导航提取规则（`<a href="/...">`、静态 `routerLink`/`[routerLink]`、`templateUrl` 与声明重定向进入 schema-v1 `edges`，动态/参数化/相对路径与 `goto(...)`/`router.navigate(...)` 保持 `opaque`）、`SourceModel::screen_edges()` 包含 `layoutChain` 组件，以及显式 `--url`/`--build-dir`/`--capture`/`dui.json` 运行复用路由清单具体路由并附带源模型与导航证据的说明（#877）。本译文尚未同步。
> 2026-12-21：英文版新增无浏览器 Next.js App Router 源码发现规则：无论项目根目录运行 `dui map PROJECT` 还是 `--entry app/layout.{tsx,ts,jsx,js}` / `src/app/layout.{tsx,ts,jsx,js}`，均在不启动服务器或浏览器的前提下确定性发现 `page.{tsx,ts,jsx,js}` 与嵌套 `layout.{tsx,ts,jsx,js}`；`(group)` 路由组从 URL 中省略但保留在各屏幕外层到内层的 `layoutChain` 中；动态段（`[id]`/`[...slug]`/`[[...slug]]`）保留为参数化 `routeTemplate` 且绝不编造运行时参数值；排除 `_private`、`@slot` 及拦截路由段；仅调用 `next/navigation` `redirect()`/`permanentRedirect()` 的具体页面输出为 `redirectEdges`（图投影为 `redirectsTo`），动态/外部/条件目标保持 unresolved；页面与共享布局中的静态 `next/link` `<Link href="/...">`、`<a href="/...">` 与字面量 `redirect("/...")` 归属其声明者并从共享布局投影至所有被包裹屏幕，动态链接保持 opaque/unresolved（#436）。本译文尚未同步。
> 2026-12-21：英文版新增 `executedDocument.determinism` 附加证据（`schemaVersion`、`fixedNow`、`seed`、`locale`、`timezone`、`clockReads`、`randomReads`），供可选 Chrome 参考捕获比对校验确定性输入一致并在旧版未播种参考上区分依赖时钟或随机数的行（#998）。本译文尚未同步。
> 2026-12-21：英文版扩展了 `rules/component-state.json` 规则模式说明：`parts` 除单个导出名外还支持别名数组（如 `Dialog`/`DialogContent`）与本地重命名导入，新增嵌套布尔 `subRoot`（`subDefaultOpenProp`）、选中值门控（`valueProp`/`defaultValueProp`/`itemValueProp`/`itemValueAutoGenerated`/`itemScopedRoles`/`item` 角色）以及宿主元素保留标志（`rootRendersElement`/`itemRendersElement`）；同时列出 AlertDialog、DropdownMenu、Popover、Tooltip、HoverCard、ContextMenu、Menubar、NavigationMenu、Tabs 的独立包与 `radix-ui` 伞包规则，并说明 Select/Toast 暂缓的原因（#1027）。本译文尚未同步。
> 2026-12-21：英文版更新了生成状态预算与截断诊断规则：声明状态优先（不占预算），其次是独立保留上限（128）的测量有限域控件，最后是按组件规模受限扩展（基线 768、每组件 16、硬上限 1,536）且按组件公平轮询分配的普通模拟变体；发生截断时在 `source-inputs.json` 中输出顶层 `diagnostics`（含 `omitted` 与计数）并在查看器状态选择器中提示（#668）。本译文尚未同步。
> 2026-12-21：英文版进一步完善了 “Session reads” 规则：明确了 `Storage.getItem` 经精确 `const` 副本进入平台 `JSON.parse`（含空值条件分支与 `const` 副本）以及经精确 `const` 副本传入 `Storage.setItem` 的 `JSON.stringify`（保留首参收窄类型）、`User | null` 等结构化联合读取证明、与读取顺序无关的证明聚合（未证明的存在性读取不掩盖一致的已证明读取形态，冲突的写入或读取证明保持不透明），并禁止任意包装调用、对象字面量、`!== null` 比较、活动 reviver、用户态 `JSON` 遮蔽和基础 `string | null` 标注生成证明（#1562）。本译文尚未同步。
> 2026-12-20：英文版新增滚动指示器模型：`scrollbarWidth`/`scrollbarColor`/`scrollbarGutter` 三个属性、`scrollbarColor` 值 kind、输入状态的 `environment.scrollbar` 事实与滚动指示器平台映射小节，并更新了测量桥中的 `classic-scrollbars` 规则（#1585）。本译文尚未同步。
> 2026-12-20: 英文版新增了 `outline` union 样式概念：`outlineStyle`/`outlineWidth`/`outlineColor`/`outlineOffset` 四个属性的词汇表行、`outline` 简写分解与 `auto` 解析规则、纯绘制分类以及各平台映射表（#1584）。本译文尚未同步。
> 2026-12-20：英文版新增矢量绘制 union 样式概念：SVG 2 §13 的 `fillPaint`/`strokePaint`/`fillOpacity`/`strokeOpacity`/`strokeWidth`/`strokeLineCap`/`strokeLineJoin`/`strokeMiterlimit`/`strokeDashArray`/`strokeDashOffset` 十个模型属性、`dashPattern` 值结构、呈现属性与样式表胜出者在同一级联中相遇的规则（SVG 2 §6.6）、`currentcolor` 的继承解析、`url()` 绘制服务器与 `context-fill`/`context-stroke` 的 unresolved 处理，以及各平台映射表（#1579）。本译文尚未同步。
> 2026-12-22：英文版新增单值矢量样式：填充规则（`fillRule`、`clipFillRule`）、渐变色标、`textAnchor`、`paintOrder`、`edgeRendering`、`strokeScaling`、`textFillColor`、`glyphSmoothing`、两个基线属性、`maskChannel`、颜色空间与滤镜颜色、`shape*` 图形坐标、`transformReferenceBox` 和 `pathTrim*` 的允许值与含义，以及 GPUI 无法绘制的值。本译文尚未同步。
> 2026-12-22：英文版新增共享布局应用的文本规则（`textMask`、软连字符与 `hyphenationCharacter`、`lineBreakStrictness`、`keep-all`、`break-spaces`、`leadingDistribution`、`lineSpacing`、`paragraphSpacing`、`textBoxTrim`），以及 GPUI 避让字形墨迹的下划线、装饰线内缩和着重号绘制的说明。本译文尚未同步。
> 2026-12-22：英文版在 `wrap` 行新增 `balance` 与 `balance-reverse`，并说明 `containment`、`contentVisibility`、`textJustify` 目前只对部分取值应用布局。本译文尚未同步。
> 2026-12-22：英文版新增 130 个单值样式：圆角形状、间隙分隔线、透视与 3D、竖排与注音、分段、包含、混合模式、图像、文字描边与连字符、断行、字体合成、着重号，以及原生专用属性（高度、材质、着色、符号、控件颜色）的允许值与含义；并说明共享布局尚未应用的样式按未验证处理的规则。本译文尚未同步。
> 2026-12-23：英文版新增控件外观 `gtk`（GTK 默认主题）、把长度取整到整点的 `lengthExpression` `round` 节点、在可增长列之间分配剩余宽度的 `tableLayout: grow`，以及外观数值 `unit`、`later` 和 `kept` 列。本译文尚未同步。
> 2026-12-20：英文版新增 `inlineTruncation`（CSS `text-overflow` 的行内溢出截断）模型属性、CSS 映射规则和省略号共享布局输出说明（#1582）。本译文尚未同步。
> 2026-12-20：英文版新增 document ancestry proof 合约、version-1 build element mapping intake artifact、expansion-only `omittedComponentAncestors` 证据，以及缺失、过期、歧义、动态或 settled-only 证据保持保守边界的规则（#1035）。本译文尚未同步。
> 2026-12-20：英文版新增 shadow host 边界证据规则：版本化 `shadowRoot` 记录 shadow tree、slot 分配、嵌套根、闭合/截断省略和 scoped stylesheet 顺序；缺少 slot/stylesheet 列表是证据不完整，未证明的 shadow host 保持 unverified/unknown 而不是空叶子（#1350）。本译文尚未同步。
> 2026-12-20：英文版为观测重定向规则补充了 fail-closed 条款：只要状态集中任一状态播种了没有值形态证明的键（既不是声明 fixture，也没有编译器形态证明——`sessionWrites` 写入形态、`consumerShapeProof` 读取证明或 schema 证明的 typed mock——例如 `runtime-observed` 不透明字符串），即使所有状态都稳定在同一目标也不记录边。报告以 `state-input-unproven: <state>: <key> has no proven value shape` 失败关闭，相关状态条目携带 `unprovenInputs`（#1015）。本译文尚未同步。
> 2026-12-19：英文版记录两项决定。(1) 观察到的导航只有在该路由确定性状态集（默认状态与所有适用的 `mock:` 状态）下的执行全部到达同一具体目标路由时，才成为 `evidence: "observed-all-states"` 的重定向边；状态不一致或任一状态在稳定前失败时不记录边，按状态分别报告（#1015）。实现细节已加入英文版：仅当默认状态执行因离开请求路由而失败时才进行证明，最多为默认执行加三个 mock 状态执行，每次执行都受相同的超时与内存上限约束；更大的状态集无法证明；只绑定 slot 或表达式的状态无法执行并阻止证明；只有一个可运行状态亦不能证明边。(2) 服务器数据始终是模拟状态：响应体形状已证明（与观察到的 method 和 URL 匹配的类型事实，或对 GraphQL 请求而言，所观察 operation 文档能通过验证的项目内唯一 GraphQL schema（introspection 结果或 SDL））的待处理请求，无论 method 与来源，默认获得带 `mock:` 来源的确定性模拟响应；形状无法证明的请求以 `response-shape-unproven` 原因保持待处理并报告为未解析；Fetch 标准网络错误（“后端不可达”）只是用户显式选择的可选状态，绝非默认（#1552）。本译文尚未同步。
> 2026-12-19：英文版新增 `tableLayout`/`borderSpacing` 模型属性与 `borderSpacing` 复合值，并新增 fixed table layout 只读取类型化值的规则（#1565）。本译文尚未同步。
> 2026-12-19：英文版新增一等模型值 `lengthExpression`：CSS Values and Units Level 4 §10 数学函数 `calc()`/`min()`/`max()`/`clamp()`（任意嵌套）经类型检查后表示为类型化表达式树（叶子为 `dimension`/`number`，运算符为 `sum`/`negate`/`product`/`invert`/`min`/`max`/`clamp`），在 `var()` 替换后由编译后 CSS 构建，下游永不重新解析文本；布局按属性的百分比基（CSS2 §10.1、§10.3.7、§10.5——绝对定位盒相对其包含块的 padding box）连同视口、字体度量与容器查询基求值；规范无法求值的输入（不支持的单位、`calc(10px + 5)` 或 `calc(1px * 1px)` 等类型不匹配、`attr()`、除以零）保持带精确原因的 unresolved；布局中不再有任何样式文本解析，`table-layout: fixed` 与 `border-spacing` 的布局行为随之移除，胜出声明作为受跟踪缺口保留在 `unmodeledStyle` 中（#1565）。本译文尚未同步。
> 2026-12-20：英文版新增文本装饰颜色、线型、粗细、下划线偏移、下划线位置和 skip-ink 的模型属性、CSS 简写/长写映射、继承规则以及 paint-only 布局读取规则（#1580）。本译文尚未同步。

> 2026-12-23：英文版新增动画 `composition` 的 `intersect` 值与样式属性 `decorationArea`。本译文尚未同步。

> 2026-12-24：英文版新增样式属性 `shrinkOrder`。本译文尚未同步。

> 2026-12-24：英文版的 `fontExtentPadding` 说明更新为按屏幕像素向外取整。本译文尚未同步。

> 2026-12-24：英文版新增 `fontLeading` 的 `below` 值与长度值、`tabStops` 的全部对齐方式、`invisibleCharacterMarks` 的空格标记，以及 `edgeAntialiasing` 的取整方向，以及 SF Symbols 的宽度与 multicolor 颜色规则。本译文尚未同步。
> 2026-12-24：英文版新增条件 `item:has:…`（格内控件所带的数）、值 `item:depth`（随该数变化的长度）、`styled:…`（应用自己给出的样式）以及 `hands` 的位置 `before-chosen`。本译文尚未同步。

> 2026-12-24：英文版新增 `hands` 条目的条件（`if`）。本译文尚未同步。

> 2026-12-24：英文版新增 `fontLeading` 的 `below` 值与 `edgeAntialiasing` 的取整方向。本译文尚未同步。
> 2026-12-19：英文版新增规则：`:has()` 相对选择器在展开后的具体渲染树中求值；除后代默认与前置 child 外，前置 next-sibling/subsequent-sibling（包括其后的相对复杂选择器链）也得到支持，开放兄弟位置、opaque 属性和未证明 class 证据保持不确定（#1586）。本译文尚未同步。
> 2026-12-19：英文版新增规则：字体整形输入（`font-feature-settings`、`font-kerning`、`font-variant-*` 长写与简写、`font-variation-settings`、`font-optical-sizing`、`font-width`/`font-stretch`）按 CSS Fonts 4 §6–7 的两个并集概念 `fontFeatures`/`fontVariationAxes` 模型属性逐元素合成（#1583）。特性映射遵循 §7.2 优先级顺序（非零 `letter-spacing` 关闭连字，低级设置最后应用）；轴映射依次为 `font-weight`→`wght`（font-matching）、斜体→`ital`、`font-optical-sizing: auto`→按计算字体大小的 `opsz`（optical-sizing）、显式 `font-variation-settings`（explicit）最后应用。两个模型属性均可继承；无法解析的输入以精确原因和部分映射 refinement 保持 unresolved。归档测量器以解析后的特性与轴整形（`wght` 按 §7.4 钳制，未知轴与浏览器一致地忽略），并更新了针对无特性回退的守卫依据。本译文尚未同步。
> 2026-12-19：英文版补充规则：容器查询与容器查询单位按未缩放 CSS 像素求值——单位基准与布局证明的查询宽度为缩放空间内容盒除以查询容器的有效 zoom，消费元素的有效 zoom 在其 used length 生成时恰好应用一次（#1575）。本译文尚未同步。
> 2026-12-19：英文版补充说明：执行报告中的画布 laid-out size 使用缩放后坐标，而展开后的画布回退属性携带供原生 zoom 使用的未缩放 CSS 长度（#1575）。此译文尚未反映该更新。
> 2026-12-19：英文版新增 `zoom` 模型属性、used-length effective-zoom 规则、百分比·`normal`·0 的计算规则、替代元素尺寸以及 CSSOM 测量读取规则（#1575）。本译文尚未同步。
> 2026-12-19：英文版更新 “Session reads” 规则：任何方法与来源的挂起请求，只要响应体形状得到证明（编译器类型化 fetch 事实与观测到的方法和 URL 匹配，或 GraphQL 请求的操作文档通过项目中唯一模式的验证），默认获得确定性 mock 响应，`mock:` 来源命名形状证明；形状未证明的请求以 `response-shape-unproven` 原因保持挂起并报告为未解决（#1552）。本译文尚未同步。
> 2026-12-19：英文版更新了解析期声明丢弃规则：值按规范机器可读值定义文法验证，被封闭文法拒绝的值在解析期无效并如浏览器一般丢弃（CSS Values 4）；文法数据或匹配器无法闭合的形式、含厂商前缀标识符的值、以及规范允许用户代理识别的遗留别名等引擎接受的形式永不构成无效证明，保留在级联中；丢弃不再静默——每个被丢弃的声明都记录为 `invalid-css-declaration` 诊断，指明属性、值文本与源位置，并由各提取路径带入模型 `diagnostics`（#1561）。本译文尚未同步。
> 2026-12-19：英文版新增规则：框架路由清单通过项目根 `tsconfig.json` 打开项目安装的官方 TypeScript 编译器程序，只扫描该程序选择的 TypeScript 源文件；只有 checker 将键表达式的类型证明为单个字符串字面量时才接受该键；不可用 tsconfig/TypeScript 或程序检查失败记录为 `compiler-oracle-unavailable` 诊断（#1562）。本译文尚未同步。
> 2026-12-19：英文版新增规则：可证明从未绘制的 Canvas 2D 位图（无调用、仅 `clearRect`/状态/变换，或仅 clipping）作为透明的 `recorded` frame 保留；`transferControlToOffscreen`、unsupported context request、未知像素 read/export、未证明的 path hit-test 分别保留精确的 `frameUnavailable` 原因，并新增 `data-dui-canvas-frame-unavailable`；渲染器将空 frame 绘成透明画布盒（#1571）。本译文尚未同步。
> 2026-12-19：英文版更新规则：CSS Animations 1 §4.1 下无匹配 `@keyframes` 规则的动画在级联完整时不存在、不覆盖任何值；简写/长写竞争按所有计时通道赋值枚举取并集；相同值的厂商前缀重复项按任一胜出者等价解析；CSS Lists 3 下 outside 图像标记在图像为已证明的本地资源且固有尺寸不超过首行高度时不可改变所读几何而解除防护（#1549）。本译文尚未同步。
> 2026-12-19：英文版在尺寸属性词表中新增 `max-content`/`min-content` 固有尺寸约束关键字，并在 GPUI 映射表中补充对应的 Taffy `max_content`/`min_content` 维度（#1561）。本译文尚未同步。
> 2026-12-19：英文版更新 “Session reads” 规则并新增顶层 `sessionWrites`：编译器证明的 `Storage.setItem` 写入形状（值经平台 `JSON.stringify` 直接序列化且类型可表示）与读取侧 `consumerShapeProof`（`typeGuard`、`annotatedBinding` 等）证明，现在使相应键的种子为该形状的规范化 JSON 确定性 mock，`mock:` 来源命名证明位置；写入形状优先于读取形状，无证明的键保持确定性不透明字符串，未通过应用自身运行时检查的种子保持失败并附原因，绝不猜测（#1562）。本译文尚未同步。
> 2026-12-19：英文版新增规则：browserless 运行时按 HTML Standard §3.2.7 实现 `innerText`/`outerText` setter——每个 LF/CR/CRLF 产生一个 `br`、`innerText` 替换全部子节点、`outerText` 替换元素本身并双向合并相邻文本节点、无父元素时抛出 `NoModificationAllowedError`；getter 仅在事实可证明时作答（无子节点的元素、不在文档中的元素、或经布局反馈证明无盒的元素返回后代文本内容，即规范答案而非 `textContent` 替身），其余读取记为带 `rendered-text-unproven` 原因的 unknown 测量读取并计入 `nonFiniteAnswers`；对标准 WebIDL 接口定义而运行时缺失的可读写访问器的赋值（只读访问器不探测：其写入在参考浏览器中从不生效，且运行时内其值由平台实现自身建立，拦截会破坏实现并报告并非应用写入产生的证据），按 `rules/webidl-accessors.v1.json`（由 `scripts/generate-webidl-accessors.mts` 从固定版本与完整性、MIT 许可的 `@webref/idl` 数据包生成）记录为 `missingBrowserApis` 的 `Interface.member` 条目（#1557）。本译文尚未同步。
> 2026-12-19：英文版新增 HTML popover 运行时与观察事实规则：browserless worker 实现标准 popover 方法、反射、按钮/输入激活、auto/hint/manual 栈、toggle 事件、移除步骤、焦点恢复与 `:popover-open` 匹配；执行结果以 `data-dui-popover-open` 决定级联，静态已证明的 popover 为关闭，未知证据保持 unresolved，并加入标准 popover UA 规则（#1556）。本译文尚未同步。
> 2026-12-19：英文版更新 “Session reads” 规则：同源重定向恢复在没有匹配的显式 fixture 时，可使用静态派生或运行时观测到的 absent Web Storage 键作为有界种子，并在成功证据中记录种子来源、逐键来源和运行轮次（#1550）。本译文尚未同步。
> 2026-12-19：英文版新增静态文档 additive runtime structure 证明规则：直接创建的 additive 文档结构可由最近的 shipped ancestor 所有，生成的包装元素可包含 shipped 元素，同文档片段链接与带文本按钮可按严格形状保留；同时按 DOM mutation-record 批次语义修正移动子树计数，且跨 task 随 shipped 子树移动的已见证 generated descendant 不重复计为新增，隐藏在 detached subtree 中的变更仍为 unproven（#1551）。本译文尚未同步。
> 2026-12-19：英文版新增规则：worker 按 CSS Font Loading Module Level 3 实现 `FontFace`/`document.fonts`——构造器语法解析、二进制源解析、`url()` 源经运行时远程资源通道（CORS 字体模式）读取、失败以 `NetworkError` 拒绝；执行证据记录 `fontFaces`，扩展将其转换为 `documentStyle.fontFaces` 条目，字节经哈希复核后按与样式表字体相同的路径测量，不可读的字节保持带原因的 unknown（#1543）。本译文尚未同步。
> 2026-12-19：英文版新增容器查询宽度条件的 expand→layout 有界不动点、经布局证明的 content-box inline size 输入，以及测量读取守卫按未决规则收窄的规则（#1519）。本译文尚未同步。
> 2026-12-19：英文版新增规则：未决 unmodeled 声明在 `unresolvedStyle` 中携带 additive `cssProperty` 证据，layout-read 防护对未决胜出者同样应用属性效果表中的 paint-only、`scrollContainerOnly` 与 `layoutDependsOn` 判定（#1519）。本译文尚未同步。
> 2026-12-19：英文版新增与连接状态无关的 `img` 源写入令牌化执行生命周期、`srcset` 候选选择、detached image evidence、`decode()` 与 WebP 固有尺寸规则（#1540）。本译文尚未同步。
> 2026-12-19：英文版新增规则：远程字体获取是按 CSS Fonts font fetching requirements 的 CORS 模式请求，在 `Origin` 头中携带固定合成文档源 `https://dui.local`；样式表保持 no-cors；缓存按两种模式分别键控；provenance 新增 `requestOrigin` 字段（#1539）。本译文尚未同步。
> 2026-12-19：英文版新增规则：静态 HTML 提取通过有界远程读取获取文档声明的远程字体样式表与字体文件，将已证明的字节具体化到 `FontSource::External` 的内容寻址字段，并且执行路径也会读取内联与同源样式表中的 `@font-face` 源（#1539）。本译文尚未同步。
> 2026-12-19：英文版新增动画声明的替换值暴露及按关键帧效果与结束状态划分 layout-read 防护范围的规则（#1526）。本译文尚未同步。
> 2026-12-19：英文版新增 `textIndent`、`lineBreakStrategy`（`greedy`/`balance`/`pretty`）与 `fieldSizing`（`fixed`/`content`）三个模型属性：`text-wrap` 简写现在级联展开为已建模的 longhand 属性，`balance`/`pretty` 换行策略、首行缩进与表单控件内容尺寸在共享布局中实现；无法测量的子集保持 unresolved 而不是静默回退为 greedy（#1523）。本译文尚未同步。
> 2026-12-19：英文版新增按规范不影响布局的未建模声明解除 layout-read 防护的规则（仅绘制、初始字面量值、display 适用范围、继承的非初始值保护）（#1522）。本译文尚未同步。
> 2026-12-19：英文版样式属性表新增 `maxLines`（CSS Overflow 4 `max-lines`，行数限制容器）与可继承的 `blockEllipsis`（`ellipsis`/`no-ellipsis`）两行（#1520）。本译文尚未同步该表。
> 2026-12-18：英文版新增容器查询长度单位 `cqw`/`cqh`/`cqi`/`cqb`/`cqmin`/`cqmax` 与 `containerType` 属性；布局中每个单位按轴对最近的可接受尺寸查询的祖先查询容器的 content box 解析，无合格容器时使用 small-viewport 回退（#1511）。本译文尚未同步。
> 2026-12-18：英文版新增规则：CSS border-width 关键字 `thin`/`medium`/`thick` 分别计算为 1/3/5px；当该边的 border-style 为 `none`/`hidden` 时计算宽度为 0，样式不确定时宽度保持 unresolved（#1510）。本译文尚未同步。
> 2026-12-18：英文版新增说明：内联 `style` 声明列表和运行时 style 对象中的 `background`/`background-*` 值使用与构建后样式表相同的有界 layered-fill 合成（#1509）。本译文尚未同步。
> 2026-12-18：英文版 `wordBreak` 关键字新增已弃用的 `break-word`，效果等同于 `normal` 加 `overflow-wrap: anywhere`（CSS Text 3 §5.2）。本译文尚未同步。
> 2026-12-18：英文版新增规则：`lab()`/`lch()` 颜色按 CSS Color 4 转换公式转为模型的 sRGB 值（#1498）。本译文尚未同步。
> 2026-12-18：英文版新增决定：模型样式词汇是各平台屏幕可见概念的并集，而非共同子集；模型尚无法表达的胜出声明保留在 `unmodeledStyle` 中作为受跟踪的缺口，不会按原文直接应用（#1491）。本译文尚未同步。
> 2026-12-11：英文版将 browserless 执行内存上限改为在固定 checkpoint 强制 GC 后测量的 V8 heap+external 字节，并保留更大的 RSS 安全上限（#1023）。本译文尚未同步。
> 2026-12-11：英文版新增规则说明：unresolved position/inset 不得当作初始值 `static`/`auto` 已证明；scheme 未证明时以 normal-flow 近似标明，scheme 已证明但 inset unresolved 时以 proven-scheme 近似标明，并记录 geometry exclusion reason（#1017）。本译文尚未同步。
> 也未同步虚拟 MessageChannel/window postMessage 任务、确定性 requestIdleCallback、scheduler.postTask/TaskController 优先级与中止，以及缺失参考浏览器全局 API 的 missingBrowserApis 执行证据规则（#1002）。
> 2026-12-11：英文版新增 component-state 规则的通用化说明（角色·状态·mounted-always override·modal 门控以 rule-pack 数据描述）、两条 radix dialog 规则，以及 presence 未证明的 package boundary 不得绘制为实心内容的规则（#994）。本译文尚未同步。
> 2026-12-10：英文版新增 HTML tokenizer html5lib 校验、SVG/MathML 属性大小写调整以及 HTML tree-construction 支持子集与 `incomplete-document` 规则的说明（#879/#1013）。本译文尚未同步。
> 也未同步“每个轴都有确定 inset 的 absolute/fixed 盒只依赖其包含块和自身子树”的布局读取证明规则（#958）。
> 也未同步 Chromium 双重 font-size 状态、`fontSizeEvidence`、输入状态 `environment.fontMinimums` 及对应读取器功能协商规则（#957）。
> 也未同步以下规则：在派发自动滚动扫描的 scroll 事件期间调度的任务及其后续调度的任务，其截止时刻不作为时间状态提供，只将其变更保留为 `time-dependent`（#1481）。
> 也未同步以下说明：`executedDocument.remoteResources` 的 `icon` 类型仅在 #1484 之前写入的模型中有效，执行器不再请求图标链接（#1484）。
> 也未同步以下规则：`link`、`a`、`area` 的 `relList.supports()` 按参考引擎（Chrome 158 headless）实测的支持令牌回答；运行时添加的 `preload`、`modulepreload`、`prefetch` 链接若指向已服务构建中的普通文件则触发 `load`，其他目标不触发事件并记录为待定请求（#1488）。
> 也未同步 element-attached（inline）样式的层叠优先级的说明（#957）。
> 也未同步 `captionSide`、`verticalAlign`、`overflowWrap` 词汇，以及 `display: contents` 子盒提升、原子 inline 内窄范围 float 提取和 emergency wrapping 边界说明（#957）。
> 也未同步在派发视口 scroll 事件期间请求的 animation-frame 回调属于同一次渲染更新、不计为时间状态的规则（#957）。
> 也未同步把声明的路由重定向记录为顶层 `redirectEdges`（`RedirectEdge` reader feature）而非屏幕、`stacks.toml` `[stack.route_records]` 数据、纯链解析（`resolve_redirect`）以及只接受在目标路由稳定的执行证明的规则（#915）。
> 也未同步 `@container` 尺寸查询的结构化证据与逐元素求值、`scale`/`rotate` 独立属性合成、SVG transform 呈现属性的无单位语法和 document-root 已证明继承种子。
> 也未同步 CSS multi-column（`columns`、`column-count`、`column-width`、`column-fill`、`column-span`、`break-inside`）模型以及已证明 whole-box 平衡布局规则。
> 也未同步 `--screen` 屏幕寻址展开以及 viewer/card 执行传递共享路由屏幕 concrete route 的规则。
> 也未同步 never-settled 执行报告中 `settled` 的 quiet-settle 含义、`completedWithoutFatalError` 字段，以及所有 virtual timer/animation-frame mutation 的 time-dependent/unverified 规则。

> 2026-12-10：英文版新增 HTML `align` 提示的 `-webkit-left`/`-webkit-center`/`-webkit-right` 块级后代对齐模型说明（#937）。本译文尚未同步。
> 也未同步执行器在 drain 入口、每个 timer/animation-frame 回调之后、viewport 滚动位置之间以及 snapshot/serialization 前都等待 host task boundary 的单一 event-loop 规则。
> 也未同步元素附属 declaration 的可选 `important` 布尔值、inline `!important` 的层叠顺序，以及 unreadable stylesheet 规则（#934）。
> 也未同步执行器在每个应用程序任务之后观察完整 microtask checkpoint、再选择下一个 virtual timer 的 event-loop 顺序规则。
> 也未同步执行时间状态规则（`executedDocument.time`、`time:` 来源、最多 8 个状态、settle 后 10000 ms 范围、zero-delay continuation 归属，以及 `--execute-time-ms` 和 viewer `time` 选择）。
>
> 2026-12-25：英文版新增规则：默认以一个时刻显示已执行的页面（所有工作结束时为最后一次变化之后，否则为稳定时），并新增诊断 `shown-before-the-end` 与 `--execute-time-ms combined`。本译文尚未同步。
> 2026-12-25：英文版新增 `--execute-time-ms settle`（无需知道时间即可选择已稳定的状态）。本译文尚未同步。
> 2026-12-25：英文版新增规则：若仅剩时间上限之后的工作，且页面此后静止的时间长于此前任意两次变化的间隔，则以最后一次变化之后的时刻显示。本译文尚未同步。
> 也未同步 `clipShape` 剪辑形状 union 样式概念（`clip-path` 基本形状与遗留 `clip`）、其值结构说明与各平台映射表（#1566）。
> 也未同步 `replacedContentFit`/`replacedContentPosition` 替换内容适配与位置 union 样式概念（CSS `object-fit`/`object-position`）、`position` 值结构说明与各平台映射表（#1581）。
> ⚠️ 本译文可能已过时，请以[英文原文](../en/source-model.md)为准。
> 也未同步 browserless worker 的 V8 battery-saver 模式及大 jsdom 应用在机器负载下 CPU 预算消耗的测量策略说明（#975）。
> 2026-12-09：英文版新增静态远程样式表证据说明（#969）。本译文尚未同步。
> 2026-12-24：英文版更新了 `listMarkerSize` 的位置说明和 `textBackgroundJoin` 对行尾空格的说明。本译文尚未同步。
> 2026-12-24：英文版新增 `fontMetricsRounding` 和 `glyphAdvanceRounding: whole`，并更新了 `tabStops`、`caretAspectRatio`、`textBackgroundHeight` 的说明。本译文尚未同步。
> 2026-12-24：英文版新增 `glyphPlacement: free`、`glyphPlacement: row-under` 和 `flexShareRounding`。本译文尚未同步。
> 2026-12-25：英文版修改了规则：项目中有多个 GraphQL 模式时，只要它们给出相同的响应形状即可接受。本译文尚未同步。
> 2026-12-25：英文版在 `lengthExpression` 的说明中新增常量 `infinity`、`-infinity`、`NaN`、`pi`、`e` 以及结果的上限。本译文尚未同步。
> 也未同步执行路径将无 `Content-Type`、空 `Content-Type` 或 `application/x-unknown-content-type` 的远程样式表与远程 `@import` 保持为未知样式表的规则（#993）。
> 也未同步样式表与内联 `style` declaration list 在 parse time 按 Chromium support baseline 丢弃未知非 custom property 名称的规则（#956）。
> 也未同步 CSS `env()` 在展开捕获环境中的长度求值、safe-area inset 的 `0px` 矩形视口规则、fallback/invalid 规则以及声明级 `provenance: "environment"`（#955）。
> 也未同步 runtime storage/cookie read 观察值播种、三轮上限、哈希路由行为证据以及 `execution-routing-unresolved` 规则。
> 也未同步顶层 `fetchReads` 编译器事实、先观察执行请求再生成类型化响应，以及未类型化请求保持 pending/unresolved 的规则。
> 也未同步顶层 `sessionReads` 编译器/语法事实、类型化会话 mock 来源，以及行为式认证会话重试规则。
> 也未同步 `builtCssCascade.keyframes`、关键帧 `propertiesUnknown` 、媒体查询布尔形式 `booleanFeatures` 以及 `builtCssCascade.unknownSheets` 的 additive schema 规则。
> 也未同步执行后表单控件 IDL 状态（`data-dui-control-*`、`markup`/`property` 来源）及其对 `:checked`、`:indeterminate`、`:placeholder-shown` 和 Chrome 审计的规则。
> 也未同步远程样式表和字体输入（`executedDocument.remoteResources`、`environment.remoteResources`、`remote-resource-unavailable` 诊断、远程 `@import` 解析、未执行的 `onload`/`onerror` 属性规则、`$DUI_REMOTE_CACHE` 与 `--offline`、未加引号的 `url(…)` 按单个 url 记号解析、跨样式表边界的解析错误使相关样式表成为未知样式表（`css-parse:`），#935）。
> 也未同步运行时公共远程资源输入与来源规则（#984：新的 `remoteResources` kind、请求合格性、`bodyBase64`、CORS/不透明/图片类型规则、最多三轮、最终执行未读取的回退响应不进入模型，以及默认 `img` credentials 解释）。
> 也未同步已执行 `img` 通过 `data-dui-image-path` 从 `executedDocument.servedRoot` 读取字节的规则、GIF/WebP 固有尺寸，以及 render-web 不把固有尺寸写成 `width`/`height` 属性的规则。

> 也未同步屏幕级 `documentStyle.styleEvidence`、缺失样式证据的 userAgent unresolved 降级，以及初始不可读样式表的 incomplete 标记规则。
> 也未同步按样式表逐个判断的 readableStylesheets/cascadeFile 精确匹配，以及缺失已读样式表时 author winner、继承值和 user-agent 值一起降为 `style evidence missing` 的规则。
> 也未同步 SvelteKit 生成路由清单与 Angular 可执行路由配置的框架路由清单提取、`svelte` 文件语言值，以及这些组件暂时保持占位符的说明。
> 也未同步静态提取中的 served content type/compat mode 样式表拒绝、无规则样式表的 `cascadeFile` 表示，以及初始 unreadable sheet 的 positioned `unknownSheets` 模型。
> 也未同步不完整 HTML 文档（`incomplete-document`）、未证明首访脚本（`unproven-script`）以及类属性缺失非内联样式规则时降为 `style evidence missing` 的规则。
> 也未同步执行器按 `rules/served-content-types.v1.json` 内容类型与文档模式拒绝非 CSS 样式表（`stylesheet-load-failed`）以及由 `cascadeFile` 证明的样式表表示规则。
> 也未同步文档级屏幕（`<page>.html#document`）的文档根执行证明与 `settledUrl` 路由/哈希重定向守卫规则。
> 也未同步基于 `--seed` 确定性 PRNG 的 `crypto.getRandomValues()`/`crypto.randomUUID()`，以及入口挂载证明对 `settledUrl` 匹配和逐元素 `parentInitialMarkupReplaced` 的要求。
> 也未同步无浏览器执行环境中仅记录不光栅化的 `CanvasRenderingContext2D`/`OffscreenCanvas` 2D 上下文、不支持上下文类型（如 `webgl`）返回 `null` 并记录、确定性/未解析 `measureText`、透明 `getImageData` 与确定性空 `toDataURL`/`toBlob`，以及每个 `<canvas>` 报告为 `unrenderable (canvas drawing not rasterized)` 并附带布局尺寸的规则。
> 也未同步布局桥按节点身份（`measurementReads.lookups` 中的读取时/稳定 xpath）而非读取时 xpath 回答测量读取的规则及其不动点条件。
> 也未同步近似渲染器将 `unrenderable` 画布绘制为其自身盒尺寸的带标签占位符的规则。
> 也未同步非 sRGB 插值空间中已证明颜色的 `StyleValue::Color.css` 精确 CSS computed-value 序列化及 sRGB fallback 规则。
> 也未同步样式表 load/error 内容属性处理器执行、字体 `screenEvidence` 屏幕适用性证据及未知字体依赖文本保持未解析的规则。
[English](../en/source-model.md) | 简体中文 | [한국어](../ko/source-model.md)

> 本文是[英文原文](../en/source-model.md)的简体中文翻译；也未同步分层背景填充 `fillLayers` 和有界纯表达式 `function`/`call`/`builtin`，以及静态资源 `staticAsset`、文件后盾状态和渲染作用域对象字面量。如有出入，以英文为准，以及 `@de-novo/canvas` 2D 相机适配规则；也未同步一次性静态 JSON 读取的 settled firstVisit 数据、静态 meta 证据、`number.toFixed` 与纯函数标量 invoke 结果；也未同步资源元素 load/error Promise 链经回调 prop/ref 触发父级 setState 的受控 settled firstVisit 证明。 也未同步已安装包 JavaScript 模块解析、选择性再导出跟随、通用 createElement/jsx 元素构造与包组件有界展开。也未同步静态 HTML 文档脚本执行与免 boot-data 分类。

> 注意：本文档尚未同步英文版关于 `dui expand --execute`、无浏览器执行沙箱契约、执行来源置信标签和 `execution-failed` 回退标记的最新增补；也尚未同步英文版关于生产字体资源提取、远程字体物化、许可证证据、文档根字体类、静态 HTML 适配器与本地图片资源的最新增补，也尚未同步 v1 追加的 15 个样式属性、`sp`、`tracks`、`transforms`、`layer`、元素 `role`、`motion` 与读取器能力协商，以及规则化默认运行时输入状态；也未同步内置 CSS 级联候选表与声明级候选引用与逐实例级联决策；也未同步文档根字体大小证明、展开后的 `rootFontSize`、展开后的 `documentStyle.colorScheme` 与 `colorScheme` 样式属性；也未同步类型派生 mock 输入状态与展开后的 `mockValues` 证据、展开后的元素 `classEvidence` 三态类证据与调用方类来源，以及注册表安装包的静态数据/版本化渲染委托规则、版本化注册表类辅助函数求值、项目本地类辅助函数组合与 `extendTailwindMerge` 主题提取以及 SVG/运行时布局规则；也未同步视口媒体查询/尺寸宿主读取、展开后的 `viewportValues` 证据与外部存储首访快照；也未同步 zustand 版本化首访证明、每屏幕确定性组合 mock 状态与 declared > default > mock 优先级；也未同步元素测量运行时值的有限域可控制状态、首渲染测量默认值与 measured 来源标记；也未同步结构化 null/undefined 比较与模块级首访函数求值；也未同步 `justifyItems`、`justifySelf`、`alignSelf`、`alignContent`、schema evolution 规则和跨平台映射；也未同步展开 placeholder 的可选 `subject` 短标签与方案感知占位符绘制策略；也未同步视口长度在展开视口中的精确求值与声明级 `provenance: "viewport"` 证据；也未同步内置 CSS `@property` 注册表与简单 `box-shadow` 列表规范化；也未同步有界局部 mutation `program` 语句表达式；也未同步有界正则 `regexTest` 与 `appearance` 样式属性；也未同步 Base UI Dialog 的版本化组件状态规则；也未同步首访级联证明、兄弟组合器、autofocus 焦点证明、`font` 简写 CSS-wide 关键字分解以及继承文本值解析；也未同步多项目数组 mock 中逐项区分值的规则；也未同步内置 CSS 伪元素主体候选排除与版本化 Chromium `@supports` 基线求值和表单控件 `appearance` 的平台映射，也未同步未解析文本承载位置的平台中立规则和首访语言/外部资源可用性环境事实。也未同步展开后的 `executedDocument`（已执行文档 URL 与执行器所服务的构建输出根）及渲染器按该记录解析同源 `<link>` href 的规则；也未同步 CSS-wide 关键字在模型映射前的通用解析（`initial`/`inherit`/`unset`/`revert`/`revert-layer`）及按值类别命名的精确未解析原因。

> 也未同步 React Router 对象路由的免浏览器执行发现、真实 leaf 组件与附加 `layoutChain` 证据、`dui expand` 对 `layoutChain` 的布局组合与 `--execute` 归属证明、懒加载路由跟随与 unresolved 路由占位符语义。

> 也未同步 `--execute` 的 4 轮 dui-layout 测量桥、未知测量 `NaN`/unresolved 证据与执行轮次证据。
> 也未同步布局读取污染规则：执行在 settle 前把非有限布局答案（`NaN`）交给应用代码时，`measurementReads.nonFiniteAnswers` 计数，整个屏幕标为 `unverified (layout-read-unknown)`，保留观察到的样式照常绘制并加整屏标记，审计与几何比较排除该屏幕的所有行，另计 `unverifiedLayoutReadUnknown`。
> 也未同步测量桥的已证明盒规则（#943）：仅绘制类值未解析不再使盒变为未证明；属性表标记为 `scrollContainerOnly` 的属性（如 `scrollbar-width`）仅在元素可能成为滚动容器时计入；`display: none` 返回零值；`offsetLeft`/`offsetTop` 依据已证明的 `offsetParent` 求值；`scrollWidth`/`scrollHeight` 仅在子树全部已证明且不含文本时求值；整数度量按 Chrome 像素对齐；`ResizeObserver` 内容矩形原点为内边距偏移；布局范围内任一其他盒未知时，该范围（最近的 absolute/fixed 定位祖先或自身的子树，没有则为整个文档）内的所有盒均为未证明（仅变换未知的元素只影响自身子树；属于祖先内联内容的元素仅在自身声明含几何未解析值时才影响范围）；属性表 `layoutDependsOn` 条件（`classic-scrollbars`、`text-inflation`、`font-shaping`）由测量桥排除，不计入。

> 也未同步 Next.js App Router 预渲染构建 HTML 作为执行 shell、逐路由 `routeShells` 证据与动态路由回退原因。

> 也未同步网格起点/终点长属性中规范化 `span N` 关键字证据的规则。

> 也未同步字体相对长度单位 `ch`、`ex`、`cap`、`ic`、`lh`、`rlh` 与 `FontRelativeLength` 读取器能力。

> 本文也未同步 built-CSS `transform-origin` 到 `transformOriginX`/`transformOriginY` 的逐实例级联投影与渲染器语义。
> 2026-12-25：英文版新增了从 `remoteResources` 取得跨源图片（`data-dui-image-url`）字节的规则，以及嵌套行内尺寸隔离的规则。本译文尚未同步。
> 2026-12-25：英文版新增了静态构建中不存在的图片请求按失败处理的规则。本译文尚未同步。

> 也未同步 TypeScript 编译器语义叠加的 1024 位置批处理、一次性/常驻服务生命周期、1024 MiB 默认内存上限、健康检查回退，以及类型派生 mock 状态的既有审查优先级。
> 也未同步带默认 `@namespace` 声明的样式表中选择器 compound 的 `namespace` 字段，以及 HTML 与 SVG user-agent 规则只匹配各自命名空间元素的规则。

> 也未同步 `--execute` 的 settled runtime stylesheet CSSOM/链接证据、按最终文档顺序重建的作者 built-CSS cascade，以及不可读 runtime stylesheet 使 cascade winner 降级的规则。

> 也未同步 `--execute` 以 settled 文档实际引用的全部初始与运行时样式表构建执行 cascade、未引用 lazy sheet 不参与、初始不可读 sheet 同样使 cascade winner 降级，以及 settled `style` 属性按 CSS declaration list 解析的规则；也未同步 `-webkit-appearance` 作为 `appearance` 的 legacy alias。

> 也未同步存在构建产物 CSS 时仅以 built CSS 作为层叠证据、无构建产物时按包解析裸 CSS `@import` 以及构建期专用 CSS 语法记为 `"stylesheet needs a build"` 的规则（#850）。

> 也未同步新增的 `visibility`、`tabSize` 样式属性，以及将模型词汇表之外的 CSS 胜出声明记录到 `unmodeledStyle` 并依据带规范引用的数据表（`crates/dui-css/rules/css-property-effects.v1.json`）将可能影响绘制或布局的属性以 `"unmodeled property <name>"` 降级到 `unresolvedStyle` 的规则（#917）。
> 也未同步以 CPU 时间（而非挂钟时间）计量执行工作预算的规则、挂钟兜底上限、`cpuMs` 证据以及 `resourceLimit` 标签（[#948](https://github.com/de-novo/dui/issues/948)）。

> 状态：schema 版本 1，2026-11-27 决定（[#353](https://github.com/de-novo/dui/issues/353)）。[默认流水线](roadmap.md#default-pipeline)的第 1 阶段。相关：[架构](architecture.md) · [领域模型](domain-model.md) · [路线图](roadmap.md)。

源码分析提供声明结构、位置和候选状态。执行证据单独记录。所选状态的实际网页树来自成功执行的构建代码。[运行约定](roadmap.md)。

| 部分 | 文件 |
| --- | --- |
| JSON Schema | [`schemas/source-model.v1.schema.json`](../../schemas/source-model.v1.schema.json) |
| Rust 类型与读取器 | [`crates/dui-core/src/source_model/`](../../crates/dui-core/src/source_model/mod.rs) |
| 参考示例 | [`fixtures/source-model/src/`](../../fixtures/source-model/src/) 中 TSX 源码对应的 [`fixtures/source-model/model.json`](../../fixtures/source-model/model.json) |
| 检查 | `npm run check:source-model` |

运行 `dui model PROJECT ENTRY.tsx`，从 TSX 入口及其相对导入生成 schema v1 JSON。可用 `dui model fixtures/source-model src/App.tsx` 运行示例。适配器读取具名函数和箭头函数组件、解构的 props、本地状态、已声明的调用返回类型、JSX 分支和列表模板、React Router 路由和链接、内联样式，以及 class 证据。Web 样式值只能由 compiled 或 built CSS 证明，不得把样式库源码当作构建后的样式表解析。运行时 class 列表和其他 runtime-computed 值来自按 #762 执行应用构建后的 client JS。CSS Modules、未支持的类和动态表达式保留原文。无需安装项目依赖、类型检查器或浏览器。

在 `dui expand --out FILE` 中添加 `--omit-expansion-report` 可从标准输出中省略详细的 `report` 字段。查看器在回放时使用此选项，避免大型级联报告占满输出缓冲区。展开的模型、执行状态、回退原因以及通过 `--execution-report` 或 `--cascade-report` 请求的文件保持不变。

在未声明路由时，TypeScript 适配器会从 `stacks.toml` 中 `[stack.bootstrap]` 所声明且被调用的客户端启动挂载（例如 `createRoot(...).render(...)`、`hydrateRoot(...)` 与 `ReactDOM.render(...)`，包括绑定的根句柄、容器空值守卫以及顶层直接调用的入口辅助函数）枚举根屏幕。它会展开线性包装与 Provider 链（如 `<StrictMode>` 或项目内 Provider），将本地导入、重导出链与透明组件包装（`memo`、`forwardRef`、`observer`）解析为被挂载的项目组件；当直接挂载内联原生 JSX 根元素而未包装组件时，使用其静态 `aria-label`、`title` 或标签名记录该根屏幕。静态分析仅做屏幕枚举：异步 `.then` 链、IIFE、未调用的辅助函数、条件分支或多个不同挂载，以及动态或未证明的挂载目标都保持未知（记录 `unresolved-bootstrap-mount` 诊断，不臆造屏幕），挂载后的具体元素树由执行构建产物客户端 JS 提供。

字面量的 URL 查询选择也是源码证据。当严格的 `URLSearchParams` 相等判断控制一个能解析为单个组件的分支时，适配器会记录 `/` 或 `/?name=value` 屏幕。选择这些组件的字面量动态导入也会作为源码读取。`?name=value` 或 `?` 这类仅含查询串的链接，只有在源屏幕是根查询屏幕且目标存在时才解析；运行时条件和 `history` 写入保持为不透明或未解析。

对于 React 类组件，适配器读取实例 `render()` 方法。它会保留在 `if` 块中赋值一次并用于返回 JSX 的条件子元素。`componentDidMount()` 中已初始化的字面量 `Router({...})` 表，只有在其中的路径也出现在类屏幕可达的字面量哈希链接中时，才能识别哈希视图。位置指向路由键和链接，条件链接在模型中仍保持有条件。单个类字段，或构造函数中一次无条件赋值，若其值是闭合字面量记录，则为初始 `state`。`render` 中对 `this.state` 及其静态字段的读取使用该记录作为本地槽位，作用在这些读取上的 `in` 会被记录。另一个初始化器、构造函数中的条件写入、通过 `this.state` 的字段或下标写入、可能改变构造该记录所用对象或数组别名的修改或调用、prop 或回退值，以及记录之外的键，都保持未知。之后的 `setState` 和错误生命周期更新不会执行；显式槽位覆盖才会选中它们。

使用 `--built-css FILE` 可读取项目内一个显式指定的 CSS 构建产物。自动提取依次检查 `dist/`、`build/` 和 `.next/`，列出第一个包含 `.css` 文件的输出目录中的样式表。若存在精确拼接的产物，发现过程先解析文档链接，再去重。链接到的合并文件在链接位置按顺序展开为各组成样式表。独立链接和已证实的依赖保留各自的位置，未链接的合并文件不能取代它们。没有入口文档时，带有本地样式表链接的各生成文档分别提供顺序证据。同一组文件顺序不一致时，可能出现并列。每个文件只有一个顺序等级，因此同一组成文件在另一张样式表前后都被引用时，两者也会并列。若文件集合冲突、本地链接有歧义或所属元素有条件限制，则记录 `unproven-built-css-applicability`，不选用任何构建样式表。此时构建仍然存在，不能用源 CSS 替代。没有文档或依赖证据时，保留独立合并文件的组成样式表。适配器按页面应用顺序合并它们：先按文档顺序取构建 HTML 中链接的样式表，再取 JS chunk 的预加载或依赖列表命名的 CSS；存在 `.vite/manifest.json` 时也使用其中的证据。文件名和哈希绝不能建立顺序；字节完全相同的副本只能用于识别构建输出已经命名的文件。诊断会列出所使用的文件以及任何无法证明的顺序。相对顺序无法证明的文件共享相同的层叠源码顺序，因此在其他层叠等级相同的情况下，跨文件冲突保持未解析，而不会凭空选出胜出者。适配器可为静态 HTML 元素解析弹性布局的方向、换行、扩展与对齐、间距、内外边距、尺寸及其上下限、前景色与背景色、不透明度、边框宽度、颜色与圆角、字号、行高和字间距。支持的规则按层、选择器优先级和声明顺序处理，并记录生效声明的字节位置。可能生效但条件或取值无法解析的规则保留为未解析值。模型记录元素上的声明，继承值和浏览器默认计算值不在此提取范围内。

同一次样式表读取还可以添加可选的顶层 `documentStyle` 上下文，其中包含 `root` 和 `body` 的排版声明。只有锚定到文档的选择器参与：`html`、`body`、`:root`、它们受支持的复合选择器，以及 `html` 的直接子代或后代。`!important`、层、优先级、源码顺序和调用方提供的根属性共同决定生效声明。无法证明选择器、at-rule 或层叠结果时，声明会明确记为 `unresolved`，而不是猜测。没有文档锚点的裸类选择器或 ID 选择器不参与。

执行时，可以在所选屏幕的 `documentStyle.styleEvidence[].observed` 中添加 `no-author-style-rules`。文档必须明确报告样式表列表，并且能逐一核对初始链接和样式块。规则表必须为空，且不存在无法读取或解析的输入，也没有选择器匹配限制。每个初始样式表的所属元素都必须仍然存在。即使多个链接指向同一文件，也要逐一核对。文档的基准 URL 发生变化后，原始 `href` 及其解析出的 URL 都必须与初始清单一致。空列表和只含注释的可读样式表都可能满足这些条件。该观察保留已有的类、脚本和样式表记录。页面读取布局时，用户代理默认值与内联声明也保留各自的来源。每个新快照都必须重新验证这些条件。如果缺少列表、文档不完整或 `@import` 无法解析，相关证据仍然不确定。

添加 `--viewport-width PX` 可在指定视口下判断单个以像素为单位的宽度媒体条件。支持 `min-width`、`max-width` 和 `(width < 768px)` 等比较。其他媒体条件保留为未解析。

对于由两个简单选择器组成的子代或后代选择器，TSX 适配器会检查组件边界内的 JSX 原生祖先元素。运行 `dui serve`，在工作区选择器中选择**打开源模型**并打开导出的 JSON。查看器根据 v1 模型绘制选定组件，并列出未解析的样式。

如果项目通过根元素的数据属性选择主题，提取时应传入相同的值，例如 `--root-attribute data-theme=dark`。适配器会解析构建产物中匹配的根变量声明。未提供此上下文时，冲突的定义保持未解析。

构建后的 CSS 可以将显示模式、横向溢出、指定最小列宽的自动适配网格以及单个弹性列映射为模型属性。body 根节点保留文档颜色。无法确认祖先链时，局部主题覆盖仍保持未解析。

构建产物的 CSS 读取器分别解析行间距和列间距，并将常用 flex 简写映射为增长系数、收缩系数和基准尺寸。

读取器在横排布局中展开块方向间距，并保留字体族回退列表（包括可解析的 var() 引用）。构建 CSS 中的文本装饰线、间距的视口最小值和 ID 选择器保留为未解析。

构建 CSS 保留四边的边框宽度、颜色和样式、表格边框合并、垂直和文本对齐关键字、大小写及空白处理。适配器解析单一背景模糊，以及具有显式百分比的受支持颜色与透明色的 sRGB、oklab 或 oklch 混合。其他滤镜组合及颜色插值空间保留为未解析。

JSX 片段保留子节点且不生成布局框。构建 CSS 支持定位、堆叠顺序、物理偏移及圆形圆角半径。同一位置硬切换的点状背景与两个显式平铺尺寸以模型颜色与长度表示。完整的 CSS `box-shadow` 列表表示为 `boxShadow`，即自定义属性解析后的规范化序列化列表；无法支持的语法或无法确定的获胜值保持未解析，而不是丢弃阴影层。

JSX 展开具名外部输入或有界条件对象时，组件实例通过 `propSources` 保存记录的顺序。按源码顺序应用各记录，再应用后续命名属性和 JSX 子节点。未知记录可覆盖先前的值，也可提供可选属性。当条件展开的每个分支都是有界对象字面量时，选中分支中没有的键不会替换先前的属性。若该条件未知，只出现在一个分支或两边值不同的键保持未解析，每个分支都有相同已证值的键保留该值，两边都没有的键仍独立地保持已证。不是有界对象字面量的分支可以覆盖任何先前的属性。JSX 中直接编写的子节点替换展开所携带的 `children` 值。

模块级 `const` 可以把状态字符串映射到零参数函数，函数返回的对象字段是表达式。当 `defaults` 是该常量且 `kind` 是属性或字面量时，`const base = defaults[kind]()` 把 `base` 记为按键查找，常量上的 `as` 或 `satisfies` 不影响这一结果。键存在时就保留，即使每个值都未解析。字面量保持字面量。封闭的内置元素是 `nodeValue`。`words["key"]()` 这类调用保持为 opaque，其 `text` 就是该源码访问器。缺少的键是不存在，而不是未知值。字段不会被编造成文案。此提取器不应用目录绑定。该集成在下游完成，访问器保持 opaque。源码关键字 `undefined` 是 `undefined` 表达式，即已知的 undefined。文本恰好是这个词的 opaque 表达式保持未解析。`title ?? base.title` 保留传入的标题，否则使用查到的字段。`action === undefined ? base.action : action` 只在调用方省略 `action` 时使用查到的字段。显式元素优先于该回退。函数值仍是 `template`，不会作为文本绘制。未知键、带参数的函数、async 函数、条件工厂，或不是模块常量的字典仍是外部读取。

生成的路由树可以声明含有命名参数但没有已知参数值的页面。适配器将模式记录为 `routeTemplate` 并关联叶级页面组件。模板没有具体的 `route`。发现结果分别统计模板和具体路由。会话、加载器和参数值在提供输入之前保持未知。

对于使用 `workspace:` 协议声明的依赖，TSX 提取器会跟踪已安装的包链接，并在所选项目根目录内读取 `package.json` 的显式字符串导出所指向的 `.ts`、`.tsx` 或 `.css` 文件。条件导出、通配符导出和仅含声明的目标仍为未解析。选择工作区根目录以包含同级包。 没有 exports 映射的包可以通过已验证的安装链接导入自己的源码子路径，包括从上级目录指回所选包的链接。

从导入模块向上查找所选根目录内最近的 `tsconfig.json` 或 `jsconfig.json`，使用其中直接声明的路径别名。子项目可以复用相同的别名。编辑嵌套配置会刷新导入图。该语法规则不处理继承配置和编译器推断的项目归属。

相对路径中的 `.js` 模块标识依次查找所选根目录内同名的 `.ts`、`.tsx` 实现。仅有类型声明或 JavaScript 文件时保持未解析。

在平面布局中，`backface-visibility` 和 `-webkit-backface-visibility` 的字面值 `visible` 或 `hidden` 本身不会阻止盒子几何测量。测量桥检查元素及其祖先的标准或带前缀的 `transform-style` 声明。如果无法排除 3D 上下文，仍保持未确认状态。绘制、定位后代和偏移父元素仍需单独检查。参见 [CSS Transforms 2 §10](https://drafts.csswg.org/css-transforms-2/#backface-visibility-property)。

继承的 `direction` 和 `writing-mode` 沿父链查找最近能确定值的声明或根节点。遍历次数以元素总数为限。胜出声明不确定或存在循环时仍保持未解析状态。

网页的外边距和内边距显式指定 `inherit` 时，仅在作者样式和浏览器默认样式的合并层叠能证明父元素没有适用声明时，才使用初始值 0。同样确认父元素没有适用声明后，`width: inherit` 和 `height: inherit` 使用初始值 `auto`。百分比保持不变。父元素的 `em` 值在继承前按已确认的父元素字号换算。样式表无法读取、条件不确定或缺少字体度量时，该值可能仍未解析。

即使书写方向未知，`overflow-x` 和 `overflow-y`（包括从 `overflow` 展开的长写属性）也可以保留胜出的声明。仅当元素属性集合已确定、没有潜在内联样式或不可读样式表，且不存在可能竞争的 `overflow-inline`、`overflow-block`、`all` 或相关动画时才适用。该规则不会推断书写方向，也不适用于逻辑尺寸。参见 [CSS Overflow 3 §3.1](https://drafts.csswg.org/css-overflow-3/#overflow-properties)。

控件的 `accent-color` 保留为绘制依据，不影响盒子尺寸。无法测量的盒子超过 256 个时，报告会按首次读取顺序优先列出应用读取结果未知的目标，再按原顺序填充剩余位置。总数和测量输入保持不变。 如果未知读取的非空路径在稳定后的组件中不存在，本轮报告会记录 `xpathAbsentFromSettledModel: true`。这不能确定路径消失的原因或替代元素。

读取时，当前文档拥有、未连接到文档且位于影子树之外的 HTML 元素没有 CSS 框。其 client、offset、scroll 尺寸和整数偏移量均为 0。`getBoundingClientRect()` 返回位于原点的空矩形，`getClientRects()` 返回空列表。回放时会记录读取顺序，无需查询最终几何信息。后续插入元素不会改变结果。此规则不提供观察器条目、SVG 测量或其他文档的几何信息。

当行内元素被唯一的流内块分割时，即使没有主布局框，也可能确定其联合边界。如果该元素是水平书写块的唯一子元素，没有影响边界的间距或装饰，且已验证的子块面积为正、左右边缘与包含块内容区一致，测量桥可将此矩形用于 `getBoundingClientRect()` 和 `IntersectionObserver`。此依据无法确定各片段、偏移、滚动、客户端尺寸或尺寸观察值。若子块更窄、存在其他内容或几何信息不确定，则保持未验证。

对于当前文档拥有、位于影子树之外且已断开连接的树中的 DOM `Range`，`getClientRects()` 返回空列表，`getBoundingClientRect()` 返回位于原点的空矩形。其他范围缺少片段几何信息。运行时将 `Range.getClientRects` 或 `Range.getBoundingClientRect` 记录为未知，并将屏幕标为 `layout-read-unknown`。与未解析的行内元素相同，列表使用一个非有限值占位符。即使范围折叠为光标，列表长度也不能证明片段数量。

未知读取保留原始 `xpath`。变化后的 `settledXpath` 表示 DOM 变化后同一元素的路径。显式的 `null` 表示元素已断开连接。仅凭字段缺失无法证明身份。对于整数读取，`metricUnavailable: true` 表示盒子存在，但无法证明请求的指标。对于未确定的目标盒子，`blockingBoxes` 按各个相关盒子的首个局部 `reason` 分组，给出 `count` 和 `exampleNodeId`。每个目标最多 16 组，每轮最多 16384 次依赖检查。`blockersTruncated: true` 表示分组不完整。这些诊断信息不会填充测量值。

当多个盒子具有相同原因时，`additionalNodeIds` 按顺序列出 `exampleNodeId` 之后的标识符。每组连同示例最多保留 32 个标识符。每轮的额外标识符共享 64 KiB 的 UTF-8 预算。省略了标识符的组带有 `nodeIdsTruncated: true`。此限制不会改变 `count`，也不会中止依赖检查。标识符仅用于同一轮的模型。

对于样式表中的 [`content-visibility: auto`](https://www.w3.org/TR/css-contain-2/#content-visibility)，仅凭位置无法判断内容是否被跳过。即使稳定后的标记相同，焦点、可见性历史和[记忆尺寸](https://drafts.csswg.org/css-sizing-4/#last-remembered-size)也可能改变结果。阻塞项的可选字段 `exampleContentVisibility` 只描述示例节点，记录 `declared: auto`、`skipped: unverified`，在固有尺寸回退值显式包含 `auto` 时还记录 `rememberedSize: unverified`。测量桥不会直接代入回退值。如果构建后的层叠可排除其他尺寸包含，元素没有隐藏属性和内联样式，且其余布局已证实，则样式表中胜出的显式 `content-visibility: visible` 可使 `contain-intrinsic-size` 不影响测量。可选运行 `node scripts/check-content-visibility.mts`，在浏览器中验证视口变化后回到相同标记的情况。

如果无法证明尺寸，`ResizeObserver` 通知将暂缓。测量桥将本次尝试记录为未知，并增加 `measurementReads.pendingResizes`。只有在后续重放中证实尺寸后才会调用回调。未送达的通知不计入非有限响应，但选定屏幕仍标为 `unverified (layout-read-unknown)`。如果每条边只有一个无条件的零长度，且布局中的四条边均为零，未确定的冗余边框总宽度不会阻止几何测量。

**来自 CSS 的行数限制。** `-webkit-line-clamp: <integer>` 是 `max-lines`、`block-ellipsis: ellipsis` 和 `continue: -webkit-legacy` 的简写。只有当指定的 `display` 为 `-webkit-box` 或 `-webkit-inline-box` 且 `-webkit-box-orient` 为 `vertical` 时该限制才生效，此时计算后的 display 变为 `flow-root` 或 `inline-block`（[CSS Overflow 4 §webkit-line-clamp](https://drafts.csswg.org/css-overflow-4/#webkit-line-clamp) 与 [§continue](https://drafts.csswg.org/css-overflow-4/#continue)；Chrome 158 的计算结果相同）。展开只映射这一种情况：旧版 display、`-webkit-box-orient: vertical` 和整数 `-webkit-line-clamp` 各自只有一个无条件的样式表胜出声明时，映射为 `display: block`（或 `inline-block`）、`maxLines: N` 和 `blockEllipsis: ellipsis`，并以 `-webkit-line-clamp` 声明作为来源。被使用的旧版条目从 `unmodeledStyle` 中移除。由于带 `maxLines` 的盒子已建立独立的块格式化上下文，模型中没有 `flow-root`。块轴溢出为 visible 时，Chrome 158 仍会绘制限制点之后的行，而规范会隐藏它们。因此只有当块轴溢出的胜出值为 `hidden` 或 `clip` 且书写模式已证实为横向时，`maxLines` 才是数字；否则保持未解析并附带原因。`-webkit-box-orient` 为横向或未确定、`-webkit-line-clamp: none` 或没有限制时，旧版 display 保持未解析：[WHATWG Compatibility Standard §3.4.4–§3.4.5](https://compat.spec.whatwg.org/#css-keyword-mappings) 将 `-webkit-box` 对应到 `flex`，将 `-webkit-box-*` 长属性对应到 flex 属性，但没有给出取值表，并标明这两种对应都不兼容 Web。Chromium 158 支持基线中没有标准的 `line-clamp`、`max-lines`、`block-ellipsis` 或 `continue`，因此这些声明会像 Chrome 一样在解析阶段被丢弃（在四行 20px 的文本上使用标准 `line-clamp: 2`，Chrome 158 中高度仍为 80px）。

旧版盒子长属性 `-webkit-box-align`、`-webkit-box-direction`、`-webkit-box-lines`、`-webkit-box-orient`、`-webkit-box-pack` 和 `-webkit-line-clamp` 只作用于旧版盒子本身，`-webkit-box-flex` 和 `-webkit-box-ordinal-group` 只作用于旧版盒子的项目。当盒子自身的 display（第一组）或其父元素的 display（第二组）是布局也采用的单个无条件模型关键字时，这些长属性无法改变几何，布局读取会将其排除。显示方式未确定或使用旧版盒子时，保留不确定性。屏幕展开可以判定单独的 `not print`、`not screen`、`not all`，以及对单个受支持宽度边界的否定，例如 `not all and (min-width:48rem)` 或相应的最大宽度条件。实时矩形响应只在原有字节上限内返回已安排测量的路径。每个结果仍需由当前文档证实。

**仅证明尺寸。** 如果唯一相关的不确定性来自已确认的行内尺寸包含，测量桥可独立于位置提供 `offsetWidth`、`offsetHeight` 和 `ResizeObserver` 尺寸。元素必须是弹性父容器中既不增长也不收缩的空弹性盒，其边框盒宽高为整数像素，内边距为固定像素值。需要确认编译后生效的声明、稳定后的类名集合，并排除所有影响布局的容器规则匹配的可能。缺少必需的类即可排除选择器。对于 `:is()` 和 `:where()`，必须排除所有分支。存在可能改变尺寸的查询、未知样式表、依赖内容的尺寸或其他布局阻碍时，无法作出此证明。这些盒子仍计入 `unresolvedMeasurements`，保留的证据标有 `sizeOnly: true`。每轮通过 `sizeOnlyBoxes` 单独计数，不计入 `knownBoxes`。它们不提供坐标、客户端尺寸、滚动数据或相交区域。

无浏览器客户端和 Web 验证渲染器将请求的宽度和高度用作虚拟屏幕的 CSS 像素尺寸。对于已执行的布局，级联可据此判断以像素表示的 `device-width` 和 `device-height`，包括带 `min-` 和 `max-` 前缀的形式。执行器的 `screen.width`、`screen.height` 和简单的 `matchMedia` 比较使用相同的尺寸。仅凭静态视口无法确定设备屏幕尺寸。其他单位和不支持的逻辑在级联中保持未确定状态。

变量替换后，显式网格轨道中的 `calc()` 可以计算同单位长度的和与差。不同单位的运算仍未确定。已知无效的字面量（如 `overflow: none`）在两个轴参与级联竞争之前被排除。等待替换的声明仍参与竞争。对于尺寸独立确定且两个轴都裁剪的外层 SVG，仅描边端点、连接样式、斜接限制和虚线模式不会导致周围布局失去证明。图形边界和变换依赖仍需单独的证据。未解析的绕组规则、绘制不透明度、绘制顺序、渐变颜色、遮罩解释和颜色调整仍会降低绘制可信度。这些属性不影响无关的 CSS 盒测量。

`measurementReads.nonFiniteDimensions` 最多记录 32 次向自定义属性写入 `NaNpx` 或 `Infinityrem` 等疑似非有限尺寸的 `setProperty` 调用。有限的字符串检查会略过带引号、含转义或过长的输入，不判断 CSS 是否有效。每条记录包含 `property`、调用时的读取次数（`afterRead`）、最近一次非有限响应的读取序号（`precedingNonFiniteRead`，从 1 开始，无则为 `null`），以及在所选快照中能匹配内联声明时的 `snapshotXpath`。额外匹配次数记入 `truncated`。仅凭顺序无法证明哪次读取导致写入，也无法证明该值在层叠中获胜。选择较早的快照时会排除之后的写入、观察和响应。

如果第 4 轮结束时仍未收敛，`layoutBridge.stopReason` 为 `round-limit`。仅在此时，`layoutBridge.limitEvidence` 记录反馈布局框是否发生变化（`boxesChanged`）、保留的输入和输出查找次数（`inputLookupCount` 和 `outputLookupCount`）以及首次不同的查找位置（`firstChangedLookup`，从 1 开始，序列相同时为 `null`）。如果一个序列是另一个的前缀，则差异从较短序列结束后的下一个位置开始。布局框查找序号可能与应用读取序号不同。`refutedAnswer` 指出页面的尺寸询问中第一个未被最后一次布局证实的回答，并给出两个值；没有时为 `null`。所有回答均为有限值也不能证明已收敛。

对同一个仍连接的元素使用相同 API 和路径重复读取矩形时，可以复用完整结果，并保留上一轮的下一个查找位置。报告保留两次读取，在 `repeatOf` 中记录从 1 开始的原始读取序号。此时 DOM、样式表修订号和 URL 必须保持不变，没有滚动偏移，并且读取不属于写入前请求及其前缀。下次查找前发生变更会阻止继续沿用原序列。只有尺寸的框、隐藏框和行内框不能作为复用依据。顺序不再匹配后，不能仅凭路径恢复被拒绝的重复读取、已分离的目标或归属已改变的路径。

如果首次执行稳定后，读取矩形的目标已移动或消失且无法确定最终布局框，则其路径仅用于安排回放时的实时测量。路径本身不能提供答案。调用 `getBoundingClientRect` 和 `getClientRects` 时，执行器检查元素仍连接到当前文档且没有滚动偏移。CLI 按调用时的树、样式表和 URL 计算布局。同一次展开中，相同快照可以复用布局。只有完整的布局框才能标记为 `readTime: true`。路径变更或移除仍记录在 `settledXpath` 中。

一个子元素的矩形得到确认后，`getBoundingClientRect` 可以根据当前文档测量新挂载的兄弟元素。通过内联样式设置绝对定位或固定定位的探测元素不会触发这项额外测量。最多 256 个兄弟元素可以同步共享一次响应。DOM 或样式表变化、导航、滚动或进入微任务时停止复用。视口滚动时仅采用不受固定定位或粘性定位影响的盒子。可选盒子不会挤占已安排的测量结果。

为触发观察器而估算页面滚动范围时，dui 会计入已测量的嵌套滚动容器的外框，并排除受容器约束的内容。绝对定位的后代可能越过静态定位祖先的溢出边界。此估算值不足以确定返回给脚本的滚动尺寸。

每次回放最多尝试 128 次，限 16,384 个元素、524,288 个 HTML 代码单元、每次请求 1 MiB、每次响应 256 KiB。每次展开的 4 轮执行通常合计最多计算 6 个不同的读取时文档布局。如果读取非有限值后又写入非有限尺寸，并且每次矩形请求的未压缩 UTF-8 数据均不超过 512 KiB，后续轮次可以将测量总数增加到最多 12 个不同的文档。每次回答仍需对应的文档和已证实的几何信息。采集写入前文档时最多请求 4 个，为后续分支留出空间。在此小文档模式下，如果指定的读取及其配对读取均已结束且未采集到样本，则释放预留容量。独立脚本重试仍限 6 个布局。证据不足或超出限额时，答案保持未知。

`measurementReads.reads` 只展示前 1,024 个测量样本。后续样本仍计入 `count` 和 `truncated`。画布文本测量按画布统计总数。如果首次确定性调用来自已连接的 HTML 画布，则贡献一个样本。文本发现独立于样本限制，按前 4,096 次盒查找进行。之后的临时文本矩形保持未知，不能沿用最终字符串的宽度。

`IntersectionObserver` 检查几何信息时，`measurementReads.intersections` 汇总该次执行截至所选检查点的结果。`checks` 包含重复检查，无论是否触发回调。`targets` 按 DOM 对象跨注册去重。`unknownChecks` 统计未确定的检查次数，`unknownTargets` 统计至少有一次未确定结果的目标数，`mixedTargets` 统计既有已知又有未知结果的目标数。`unknownByReason` 按每次未确定检查中首个缺失的输入（`target`、`root` 或 `margin`）计数。超过样本上限后仍继续统计。延迟加载图片的检查单独处理。统计不影响回调或验证结果。可选的 `liveLayout` 记录实时快照尝试次数（`snapshots`）、共用同一快照判定的检查次数（`shared`），以及达到尝试或不同布局数量上限后未获结果的检查次数（`attemptLimit`、`layoutLimit`）。共用判定的检查也可能达到布局上限。布局次数耗尽后，如果待序列化的属性数量与所有缓存文档都不同，且无法从尺寸变化通知获取布局框，工作线程可跳过完整序列化。可选计数器 `skippedSerialization` 记录这些尝试。属性数量相同仍须校验完整摘要。

如果回调或定时器执行后观察目标的路径不变，但已知框消失，下次执行可在观察时请求几何信息。旧坐标会被丢弃。滚动前，即使根框未知，也可以根据已知后代元素的边界确定滚动探测范围。该范围不能用于回答根框查询。实时请求共享每次执行最多尝试 128 次的现有限制。缺失的几何信息仍未验证。在同步视口滚动通知中，多个观察目标可以共用一次实时矩形测量。执行回调、嵌套通知、DOM 变更、样式更新、URL 或滚动位置变化都会终止复用。

应用复用一个绝对定位元素测量多个字符串的矩形时，仅凭最终 XPath 无法证明各字符串的宽度。对于 HTML body 的直接子元素（`span`、`div` 或 `p`），若使用内联 `position: absolute`、像素单位的左侧及顶部偏移和 `white-space: pre`，且存在重复读取，执行器最多可调度 256 条路径和 256 个长度不超过 128 个 UTF-16 代码单元的单行字符串，包括各个单词。优先保留已观测的字符串和单词，剩余名额可用于普通空格和不换行空格。测量器使用当前字体分别测量两者，以供后续断行时使用。读取时的文档快照确定级联、字体及原点。布局测量器在原有矩形预算内批量测量字符串，优先使用归档字体的字形前进量。仅文本更改和重复写入相同内联样式可保留批次。目标替换、其他 DOM 变动、CSSOM 更改、滚动或导航都会使复用失效。确认绝对定位原点后，重新测量时只减去一次当前视口滚动偏移量。此类测量仍不支持元素内部滚动。存在尺寸约束或不支持的情况保持未知。查询记录的 `textRun` 保存字符串序号和矩形以判断收敛。CLI 回放报告会移除临时字符串列表。

在 SVG 内，`getComputedStyle(element).fontSize` 和 `getPropertyValue("font-size")` 可以使用当前元素或其 SVG 祖先的非负无单位数值、像素值、`em`、`rem` 或百分比 `font-size` 表现属性。执行器逐级先检查 DOM 引擎匹配的声明。元素自身的声明优先于表现属性或继承值。执行器读取当前属性和级联，不修改文档。其他单位、CSS 数学表达式及其他属性沿用 DOM 引擎的结果。此修正仅适用于直接读取计算后的字号。

无浏览器执行器跟踪有限的 `Element.animate()` 效果的生命周期。虚拟时钟驱动 `finished`、完成和取消事件，`getAnimations()` 列出活动的脚本效果。每次执行最多允许 512 个效果，结束时间不得超过创建后 10,000 ms。向前填充的效果在完成后仍保留在列表中，直到被取消。不支持自定义时间线和伪元素。不对关键帧进行插值，也不播放 CSS 动画。`scriptAnimationCount` 大于零时添加 `script-animation-unverified` 诊断。查看器保留执行后的文档，两个比较工具均排除该屏幕的行。

无浏览器执行时，`matchMedia` 与视口展开使用相同的 `hover`、`pointer` 和 `prefers-reduced-motion` 设置。默认值依次为 `hover`、`fine` 和 `no-preference`。可通过 CLI 的 `--media-env` 覆盖设置。仅查询特性名时，值为 `none` 或 `no-preference` 则返回假。设置在单次执行期间保持不变。

在无浏览器执行中，框架的尺寸就是其元素的尺寸：框架窗口的 `innerWidth`、`innerHeight` 和 `matchMedia` 读取该盒子，发往框架的消息按虚拟时钟送达。框架内部的布局不会计算。应用在其中读取尺寸、位置或渲染文本时得到未知结果，该屏幕为未验证。

服务器入口可以在处理函数返回后继续写入响应；文档会读取到响应结束。如果入口在未结束响应的情况下进入空闲，则保留已写入的 HTML，并在执行报告中记录 `serverResponseUnfinished`。

可选字段 `prefersContrast` 记录编译后的 `prefers-contrast` 条件。视口展开和无浏览器 `matchMedia` 共同使用 `--media-env prefers-contrast=no-preference|more|less|custom` 所选的值。默认值为 `no-preference`，仅在此值下不带值的查询为假。此设置不会启用强制颜色模式，也不会改变配色方案。编译后的条件中未知或互相冲突的值仍为不支持。

可选字段 `forcedColors` 记录 `forced-colors`。可用 `--media-env forced-colors=none|active` 独立选择查询环境，默认值为 `none`。不带值的查询仅在 `active` 时为真。此设置控制编译后的 CSS 和脚本分支，不模拟系统调色板替换，也不验证最终颜色。

通过 `--media-env prefers-color-scheme=light` 或 `--media-env prefers-color-scheme=dark` 为编译后的媒体查询和无浏览器运行时的 `matchMedia` 指定相同的用户偏好。无浏览器执行默认为 `light`。未指定时，静态展开保留已有的文档证据。该偏好不会设置根元素的类，也不会覆盖文档的 `color-scheme` 声明。

每次 `ResizeObserver` 注册都有独立标识。取消注册后，即使再次观察同一元素，之前排队的通知也不会送达。在反馈回放中，如果查找顺序发生偏离，执行器可以通过现有进程管道请求一次通知时的文档布局。此前在通知时成功测量的目标也会重新测量。首次执行不会发出此请求。采集写入前文档的轮次只有在安排了独立矩形测量时才能发出请求。请求上限为 256 个排队注册、16,384 个元素和 1 MiB，响应上限为 256 KiB。保留原来的 4 轮限制和执行监控。

执行器默认传输 JSON。较大的实时请求使用 zlib 无损压缩，并以一个零字节开头。UTF-8 HTML 和请求传输数据分别不得超过 1 MiB，解压后的请求不得超过 8 MiB。摘要根据压缩前的证据计算。响应超限时只返回请求的目标，省略的兄弟元素保持未知。单次展开内，包含目标列表的请求完全相同时可以复用上次通知的布局。每个执行器仍会检查当前文档和注册身份。发送通知测量请求时，报告在 `measurementReads.deliverySnapshot` 中记录元素数量、解压后的字节数和传输字节数。

在通知时，执行器按注册顺序收集同一观察器中已证实尺寸的条目，并调用一次回调。实时重放时，组内任何一次查询偏离原顺序，整个列表都需要使用同一份通知时的快照。未证实的条目继续等待。回调可以取消后续任务或注册新目标，但已收到的列表保持不变。不同观察器各自接收回调。桥接层处理首次通知，不模拟后续尺寸变化周期。

如果矩形布局额度已用尽且有待送达的尺寸通知，回放可以在先前的矩形读取时提前请求本次通知的唯一布局。此前已送达的注册记录只用于选择要测量的路径。回调仍在正常时点运行。执行器再次比较序列化的树、样式表和 URL，检查元素身份及文档顺序，并要求注册仍然有效。测量后新增的注册还必须匹配预定的编号和路径。证据变化时通知保持待送达状态。之后的矩形读取只有在文档状态和元素相同时才能使用该布局的完整布局框。4 轮执行限制和请求上限保持不变。

CLI 对该快照应用构建后的样式级联和共享布局引擎。`deliveryTime: true` 标明通过此路径尝试的测量。尺寸得到证明后可以送达通知，同步回调可以读取同一快照中其他已证明的布局框。DOM 或样式表变更、滚动或 URL 变化会使复用失效。已分离、被替换或新注册的目标不能借用原有通知。证据不足时通知仍处于等待状态。此前返回过非有限值的屏幕仍未验证。

当矩形读取没有稳定后的布局框时，现有的 4 轮循环可以请求一份较早的文档。默认选择第一次记录的非有限写入。若多次写入仍然存在，同一元素上未解析的几何值直接引用的写入可以优先。这只决定测量顺序。执行器最多采集 16,384 个元素和 1 MiB 的序列化证据。回放检查查找前缀、读取序号、API、XPath、先前的非有限写入以及树、样式表和 URL 的摘要。未知回答的诊断记录不参与文档摘要。没有独立的读取时证据时，所选前缀中较早的未知矩形保持未知，以免后续结果改变自身输入。不同路径上连续两次 `getBoundingClientRect` 需要分别证明布局框并匹配相同的文档摘要。紧接的 `getClientRects` 只有在元素相同、证据匹配时才可共用前一个矩形。报告以 `readTime` 标记这些回答。客户端重新计算样式，保留字面无效的 CSS。

执行后的元素可以带有 `data-dui-scroll-left`、`data-dui-scroll-top`、`data-dui-scroll-max-left` 和 `data-dui-scroll-max-top` 字面量属性。转换器会丢弃应用自行设置的同名保留属性。仅当选定状态下两个轴的范围均已测得且位置非零时，才记录局部滚动位置。恢复后会核对两个轴的实际位置。屏幕仍标记为 `layout-read-unknown`，并排除在比较之外。

对于 `height: calc(100% - 1px)` 等常规流中的高度，共享布局使用父元素确定的[内容盒高度](https://www.w3.org/TR/css-sizing-3/#box-sizing)。布局先应用固定的最小和最大高度，再为 `border-box` 减去上下内边距和边框。模型保留层叠胜出的声明。如果父元素高度为自动、所需的边距或约束不确定，或子树被隐藏，计算结果保持未解析。如果布局改变了计算基准，组件会禁用这些计算并重新布局一次。

共享布局仅在替换元素的固有宽度和高度都为正数时，才使用两者推导宽高比。对于没有固有宽高比的表单控件，除非 CSS 指定宽高比，否则两个轴独立计算。最小和最大尺寸仍然有效。即使暂定尺寸与参考值一致，不受支持的 `field-sizing: content` 测量仍未验证。

在行内布局中，如果空的 `input` 或 `textarea` 的显示方式和尺寸已知，它会占据一个盒子。计算尺寸时会考虑 `box-sizing`、边框和内边距。如果无法确定显示方式或尺寸，盒子会记录未解析的原因，尺寸为零。布局不会推测原生控件的默认尺寸。含有内容的 `textarea` 会保留其文本。

对于正常流中指定了宽度且最小宽度为自动值的非替换块，`min-height` 不会通过 `aspect-ratio` 增大指定宽度。高度为自动值时，仍可根据宽高比计算高度。显式最小宽度以及弹性项目和网格项目各自的尺寸规则仍然适用。

对于处在正常流中且边框盒宽度确定的横排 textarea，如果相等的像素最小和最大高度锁定了实际高度，浏览器外的读取器就能排除 `field-sizing: content` 对高度的影响。如果扣除边框和内边距后，观察到的标记值或占位文字能以明确的行高在最小高度内排成一行，也可仅依靠最小高度。每个可打印的 ASCII 字符均按近似文本模型中的最大字符宽度计算。在后一种情况下，脚本写入的值、换行不确定或行高未知都会使测量保持未验证。

[`contain: content`](https://www.w3.org/TR/css-contain-2/#contain-property) 只提供布局和绘制等包含效果，无法单独确定盒子大小。在覆盖式滚动条模型中，如果普通块级滚动视口的 `border-box` 像素尺寸与实际布局一致，且它位于块级流中或是不会伸缩的弹性项目，也没有其他几何依赖阻止读取，则可提供外部矩形和客户区尺寸。视口内的不确定性不会阻止对独立兄弟元素的测量。仅凭外部测量，后代几何、滚动范围和滚动写入仍未验证。如果两个轴的尺寸均为 `100%`、最小尺寸均为零，并且视口填满像素尺寸确定的块或高度确定的纵向弹性容器的剩余空间，也可测量。后一种情况要求父弹性项目裁剪溢出内容，基准尺寸和最小高度均为零，且没有其他流内子元素。如果纵向容器高度为百分比，网格行必须能独立确定尺寸。固有尺寸或无法确定的兄弟元素影响仍会阻止读取。视口外的文本测量仍使用近似字体度量。

当整个内容流由固定高度的块或单层不换行的纵向弹性容器中的固定像素行组成时，测量桥可以单独检查内容。对于 `height: max-content`，它根据各行位置、间距、内边距、边框和可能的 `min-height: 100%` 下限核对实际列高。未裁剪的文本、定位内容或不确定的跳过状态会使内容流保持未验证。被读取的后代若声明 `content-visibility: auto`，可以通过 `contentVisibility` 报告 `skipped: unverified`，必要时还会报告 `rememberedSize: unverified`。

对于这些内容流，稳定布局会安排一次有资源上限的检查，根据调用时的文档重新测量。移动前需要由当前布局确认两个轴的滚动范围。后代的客户区矩形只扣除一次实际偏移量。文档变化可能使先前的偏移量失效。保存偏移量还需要稳定时的范围一致。无法检查时，请求的测量值保持未知。

测量[弹性行的固有宽度](https://www.w3.org/TR/css-flexbox-1/#intrinsic-item-contributions)时，共享布局将同时指定 `width: 0px` 和 `flex-basis: 0%` 的流内项目的起始宽度视为零。内容仍可溢出，最小尺寸、内边距和弹性增长仍然生效。此规则不适用于 `width: auto`、百分比宽度、列方向的基准尺寸、替换元素或宽高比。模型保留原始声明。

自动布局表格时，共享布局先测量各单元格内块级子树的最小和最大内容宽度，再为各行分配统一的列宽。显式行和由连续单元格组成的匿名行使用相同的计算方式。表格保留指定的最小宽度，并可随更宽的列扩展。固有尺寸测量保留未验证的布局证据。

在裁剪溢出内容的单行网格中，即使某个项目内部的布局尚未确定，也可能验证另一个项目的矩形。测量桥会检查网格的可用宽度、确定的高度、轨道尺寸、项目最小尺寸和位置。支持在一行内自动放置的项目或明确指定在该行的项目，包括重叠放置。轨道尺寸依赖内容、位置不确定、基线对齐或可能出现滚动条时，保留依赖关系。该验证不会消除网格本身、受影响项目或其内容的不确定性。

默认的 `layout-boxes` 测量器和无浏览器布局反馈按声明的字体族顺序解析受支持的字符。只有适用于当前屏幕的字体通过 Unicode 范围排除了该字符，或其已验证的 Unicode 映射缺少相应字形时，才会使用后续字体族。如果缺少字体族、适用性未知、多个字体重叠或文件不可用，则保留该段文本的估算值。使用同一字体的相邻字符一起整形。TTF、OTF 和 WOFF2 文件必须具有可用的水平度量，且摘要和大小与记录相符。独立测量只读取模型同目录的文件。无浏览器执行也可在写入输出归档前使用已记录的字体字节。对于外部字体，两种路径都要求执行文档中恰好有一条匹配的 HTTPS 字体响应，包括原始和最终 URL、类型以及匿名跨源使用许可。临时测量快照遵循同样的规则来确定当时生效的样式表。此过程有资源上限，处理字距为零的正体可打印 ASCII 和预组合韩文音节。

> 2026-12-25：英文版新增了多文件字体的测量文件选择规则和 WOFF 支持。本译文尚未同步。

在单次展开期间，当资源摘要、字重、可变字重要求和文本相同时，可以复用成功计算的水平前进量。每次布局重新检查屏幕适用性、当前文件内容和字形覆盖范围。失败结果不会跨次复用。`fontAdvances` 统计包括重复调用在内的归档测量和估算次数。`secondaryRuns` 统计使用后续字体族的调用次数。`estimatedByReason` 按原因计数，不含原文。`uniqueShapes` 统计本次布局中去重后的请求，分为 `shapingAttempts` 和 `reusedShapes`。`verifiedAssets` 统计成功验证的字体读取次数。`reusedAssets` 统计验证文件后复用已解码字体数据的次数。每次展开最多缓存 8 个字体及 16 MiB 的解码数据。显式指定外部测量器时保留其原有行为。

后续行的尺寸未知时，仍有可能独立测量前面的行。测量桥会检查可用宽度，以及直到文档根元素的自动高度条件。适用情况包括不换行的纵向弹性容器中不分配剩余空间的项目，以及列宽独立确定的网格中的自动放置行。对于隐式单列，后续项目必须裁剪溢出，并且没有基于内容的最小宽度。若共享同一行、指定网格线、跨行、存在相互影响的高度限制或放置不确定，则保留依赖关系。这不能证明后续表格或查询容器的尺寸。在可换行的横向弹性容器中，每个可见项目都必须以自动基准尺寸占满可用宽度，不允许增长、更小的最大宽度或水平外边距。项目之间允许普通空白。如果存在重新排序、反向换行、交叉轴尺寸限制或无法确认的换行，则保留依赖关系。

在同一行内，边框盒占满宽度的块即使具有行内尺寸包含，也可能不影响其他网格项的测量。列宽必须显式指定且不依赖内容。块的直接父项必须是拉伸到列宽并裁剪溢出内容的纵向弹性容器。块和后代保留原有父级和各自的不确定性。如果查询只在 `visible` 和 `hidden` 之间切换 `visibility`，且没有其他声明可能折叠盒子，布局就不会改变。测量桥不会推断实际绘制值。

如果块只有一个 `inline-block` 子项，就可以按分配到的宽度测量子项中的文字和行内图标。子项的边框盒宽度必须为 `100%`，外边距为零，垂直居中且高度足以覆盖父级行框。父子双方都必须明确指定行高。子项内部保留正常换行和长单词的紧急换行。混排行、自动宽度和基线对齐仍沿用原子行内布局。

即使后面的表格使祖先元素的总高度无法确定，位置已得到证明的前置块仍可返回 `offsetLeft` 和 `offsetTop`。直到文档根元素的各级块都必须采用静态定位和水平书写模式，自身布局已得到证明，无浮动、滚动或中间包含块，且 `body` 的内边距边缘与文档原点重合。此证明不能确定表格或其祖先元素的尺寸。

执行桥分别验证 `scrollWidth` 和 `scrollHeight`。如果不自动换行的单行 `pre` 内容具有已验证的行高和明确的纵向边界，即使字形宽度是近似值，也能确定纵向范围。只要普通的非原子内联元素不引入定位、原子内联内容、生成文本、换行或影响几何的未知项，边界内容可以拆分在这些元素中。可能留下空行的硬换行需要不依赖字体的行高，并且换行元素与块必须具有相同的具体字体大小和行高。末端外边距或内边距的影响不确定时，受影响的轴保持未知。如果元素在回放稳定前移动且无法获取最终盒子，后续回放可在原有布局预算内测量调用时的客户区尺寸或偏移尺寸。原路径仅用于安排测量，不能用来获取另一个元素的尺寸。如果同一次更新使观察目标移动，执行桥会在通知交付时测量尺寸变化。无法测量的值仍为未知。

处理同一批初始注册或一次滚动通知时，工作线程在调用每个观察器的回调前按注册顺序测量其目标。所有已确认且发生变化的条目通过一次调用传递。没有条目时不调用回调。回调对文档的更改不会影响本批已采集的几何信息。下一个观察器检查当前文档。新注册的目标在单独的通知中处理。

在视口当前位置再次检查不会触发 `scroll` 事件。页面已在顶部时，自动滚动检查的第一站也遵循此规则。在即时滚动模型中，`window.scrollTo()` 保留未指定轴的当前偏移量。监听器内再次滚动不会改变外层监听器请求的动画帧归属。需要实际移动的平滑滚动请求和非有限坐标会保持当前位置不变并增加 `measurementReads.unresolvedScrolls`。

每次 `IntersectionObserver` 注册都单独保存待处理通知和阈值历史。取消后再次观察会创建新的注册。观察目标消失或移动到无法测量的最终盒子时，回放可以在移动前后测量当时的实际目标。仅当序列化的文档、样式表、URL 和元素身份均一致时，才可复用尺寸通知的测量结果。滚动视口时，执行桥只应用一次滚动偏移量。对于固定定位或粘性定位的子树，若视口位置不确定，则保持未验证状态。执行桥先根据测得的文档范围规划滚动，再将响应限制为所请求的目标。布局预算保持不变，合并模型中随时间变化的样式仍为未解析。

首次获得已知观察结果后，仅在相交状态改变或比例跨越指定阈值时触发回调。用未经舍入的比例与已排序的阈值比较，等于阈值时归入上方区间。零面积目标接触根边界或位于根内时比例为 1，分离时为 0。未确定的检查保留上次通知状态。所有检查仍计入证据。

字面值 `min-width: fit-content` 保留为 `minWidth` 的 `fit` 关键字，网页查看器直接应用它。水平弹性项中的纯文本标签若禁止换行、溢出可见、宽度为自动且没有最大宽度和宽高比限制，则其自动最小宽度与该值等效，因为最小内容宽度与最大内容宽度相等。其他情况在近似布局中仍未得到证实。

换行的 `fit-content` 文本使用可用宽度，以自然宽度为上限。如果自动调整大小的纵向弹性容器比受百分比最大宽度限制的子项更矮，可以按已解析的列宽重新测量。这些近似值无法证明字体加载时机、`content-visibility: auto` 跳过或记忆的高度，也不能授权恢复滚动。

[遮罩层](https://www.w3.org/TR/css-masking-1/#the-mask-image-rendering-model)影响绘制结果。标准和受支持的带前缀遮罩层声明保留绘制诊断，同时允许测量 CSS 盒子。仅当原始声明列表与模型一致、没有竞争的内联简写或重复声明，且没有未知样式表或可能启用动画的重要规则可以覆盖它时，测量桥才会排除内联 [`animation-name: none`](https://www.w3.org/TR/css-animations-1/#animation-name) 对测量的影响。此判定仅用于几何测量，保留动画证据。

列表标记几何遵循 [CSS Lists 3](https://www.w3.org/TR/css-lists-3/)：`outside` 位置的标记位于列表项首行基线之前，因此图像标记只有在图像高于该行时才会增加首行高度。在带有附加 `marker` 字段的模型中，携带标记片段且尺寸有限的 `list-marker` 子盒是文本标记的正面几何证据；`none` 和空文本没有标记几何。未解析的位置、内容或字体证据、缺失的盒以及标记特有的布局证据会使读取保持未知。图像标记尚未布局。既有的窄范围证明仅在图像位于 `outside`、水平 LTR 上下文已证明、没有任何 `::marker` 规则可能改变标记度量、图像是已证明的本地 PNG、GIF 或 SVG 资源，且实际高度不超过列表项首行基线时回答读取。`inside` 图像、渐变或其他尺寸未知的图像、过大的图像以及不确定的样式证据保持未解析。没有 `marker` 字段的旧模型使用保守重建：每个胜出的 `list-style` longhand 只取自身 component（包括省略时的 reset）；文本标记仍保持未知，而相同的小型 outside 图像证明继续适用。

即使属性没有基础声明，动画也可能改变几何尺寸或位置。展开时将胜出的动画声明保留为未建模证据。仅当动画名称明确、所有样式表均可读取，且所有同名关键帧定义只改变支持的颜色、不透明度或盒阴影时，布局读取才可以忽略其几何影响。绘制仍未验证。缺失定义、规则冲突、自定义属性、变换或滤镜会使几何信息保持未证实状态。

即使 `@keyframes` 可能写入 `--gap`，与该变量无关的 `height: 100%` 仍然有效。展开阶段沿祖先链解析自定义属性时会检查动画可能写入的值。受动画影响的值仍然未知，因此 `width: var(--gap, 42px)` 不能直接使用回退值。通过其他变量间接引用时也遵循此规则。本地声明可以替换继承值。若检查过程中动画名称本身需要变量替换，则保留未确定的依赖关系以避免递归。旧模型的 `propertiesUnknown` 标记仍会阻止确认全部属性。

当高度和包含块的内容宽度均已确定时，正常流中的行内替换元素即使没有固有宽度也可以使用百分比宽度。例如，在 220px 的内容区域内使用 `width: 100%; height: 32px; box-sizing: border-box`，若内边距和边框能放入该区域，边框盒为 220px × 32px。最终排行时仍按百分比计算。基准宽度未知、高度为自动且没有独立尺寸证据或约束不受支持时，尺寸仍未确定。

当内联 `font-weight`、`font-family` 或 `color` 的值是单独的 `var()` 时，展开阶段先在继承的自定义属性环境中解析它，再比较声明的重要性。支持 1 到 1000 的数字字重、`normal`、`bold`、支持的字体列表及不依赖上下文的颜色。替换不会将独立的词元拼成新的数字或标识符。保留源文本。如果存在未知样式表、动画可能影响该值或结果不受支持，该值保持未解析。已解析的字体名称不能证明字体文件可用。

交叉观察器回调尚未触发时，布局反馈会使用回调前的当前属性。实际匹配的动画仍会阻止相关属性的判定。最终发布的展开结果保留执行稳定后的保守判定。内联尺寸与偏移量可使用已证明的继承自定义属性长度。[深度为 0 的平移](https://drafts.csswg.org/css-transforms-2/)仍保留包含块。[滚动锚定](https://drafts.csswg.org/css-scroll-anchoring-1/)不决定盒子尺寸。只有证明没有贡献时，才从[可滚动溢出区域](https://drafts.csswg.org/css-overflow-3/#scrollable)排除被裁剪的内容和固定定位的后代。外露文本和不确定的[包含块](https://drafts.csswg.org/css-position-3/#def-cb)仍可能阻止得出数值。

对于 `grid-template-columns`，已确定类型的显式轨道列表（包括固定次数的 `repeat()`）只提供 `gridTemplateColumns`。支持的 `repeat(auto-fit, minmax(…, 1fr))` 在最小值为非负长度或百分比时只提供 `gridColumnMinimum`。编译后的规则、内联 CSS 和已解析的样式对象均遵循这一区分。两种形式按同一 CSS 属性比较优先级。内联值优先于普通作者规则，胜出的重要规则会替代落败的内联值。未知值仍保持未确定状态。

命名网格模板区域和命名网格定位是增量 v1 样式词表中的一等类型值（[#1019](https://github.com/de-novo/dui/issues/1019)）。`grid-template-areas` 映射到 `gridTemplateAreas`（`none`，或按 CSS Grid 1 §7.3 校验的矩形 `gridAreas` 矩阵——空单元格 `.` 为 `null`，命名单元格为合法 `<custom-ident>`，最多 4,096 个单元格和 65,536 字节）。非矩形命名区域、列数不一致的行、空字符串以及不支持的语法都保持未解析，绝不猜测矩阵。`grid-template` 和 `grid` 简写分解为 `grid-template-columns`、`grid-template-rows` 与 `grid-template-areas`（`grid` 还包含 `grid-auto-*`），包括区域行形式中省略的行轨道尺寸默认取 `auto`（CSS Grid 1 §7.4–§7.5）；显式方括号线名保持未解析。`grid-area`、`grid-row`、`grid-column` 和四个 `grid-*-start`/`end` 长写中的命名定位按 CSS Grid 1 §8.3 映射为类型化的 `gridLine` 值（`name`、可选非零整数 `index`、可选 `span: true`），以便布局直接相对 `gridTemplateAreas` 解析裸区域名、隐式 `<name>-start`/`<name>-end` 网格线和命名 span。分别需要 `StyleProperty(GridTemplateAreas)`、`GridAreasValue` 与 `GridLineValue` 读取器特性。

**测量不确定时的网格预览。** 执行期间收到非有限测量值时，只有在最后一轮布局结束后，才可在未解析的 `gridTemplateColumns` 值的 `refinement` 中加入预览。原文、原因、来源和内联属性均保留。显式列列表中只有一个变量且替换后尺寸为非有限值时，预览可使用作者声明的单列回退值。若唯一含变量的 `calc()` 列无法解析，预览采用 `auto` 内在尺寸。每处近似都会记录 `unverified-grid-preview` 诊断。预览不参与应用测量，整个屏幕仍标记为 `layout-read-unknown` 并排除在比较之外。

**隐式网格轨道。** `gridAutoFlow` 按行或按列放置项目。`gridAutoColumns` 和 `gridAutoRows` 列表在各自轴的隐式轨道上循环使用。显式轨道保留原位。密集放置和不支持的轨道列表仍未解析。对于水平书写的网格，当指定宽度、实测边框盒宽度和宽度上下限均为同一正像素值时，仅行内尺寸包含不会改变行内尺寸贡献。查询容器还需证明没有适用的查询依赖它。

对于弹性或网格父元素内自动宽度的水平网格，测量桥可以将行内尺寸贡献与子元素的最终布局分开。空的行内贡献保留内边距和边框。子元素按分配的宽度测量，并将块尺寸反馈给父元素。只有在 4 次计算内稳定的尺寸才可采用。嵌套包含、未知轴、适用的查询和不支持的定位仍未证实。

编译后的颜色声明支持 148 个不区分大小写的 CSS 命名颜色，表示为绝对 sRGB 值。使用该值的属性决定标识符是否表示颜色。同名的字体族仍然是字体族。两种画布文档均使用显式的 `boxSizing` 值，缺少时不设置。

当帧记录不可用或被拒绝时，画布保留不可渲染的占位符。每个启用的无浏览器执行都默认记录有上限的 Canvas 2D 帧。这适用于显式的 `dui expand --execute` 运行，也适用于查看器为 `dui map` 生成的归档进行的后台或热重载执行；`--execute-canvas-frame` 仍作为兼容性空操作被接受。执行检查点可通过 `recorded` 状态和 `data-dui-canvas-frame` 字面量携带完整的 HTML Canvas 2D 近似帧。版本 1 包含 `version`、固有 `width`、`height` 和有序 `commands` 数组，支持路径、裁剪、矩形、文本、纯色样式、绝对变换、虚线、保存及恢复和 source-over 合成。只有无裁剪且使用单位变换的全幅清除才可丢弃此前绘制。保留状态栈并拒绝复用已丢弃的路径。位图重置后重新开始。外部图像、像素依赖、不支持的状态、不完整的路径或超限均保留占位符。每个画布各轴上限 4,096、总计 4,194,304 像素、4,096 条命令和 128 KiB，最多记录 8 个画布。选择精确时间状态时，画布证据和帧来自该检查点，而不是最终的组合文档。渲染器再次验证数据。动画完成、字体和布局准确性仍需单独验证。在 390×844 和 1440×920 下与独立浏览器像素比较并单独检查周围内容。

版本 2 增加 `["gradient", style, kind, coordinates, stops]` 和 `["drawImage", frame, ...rectangle]`。每次填充或描边时为线性、径向和锥形渐变生成快照，最多包含 32 对偏移量和颜色。复制时使用绘制当时另一个已记录的 HTML 或离屏画布的完整快照。矩形参数为 2、4 或 8 个，最多复制 8 次，源像素合计不超过 4,194,304。命令和字节计入目标画布的限额。拒绝嵌套复制、自身复制、像素读取、位图转移以及无法解析的源。不使用这些操作的帧仍为版本 1。

无浏览器客户端在本地解码没有请求体的 `data:` URL 的 `GET` 请求。精确匹配的资源声明优先。编码后的 URL 每次请求最多 1 MiB，每个工作进程累计最多 8 MiB。超出限额、使用其他方法、带请求体或要求完整性校验的请求保持待定。格式错误的数据会失败。fetch 诊断的 URL 字段仅记录 `data:` 协议。应用仍会收到响应 URL 和字节。

独立选项 `--execute-virtual-clock` 让客户端的 `Date.now()`、无参数的 `new Date()` 和 `Date()` 从固定时间起点随虚拟时间推进。性能计时使用同一起点。默认时钟和服务器时钟保持固定。由数字组成的 `Path2D` 作为独立路径重放，省略浏览器忽略的非有限路径坐标。

如果已执行的自定义元素具有已证实的节点路径，查看器卡片可以通过惰性 span 保留记录的light DOM。宿主仍为近似呈现。网页渲染器可选的 `--boxes-out` 报告以 CSS 像素为单位，通过 `controlClipping` 记录正常流中的控件被局部 hidden 或 clip 溢出边界部分裁剪的情况。排除可滚动的轴、完全隐藏的控件和不支持的变换。未记录不能证明可见性。保留原始页面上相同的裁剪。

## 1. 原则

1. **声明，而非观察。** 模型只记录代码所说的内容。它不运行处理函数，不调用 API，也不启动浏览器。捕获结果留在[捕获上下文](domain-model.md#2-实体值对象与标识)中。
2. **不编造。** 只有运行时才知道的值是 `opaque` 表达式。适配器读不出的类型是 `unknown`。无法映射的语法是 `placeholder` 节点。无法解析的样式是 `unresolved` 值或 `unresolvedStyle` 条目。每一项都保留源码文本或原因。
3. **每个事实都有位置。** 界面、组件、槽位、节点、样式、token、列表项 schema 和边都带有源码位置。可能来自不同来源的事实带有 `origin`：`syntax`、`compiler` 或 `inferred`。`inferred` 表示由 AI 或启发式填补的空缺。
4. **确定性。** 相同的源码产生相同的字节。模型没有时间戳，也没有绝对路径。顶层列表按标识符排序。子节点保持源码顺序。写入方省略缺失的可选字段、`false` 标志以及空列表和空映射。
5. **语言中立。** 布局、状态、导航和样式使用中立术语。每个适配器把自己的语法映射到这些术语上。

## 2. 文档

v1 可选字段 `builtCssCascade.keyframes[].unconditionalEndTranslation` 记录编译后无条件定义中唯一显式 `to` 或 `100%` 端点的完整变换。`x` 和 `y` 均为有限的 `px` 长度。旧模型等缺少该字段时，端点仍未证实。提取器仅接受单个平移，且只允许写入 transform 和 opacity。条件定义、重复端点或不完整定义均省略此字段。 可选字段 `executionTimeState.quietMs` 表示截至该次捕获的已证实静默时长（毫秒），不能证明更早读取时的动画阶段。

v1 可选字段 `builtCssCascade.keyframes[].unconditionalStartTranslation` 记录具有已证实终点的单个显式 `from` 或 `0%` 位移，单位为 `px` 或 `rem`。仅当延迟为零且初始缓动连续时，虚拟文档时间零点的实时相交读取才能使用它。它不提供不透明度或之后的几何信息。

仅当文档时间轴上运行的单个动画具有唯一定义、方向为 normal、迭代 1 次、合成为 replace、延迟和时长均为 0、填充为 forwards 或 both 时，视觉测量才可将平移与祖先矩阵合成。此时结束后阶段始于时间 0。内联时长 0 可以覆盖已证实为普通优先级的样式表简写。变换冲突、时间或胜出声明不确定时，视觉几何仍未知。平移与原点无关。不透明度、滚动溢出和其他关键帧效果仍未经验证。

如果根目录的 `index.html` 没有其他竞争入口，且 `dui.json` 只包含 `sourceInputs`，dui 仍按 HTML 发现页面。可以使用内联对象或相对于项目的 JSON 路径。`dui map PROJECT` 验证输入，将 `source-inputs.json` 保存在 `source-model.json` 旁边。`graph.json` 和 `report.json` 都指向保存的输入。将 `RUN` 换成映射的输出目录，运行 `dui expand RUN/source-model.json --screen route:/ --width 390 --height 844 --execute --out expanded.json` 即可重放。首次访问只补充缺少的槽位和表达式，保留项目提供的值、来源、环境、响应和重放步骤，包括在 `default` 中声明的内容。显式主机、其他发现设置、URL 或构建目标、`--capture` 和 `--html-dir` 各自沿用原有的发现规则。

对于没有共同入口或可验证链接的本地文档集合，使用 `dui map PROJECT --html-dir DIR`。`DIR` 是项目相对目录或 `.`。此模式选择具有显式 HTML 根元素、标题和正文内容的独立 UTF-8 `.html` 和 `.htm` 文件。跳过隐藏路径、依赖目录、符号链接和带有元刷新指令的文档。路径段可包含字母、数字、点、下划线和连字符。上限为 16,384 个目录项、每个文档 1 MiB、全部 HTML 共 16 MiB。超出任一上限则生成失败。路由和资源路径均以 `PROJECT` 为根。显式链接可连接所选文档，但不会扩大选择范围。归档记录 `sourceEntries` 和 `screenDiscovery.htmlDirectory` 以便重新加载。文件路径不能证明公开 URL 或执行成功。此模式不会获取远程样式表或把任意页面的字体应用到全部文档。样式表序列不同时，共享级联保持未验证状态。使用 `--capture` 时应另选可运行的项目。

使用 `dui map PROJECT --html-dir DIR --direct-only` 可仅选择该目录直属的独立文档。选择文档时跳过子目录，对所选层级应用相同的限制。链接的资源仍以原项目为基准解析。若未选中任何文档则操作失败，不会扩大搜索范围。归档将 `screenDiscovery.htmlDirectoryScope` 记录为 `direct`，重新加载时会纳入同一目录中新增的文档并排除子目录中的文档。未记录范围的旧目录归档保留递归选择。遇到未知范围时停止重新加载。选择范围外的文件仍未评估。

在静态 HTML 中，解析器插入的经典脚本以该脚本之前、非惰性标记中的第一个 `<base href>` 为基准解析 `src`。后面的基准地址不影响先前的请求。文档 URL 仍决定源和路由。如果先执行的脚本在文件加载前更改了解析后的 URL，查看器会保留带标记的静态回退视图。文件缺失时不会在 `dist/` 下再次查找。

每种执行模式都在解析完成的 DOM 和可用的本地样式表上按 [HTML 标准顺序](https://html.spec.whatwg.org/multipage/parsing.html#the-end)运行同一个文档生命周期。阻塞解析器的经典脚本在 `loading` 状态下按文档顺序执行，每个脚本之后先排空其微任务，外部文件还会触发脚本元素的 `load` 事件。内联经典脚本的调度属性仍然无效。随后就绪状态随 `readystatechange` 变为 `interactive`，延迟经典脚本与模块脚本在同一个保持文档顺序的队列中执行，每个脚本的微任务排空后才执行下一个。`DOMContentLoaded` 在 `interactive` 状态下派发。异步脚本在此之后、就绪状态变为 `complete` 之前按文档顺序执行；随后窗口收到 `load` 和 `persisted: false` 的 `pageshow`。该过程只在完整树上重现就绪状态，不模拟流式解析，也不在脚本之间推进虚拟计时器；异步脚本的文档顺序是对标准所允许的并发获取行为的确定性处理。执行报告以 `lifecycle.phases` 和 `lifecycle.events` 记录生命周期，静态文档验证要求该证据。报告中的 `executedDeferredScriptCount` 计入外部脚本总数。外部经典脚本含 `async`、延迟脚本与显式引导脚本并存、待处理请求发生变化、完整性或 UTF-8 校验失败时，保留带标记的静态回退视图。脚本执行本身不能证明生成元素的身份。

仅含同步经典脚本、没有显式引导脚本或独立入口的静态文档也按相同顺序进入就绪状态，此时延迟队列为空。工作进程在执行下一个脚本前处理完当前脚本的微任务。外部脚本的 `load` 事件先于文档就绪。工作进程在执行前再次检查待处理的脚本请求。

脚本请求受阻时，`execution.evidence.primaryScriptBlocker` 记录最先发现的原因，`scriptBlockers` 列出经去重和排序的全部原因。覆盖率工具检查首个原因是否在列表中，仅对旧报告使用消息前缀。

对于带 `crossorigin="anonymous"` 的跨源同步经典脚本，可信的构建方可提供随该构建记录的公开 HTTPS 响应。在构建根目录下放置 `dui-scripts/<html-sha256>.json` 和 `dui-scripts/<body-sha256>.js`。占位符分别替换为原始 HTML 字节和传输解压后的响应正文字节的 SHA-256 小写十六进制摘要。每个含查询参数的完整解析 URL 记录一份响应。构建方为响应元数据负责。摘要校验一致性，不能证明发布者身份。

```json
{
  "version": 1,
  "htmlSha256": "<html-sha256>",
  "responses": [{
    "url": "https://assets.example/lib.js?v=2",
    "finalUrl": "https://assets.example/lib.js?v=2",
    "redirected": false,
    "status": 200,
    "contentType": "application/javascript; charset=utf-8",
    "accessControlAllowOrigin": "*",
    "sha256": "<body-sha256>"
  }]
}
```

工作进程在运行文档脚本前检查全部响应。仅接受直接返回 200、允许通配符 CORS 且采用 UTF-8 的 `text/javascript` 或 `application/javascript` 响应。若指定完整性摘要，必须匹配最强算法。每份文档最多 32 个请求，元数据上限 64 KiB，单个正文上限 2 MiB，去重后正文总量上限 8 MiB。报告按 URL 和摘要标识 `recorded-script`，缓存跟踪元数据和正文。遇到重定向、凭据、证据缺失、字节变化、异步或延迟执行、记录代码中的动态导入时，保留带标记的静态回退视图。不会发起网络请求。

离线命令 `node scripts/package-viewer-scripts.mjs CAPTURES NEW_DIR URL HTML [URL HTML ...]` 将可信响应记录打包到新的 `dui-scripts` 目录。每一对参数是文档 URL 和构建后的 HTML 文件。对每个外部请求，使用含查询字符串的绝对 URL 的小写 SHA-256 作为文件名。无换行的精确 URL 使用 `.url` 后缀，含末尾空行的单个 HTTP 响应头块使用 `.headers`，未压缩的正文使用 `.body`。记录方必须实际观测到匿名 GET 直接返回的公开响应。工具先验证整批输入再创建目录，不拉取或执行脚本。缺少完整性信息时，后续记录不能证明早期构建收到的内容。

文档执行要求根节点具有高置信度的 `static-html-document` 证据，且无运行时错误。工作进程在应用运行前按 DOM 对象身份记录原始路径。执行报告中的 `shippedXpath` 表示原始路径，`xpath` 表示当前位置。移动元素保留身份，克隆或设置属性不能获得原始身份。每次展开都按前序遍历为元素和非空文本分配各不相同的 `runtime-dom@` ID，作用域仅限该次展开。

选定具体时刻时，工作进程会随该时刻的树记录客户端挂载状态、路由监听器和历史记录、原始文档元素的身份、网络响应、等待中或失败的请求以及存储读取次数。之后的挂载或标题恢复不能证明较早的快照有效。合并视图使用最终观测值。致命错误、用于缓存验证的产物读取记录以及可选时刻列表仍覆盖整个运行过程。

在所选时刻的执行报告树中，具有影子根的宿主节点记录版本 1 的 `shadowBoundary`。缺少此证据的旧报告无法证明投影关系。封闭根只公开版本、模式和 `omitted` 判定。开放根最多统计 2,048 个节点的结构，不进入嵌套根，也不将影子树中的文本或 CSS 复制到文档中。统计被截断时，投影保持未确定。

两种投影可保留普通树的可见内容。对于 `empty-live-region`，没有普通子节点的宿主只允许一个显式设置实时通知的空 `alert` 或 `status`。它必须绝对定位，裁剪区域为零，溢出隐藏，尺寸和外边距受限，且无其他影子内容或采用的样式表。报告保留角色和实时通知设置，不声称能复现辅助技术的播报。对于 `default-slot`，工作进程检查所分配节点的对象身份。开放根必须只包含一个没有属性的空插槽，且没有采用的样式表。分配的节点必须与宿主的普通子节点逐个为同一对象且顺序相同，最多 16,384 个。CLI 在使用树进行执行验证或布局反馈前核对计数和子节点类型。其他投影保留带标记的静态回退。此变更仅向报告添加证据。渲染作用域内的内容前，必须先在带版本的模型中表示作用域和祖先关系。

只有当宿主确认元素及其原有样式属性匹配，且执行时的无条件声明具有相同的属性名、文本、值和重要性时，才保留内联声明的源码位置。运行时缺少属性不能证明其与无法确定的原始属性相同。仅在运行时存在的声明保留运行时位置。

> 2026-12-25：英文版重写了接受静态文档脚本所改页面的规则：以执行结束时的页面为准；运行时添加的元素标为 `runtimeOnly`，并以 `data-dui-added-in`（最近的原始元素的位置）说明其所在；用相同输入运行两次，若结果不同则以 `executed-runs-differ` 标为未验证。旧规则的段落已删除。本译文尚未同步。
> 2026-12-25：英文版新增规则：页面绘制之后出现的错误（无人处理的 promise 拒绝、计时器和事件中的错误、`reportError()`）不会终止执行，而是连同源码位置记录在 `errors` 和诊断 `page-errors` 中。本译文尚未同步。

如果首次执行文档时只报告脚本错误，并记录了 `getBoundingClientRect()` 返回非有限值，布局桥可重试一次。仅传递请求的路径（最多 256 个）。重试时根据读取时刻的新快照计算布局（最多请求 6 次），包括变更回调前已添加的元素。实时测量结果使脚本得以继续调用 `getBoundingClientRect()` 时，同一次重试可在原有限制内测量新路径。最终执行也必须再次确认每条新增的实时测量路径。重试失败时，`requestedSites` 和 `confirmedSites` 以最初请求的路径为准。仍须通过原有的资源、DOM 和布局检查。重试和最终执行都必须确认每条请求路径在读取时的测量结果，且读取记录未截断、没有非有限值。成功时 `layoutBridge.recoveredRectangleSites` 记录路径数。失败时保留标明为静态结果的画面。 重试未成功时，原始失败报告的 `layoutBridge.rectangleRetry` 会记录请求路径数、快照数、回复数、读取时确认的路径数，以及可获得的非有限值答复数。未确认的路径按快照分别计数，并列出最多 32 个不同的未建模 CSS 属性名。跟踪记录区分模型属性值未确定和声明未建模两种情况。覆盖率报告只保留计数、标志和 `layoutIssues` 中的固定类别。这些诊断不提供几何数值，也不替换原始错误。

实时矩形读取成功后，同一次重试也可以根据调用时已完整确认的盒子测量后续的 `offsetWidth`、`offsetHeight`、`clientWidth` 和 `clientHeight`。最终执行必须按相同的路径和 API 顺序重新测量，包括重复调用。尺寸读取不能确认同一路径的矩形读取。成功后，`layoutBridge.recoveredSizeReads` 单独记录这些调用的次数。两类读取共享相同的限制。达到上限后，属性数量不同即可排除之前的快照。数量相同时仍须核对完整文档的摘要。

重试失败时，`unresolvedSiteSnapshots` 统计初始请求路径未解析的次数，`unresolvedDependentSnapshots` 统计新增请求路径未解析的快照数。两者的原因都计入 `layoutIssues`。对于选中的执行，`rectangleMisses` 分别统计无法再测量不同文档（`layoutLimit`）、没有可用回复（`noReply`）和回复中缺少完整矩形（`missingBox`）的次数。最多统计 128 次尝试。多次尝试可以共享同一快照，脚本也可能因其他原因失败。缺少执行器证据时为 `null`。旧报告可省略这两个新字段。 覆盖率和发布就绪报告按观测到的未命中类型组合将脚本执行受阻的用例计入 `rectangleGroups`。每个用例只计一次，评分不变。

新到达的调用需要重新布局时，其路径会加入重试的 256 KiB 回复优先集合。主机优先保留这些路径已证实的矩形，然后才考虑可选的兄弟元素几何信息。路径不含坐标，也不改变快照标识。文档未变化时，重复读取仍使用同一份回复。缺少的框保持未知。如果回复超过限制，主机会先移除可选矩形中单独的尺寸、偏移量和观察器测量值。可见性标记、变换的不确定性以及不同于布局坐标的视觉坐标会保留。如果仍然超出限制，主机会省略这些可选矩形。

只有原始元素唯一且除 `style` 外的直接属性均未改变时，才能使用静态样式和资源证据。内联证据还要求 `style` 原文相同。子节点列表、属性、字符数据或样式表变化后，展开会在运行时树中重新匹配选择器。这包括 CSSOM 修改、禁用样式表和采用样式表。如果所有初始样式表均可读且均被明确禁用，并且没有其他样式表，即使运行时层叠为空，也会保留匹配的内联声明。

工作进程在调度之前将 `setTimeout` 和 `setInterval` 的延迟转换为 32 位有符号整数。负值按 0 处理。例如，1000.8 ms 和 1000.2 ms 都变为 1000 ms。在同一时刻以相同优先级调度的回调按注册顺序执行。如果模型无法表示提供或选中的时刻，或缺少任一截断标志，则省略整个 `executedDocument.time` 字段。执行报告保留原始观测值。

每个 `setInterval` 回调及其零延迟后续任务都属于当前触发时刻。下一次触发沿用原来的取消 ID，在时间和优先级相同的已有任务之后排队。例如，文档在 500 ms 时稳定，定时器在 1,000 ms 和 2,000 ms 时触发并在第二次触发时自行取消，则提供 `t1000` 和 `t2000`，不会添加 `t3000`。

只有在某个时刻的工作完成后，才会提供该时刻（[#1479](https://github.com/de-novo/dui/issues/1479)）。当处理上限中止执行时，待处理任务只能证明存在一个截止时刻，不能证明该时刻会改变什么。工作进程不提供待处理任务中最早的状态时刻及其后的所有稳定后时刻，因此因上限而遗留的零延迟后续任务也会撤回它所延续的时刻。截止时间晚于稳定后 10000 ms 的待处理任务会设置 `beyondHorizon`。如果仍有截止时间在范围内的待处理工作，报告的 `timeStates.unfinishedFromMs` 记录其中最早的状态时刻。合并文档可能缺少这些工作的效果，且相应的值没有 `time-dependent` 标记，因此外壳会添加 `timer-drain-incomplete` 诊断，并将 `execution.verification` 报告为 `{ "status": "unverified", "reason": "timer-drain-incomplete" }`。文档仍会绘制，但 Chrome 参考审计和几何比较会排除该屏幕。此前已完成的时刻仍可作为精确状态选择。选择被撤回的时刻会以 `not-an-offered-due-time` 失败。例如，页面在 500 ms 稳定，完成了 600 ms 的定时器，700 ms 处的零延迟循环仍在运行，且从未到达 800 ms 的定时器，则提供 `settle` 和 `t600`，`unfinishedFromMs` 为 700。

如果布局反馈改变了稳定时刻，可选时刻以最终执行为准。首次探测可能需要先测量盒子，才能判断请求的时刻是否早于稳定时刻。

对于未声明响应的 `fetch` 和 `XMLHttpRequest` 请求，只有无请求体、无应用设置的请求头的 GET 请求才能使用静态文件或固定的远程响应。本地响应必须来自普通文件。明确要求包含凭据的跨源请求不能重放。请求头无法读取时也会暂停重放。URL 包含凭据时请求失败，仅记录源。待处理请求只记录 `hasAuthorHeaders`，不记录请求头名称和值。宿主仍会拒绝旧报告中请求头列表非空的请求。显式指定的响应仍标记为模拟数据。其他请求的 URL（包括查询参数）仍可能出现在报告中。

对于已获得响应的 `XMLHttpRequest`，工作进程按 `responseType` 转换原始字节。`blob` 和 `arraybuffer` 均保留准确的字节范围。已知内容类型时，Blob 会保留该类型。文本按 UTF-8 解码，空或无效的 JSON 返回 `null`。读取非文本响应的 `responseText` 会抛出 `InvalidStateError`。本地文件、已声明响应和获准使用的离线副本遵循相同规则。转换不会扩大资源访问权限。

工作进程支持非模态 `dialog` 的 `close()` 和 `returnValue`。再次关闭已关闭的对话框不会改变返回值或事件队列。对话框打开时，先分派 `beforetoggle`，然后重新检查状态。如果仍然打开，则移除 `open` 并保存传入的返回值。虚拟调度器按对话框合并待处理的 `toggle` 事件，并为每次完成的关闭操作分派一次 `close` 事件。不支持模态顶层渲染、焦点恢复或 `showModal()`。

对于顺序不同、重复或带条件的样式表，`documentStyle.pageStyles` 将每个 HTML 文件关联到一个有序分组。相同分组共享本地已编译的样式表。内联 CSS 仅保存其源码切片以及原始 HTML 的字节、行和列偏移（不含偏移的旧版遮蔽内联源码仍可读取）。展开时只选取目标文件的分组与字体证据，依次独立解析各样式表，并移除源池。缺失或远程样式表保持未知。若不支持所属元素的条件，该组的字体适用性也未经验证。源池与每个有序序列的上限均为 16 MiB，每个序列最多 256 个样式表。超出限制的样式表会从归档中省略，在受影响分组中记录为未知样式表并附带未验证诊断，同时保持该组的字体适用性未经验证，从而在不影响无关页面的前提下保持有界提取。

HTML 中重复的 `data-*` 属性保留首个值和 `html-parse-recovered` 诊断。只有规范化后的名称、解码后的值以及是否显式赋值都一致，且无其他解析错误时，文档结构才能继续作为依据。后缀必须由一个或多个 ASCII 字母、数字、连字符、下划线或句点组成。数据属性值冲突、脚本来源属性重复或文档末尾的语法错误仍会导致 `incomplete-document`。样式表发现、挂载节点的祖先分析和脚本枚举采用同一规则。脚本来源、执行顺序、文档变更和组件来源仍需单独证明。

以下两种情况也保留 `html-parse-recovered` 诊断和原始字节位置。普通 HTML 元素或 HTML 中的 SVG 根元素出现重复的 `class` 属性时，即使首个值为空，也只保留该值，不合并类名。此例外不适用于脚本与样式元素、文档根元素、MathML 或外部命名空间内部的属性。

在普通 HTML 流中，如果空的行内元素之后出现无匹配的普通结束标签，随后直接父块关闭，且中间只有 HTML 空白，则可以忽略该结束标签。父块关闭前的空白仍属于行内元素。解析器不会猜测或改写标签名称。涉及格式元素、表格、模板、外部命名空间、其他插入内容或混合恢复类型时，文档仍被视为不完整。

块元素可以隐式结束段落。当同一正文作用域内的块元素结束后出现无匹配的 `</p>` 时，即使中间有文本或已闭合的格式元素，解析器插入起始标签长度为 0 的空段落，并保留 `html-parse-recovered` 诊断。此规则要求已记录隐式关闭，没有其他解析错误，也没有跨越表格、模板、外来命名空间、格式元素或按钮的作用域。脚本执行和渲染仍需分别验证。

当 `tr` 或 `col` 直接出现在 HTML `table` 下时，解析器在首个子元素前插入省略的 `tbody` 或 `colgroup`。连续的同级元素共享该分组。分组的起始标签长度为 0。分组与首个子元素的字节位置相同，但模型 ID 不同。CSS 选择器和执行路径都会识别该分组。显式分组保持不变。若表格内容需要移位，文档仍被视为不完整。

```mermaid
flowchart LR
  F[files] -.-> L((locations))
  S[screens] --> C[components]
  C --> SL[slots]
  C --> N[node tree]
  N -->|instance| C
  N --> ST[style declarations]
  ST --> T[tokens]
  SL --> IS[itemSchemas]
  N -->|list itemType| IS
  E[edges] -->|from| N
  E -->|to| S
```

| 字段 | 内容 |
| --- | --- |
| `schemaVersion` | `1` |
| `extractor` | 写出模型的适配器的 `name` 和 `version` |
| `files` | 相对项目的 `path`（`/` 分隔）、`language`（`typescript`、`vue`、`swift`、`kotlin`、`dart`、`css`）、所读字节的 `sha256`，以及它 `imports` 的项目文件。热重载使用这些摘要和导入图 |
| `screens` | `id`、`name`、路由器声明时的 `route`、根 `component`、`origin`、`location` |
| `components` | `id`、`name`、`location`、`slots`，以及一个 `root` 节点 |
| `itemSchemas` | 集合项的形状：`id`、`name`、`fields`（`name`、`type`、`optional`）、`origin`、`location` |
| `tokens` | 设计 token：`id`、按原样书写的 `name`、`group`、`value`、可选的 `modes`、`syntax`，以及 `location` 或 `package` |
| `edges` | 导航：`id`、触发节点 `from`、`kind`、`to`、`origin`、`location` |
| `diagnostics` | 适配器要报告的其他内容：`code`、`message` 和可选的 `location` |

**位置**由 `file`、从 1 开始的 `line` 和 `column`（column 按 Unicode 标量值计数），以及从 0 开始的 UTF-8 字节偏移 `start` 和 `end`（不含 `end`）组成。

<a id="action-replay"></a>
**操作重放。** 可选的 `executedDocument.replay` 用用例 `id` 和 `initialState` 标识一次执行。`steps` 按序保留全部 1–16 个操作，包括重复的操作。每步记录 `kind`（`focus`、`input`、`click`、`select`、`deselect` 或 `key`）、原样匹配的 `targetId` 和 `outcome`。只有 `input` 记录 `sampleId`。[输入计划](web-viewer.md#replay-example)提供样本值，最多 512 个 UTF-16 代码单元。轨迹省略该值、Cookie 和存储内容。用例、目标和样本 ID 各包含 1–128 个 Unicode 标量值，不含空白或控制字符。

`select` 和 `deselect` 要求提供 `optionId`，限制与 `targetId` 相同。在支持的选择控件上执行操作时，可以记录 `selection.before`。若还能定位到相应的选择控件，也记录 `selection.after`。复选框提供 `checked` 和 `indeterminate`，单选按钮提供 `checked`。选择列表提供 `multiple`、按顺序记录各项 `targetId`、`disabled` 和 `selected` 的 `options` 以及遗漏数 `omitted`。单选列表最多选中一项。选择证据不含选项标签、字段值或组名。参见[原生选择控件](state-machine.md#native-choices)。

只有 `key` 操作包含 `stroke`。`key` 可取 `Tab`（可加 `shift`）、`Enter`、`Space`，或带 `ctrl`、`alt` 或 `meta` 的小写 ASCII 字母（也可加 `shift`）。`notFocused` 表示目标没有焦点，停止后续操作且不分发事件。分发后，`keyboard` 记录 `trusted: false`、`focusBefore`、可选的 `focusAfter`、`defaultAction` 和最多 64 个有序 `events`。事件包含 `kind`、可选的 `targetId`、应用取消标记 `prevented`，提交时还可记录观察到的 `submitterId`。`submissionBlocked` 表示宿主拦截了应用未取消的提交。`invalid` 和 `submit` 记录实际结果。即使已分发按键事件，无法支持的默认行为仍会明确标出。参见[键盘重放](state-machine.md#keyboard-replay)。

已执行的步骤在 `effects` 中用四个布尔值分别记录序列化的 `markup`、当前 `focus`、表单 `control` 的实时值或选项、网络记录中的 `requests` 是否变化。任一变化记为 `changed`。四项都为假时记为 `unchanged`，隐藏状态和像素是否相同仍然未知。控件为 `disabled` 或修改时为 `readOnly` 只跳过该步。目标为 `missing`、`ambiguous` 或 `unsupported` 时停止，剩余步骤均为 `unvisited`。只有已执行的步骤才附带布尔值。没有轨迹时无法证明发生过交互。

## 3. 标识符

对于 Vue 生成的路由表，屏幕发现和源模型都从 `RouteRecordInfo` 的路径参数读取 URL。记录名称用于关联页面文件。父级与索引页声明同一 URL 时，由索引页提供屏幕，父级保留在组件链中。无关记录指向同一 URL 或路径参数未绑定时，路由仍为未解析状态。保留声明的 URL 末尾的斜杠。

标识符是不透明的字符串。只有适配器创建标识符；只要声明的文件、名称和在树中的位置不变，标识符就必须不变，这样热重载才能只修补变化的部分。参考示例使用下面的模式，其他适配器也应遵循。

| 实体 | 模式 | 示例 |
| --- | --- | --- |
| Component | `<file>#<name>` | `src/Orders.tsx#Orders` |
| Slot | `<component>.<name>` | `src/Orders.tsx#Orders.filter` |
| Node | `<component>@<path>`：从根开始的子节点索引，分支 arm 计为一层 | `src/Orders.tsx#Orders@0.2.1.0` |
| Screen | `route:<path>`，根视图使用组件 ID | `route:/settings` |
| Item schema, token | `<file>#<name>`，框架默认值使用 `<package>#<name>` | `tailwindcss#--text-2xl` |
| Edge | `<trigger node>:<kind>` | `src/Orders.tsx#Orders@0.3:link` |

带有 `route` 的界面通过路径对应到捕获上下文的 `ScreenId`，因此可以在模型旁边展示可选的捕获依据。

## 4. 槽位与表达式

**槽位**是组件读取、审阅者可以设置的值：`prop`、已声明的 `local` 状态，或来自 `store`、`context`、`route`、`query` 或其他 `external` 调用的数据。它就是术语表中的[状态槽](../i18n.md#glossary)。槽位有 `type`、可选的 `initial` 值（local 状态的初始值或 prop 的默认值）、prop 的 `optional`，以及非 local 数据读取的 `source` 文本。

对于 `{ title: heading = "Untitled" }` 这样的解构参数，公开的 prop 槽位名为 `title`。对局部绑定 `heading` 的读取（包括后续参数的默认值）引用同一个槽位。

TypeScript 适配器可以用确定性的示例数据初始化查询槽位。它从值语法中读取查询的字面量夹具以及与字面量资源键关联的本地集合工厂。对于将记录追加到数组的生成器，它从记录表达式中生成最多三个样本。缺少依据的动态字段会被省略。槽位标记为 `origin: inferred`，`static-query-sample` 诊断列出资源、夹具位置和省略的字段。这些值仅用于预览。适配器在这一步不会执行生成器、发送请求或调用类型预言机。显式源输入仍优先。

| 类型 `kind` | 含义 |
| --- | --- |
| `boolean`、`string`、`number` | 基本值 |
| `enum` | 字面量 `values` 的封闭集合 |
| `array` | `item` 的列表 |
| `object` | 由列表项 schema `schema` 描述的对象 |
| `node` | 传入的 UI 内容（children、`ReactNode`、`@ViewBuilder`） |
| `function` | 回调 |
| `unknown` | 无法读取；可选的源码 `text` |

**表达式**说明值从哪里来。

| 表达式 `kind` | 含义 |
| --- | --- |
| `array` | 有序的模型值数组。 |
| `template` | 捕获声明作用域中的槽位、列表项和参数的渲染函数节点。只通过 `invoke` 绘制。 |
| `nodeValue` | 在读取该表达式的位置绘制的界面节点。渲染函数不是节点值。 |
| `project` | 使用一个局部参数逐项映射有界数组。 |
| `entries` | 由键值对数组构造的字符串键查找表。 |
| `literal` | 源码中写出的 JSON `value` |
| `undefined` | 源码关键字 `undefined`，即已知的 undefined。opaque 表达式不是这个值。 |
| `slot` | 读取同一组件的槽位，可带字段 `path`，例如 `["length"]` |
| `item` | 读取外层 `list` 节点的当前项，并带字段 `path`。这就是字段到 UI 的绑定 |
| `object` | 具有静态可见键的有界对象字面量 |
| `index` | 有界键查找。键缺失或输入未知时保持未解析，而不回退到其他条目 |
| `optionalIndex` | 接收值为已知的 null 或 undefined 时，结果为 undefined。接收值未知时保持未解析。 |
| `conditional` | 条件值已知时，仅解析选中的分支。 |
| `unary` | 对一个表达式进行确定性的 `!` 运算 |
| `binary` | 对两个表达式进行确定性的 `&&`、`||`、`??`、`in`、相等性或数值比较运算。`in` 对已知对象的自有键为真；仅当该对象是无原型的源码闭合记录且键不存在时为假。继承名、不完整记录、null 和非对象保持未解析 |
| `opaque` | 模型不求值的代码：其 `text` 以及其中的槽位与列表项 `reads` |

当调用是纯粹的目录查找，并且语言区域、命名空间、键，以及这些索引所选中的项目内 JSON 模块都是源码中的闭合常量时，该调用成为字面量。语言区域和命名空间是该模块上的静态属性名或静态索引。缺失的键、动态 import、参数、会话或请求中的语言区域，以及插值参数仍是 `opaque` 表达式。适配器不编造回退文案。

**只读消息预览（[#1048](https://github.com/de-novo/dui/issues/1048)，2026-12-12 决定）。** 使用已保存的 TSX 源模型和文本节点 ID 运行 `dui message-source PROJECT MODEL NODE --locale LOCALE [--preview TEXT]`。仅支持 `labels["shelf.closed"]()` 这样的直接 JSX 调用。已声明的命名空间、字面量键、显式指定的语言区域和唯一的纯文本 JSON 字符串必须与映射的表达式和文件哈希一致。调用中指定的语言区域必须与请求一致。键缺失或重复、插值、绑定被遮蔽或无法证实、证据过期或语言区域来自推断时，返回 `unresolved` 和原因，不显示预览或影响范围，也不回退到其他语言区域。对于具名导入，可以通过相对路径或同一工作区的自有包追踪一次命名空间再导出。当前目标必须与已保存模型中调用方导入的文件一致。包导入还要求工作区内的解析结果唯一，且没有匹配的路径别名。

验证通过后，`call` 和 `catalog` 分别给出路径、SHA-256 摘要和左闭右开的 UTF-8 字节范围。目录中的范围包含 JSON 引号。`--preview` 并列显示解码后的值和拟议的纯文本。`impact.knownUseSites` 列出已映射的 TypeScript 文件中已证实的调用，包括所选调用。一次调用可能出现在多个屏幕上。仅观察到一次调用无法证明整个工作区中只有这一处使用。多个屏幕共享消息或使用范围不确定时禁止应用。这里的覆盖范围始终为 `incomplete`，因此 `application` 始终为 `blocked`，有多处调用时还会给出 `known-reuse` 原因。此命令不签发应用令牌，也不更改消息目录、JSX、源模型或实时保存功能。

### 候选状态和具体路径

生成地图时，`screenDiscovery.compilerStateDomains` 记录项目官方 TypeScript 编译器确认的 TSX 槽位有限选项。每行包含槽位 ID、源码范围、编译器、类型和值。布尔值、标量字面量和仅包含字面量的封闭联合类型可以提供候选值。开放联合类型、歧义响应和源码范围不匹配的响应均排除。类型允许某个值并不能证明该状态可达。

构建产物可以独立确认完整路径。`screenDiscovery.routeStates.rows` 的每行将模板、具体路径和参数一起保存。例如，仅凭 `/en/products/tea` 和 `/ko/products/rice` 无法证明 `/ko/products/tea` 存在。发现元数据保存在地图报告和图中。模型为具体屏幕使用 `route`，将未确认的动态声明保留为 `routeTemplate`。参见[路径规划](web-viewer.md)。

### 显式运行时输入状态

客户端和服务端工作进程在每个内存检查点都保留三轮宿主任务。如果在前两轮中的任意一轮开始前，V8 堆内存与外部内存之和达到或超过上限，则从该轮起，每轮开始前都强制执行垃圾回收。最后一轮开始前始终强制执行垃圾回收。仅根据最后一轮结束后的采样值判断是否超过上限。独立的进程 RSS 限制始终生效。

当路由使用已构建的服务器处理程序时，服务器和客户端工作进程会在加载入口模块前设置相同的固定 `Date`。默认时间为 `2025-01-01T00:00:00Z`。显式日期参数保留原有含义。CPU 计量和虚拟任务调度各自使用独立的时钟。

在页面稳定后的 10000 ms 时间范围之外，回调仍可能继续调度任务。超出该范围的回调每增加一次超过 10000 ms 的延迟，其调用链的深度就增加一层。消息和微任务会继承该深度。深度达到 512 后，工作进程让相应任务在后续处理轮次中继续等待并记录 `beyondHorizon`。后续任务不能越过它。独立的一次性任务分别计算深度。

源模型仍然只记录源代码事实。运行时夹具值在可信本地项目配置中单独提供。在 `dui.json` 中把 `sourceInputs` 设置为该对象，或设置为包含该对象的项目相对 JSON 文件：

```json
{
  "defaultState": "populated",
  "states": {
    "populated": {
      "slots": {
        "src/Orders.tsx#Orders.orders": [
          { "id": "o1", "title": "Fixture order", "status": "open" }
        ]
      },
      "expressions": {
        "formatCurrency(order.total)": "$42.00"
      }
    },
    "empty": {
      "slots": {
        "src/Orders.tsx#Orders.orders": []
      }
    }
  }
}
```

如果默认状态最终到达同源的另一条路由，查看器可以使用唯一匹配且显式声明的 `mock:` 状态重试一次。请求必须只绑定一个屏幕，且样例只包含存储值。每个键都必须有 `mock:` 来源记录，且在该存储区域读取时确实不存在。自动生成的状态、已有的值和有歧义的样例均被排除。重试和后续布局或资源回放都必须读取所提供的键，最终到达请求的完整 URL，并通过常规组件验证。失败时保留静态回退。

槽位键是提取模型中的完整稳定槽位 id；表达式键是不透明表达式的精确 `text`。`dui map PROJECT --entry ENTRY.tsx` 会按提取结果验证每个提供的键，未知键会导致失败，而不会猜测或静默忽略。有效值会逐字复制到不可变运行归档中的 `source-inputs.json`，查看器图以 `sourceInputs` 引用它。归档值是显式审查证据，不应存放机密。

在查看器中，显式的 `state` URL 参数精确选择该状态。未选择状态时应用 `defaultState`。未知的显式状态不选择任何值。渲染器只接收所选状态的槽位和表达式映射；未提供的槽位保留源模型中的初始值或占位符。热重载只修补源代码事实，并在每个补丁后重新应用同一不可变输入状态。此路径不运行应用代码，也不使用浏览器路由拦截或网络载荷注入。

片段可通过 `provides` 向子树提供值。`context` 表达式读取最近的匹配声明，也适用于传入的子节点。`record` 保留初始存储中可确定的字段。适配器可通过本地包装函数追踪延迟初始化、推迟水合的存储和字段选择器。持久化或模拟状态可通过源输入提供。无法解析的字段、选择器和副作用保持未知。

## 5. 节点

| 节点 `kind` | 字段 | 含义 |
| --- | --- | --- |
| `element` | `tag`、`module`、可选 `role`、可选 `roleProvenance`、`props`、`style`、`unresolvedStyle`、`children` | 平台元素，或模型未描述的某个包（`module`）中的组件。已变成样式的属性不再重复写入 `props` |
| `instance` | `component`、`props`、`children` | 对模型中组件的使用。prop 名称与目标的 `prop` 槽位一致 |
| `text` | `parts` | 由字面量片段和绑定片段组成的文本 |
| `branch` | `on`、`arms` | 依赖某个值的 UI：`if`、`&&`、三元表达式和 `switch`。每个 arm 有 `when` 和 `children` |
| `list` | `source`、`item`、`itemType`、`key`、`children` | 为每一项重复的 UI。`children` 是单项模板 |
| `outlet` | `slot` | 绘制 `node` 槽位所持有的 UI 内容 |
| `placeholder` | `reason` | 适配器无法映射的源码 |

元素 `role` 是独立于 `tag` 源码拼写的平台中立类型：`container`、`text`、`image`、`button`、`textField`、`list`、`listItem`、`scroll`、`link` 或 `routeOutlet`。该字段可选；缺失表示未声明角色。可选的 `roleProvenance` 记录适配器如何证明该角色（`origin` 以及可选的 `rule`、`module`、`symbol` 标识），仅在存在 `role` 时有效。`routeOutlet` 元素标记外层布局在 `layoutChain` 组合中渲染子路由的位置，使展开引擎不依赖任何路由包或组件名称。

每个节点都有 `id` 和 `location`。分支 arm 的 `when` 是 `{"equals": <value>}`、`{"truthy": true|false}` 或 `"otherwise"`。`otherwise` 放在最后。审阅者可以直接选择 `on` 的值或某个 arm，因此切换 `isOpen` 或列表数量会改变画面，而无需运行代码。

## 6. 样式

可继承的 `textShadow` 在字形和文本装饰后面绘制阴影，不改变字形前进宽度、换行或盒子几何。`textShadows` 值的 `layers` 按从后到前的顺序存放，最多 32 层。空列表清除阴影。每层包含带符号的长度 `x` 和 `y`、非负长度 `blur`（高斯标准差的两倍）以及可选的 `#rrggbb` 或 `#rrggbbaa` 格式的 `color`。长度不接受百分比。省略颜色时使用绘制时的当前文字颜色。展开阶段在声明元素上解析相对字体的偏移量，然后再继承。任一层无法解析时，整条声明保持未解析。参见[平台转换](platform-inventory.md)。

当无浏览器 HTML 布局只使用估算的字形前进宽度时，编译后唯一胜出的 `font-optical-sizing: auto | none`、`text-spacing-trim: space-all`、`text-autospace: no-autospace`、`font-synthesis: style | weight | none` 或标准 `text-rendering` 关键字不会给估算增加不确定性。使用归档字形前进宽度时，这些声明仍未得到验证。正常词间距不增加额外宽度。对于 `hyphens: none | manual`，还必须确认整个子树的文本已知且不含软连字符 (U+00AD)。后代元素的覆盖声明单独检查。自动断字和可能出现的列表标记仍未得到验证。原始声明会保留。这些测量不能验证浏览器像素。

展开阶段在子元素继承之前，将编译后的 `text-wrap`、`text-wrap-mode` 与 `white-space` 一起参与层叠，确定换行模式。现有的 `whiteSpace` 值同时表达两种效果。例如，`nowrap` 将 `normal` 变为 `nowrap`，将 `pre-wrap` 变为 `pre`，同时保留空白字符的处理方式。当 `text-wrap: balance` 或 `text-wrap: pretty` 简写声明胜出时，换行模式重置为 `wrap`。除非纯文本叶元素禁止换行，否则保留未建模的断行样式证据。在该简写声明胜出的普通水平块中，若完整的字面文本位于一行且没有溢出，DOM 测量无需选择断行位置。此判断采用布局引擎估算的字符宽度。根据 [CSS Text 4](https://drafts.csswg.org/css-text-4/#valdef-text-wrap-style-balance)，`balance` 在不超过 5 行时保持行数。对于单一样式、直接作为子节点的 ASCII 文本，若 2–5 行完整显示，实测各行高度相同且符合显式行高，总和等于内容高度，并且没有溢出或分栏，测量桥也可确定块尺寸。该平衡检查无法确定具体断行位置或嵌套文本的几何信息。遇到参与竞争的 `white-space-collapse` 或无法用一个关键字表达的组合（如 `pre-line` 与 `nowrap`）时，保留未建模的证据。

共享行内布局从每行起点计算 `pre` 和 `pre-wrap` 中保留的制表符位置，跨样式片段时沿用同一起点。数值形式的 `tab-size` 表示空格前进宽度的倍数，默认值为 8。已解析的长度直接指定间隔，零值不增加宽度。根据 [CSS Text 间距规则](https://www.w3.org/TR/css-text-3/#white-space-phase-2)，距离小于 `0.5ch` 时跳过该制表位。固有宽度、行内边界和文本片段使用相同的位置。当首选字体为通用字体族 `monospace` 或 `ui-monospace` 且没有字体数据时，确定性估算为 ASCII 空格和字母分配相同的前进宽度。这些值仍是估算值。

当 `text-wrap: pretty` 简写胜出、空白处理为普通模式且行高明确时，布局引擎测量简单文本和基线对齐的行内片段。如果最后一行只有一个词，引擎可以把前面由普通空格隔开的整个词移到末行，前提是两行均能容纳内容且行宽差减小。移动后重新计算两行的高度和行内边界。[CSS Text 4](https://drafts.csswg.org/css-text-4/#valdef-text-wrap-style-pretty) 允许不同的断行位置。此估算不保证与浏览器一致或行数不变。此测量路径不涵盖裁剪、溢出、浮动、多栏、原子行内框，以及与嵌套行内片段混合的强制换行。

在行内内容中，处于正常流且为 `display: inline` 或 `display: block` 的 `br` 会结束当前行。隐藏的换行不添加空格或新行。不换行空格保留在词内。纯文本的 `pretty` 调整按强制换行分段进行。对于含换行和简单行内文本的 `balance` 标题，只有每段都匹配一条完整且等高的实测行时才能确认块高度。此依据无法确定换行元素自身的坐标。

展开后的 HTML 元素可包含 `generatedText.before` 和 `generatedText.after`。每项的 `text` 保存编译后 CSS 中胜出的字符串，`location` 保存声明位置。仅支持单个带引号的字符串，源文本最多 4096 字节，解码 CSS 转义后必须是非空的 UTF-8 字符串且不超过 512 字节。渲染器从原元素继承样式。若需要单独的盒子或字体、匹配不确定、样式表不可读或内容为计数器等动态值，则无法确定字符串。这些伪元素不添加 DOM 子节点或源文本，也不改变选择器匹配结果。若未测量生成字符的宽度，无浏览器执行中依赖该宽度的几何读取仍标为未验证。

`listStyleType` 接受开放式 counter-style keyword 或 `none`；`listStyleImage` 接受 image 或 `none`；`listStylePosition` 限定为 `inside` 或 `outside`。这三个继承声明是输入，而 `marker` 是展开阶段据此证明的生成结果。

display 已证明为 `list-item` 或 display 仍未知的展开 HTML 元素可携带附加可选字段 `marker`。该字段是仅展开阶段生成的内容，绝不是 DOM 子节点：不改变兄弟路径、`:empty`、源文本或选择器匹配。`position` 为 `inside`、`outside` 或 `unresolved`；`content` 为 `none`、`text`、`image` 或 `unresolved`；`font` 为 `resolved` 或 `unresolved`。文本标记的 `text` 是包含前缀和后缀的计数器表示。`counterStyle` 记录生成该文本的预定义样式；即使字符串相同，字面量字符串也没有该字段。`color` 仅在存在标记专用颜色证据时出现；缺省表示使用原元素颜色。读取器特性为 `ListMarker`。在标记建模之前写出的模型、非列表项元素、已证明不生成盒的元素，以及 SVG 或 opaque-component 边界都没有该字段。

展开按树顺序根据 `ol`/`ul` 用户代理规则求值 HTML `list-item` 计数器，包括 `ol[start]`、`reversed`、`li[value]`，以及已证明的 `counter-reset`、`counter-increment` 和 `counter-set` 输入。计数器文本实现 [CSS Counter Styles 3](https://www.w3.org/TR/css-counter-styles-3/) 预定义的 `disc`、`circle`、`square`；decimal 和数字 numeric 样式 `decimal`、`decimal-leading-zero`、`arabic-indic`、`bengali`、`cambodian`/`khmer`、`cjk-decimal`、`devanagari`、`gujarati`、`gurmukhi`、`kannada`、`lao`、`malayalam`、`mongolian`、`myanmar`、`oriya`、`persian`、`tamil`、`telugu`、`thai`、`tibetan`；alphabetic 样式 `lower-alpha`/`lower-latin`、`upper-alpha`/`upper-latin`、`lower-greek`、`hiragana`、`hiragana-iroha`、`katakana`、`katakana-iroha`；additive 样式 `lower-roman`、`upper-roman`、`armenian`/`upper-armenian`、`lower-armenian`、`georgian`、`hebrew`。应用其规定的范围、后缀、负号、零填充和十进制回退。自定义 `@counter-style` 规则、其他预定义样式、未知标识符和未证明的计数器序列均以带原因的 unresolved 保留。

展开先应用[必需的用户代理 `::marker` 规则](https://www.w3.org/TR/css-lists-3/#marker-pseudo)，再匹配作者 `::marker` 规则。作者规则可以证明 `content: normal`、`content: none`、一个字面量 content 字符串、颜色，或已建模的 font 属性（`font-family`、`font-size`、`font-weight`、`font-style`、`line-height`、`letter-spacing`、`white-space`、`text-transform`、`font-variant-numeric`）。CSS-wide keyword 只有在其继承、initial 或 user-agent referent 已证明时才解析。模型记录的 font 值是计算值：绝对长度以 px 表示，weight 是数字；渲染器不再对原始声明进行层叠。动态 content、不确定的选择器匹配、不支持的值形式，以及其他影响几何的 `::marker` 属性会使相应 content 或 font 保持 unresolved。未证明的标记颜色保留为 `color` 中的 unresolved style value，不会猜测绘制颜色。

在共享 HTML 布局中，已建模的文本标记首先作为列表项首行中的一个原子 run 测量。inside 标记在该行开头占据 inline 前进宽度。outside 标记水平前进宽度为 0，但其 font metrics 仍留在首行，因此片段移动前可能抬高该行。随后布局把这些片段移入按首行 baseline 对齐的 generated `OWNER_ID::marker` 盒（kind 为 `list-marker`）。按照 CSS Counter Styles 3 的许可，`disc`、`circle`、`square` 使用 UA 选择的 symbolic glyph 几何，而不是计数器字符的前进宽度。`none` 和空文本不生成盒。图像标记、强制换行或跨多行断裂、受支持范围外的 white-space 或 text-transform、缺失 font metrics，以及 unresolved position、content 或 font 方面，都会使 list-marker geometry 以带原因的 unresolved 保留而不猜测。目前只有 Web 输入映射到这一概念；原生输入映射留待后续工作。无法绘制已建模标记的渲染器必须报告 unsupported，而不是使用原始源码 CSS。

当编译后的 `table-layout: fixed` 声明胜出且表格宽度为显式长度或百分比时，布局引擎采用首行单元格的非百分比宽度，将剩余宽度平均分给自动列。后续行即使内容溢出也使用相同的列宽。分离边框时，在单元格之间及表格外沿预留水平和垂直 `border-spacing`，合并边框时间距为 0。可选字段 `unmodeledStyle[].substitutedValue` 在保留原始声明的同时记录有界变量替换后的间距值。非继承的已注册 `<length>` 必须在替换后通过校验。相对长度在布局时计算。该近似结果保留未验证证据。间距未知、合并单元格、显式列元素或不支持的宽度仍采用固有尺寸计算。参见 [CSS 2 表格布局](https://www.w3.org/TR/CSS22/tables.html#fixed-table-layout)。

v1 架构接受 `backgroundClip` 和最多 512 个字符的可选字符串 `unmodeledStyle[].substitutedValue`。对应的读取功能为 `StyleProperty(BackgroundClip)` 和 `SubstitutedStyleValue`。未提供替换值时无需额外功能。架构检查会将所有样式属性和未建模声明的字段名称与 Rust 读取器逐一核对。

遇到 `display: contents` 包装元素时，在实际盒树中检查兄弟顺序。如果两条分支通过已证实不生成盒的包装元素到达同一普通水平块容器，后面的块不会移动前面的常规流块。浮动、脱离常规流的兄弟、多栏、flex、grid 以及未完全扁平化的情形仍保留依赖。

共享布局在允许换行的行内文本中，对相邻的 ASCII 字母和数字应用 `word-break: break-all`（CSS Text 3 §5.1）。这些换行机会可以利用当前行的剩余空间，缩小最小内容宽度。后代元素可用 `normal` 恢复默认行为。`white-space: pre` 和 `nowrap` 不会增加此类换行机会。标点遵循原有规则。非 ASCII 字符的 `break-all` 换行和其他 `word-break` 值仍未确定。逐字测量可能影响字距调整和连字。Web 渲染器和画布将模型中的关键字传给 CSS，由渲染引擎使用自身的字体度量和换行规则。这些结果与共享布局的估算分开记录。

验证 `overflow-wrap: break-word` 时，查看器会根据源节点 ID 检查每个非空白文本节点对应的行片段，包括匿名块和合并到父行的行内文本。缺少片段或无法解释的溢出会使测量值保持未知。确定性的 ASCII 字符宽度只需遍历一次即可累计。超过归档字体排版上限的单词会对整词及所有前缀采用相同的估算方式。

行宽确定时，`overflow-wrap: break-word` 和 `overflow-wrap: anywhere` 只拆分常规换行后仍然溢出的单词。只有 `anywhere` 会在计算最小内容宽度时计入这些紧急换行机会。共享布局引擎使用每个此类词元中最大的字符前进宽度。支持字间距为零的 ASCII 文本。对于 `anywhere`，没有边距、边框或垂直对齐调整的单一普通行内文本也可以跨行拆分。每个片段都保留源元素和文本的标识。浮动导致的可变行宽、不支持的字素边界和窄于单个字符的行可能使几何信息保持未解析状态。对于非等宽字符，每个 `anywhere` 片段的前缀测量上限为 1,024 个 ASCII 字符。更长的非等宽片段保持未解析状态。

模型只有一个 `gap` 值。CSS 和内联 TSX 中的 `1.5rem 1.5rem` 均可表示该间距。两个值不同时，以及单独声明 `row-gap` 或 `column-gap` 时，保留未解析的源码。

元素的 `style` 是一个声明列表。每条声明有 `property`、`value`、可选的 `when` 条件和 `from`（声明的来源）：`syntax`（`class`、`inline`、`modifier`、`stylesheet`、`theme`）、其 `text`（一个类、一个内联条目、一个 modifier）和 `location`。声明按顺序生效。在条件成立的声明中，后面的生效。

| 分组 | 属性 | 值 |
| --- | --- | --- |
| Layout | `direction` | `row`、`column`、`row-reverse`、`column-reverse`、`overlay` |
| | `alignItems` | `start`、`center`、`end`、`stretch`、`baseline` |
| | `justifyContent` | `start`、`center`、`end`、`stretch`、`spaceBetween`、`spaceAround`、`spaceEvenly` |
| | `wrap` | `wrap`、`nowrap` |
| | `grow` | number |
| Spacing | `gap`、`paddingTop`、`paddingBottom`、`paddingStart`、`paddingEnd` | length |
| | `marginTop`、`marginBottom`、`marginStart`、`marginEnd` | length、`auto` |
| Size | `width`、`height`、`minWidth`、`maxWidth`、`minHeight`、`maxHeight` | length、`auto`、`fill`、`fit`；`none` 仅用于 `maxWidth` 和 `maxHeight` |
| Color | `color`、`background`、`borderColor` | color |
| | `opacity` | number |
| Typography | `fontFamily` | 任意 keyword |
| | `fontSize`、`letterSpacing` | length |
| | `textShadow` | `textShadows` |
| | `fontWeight` | number |
| | `fontStyle` | `normal`、`italic` |
| | `lineHeight` | length 或 number |
| | `textAlign` | `start`、`center`、`end`、`justify` |
| Radius and border | `borderRadius`、`borderWidth` | length |

`justifyContent` 的 `stretch` 关键字需要读取器支持 `JustifyContentStretch`。它将弹性项目排列在主轴起点（包括反向排列），并将剩余空间分配给符合条件的自动网格轨道。

`row-reverse` 和 `column-reverse` 保持 `row`、`column` 的主轴，同时交换主轴起点和终点。平台映射为：Web/CSS 使用 `flex-direction: row-reverse` 或 `column-reverse`；GPUI/Taffy 和共享 dui-layout 使用相应的反向 flex-direction；SwiftUI/AppKit、Compose、GTK 和 WinUI 在布局路径能够表示时，组合反向子节点顺序和反向 start/end 排布，否则通过平台的 unrenderable 标记报告 `direction`。渲染器绝不能把反向方向静默当作 `row` 或 `column`。

`Start` 和 `end` 是书写方向上的起始侧和结束侧。

| 值 `kind` | 字段 |
| --- | --- |
| `length` | `value` 和 `unit`：`px`、`rem`、`em`、`percent`、`pt`、`dp`、`vw`、`vh`、`svw`、`svh`、`lvw`、`lvh`、`dvw`、`dvh`、`vmin`、`vmax` |
| `clamp` | 字面长度操作数 `min`、`preferred` 和 `max` |
| `color` | `value`：小写 sRGB `#rrggbb` 或 `#rrggbbaa` |
| `number` | `value` |
| `keyword` | 属性列表中的 `value` |
| `gridAreas` | 非空矩形单元格矩阵 `rows`（合法区域标识符字符串或表示 `.` 空单元格的 `null`）；每个命名区域必须占据单个实心矩形（CSS Grid 1 §7.3） |
| `gridLine` | 命名网格线引用 `name`（排除 CSS 全局关键字、`auto`、`span` 与 `default` 的合法 `<custom-ident>`）、可选非零整数 `index` 以及可选 `span: true`（`span` 为 `true` 时若存在 `index` 必须为正整数）（CSS Grid 1 §8.3） |
| `token` | `token` ID，解析后以 `resolved` 给出最终值 |
| `unresolved` | 源码 `text` 和 `reason`，以及可选的类型化 `refinement`。所有属性都接受 |

视口长度和有界的字面 `clamp()` 表达式仍在现有 `unresolved` 外壳中输出，并带有类型化的数值 `refinement`，因此不认识该 refinement 的 v1 消费者仍保留原来的回退。任意 calc 表达式、无界或非字面 clamp 以及不支持的单位仍保持未解析，并且没有 refinement。

当条件的所有字段都成立时条件成立：`minWidth` 和 `maxWidth`（length）、`interaction`（`hover`、`focus`、`pressed`、`disabled`）、`colorScheme`（`light`、`dark`），以及必须为真的表达式 `expr`。适配器看到但无法映射到属性的样式（例如 CSS Module 类）连同其 `syntax`、`text`、`reason` 和 `location` 放入 `unresolvedStyle`。浏览器永远不会填补它。

参考示例记录 class 证据、内联样式和已证明的 CSS declaration。在 Web 上，spacing 和其他值只有在 compiled stylesheet 证明它们时才解析；class token 本身没有含义。其他语法（[样式与设计 token](roadmap.md#default-pipeline)）在其适配器出现后使用相同的声明。

对于 `.module.css` 的默认导入，`className={styles.card}` 读取匹配的 `.card` 和 `tag.card` 规则。适配器按选择器优先级及源码顺序排列声明，最后应用内联样式，并记录简单的 `min-width` 或 `max-width` 媒体条件。每条声明都指向 CSS 源码位置。未支持的值和属性保留原文。若模块使用此范围之外的选择器或 at-rule、类组合或 `!important`，则类引用保留为未解析。

样式表中的 `padding-inline-start: 12px` 和内联的 `paddingInlineStart: 12` 都输出 `paddingStart`，长度为 `12px`。两种书写方向均保留逻辑起点和终点。外边距也支持负长度和 `auto`。

例如，`padding-inline: 2px 5%` 和 `paddingInline: "2px 5%"` 都输出值为 `2px` 的 `paddingStart` 和值为 `5%` 的 `paddingEnd`。

## 7. Token

token 保留源码使用的名称（`--color-brand`、`--text-2xl`），以便之后成为设计变量。`group` 是 `color`、`spacing`、`typography`、`radius`、`size` 或 `other`。`value` 是最终值，或指向另一个 token 的 `token` 值（别名）。别名不得形成循环。`modes` 保存各模式的值，例如 `dark`。项目 token 有 `location`。框架默认值有 `package`（`tailwindcss`），没有位置。

在同一个导入的主题样式表中，颜色或圆角 token 可以通过 `var(--name)` 引用同组的另一个 token。模型保留直接引用及解析后的值。循环引用、缺失的定义和带回退值的表达式以未解析值保留源码。

## 8. 边

`kind` 是 `link`（声明式链接，例如 `<Link>` 或 `NavigationLink`）、`navigate`（命令式调用）或 `present`（覆盖在当前界面上的弹层或对话框）。`to` 是 `screen`、不匹配模型中任何界面的 `route` 路径，或 `opaque` 表达式。边从触发它的节点开始。其所属界面由绘制该节点的界面决定，包括经由组件实例的情况（`SourceModel::screen_edges`）。

## 9. 校验与版本

JSON Schema 检查形状、枚举、模式和必填字段。Rust 读取器（`SourceModel::from_json`）还会检查 schema 无法表达的规则：

- 标识符有序且唯一，槽位名称在组件内唯一；
- 每个位置和导入都指向已列出的文件；
- 每个引用都能解析：界面与实例的组件、实例 prop、同一组件内的槽位读取、列表内的列表项读取、列表项 schema、token，以及边的节点和界面；
- 样式值符合其属性，token 别名不循环，`otherwise` arm 位于最后。

`npm run check:source-model` 用 schema 校验参考示例，检查错误形状会被拒绝，并运行读取器的测试。这些测试还会检查参考示例中的每个位置都指向 fixture 源码，并且文件摘要一致。

版本 1 只通过新增来变化。旧读取器可以忽略的新可选字段、新样式属性、新枚举值或新节点种类仍属于版本 1。删除或重命名字段、枚举值或种类，把可选字段改为必填，或改变已有值的含义，都会产生带有新 schema 文件的 `schemaVersion` 2，此后版本 1 的文件和读取器不再改变。`npm run check:source-model-additive` 将版本 1 schema 与拉取请求的基准分支比较，出现删除或重命名即失败。读取器拒绝它不认识的版本。

## 10. 绘制模型

渲染器读取 `dui-core` 中的 `SourceModel`。`dui-core` 没有 I/O，并且可以构建为 `wasm32-unknown-unknown`，因此桌面查看器和网页画布共用同一个读取器。所有属性都映射到 flexbox 引擎。参考目标 [GPUI](roadmap.md#default-pipeline) 的映射如下。以这种方式绘制的卡片标注为近似。

| 模型 | GPUI |
| --- | --- |
| `direction` `row`、`column`、`row-reverse`、`column-reverse` | `flex_row`、`flex_col` 以及相应的 Taffy 反向方向 |
| `direction` `overlay` | 子节点以 `absolute` 相互叠放 |
| `alignItems`、`justifyContent`、`wrap`、`grow` | 同名的 Taffy flexbox 值 |
| Spacing 和 size 属性 | 同名的 padding、margin、gap 和 size。GPUI 从左到右布局，因此 `start` 和 `end` 对应 left 和 right |
| `fill`、`fit`、`auto` | `relative(1.)`、内容尺寸、`auto` |
| `px`、`rem`、`percent` | `px`、`rems`、`relative` |
| `pt`、`dp` | `px`。三者都是逻辑像素 |
| `em` | 乘以元素字号后的 `px` |
| `color` | `rgba` |
| `lineHeight` number | `line_height(relative(n))` |
| `textAlign` `justify` | `start`。GPUI 只有 left、center 和 right |
| 带 `minWidth` 或 `maxWidth` 的 `when` | 相对单位使用逻辑视口的初始用户代理字号，独立于模型化的根字号和父级字号，然后在布局前按格子宽度判定 |
| 带 `interaction`、`colorScheme` 或 `expr` 的 `when` | 审阅者选择该状态时应用 |
| `token` | 其 `resolved` 值。没有该值的 token 按 `unresolved` 绘制 |
| `unresolved`、`unresolvedStyle`、`placeholder`、`opaque` 文本 | 带标签的占位符。绝不由浏览器填充 |

对于网页画布的 TypeScript/DOM 模型预览，`documentStyle` 的根排版应用于隔离的模型文档或 shadow host，body 排版应用于 body 或 document-body 包装元素。普通 `em` 保持为 CSS 长度，因此在其属性上下文中解析。在 shadow-root 卡片中，`rem` 按模型化的根字号解析，视口长度按逻辑卡片视口解析；二者都输出为像素，因此不会使用查看器文档或外部视口。类型化 clamp 对每个操作数使用相同的基础解析，并保留为有界 CSS clamp。

构建后的样式表可以将单类选择器的 display 声明按顺序写入 `documentStyle.displayClasses`。组件 ID 对应路由生成的 HTML 所链接的样式表，`*` 表示显式提供的公共样式包。渲染器根据卡片的逻辑视口计算宽度条件。透传的类名及受支持的类名组合函数保留源码输入。客户端快照返回 `matchMedia` 的匹配结果时，字面量宽度查询以 `viewportMatches` 表示。其他查询及无法解析的输入保留为未知。

源码可证明的惰性属性只从模型 props 绘制。预览交付受支持的视觉属性，包括 `aria-busy`，以及名称为小写标记的 `data-*` 状态属性。保留给查看器的名称 `data-model-*` 和 `data-dui-*` 仍由查看器控制。布尔值 `aria-busy` 写成字符串 `true` 或 `false`。数据属性上的布尔值 `true` 写成字符串 `true`；布尔值 `false`、null 和未知值保持缺席。字符串和数字通过 DOM 属性 API 写入，因此序列化后的标记会转义它们。事件处理函数和不受支持的属性留在元素之外。shadow host 保持 inert。

对于在 Lingo i18n.json 中声明单个 JSON 目录路径模板的项目，TypeScript 适配器可预览 i18next 字面量键。推断的 $previewLocale 上下文插槽将 locale.source 用作静态预览的默认语言。可通过 sourceInputs 提供已知的请求语言。缺失键、插值和动态键会显示在卡片诊断中。
