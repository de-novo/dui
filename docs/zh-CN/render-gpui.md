# GPUI 渲染器
> 2026-12-24：英文版新增了应用声明了余量（headroom）的颜色在普通屏幕上会变暗的测量结果。本译文尚未同步。
> 2026-12-24：英文版新增了把效果组内旋转、倾斜或投影的盒子与该组一起绘制的规则。本译文尚未同步。
> 2026-12-24：英文版新增了按测量值绘制系统材质和玻璃（`surfaceMaterial`、`surfaceMaterialTint`、`materialUnion`）的说明，以及混合比例与长度的计算式圆角半径的说明。本译文尚未同步。
> 2026-12-24：英文版新增了绘制背景图片层的分辨率和滤镜、盒子路径形状及其内阴影、网格渐变以及媒体播放控件的说明。本译文尚未同步。
> 2026-12-24：英文版新增了逐像素绘制只显示图片一部分的层的说明。本译文尚未同步。
> 2026-12-24：英文版新增了粒子的绘制方式（图片、叠加的光和深度经由绘图路径）。本译文尚未同步。
> 2026-12-23：英文版新增了把 `backdropBlur` 的滤镜列表按顺序应用到盒子后方画面的说明。本译文尚未同步。
> 2026-12-23：英文版新增了按 Compose 的方式绘制 `blurRamp`、`grainTexture` 和表面光照（`surfaceLighting` 等）的方法及测量结果。本译文尚未同步。
> 2026-12-23：英文版新增了绘制文本背景轮廓以及把字形对齐到设备像素的方法。本译文尚未同步。
> 2026-12-23：英文版新增了 SVG 图形中的文字按页面文字的浓度绘制的规则，以及绘制刻度、光标和滚动条新属性的方法。本译文尚未同步。
> 2026-12-23：英文版新增了绘制 `pixelSnapping` 的 `half-down` 与 `none` 的规则。本译文尚未同步。
> 2026-12-23：英文版新增了旋转文字的位置规则（行首落在整设备行，字形按四分之一像素定位）以及从字体读取竖排字形的方法。本译文尚未同步。
> 2026-12-23：英文版新增了效果组中带形状和缺口的方框、按声明读取的样式的确定、按语言的大小写、用字形绘制的画布文字、文字描边的浓度曲线、圆弧上的标记、`space` 图块和虚线的位置、边框下的背景以及 3D 图层栅格化比例的规则。本译文尚未同步。
> 2026-12-23：英文版新增 `elevation` 按 `elevationLight` 指定的光源绘制阴影的说明，以及按 Chrome 测量结果绘制移动不足一像素或缩放的文字、效果组、盒子边缘和浅色文字浓度的说明。本译文尚未同步。
> 2026-12-23：英文版“One card for every viewer”一节新增 100 个画面运行的速度与内存测量及后续工作、桌面二进制大小的来源，以及所有图片夹具均为有效模型的证明。本译文尚未同步。
> 2026-12-23：英文版新增“One card for every viewer”一节，介绍所有查看器共用的卡片 API（`card.rs`）、`dui desktop` 改用该卡片绘制、图片共享以及 `--draw-cards` 对比结果。本译文尚未同步。
> 2026-12-23：英文版新增了 `compare-canvas-pages.mjs` 的说明，它把画布页面从头到尾与 Chrome 比较。本译文尚未同步。
> 2026-12-23：英文版新增了页面字体（`@font-face`）一节，涵盖文件格式、名称隔离、字体匹配、合成、尺寸与度量描述符、调色板与 COLR、报告、内存以及与 Chrome 的比较结果。本译文尚未同步。
> 2026-12-23：英文版新增了直角模糊阴影的边缘位置规则，以及报告尺寸非整数且模糊较小的阴影的规则。本译文尚未同步。
> 2026-12-23：英文版中首字下沉（`initialLetterSize`、`initialLetterSink`）不再报告，而是绘制在布局给出的位置。本译文尚未同步。
> 2026-12-23：英文版新增了按 `boxShape` 绘制边框、背景和阴影的规则。本译文尚未同步。
> 2026-12-23：英文版新增了把 `foregroundLayers` 画在内容之上的规则。本译文尚未同步。
> 2026-12-23：英文版新增了绘制按 `imageSlice` 切分的内容图像的规则。本译文尚未同步。
> 2026-12-23：英文版新增了按 `imageViewBox` 绘制裁剪图像的规则。本译文尚未同步。
> 2026-12-23：英文版新增了 SVG 列表标记图像的绘制，以及把字节缺失或无法解码的内容图像和标记图像报告为 `src`、`listMarkerContent` 的规则。本译文尚未同步。
> 2026-12-23：英文版中 `::first-line` 颜色也绘制在嵌套块、列表项、匿名块持有的首行以及浮动首字母上。本译文尚未同步。
> 2026-12-23：英文版新增说明：非浮动行内盒（包括首字母）上的 `backgroundClip: text` 只报告，不绘制其背景。本译文尚未同步。
> 2026-12-23：英文版新增说明：跨列拆分的块的背景以及 `backgroundClip: text` 背景在列与列之间连续。本译文尚未同步。
> 2026-12-23：英文版中网格间隙装饰改为像 Chrome 那样绘制：`break`、`visibility`、端点与交叉处的 inset（含 `overlap-join`）以及立体样式。本译文尚未同步。
> 2026-12-22：英文版新增了绘制生成内容图像与列表标记图像的方式。本译文尚未同步。
> 2026-12-22：英文版新增了首字母盒与首行颜色的绘制方式。本译文尚未同步。
> 2026-12-22：英文版新增说明：分列输入与浮动形状输入（`wrapShape`、`wrapShapeMargin`）无需绘制，渲染器不再报告它们。本译文尚未同步。
> 2026-12-22：英文版新增了 `pathMarkerStart`/`pathMarkerMid`/`pathMarkerEnd` 属性，以及 GPUI 内联 SVG 的 CSS 变换原点组合、标记、嵌套 `svg` 几何、以虚线绘制的轮廓裁剪，和省略并报告无法表达的元素的规则。此译文尚未同步。
> 2026-12-23：英文版已反映旧的 GPUI 布局路径（`--layout-mode legacy`）被移除：shared layout 失败时，窗口显示原因，报告以 `layout` 记录。本译文尚未同步。

