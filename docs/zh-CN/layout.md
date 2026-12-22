# 共享布局引擎
> 2026-12-23：英文版新增了 `initialLetterSize`、`initialLetterSink` 首字下沉的布局规则，以及相对定位的浮动按其原位置缩短旁边各行的规则。本译文尚未同步。
> 2026-12-23：英文版修改了列表标记图像的布局说明（高于字体上升高度的图像会抬高该行）。本译文尚未同步。
> 2026-12-23：英文版新增了宽高都给定的替换元素不使用自然宽高比的规则。本译文尚未同步。
> 2026-12-23：英文版新增了用 `imageResolution` 换算自然尺寸的规则。本译文尚未同步。
> 2026-12-23：英文版新增了用 `imageCrop` 裁剪的图像的布局规则。本译文尚未同步。
> 2026-12-23：英文版新增了规则：flex 或 grid 的 `::before`/`::after` 盒子的内容列表作为一个匿名块项目布局。本译文尚未同步。
> 2026-12-23：英文版新增说明：`boxDecorationBreak: clone` 的行内盒被块拆分时，每一部分都保留包括外边距在内的全部边缘。本译文尚未同步。
> 2026-12-23：英文版新增了每个网格间隙导出的 `cells` 说明（每条交叉轨道两侧是否有项目、是否有跨越的项目）。本译文尚未同步。
> 2026-12-23：英文版 §5 新增了 `safeAreaInsets` 将盒子扩展到安全区域的说明。本译文尚未同步。
> 2026-12-23：英文版 §5 新增了 `placementVisibility` 隐藏锚定盒的说明。本译文尚未同步。
> 2026-12-23：英文版 §5 新增了 `marginTrim` 的布局说明。本译文尚未同步。
> 2026-12-23：英文版 §5 新增了尺寸包含（`containment: size`、`inline-size`）的布局说明。本译文尚未同步。
> 2026-12-23：英文版 §5 中 sticky 盒的说明（滚动容器的内边距、嵌套 sticky、表格部分）以及查看器水平滚动从初始位置开始的说明已更改。本译文尚未同步。
> 2026-12-22：英文版 §5 新增了顶层（`topLayer`）的布局与绘制顺序说明。本译文尚未同步。
> 2026-12-22：英文版 §5 新增了锚点定位（`anchor()`、`anchor-size()`、`placementArea`、`anchorCenter`、`placementFallbacks`）的说明。本译文尚未同步。
> 2026-12-22：英文版 §5 新增了静止画面的初始滚动位置（`scrollOffset`、`scrollShift`）以及该位置下 sticky 盒的说明。本译文尚未同步。
> 2026-12-22：英文版 §5 新增了决定定位盒包含块的共用函数（`containsPositioned`）以及放在祖先内的 `fixed` 盒的说明。本译文尚未同步。
> 2026-12-23：英文版更新了以下说明：行数限制的省略号作为 `textLines` 片段输出、包裹块的行内盒的片段（`inlineFragments`）、按钮内容垂直居中、行内表格的基线、根盒的方向与外边距合并，以及按 `verticalAlign` 排列行。本译文尚未同步。
> 2026-12-22：英文版新增了生成内容中的 `url()` 图像与列表标记图像（`list-style-image` 的 7px 间距、`::marker` `content` 图像）的布局规则。本译文尚未同步。
> 2026-12-22：英文版新增了 `::first-letter` 盒的布局（行内盒与浮动）以及 `::first-line`、`initialLetter*` 的当前范围。本译文尚未同步。
> 2026-12-22：英文版新增了浮动盒按 `wrapShape`（shape-outside）区域缩短旁边行的规则，以及像 Chrome 那样扩大 `wrapShapeMargin` 的方式。本译文尚未同步。
> 2026-12-22：英文版新增了行内盒的 `boxDecorationBreak: clone`（每行重复起始与结束边缘的规则，以及在 Chrome 中测得的换行行为）。本译文尚未同步。
> 2026-12-22：英文版新增了多列容器把块盒分到多列时每列的区域 `blockFragments`，以及有内容的相邻列之间间隙的 `gaps` 输出（用于列分隔线）。本译文尚未同步。
> 2026-12-22：英文版 §5 重写了表格说明：单元格合并、间距、列宽分配、行高、垂直对齐、合并边框（`collapsedBorders`）、标题（`decorationArea`）以及缺失表格盒的补充。本译文尚未同步。
> 2026-12-22：英文版 §5 新增了边框宽度取整、最小与最大尺寸的 `min-content`、`max-content`、`fit` 测量、`overlay` 子项共享单元格、`flexBasis: content`、`gridColumnMinimum` 的全部长度形式，以及没有 display 值的表格标签默认值的说明。本译文尚未同步。
> 2026-12-22：英文版新增了网格容器间隙区域 `gaps` 的输出。本译文尚未同步。
> 2026-12-22：英文版新增了行内盒按行划分的区域 `inlineFragments`、行内盒的外边距与边框布局，以及行内内容中 absolute 盒子的规则。本译文尚未同步。
> 2026-12-21：英文版 §5 新增 CSS Grid 1 §7.3 与 §8.3 的 `gridTemplateAreas` 及命名 `gridLine` 定位规则：经校验的矩形 `gridAreas` 矩阵仅在 `grid`/`inline-grid` 容器上映射到 Taffy 的 `grid_template_areas`，命名区域、隐式 `<name>-start`/`<name>-end` 网格线与命名 span 直接按规范解析而无猜测回退；非矩形矩阵或无效线名会清除生效值并以精确原因记录在盒的未解析列表中（#1019）。本译文尚未同步。
> 2026-12-21：英文版 §11 更新了 SVG 内部 `getBoundingClientRect()` 几何证明范围（组合 CTM 旋转/斜切变换、椭圆弧、嵌套 `<svg>` 视口与百分比长度、`ellipse` `auto` 半径、零尺寸非渲染图形、完整不可渲染元素集及未证明原因）（#980）。本译文尚未同步。
> 2026-12-20：英文版新增多根（fragment、skip-link + `<header>` + `<main>` + `<footer>`、混合文本/元素根）布局规则：单元素根保持原行为，多个顶层项按文档顺序在常规流视口块容器中全部获得有限几何（#1611、#1494）。本译文尚未同步。
> 也未同步 `inlineTruncation` 的行内溢出省略号布局规则与盒树新增的 `inlineEllipses` 输出（#1582）。
> 2026-12-20：英文版新增 document ancestry projection 的布局输入规则：已证明的惰性外部组件边界不产生盒、选择器祖先或定位依赖；`omittedComponentAncestors` 只是来源证据，绝不能具体化为盒（#1035）。本译文尚未同步。
> 2026-12-20：英文版新增文本装饰的 paint-only 几何规则（装饰墨迹不影响尺寸、位置、换行、baseline 或 scrollable overflow；propagation 不是普通继承）（#1580）。本译文尚未同步。
> 2026-12-20：英文版 §5 新增滚动条空间规则：保留空间遵循经证明的环境事实（overlay/classic 及厚度），gutter 仅作用于 inline 边缘，依赖内容 overflow 的 presence 不作猜测而以精确原因保持 unknown（#1585）。本译文尚未同步。
> 2026-12-19：英文版新增 `TextFont::features`/`TextFont::variation_axes` 测量输入（CSS Fonts 4 §6–7 的解析并集映射）、归档测量器的整形应用规则，以及外部 JSON-lines 测量协议携带这两个字段的规则（#1583）。本译文尚未同步。
> 2026-12-19：英文版更新：CSS 数学函数 `calc()`/`min()`/`max()`/`clamp()`（任意嵌套）以源码模型的类型化 `lengthExpression` 树到达布局，不再重新解析文本，按视口、字体度量、容器查询与百分比基求值（#1565）。本译文尚未同步。
> 2026-12-19：英文版新增容器查询宽度条件的 expand→layout 有界不动点、经布局证明的 content-box inline size 输入，以及测量读取守卫按未决规则收窄的规则（#1519）。本译文尚未同步。
> 也未同步行内原子根元素百分比高度的外层包含块规则（stretch/flex/grid 区域的确定基准、`auto`/zero/`none` 回退与未证明基准）（#1533）。
> 也未同步行内原子容器（`inline-block`/`inline-flex`/`inline-grid`）的子树独立布局、收缩适应尺寸、百分比 padding 与 `inline-table` 未解析证据规则（#1532）。
> 2026-12-19：英文版新增动画声明的 layout-read 防护范围规则（关键帧效果分类、替换后的 `var()` 名称、静默窗口内的结束证明）（#1526）。本译文尚未同步。
> 也未同步首行缩进（`textIndent`）、换行策略（`lineBreakStrategy` 的 `balance`/`pretty`）与表单控件内容尺寸（`fieldSizing: content`）的布局规则说明（#1523）。
> 也未同步按规范不影响布局的未建模声明解除 layout-read 防护的规则（仅绘制、初始字面量值、display 适用范围和继承保护）。
> 也未同步原生文本控件 intrinsic 尺寸的按轴规则（宽度保持未证明，高度按 rows/line-height 证明）。
> 也未同步容器查询长度单位 `cqw`/`cqh`/`cqi`/`cqb`/`cqmin`/`cqmax` 的布局解析规则（按轴对最近的合格查询容器的 content box 解析，无合格容器时使用 small-viewport 回退）。
> 也未同步盒树新增的 `border`/`padding` 边尺寸输出。
> 也未同步百分比 `calc()` 尺寸的基准（块级与 flex 项目、行内原子盒的直接原子子项、绝对定位盒）以及保持未解析的情形。
> 也未同步行数限制容器（`maxLines`）的布局规则与盒树新增的 `blockEllipsis` 输出。
> 也未同步归档字体 `line-height: normal` 的度量规则（hhea/OS·2 来源顺序、独立舍入、首个可用字体）与非替换行内盒的内容区域矩形规则（CSS2 §10.6.1）。

[English](../en/layout.md) | 简体中文 | [한국어](../ko/layout.md)

> **过期翻译占位**：本文档尚未翻译。请以[英文原文](../en/layout.md)为准；英文是权威来源。

在横向 Flex 布局中，如果可增长的项目基准尺寸为 0、宽高均为自动且指定了 `aspect-ratio`，但高度仍为 0，引擎可按分配后的宽度重算一次。子元素的百分比高度以应用最小和最大尺寸限制后的高度为准。交叉轴拉伸的项目不参与重算，宽度变化时丢弃重算结果。
