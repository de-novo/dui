> 状态：单元证明列为 实验实现（{total} 个单元中 {all_proven} 个已证明：其中 {proven} 个 dui 绘制其模型与 Chrome 相同，{host_proven} 个与平台宿主的工具包相同；{differs} 个与 Chrome 绘制其模型的图片不同，{failed} 个与 Chrome 绘制其参考页面的图片不同；{equality_only} 个仅验证相同：与 Chrome 的图片相同，但场景未显示该值的效果；{not_proven} 个无法用 Chrome 或宿主的图片证明，这与 dui 是否绘制它们无关；{placeholder} 个是绘制为占位符的未解析值），同时提供已发布的 GPUI WebAssembly 查看器（`dui.sh/demo/`、`dui open`）。

清单与 Web column 相同：**{total} 个单元**，由 [`adapters/render-web/model-validator`](../../adapters/render-web/model-validator/src/cells.rs) 从模型推导到 [`rules/render/web.json`](../../rules/render/web.json)。[`rules/render/gpui.json`](../../rules/render/gpui.json) 为每个单元给出 [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json) 中已提交图片判定（{browser}，`{options}`）以及 [`adapters/render-gpui/fixtures/platform-verdicts.json`](../../adapters/render-gpui/fixtures/platform-verdicts.json) 中平台宿主证明的结果。

| 结果 | 单元 |
|---|---:|
| 已证明：dui 绘制模型与 Chrome 相同 | {proven} |
| 已证明：dui 的绘制结果与平台宿主相同 | {host_proven} |
| 与 Chrome 的图片不同（`assertion-failed`） | {differs} |
| 与 Chrome 绘制的参考页面不同，或 dui 报告未绘制（`picture-check-failed`） | {failed} |
| 仅验证相同：与 Chrome 的图片相同，但场景未显示该值的效果（`equality-only`） | {equality_only} |
| 未证明：Chrome 无法绘制该值（`no-official-renderer-proof`） | {chrome} |
| 未证明：Web 渲染器尚未绘制该值（`no-official-renderer-proof`） | {web_not_drawn} |
| 未证明：Web 渲染器自身对该值的图片尚未证明（`no-official-renderer-proof`） | {web_unproven} |
| 未解析的值，绘制为占位符（`placeholder-only`） | {placeholder} |
| **合计** | **{total}** |

当 dui 绘制单元模型的结果与 Chrome 绘制其参考页面的相同、去掉该值后图片会改变，并且 dui 绘制同一模型也与 Chrome 经由 Web 渲染器绘制的相同时，单元即已证明。第一项比较由 `gpui-pictures cells` 进行，并决定 Web column 的判定。未由此证明的单元列在 [`picture-check.json`](../../adapters/render-web/model-validator/picture-check.json) 中。“未证明”表示没有图片证明该单元，并不表示 dui 什么都不画。Chrome 无法绘制的值改由平台宿主的图片证明（`gpui-pictures platform --proofs`）：dui 的图片必须与宿主的相同，模型必须声明该值，且去掉该值重新绘制时图片必须改变。以其他单位、`clamp`、令牌或继承写出的同一值，在用它重绘已证明的图片且逐字节相同时即已证明。其余此类单元的 detail 写明宿主的发现，或没有宿主图片使用该值。

常规 Chrome 比较允许最多 8 个像素在任一颜色通道上与另一张图片相邻像素取值范围的距离超过 24。通过比较的图片仍可能有抗锯齿或颜色差异。只有尺寸相同且每个坐标的所有通道值都相同，才算像素完全一致。[排版测量结果](../../.github/pr-evidence/web-type-controls/rgb.tsv)还列出同一坐标上任一 RGB 通道相差超过 2 的像素数量和百分比。数量为 0 时仍可能有更小的差异。每个 unsupported 行的 `detail` 用通俗的话说明原因以及 dui 对该模型的报告。`npm run check:column` 不绘制，逐行与判定核对。

两项比较均通过时，该单元只在平台宿主一栏计数一次。仍须通过 Chrome 比较。

[Android](../../.github/pr-evidence/android-shapes/README.md) 和 [SwiftUI](../../.github/pr-evidence/apple-treatments/README.md) 的配对程序检查圆角裁剪后哪些后代色块仍然可见。支持矩阵保留每个宿主的观测结果，重叠单元格只计一次。Android 还检查显式设置的虚线段长度和间隔。[AppKit](../../.github/pr-evidence/apple-lines/README.md) 在字体固有行距为零时检查显式行间距。这些结果不能证明支持源码提取、填充边缘平滑、默认虚线图案、项目符号、条纹行、玻璃效果或自动行距。

资料归档于 2026-12-27 KST。可选的复验使用 macOS 26.5 和基于 JDK 21 的 Android layoutlib 17.1.1。两个取值和省略值均须在 390×844 和 1440×920 下分别以 1× 和 2× 逐像素匹配。替换和删除各自都须产生超过八个像素的可见变化。检查器输出复验的 UTC 时间，并将模型和图像保留在所示的临时目录中。

{differences}