> 2026-12-23：英文版新增了按 Material 公布的级别绘制 `elevation` 的规则（Material 3 令牌 0、1、3、6、8、12dp，Material Web 的主阴影 30% 与环境阴影 15%），以及级别之间的高度会被报告。本译文尚未同步。
> 2026-12-23：英文版新增了凹角外轮廓的外边缘规则（半径盒不变，曲线仍锚定在盒子自身的角上向外移动，并以直线台阶与各边相接）。本译文尚未同步。
> 2026-12-23：英文版新增了 CPU 组绘制的盒子按抗锯齿边缘（每个像素落在裁剪区域内的比例）应用 `clipShape` 的方式，以及 CPU 组的圆角边框和轮廓同样按比例绘制。本译文尚未同步。
> 2026-12-23：英文版新增了圆角阴影用 CPU 遮罩（抗锯齿形状的高斯模糊）绘制的规则，以及 Chrome 的测量结果：外阴影只在盒子完全覆盖像素处被裁掉，内阴影画到内边距盒触及的每个像素。本译文尚未同步。
> 2026-12-23：英文版新增了把透视投影的盒子作为一个图层绘制的方式（按整数倍率光栅化、在像素中心双线性采样、投影轮廓按精确面积覆盖）以及尚未匹配的两种情况。本译文尚未同步。
> 2026-12-23：英文版新增了 `shadowBlurStyle` 的绘制规则，以及 `surfaceMaterial`、`contentVibrancy`、`grainTexture`、`materialUnion`、`surfaceLighting`、`shaderEffect` 在非初始值时被报告为不支持的原因。本译文尚未同步。
> 2026-12-23：英文版新增了列表标记图片的绘制说明（由 `dui-layout` 放置：图片保持固有尺寸，渐变为首个字体上升高度一半的正方形，底边位于基线，与文字相距 7px），以及标记图片也按最近邻像素采样。本译文尚未同步。
> 2026-12-23：英文版新增了带边框的凹角内边缘的绘制规则（仍以外角为锚点，按相接边的宽度增大半径）。本译文尚未同步。
> 2026-12-23：英文版新增了按最近邻像素绘制 `imageSampling: pixelated` 和 `crisp-edges` 的说明。本译文尚未同步。
> 2026-12-23：英文版新增了 SVG 滤镜的 `filterColorSpace: auto`（按 sRGB 绘制）以及将光照颜色转换到线性色彩空间的规则。本译文尚未同步。
> 2026-12-23：英文版新增了沿交线切分相交 3D 平面并分别绘制的说明（`depthClips`）。本译文尚未同步。
> 2026-12-23：英文版新增 HTML 元素与表单控件的默认外观（焦点环、文本光标、刻度、媒体控件、损坏的图片），以及与 Chrome 比较的 `compare-html-defaults.mjs` 的说明。本译文尚未同步。
> 2026-12-23：英文版新增图标的绘制方式，以及仅原生平台才有的绘制（内容遮盖、同心圆角、粒子、凸版文字、子树适配）的说明。本译文尚未同步。
> 2026-12-23：英文版从不支持列表中移除了图片比较已完成的项目，并新增 `emptyCells`、`resizeHandle`、绘制属性中字体与容器单位的解析、SVG 图片尺寸和 `currentcolor` 默认值的说明。本译文尚未同步。
> 2026-12-23：英文版新增了规则：透视图层在视口中可见的部分被裁成比图层更小的矩形时，像 Chrome 一样不做边缘抗锯齿（像素中心在轮廓内即绘制）。本译文尚未同步。

[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> 状态：dui 0.4 G3 实验实现。8737 个单元中 5745 个已证明：其中 5737 个 dui 绘制其模型与 Chrome 相同，8 个与平台宿主的工具包相同。0 个与 Chrome 的图片不同。2452 个无法用 Chrome 的图片证明，这与 dui 是否绘制它们无关；540 个是绘制为占位符的未解析值。
>
> 目标角色（2026-12-18 决定）：此适配器是桌面和 Web 的 GPUI viewer 所使用的单一 GPUI renderer 的起点。GPUI 0.3 升级和 Web 构建在 [#1494](https://github.com/de-novo/dui/issues/1494) 中跟踪。

GPUI 渲染器适配器是 [`adapters/render-gpui/`](../../adapters/render-gpui/) 中的独立 Rust crate。它读取 schema v1 源模型，并用 Zed 的官方 UI 框架 GPUI 绘制。证明路径用查看器所用的 painter 在无窗口的情况下绘制每个单元的模型（`tools/draw-models`），再经由 Web 渲染器在 Chrome 中绘制同一模型，然后比较两张图片。它不是 GPUI 绘制的重新实现，也不属于默认 `dui` 渲染路径。

## 渲染器环境

| 项目 | 记录值 |
|---|---|
| 渲染器 | GPUI（`zed-industries/zed`，crates.io `gpui`） |
| crate 版本 | `gpui 0.3.0` |
| 源修订 | `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` |
| OS | macOS 26.5.2 (25F84)、Apple M1 Pro |
| 工具链 | rustc 1.100.1、cargo 1.100.1 |
| 比较用 Chrome | Google Chrome for Testing 161.0.8219.4 |
| 比较选项 | `--line-height 24`，390×844 图片 |

## 当前单元结果

清单与 Web column 相同：**8737 个单元**，由 [`adapters/render-web/src/cells.ts`](../../adapters/render-web/src/cells.ts) 从模型 validator 推导到 [`rules/render/web.json`](../../rules/render/web.json)。[`rules/render/gpui.json`](../../rules/render/gpui.json) 为每个单元给出 [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json) 中已提交图片判定的结果。

| 结果 | 单元 |
|---|---:|
| 已证明：dui 绘制模型与 Chrome 相同 | 5737 |
| 已证明：Chrome 无法绘制该值，dui 绘制它与平台宿主相同 | 8 |
| 与 Chrome 的图片不同（`assertion-failed`） | 0 |
| 未证明：Chrome 无法绘制该值（`no-official-renderer-proof`） | 2259 |
| 未证明：Web 渲染器尚未绘制该值（`no-official-renderer-proof`） | 5 |
| 未证明：Web 渲染器自身对该值的图片尚未证明（`no-official-renderer-proof`） | 188 |
| 未解析的值，绘制为占位符（`placeholder-only`） | 540 |
| **合计** | **8737** |

只有当 Web column 已将 Web 渲染器对该模型的图片与 Chrome 自身的绘制对照证明，并且 dui 绘制同一模型与 Chrome 经由 Web 渲染器绘制的相同时，单元才算已证明。“未证明”表示 Chrome 的任何图片都无法证明该单元，并不表示 dui 什么都不画。Chrome 无法绘制的值改由平台宿主的图片证明（`compare-platform-pictures.mjs --proofs`，记录在 [`fixtures/platform-verdicts.json`](../../adapters/render-gpui/fixtures/platform-verdicts.json)）：dui 的图片必须与宿主的相同，模型必须声明该值，且去掉该值重新绘制时图片必须改变。其余此类单元的 detail 写明宿主的发现，或没有宿主图片使用该值。

当与另一张图片相邻像素范围在某个颜色通道上相差超过 24 的像素不超过 8 个时，两张图片视为相同，因此不计抗锯齿。每个 unsupported 行的 `detail` 用通俗的话说明原因以及 dui 对该模型的报告。`check-column.mjs` 不绘制，逐行与判定核对。

## 结构

| 路径 | 用途 |
|---|---|
| [`adapters/render-gpui/Cargo.toml`](../../adapters/render-gpui/Cargo.toml) | 独立 crate manifest。它有自己的空 `[workspace]` table 和 lockfile。 |
| [`adapters/render-gpui/src/main.rs`](../../adapters/render-gpui/src/main.rs) | 实验性 GPUI model viewer。它打开真实窗口并渲染已实现子集；unsupported node 和 unresolved style 会成为可见 placeholder。 |
| [`adapters/render-gpui/src/bin/validate-fixture.rs`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | 使用 `dui-core` parsing 和 validation 的 canonical fixture validator。 |
| [`adapters/render-gpui/fixtures/basic.json`](../../adapters/render-gpui/fixtures/basic.json) | capture harness 使用的 schema v1 smoke fixture。 |
| [`adapters/render-gpui/fixtures/cells/`](../../adapters/render-gpui/fixtures/cells/) | 生成的 per-cell source-model fixture 和 capture assertion。 |
| [`adapters/render-gpui/scripts/cells.mjs`](../../adapters/render-gpui/scripts/cells.mjs) | 列出单元清单，即 Web column 的单元 id。 |
| [`adapters/render-gpui/scripts/generate-cell-fixtures.mjs`](../../adapters/render-gpui/scripts/generate-cell-fixtures.mjs) | 重新生成 per-cell fixture 和 assertion。 |
| [`adapters/render-gpui/scripts/generate-column.mjs`](../../adapters/render-gpui/scripts/generate-column.mjs) | 从 Web column 和图片判定重新生成 `rules/render/gpui.json`。 |
| [`adapters/render-gpui/scripts/column-cells.mjs`](../../adapters/render-gpui/scripts/column-cells.mjs) | 给出每个单元的行：supported，或附有通俗原因的 unsupported。 |
| [`adapters/render-gpui/scripts/compare-chrome-pictures.mjs`](../../adapters/render-gpui/scripts/compare-chrome-pictures.mjs) | 用 dui 以及经由 Web 渲染器的 Chrome 绘制每个模型并比较图片；加 `--verdicts` 时记录每个单元模型的判定。 |
| [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json) | 已提交的每个单元模型的判定：比较所用的 Chrome 和选项，然后每张图片一行。 |
| [`adapters/render-gpui/scripts/check-column.mjs`](../../adapters/render-gpui/scripts/check-column.mjs) | 不绘制，按 `rules/render/schema.json`、清单和图片判定检查 column。 |
| [`adapters/render-gpui/scripts/check-fixtures.mjs`](../../adapters/render-gpui/scripts/check-fixtures.mjs) | 使用 `dui-core` 验证源模型，使用 GPUI 查看器的解析器验证归档元数据。 |
| [`adapters/render-gpui/scripts/capture.mjs`](../../adapters/render-gpui/scripts/capture.mjs) | macOS exact-window capture driver。需要已构建的 fixture binary 和 Screen Recording 权限。 |
| [`adapters/render-gpui/scripts/window-id.swift`](../../adapters/render-gpui/scripts/window-id.swift) | 用于识别该进程拥有的屏幕上 GPUI 窗口的 CoreGraphics window-list probe。 |
| [`adapters/render-gpui/scripts/check-cell.mjs`](../../adapters/render-gpui/scripts/check-cell.mjs) | 在两个必需 viewport 尺寸下重新运行一个 cell proof。 |
| [`adapters/render-gpui/scripts/run-cell-proof.mjs`](../../adapters/render-gpui/scripts/run-cell-proof.mjs) | 运行所有生成的 cell proof，并写入 `target/cell-proof/report.json`。 |
| [`adapters/render-gpui/scripts/oracle-assertions.mjs`](../../adapters/render-gpui/scripts/oracle-assertions.mjs) | 在 pixel 检查前，根据 shared-layout evidence 将紧凑 probe recipe 具体化。 |
| [`adapters/render-gpui/scripts/assert-capture.mjs`](../../adapters/render-gpui/scripts/assert-capture.mjs) | 已捕获 PNG 的 pixel assertion runner：检查 exact dimension 以及默认 channel tolerance ≤ 2 的 RGB sample/region。 |
| [`rules/render/gpui.json`](../../rules/render/gpui.json) | GPUI platform column：以 JSON 数据记录 renderer 环境和全部 cell 结果。 |

## 命令

```sh
# Build the tool that draws models without a window.
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target

# Compare every cell model with Chrome and record the verdicts.
node adapters/render-gpui/scripts/compare-chrome-pictures.mjs --line-height 24 --verdicts

# Compare some models again; the verdicts of the others are kept.
node adapters/render-gpui/scripts/compare-chrome-pictures.mjs --line-height 24 --verdicts --filter style.wrapShape

# Record what a platform host's pictures prove of the values Chrome cannot draw
# (a whole run in the host's own look; see compare-platform-pictures.mjs for each host).
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host gtk --proofs

# Regenerate and validate the GPUI column.
node adapters/render-gpui/scripts/generate-column.mjs
node adapters/render-gpui/scripts/check-column.mjs

# Capture the smoke fixture manually.
node adapters/render-gpui/scripts/capture.mjs \
  --input adapters/render-gpui/fixtures/basic.json \
  --width 390 --height 844 \
  --out adapters/render-gpui/target/basic-390x844.png
```

比较的图片是 `adapters/render-gpui/target/` 下的构建产物，不会提交。已提交的判定、check 命令和 column 条目是可重复的证明输入。

## shared layout 模式

自 shared-layout rollout（[layout](layout.md) §10）以来，viewer 使用 `dui-layout` 而不是自己的 Taffy tree 计算 geometry。文本用 GPUI 自己的 text system 测量，因此 measuring 和 painting 使用一致的字体。binary 在一次 canvas pass 中把每个 box 和 `textLines` fragment 绘制在精确的 shared-layout 坐标上——没有 re-layout、re-wrapping 或 re-alignment——并直接从 box tree 写入 `--bounds-out`。导出的 evidence 包含 resolved border/padding edge 和 node-relative text fragment，因此 proof probe 会从 renderer 实际绘制的同一 geometry 具体化。CSS-styled control 按 CSS box 绘制；native-looking chrome 仅限于没有 author box styling 且 `appearance` 不是 `none` 的 control。readiness line 报告 `layoutMode`（`shared` 或 `legacy`）以及 `glyphCoverage` object；后者统计固定 Hangul/CJK/emoji probe 以及所有 measured/painted run 中缺失的 `.notdef` glyph。`--layout-mode legacy` 为 before/after evidence 保留 rollout 前路径；当 shared layout 失败时，renderer 会输出 stderr warning 并 fallback 到该路径。与 legacy recorder 和 web oracle 一样，placeholder strip 不导出 geometry box。

此 rollout 中的 `dui-layout` 变更（additive、minimal）把 placeholder node 建模为 renderer 实际绘制的 canonical height-fixed single-line strip（`nowrap`、一个 12px line box 加上 4px vertical inset，总计 16px），因为 canonical strip 的内容使用 absolute positioning 且不会 wrap。

## 差异最多的属性

图片与 Chrome 不同的单元最多的属性：

| 属性 | 单元 |
|---|---:|

