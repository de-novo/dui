[English](../en/render-gpui.md) | [简体中文](../zh-CN/render-gpui.md) | [한국어](../ko/render-gpui.md)

> ⚠️ 本译文可能已过时，请以[英文原文](../en/render-gpui.md)为准。

# GPUI 渲染器

<!-- gpui-column:status:start -->
> 状态：单元证明列为 实验实现（8941 个单元中 7690 个已证明：其中 5921 个 dui 绘制其模型与 Chrome 相同，1769 个与平台宿主的工具包相同；0 个与 Chrome 的图片不同；688 个无法用 Chrome 或宿主的图片证明，这与 dui 是否绘制它们无关；563 个是绘制为占位符的未解析值），同时提供已发布的 GPUI WebAssembly 查看器（`dui.sh/demo/`、`dui open`）。
<!-- gpui-column:status:end -->

GPUI 渲染器适配器是 [`adapters/render-gpui/`](../../adapters/render-gpui/) 中的独立 Rust crate。它读取 schema v1 源模型，并用 Zed 的官方 UI 框架 GPUI 绘制。其单线程 WebAssembly 构建是 `dui.sh/demo/` 和 `dui open` 的已发布浏览器查看器。此外，单元证明测试框架会在 macOS 上打开真实可见的 GPUI 窗口，直接识别该进程拥有的窗口，用 macOS `screencapture` 捕获该窗口，将 PNG 转换为 sRGB，并检查捕获比例下的精确像素断言。该 macOS 窗口捕获框架不是 GPUI 绘制的重新实现，也不属于默认 `dui` 渲染路径。

<a id="pages-and-local-archives"></a>
## Pages 与本地归档

[原生与 Web 加载器](../../adapters/render-gpui/src/viewer/load.rs)共享模型选择逻辑。向 `--map` 传入运行目录、`graph.json`、`overview.json`、`report.json` 或模型文件。在 Web 端，使用 `?archive=` 指定单个归档，或使用 `?manifest=` 指定项目列表。目录 URL 会解析为 `graph.json`。两者均未指定时，查看器会探测 `./archive/runs.json`，清单不可用时回退至内嵌展示项目。

每个屏幕都可以声明自己的模型。加载器依次尝试声明的 `expandedModel`、`source-model.json` 旁的 `expanded-model.json`、原始源模型。运行图也可在屏幕的 `sourceModel` 中写入展开模型文件名。展开模型缺失或无效时，回退至该运行的原始模型。查看器会在使用前校验模型，并将包括 fragment 根在内的完整屏幕组件传入 `dui-layout`。在桌面端，`dui desktop`（`apps/desktop`）使用相同的共享 `dui-layout` 多根几何与 GPUI 绘制器渲染 `expanded-model.json`。对比图像不参与此选择。

Pages 使用 `dui expand --all-screens MODEL --width PX --height PX --out FILE --scrollbar overlay` 为每种卡片尺寸分别展开保留的屏幕。同时传入 `--execute-timeout-ms 20000`，让每个屏幕最多使用 20 秒 CPU 时间，而不是默认的 10 秒。该命令使用同目录下 `source-inputs.json` 的默认状态。`graph.json` 中可选的 `viewportModels` 数组将精确的 `width` 和 `height` 与相对路径 `expandedModel` JSON 文件关联。初始 390×844 模型为 `expanded-model.json`，1440×920 模型为 `expanded-model-1440x920.json`。查看器打开项目时加载两者，离线切换尺寸时保留选中的卡片和输入。缺少对应尺寸时标为无法渲染。没有该数组的归档仍使用上述选择规则。

仅演示显式请求叠加式滚动条。CLI 默认不指定此设置。Pages 在两种尺寸下都通过 `--execute` 请求在沙箱中执行所有项目，包括构建类型未知的新项目。没有脚本的页面仍会运行文档生命周期。映射的对话框必须由原始按钮打开。模态显示仍标记为 `unverified`。诊断分别统计已执行的屏幕、未经验证的结果和静态回退。私有执行输入不进入归档。

在已安装 Node 26、仓库依赖、已构建的 dui CLI、Chromium 和 Trunk 0.22.2 的环境中，于仓库根目录运行以下命令。省略 `SHOWCASE_PROJECTS` 可构建完整目录。

```sh
rustup target add wasm32-unknown-unknown
SHOWCASE_PROJECTS=dui-site npm run build:pages-demo
npm run verify:pages-demo
cargo run --manifest-path adapters/render-gpui/Cargo.toml --locked --bin dui-render-gpui -- --map site/demo/archive/workspace
```

Trunk 使用相对资源 URL 将单线程应用输出到被忽略的 `site/demo/` 目录。静态落地页（`site/src/pages/index.astro`）展示真实 GPUI 截图并链接至 `./demo/`。导出的证据和交互说明见 [Pages 约定](web-viewer.md#github-pages-demo)。

在仓库根目录运行 `cargo run --locked -p dui-check -- gpui-web-build --viewer` 可替换 `adapters/render-gpui/target/web`，且不写入报告。准备归档前，将 `--viewer` 换成 `--pages` 可替换 `site/demo`。省略这两个选项时，命令会构建本地查看器，并将耗时（秒）、选中的 Wasm 路径、字节数及使用级别 9 的 gzip 压缩后的大小写入 `adapters/render-gpui/evidence/web-build.json`。添加 `--offline` 可使用已缓存的工具和依赖。

Rust 命令用相对 URL 运行 Trunk。替换现有查看器之前，命令会在暂存目录检查生成的模块引用及其完整性值。构建失败或产物无效时会保留原目录。

<a id="serve-a-saved-run"></a>
### 打开已保存的运行

发行构建（`tools/check/examples/release/archive.rs`，启用 `DUI_EMBED_GPUI_WASM=1`）嵌入 GPUI WebAssembly 查看器。`apps/canvas` 已删除，因此未设置 `DUI_EMBED_GPUI_WASM=1` 的普通本地 `cargo build -p dui` 不嵌入任何查看器，也从不调用 Trunk；此时 `dui open` 提供通过 `DUI_GPUI_WEB_DIR` 或检出目录中 `adapters/render-gpui/target/web` 找到的包。要在本地检出中提供 GPUI 查看器，先构建一次其单线程包。在安装好 CLI 依赖的仓库根目录运行以下命令。

```sh
rustup target add wasm32-unknown-unknown
cargo run --locked -p dui-check -- gpui-web-build --viewer
cargo build -p dui --locked
npm ci --prefix adapters/render-gpui/fixtures/workspace
npm run build --prefix adapters/render-gpui/fixtures/workspace
target/debug/dui map adapters/render-gpui/fixtures/workspace --entry App.tsx
DUI_GPUI_WEB_DIR=adapters/render-gpui/target/web target/debug/dui open --no-browser RUN_DIR
```

将 `RUN_DIR` 替换为 `map` 结果的 `output` 目录。对比时传入同一项目的两次运行，最新的在前。要验证 Workspace 示例，请保持服务器运行，在另一个终端中将下面的 `URL` 替换为打印出的 `http://127.0.0.1` 地址。此可选的 Rust 测试会启动 Chromium。需要时可通过 `DUI_CHROMIUM` 指定可执行文件。

```sh
DUI_OPEN_URL="URL" cargo test --locked -p dui --bin dui chromium::replay_reference::viewer::open::workspace -- --ignored --exact --nocapture
```

该检查在 1440×920 和 390×844 下等待四张卡片全部绘制完毕，并验证展开模型、评论和对比请求、屏幕和状态选择、检查器标签页、主题、控件边界及非共享 WebAssembly 内存。启用本地执行时，检查会等待所选屏幕的版本号与实际绘制的版本号一致。使用 `--no-execute` 时仅验证保存的预览。将 `DUI_OPEN_FRAMES` 设为私有输出目录可保存渲染帧。

要将预构建目录打包进二进制，运行 `DUI_EMBED_GPUI_WASM=1 cargo build -p dui --locked`。构建默认读取 `adapters/render-gpui/target/web`，可通过 `DUI_GPUI_WEB_DIR` 覆盖。构建时的相对路径以仓库根目录为基准，运行时的相对路径以当前工作目录为基准。参见[本地查看器选择与归档 URL](web-viewer.md#local-viewer)。

<a id="deep-links-and-live-comments"></a>
### 深层链接与实时评论

除 `?manifest=` 和 `?archive=` 之外，Web 查看器还读取以下查询参数：

| 参数 | 效果 |
|---|---|
| `?run=<key>` 或 `?project=<key>` | 打开对应项目或运行。两者同时存在时 `project` 优先。 |
| `?view=compare` | 选中第一个界面并打开 `Diff` 标签页。 |
| `?compare=<beforeKey>` | 效果同 `view=compare`。在 `dui open` 中还会请求 `/api/diff?before=<beforeKey>&after=<activeKey>&pixels=0` 并附加该 diff。 |

键只能包含字母、数字、`-`、`_` 或 `.`，且最多 128 个字符；其他值会被忽略。静态宿主不会收到 `/api/diff` 请求，而是保留清单中的 `diff.json`。

`dui open` 会在 `/archive/runs.json` 中为带有评论的每个已保存运行标记 `"writableComments": true`。静态清单从不设置该标志。对于可写运行，`Comments` 标签页会显示原生评论输入框，且在界面已有评论时提供解决和重新打开控件。评论输入框支持韩语 IME 输入。组合期间按 Enter 只提交组合文本而不发送请求；再次按 Enter 或点击 `Add` 才会向 `POST /api/comments` 发送 `{"op":"add","target":{"kind":"screen","path":<route>}}`。解决和重新打开会发送 `{"op":"resolve"|"reopen","id":…}`。每次写入后，查看器重新读取 `/api/comments?run=<key>` 并更新检查器的计数和列表。标签页可见时，查看器每 4 秒轮询一次 `/archive/runs.json` 和当前运行的评论。当运行列表变化时，界面显示 `Archive updated · Reload` 按钮并由状态区播报。静态宿主不会发出 `/api` 请求、评论写入或轮询。

<a id="viewer-switch-gates"></a>
### 查看器切换闸门

在仓库根目录显式运行此 Rust 测试。它需要 Chromium 和 `ffmpeg`。如果浏览器不在默认路径中，请设置 `DUI_CHROMIUM`。

```sh
cargo run --locked -p dui-check -- gpui-web-build --viewer
cargo build -p dui --locked
npm ci --prefix adapters/render-gpui/fixtures/workspace
npm run build --prefix adapters/render-gpui/fixtures/workspace
cargo test --locked -p dui --bin dui chromium::replay_reference::viewer::gates::switch -- --ignored --exact --nocapture
```

[测试](../../crates/dui/src/chromium/replay_reference/viewer/gates.rs)在独立的 `HOME` 中映射 [Workspace 夹具](../../adapters/render-gpui/fixtures/workspace/App.tsx)三次，然后启动 `dui open --no-browser`。另一个静态服务器提供一次导出的运行。测试使用 Chromium 在 1440×920 和 390×844 下检查两个服务器。Rust 直接读取浏览器事件来验证韩语输入法的组合过程和短暂的复制提示。出现 HTTP 错误、控制台错误、未捕获异常或缺少必要的观测结果都会导致测试失败。

使用 `DUI_BIN` 和 `DUI_GPUI_WEB_DIR` 指定其他 CLI 和查看器构建。报告、截图和视频保存在 `adapters/render-gpui/target/gates` 或 `DUI_GATES_OUT`。首帧耗时测至全部 40 张卡片绘制完毕后读取合成画面的时刻。即使原始文件相同，Rust 编码器生成的 gzip 大小也可能不同。下方的历史运行记录包含 [`gates.json`](../../adapters/render-gpui/evidence/gates.json)、[1440×920](../../adapters/render-gpui/evidence/gpui-gates-1440x920.png) 与 [390×844](../../adapters/render-gpui/evidence/gpui-gates-390x844.png) 截图，以及[视频](../../adapters/render-gpui/evidence/gpui-gates.mp4)。

结果记录于 2026-12-20，环境为 arm64 macOS 26.5.2、Chrome for Testing 161.0.8219.4（device scale 1）、Node 26.15.0、Trunk 0.22.2。以下每项检查在两种视口下均通过。

| 检查 | 结果 |
|---|---|
| 键盘与焦点 | `/` 聚焦搜索框。`Escape` 清除筛选并将焦点返回地图。`ArrowRight` 和 `ArrowLeft` 移动选择。`1`、`3`、`2` 分别切换至 Inspect、Comments 和 Diff。`Tab` 可依次到达搜索、视口、主题、字段、值和复制控件。 |
| 搜索中的韩语 IME | CDP 组合输入 `ㅅ`、`서`、`서우`、`서울` 在组合过程中将 40 张卡片的 City Guide 筛选至 5 张卡片。输入框保持焦点并保留 `서울`，提交前未触发 `compositionend`。提交后仍保留 5 张卡片。 |
| 评论中的韩语 IME | 组合并提交 `주문 확인`。组合期间未发送 `POST`。按一次 Enter 恰好发送一次 `POST /api/comments`。 |
| 文本选择与复制 | 选择字段显示源码位置 `App.tsx:66:5`。复制操作选中完整值，状态区播报 `Copied`。 |
| 无障碍 | `#status` 带有 `role=status` 和 `aria-live=polite`。所有可见控件均有名称。画布与地图文本区域带有标签。 |
| 主题 | 浅色 → 深色 → 浅色。根元素的 `data-theme` 随每次切换更新。 |
| 深层链接 | 在静态宿主上，`?run=workspace&view=compare` 在 Diff 标签页打开 `/orders`。在 `dui open` 上，`?compare=<oldest run>` 发起实时 `/api/diff` 请求并打开 Diff 标签页。 |
| 实时评论 | 在 `/orders` 新增一条评论并标记为已解决，刷新页面后仍保持已解决状态。评论计数在 1440×920 下从 1 → 2，在 390×844 下从 2 → 3。 |
| 实时重载信号 | 执行新的 `dui map` 运行后，在一个轮询周期内出现 `Archive updated · Reload` 且状态区进行播报。 |
| 静态宿主 | 17 次请求，0 次 `/api` 请求，无 404。 |
| 布局 | 水平溢出为 0。单个画布。所有可见原生控件均在视口内。 |

| 第 4 步测量（本次构建） | 1440×920 | 390×844 |
|---|---:|---:|
| 首帧，40 张卡片 City Guide | 316 ms | 278 ms |
| 绘制后已用 JS 堆 | 1,843,184 | 2,174,128 |
| WASM 线性内存（字节） | 34,472,936 | 31,064,064 |
| WASM 内存数 / 共享数 | 1 / 0 | 1 / 0 |
| `crossOriginIsolated` | false | false |

首帧耗时从页面导航开始计算，至全部 40 张卡片报告绘制完成后的第二个动画帧为止。每个数值均来自全新配置下的单次运行。

| 初始资源（本次构建） | 原始字节 | gzip 9 级字节 |
|---|---:|---:|
| WASM（`release-wasm`） | 13,550,970 | 5,457,305 |
| 生成的 JavaScript | 163,879 | 23,864 |
| DOM 桥接 | 10,825 | 3,342 |
| HTML | 5,316 | 2,018 |
| 本地回退字体 | 3,727,996 | 1,797,276 |
| 合计 | 17,458,986 | 7,283,805 |
| React 查看器 `apps/canvas`，全部 17 个已构建 JS、CSS 和 HTML 文件 | 1,191,967 | 352,727 |

WASM SHA-256 `3a82b4702bfdab7991d6c03bfa9c2b8eeffe29176f74548c42cb31226e480a98`。React 行仅作体积对比，未在同一张 40 卡片地图上测量 React 的首帧时间和内存。

在 pull request 和 `main` 推送上，[`.github/workflows/gpui-viewer.yml`](../../.github/workflows/gpui-viewer.yml) 会构建 GPUI WebAssembly 包与 `dui` CLI，并以 `DUI_VIEWER=gpui` 和 `DUI_GPUI_WEB_DIR` 运行 11 个验证脚本套件（`check:viewer`、`check:viewer-renders`、`check:diff`、`check:i18n`、`check:comments`、`check:audit`、`check:transitions`、`check:hot-reload`、`scripts/check-project-hot-reload.mts`、`check:source-inputs`、`check:html-cards`）。无头 GPUI PNG 输出（[#1494](https://github.com/de-novo/dui/issues/1494) 第 6 步）仍作为单独的后续事项跟踪。

## 渲染器环境

| 项目 | 记录值 |
|---|---|
| 渲染器 | GPUI（`zed-industries/zed`，crates.io `gpui`） |
| crate 版本 | `gpui 0.3.0` |
| 源修订 | `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` |
| OS | macOS 26.5.2 (25F84) |
| SDK / 工具链 | Xcode 26.6 (17F113)、rustc 1.100.1、cargo 1.100.1 |
| GPU / 显示器 | Apple M1 Pro、Metal 4、内建 Liquid Retina XDR 3456×2234 Retina、backing scale factor 2.0 |
| 捕获视口输入 | 390×844 和 1440×920 logical pixels |
| 捕获 backing 尺寸 | 记录比例下为 780×1688 和 2880×1840 pixels |
| 字体比例 | fixture 输入；默认 1.0 |

## 当前单元结果

<!-- gpui-column:results:start -->
清单与 Web column 相同：**8941 个单元**，由 [`adapters/render-web/src/cells.ts`](../../adapters/render-web/src/cells.ts) 从模型 validator 推导到 [`rules/render/web.json`](../../rules/render/web.json)。[`rules/render/gpui.json`](../../rules/render/gpui.json) 为每个单元给出 [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json) 中已提交图片判定（Google Chrome for Testing 161.0.8219.4，`--line-height 24`）以及 [`adapters/render-gpui/fixtures/platform-verdicts.json`](../../adapters/render-gpui/fixtures/platform-verdicts.json) 中平台宿主证明的结果。

| 结果 | 单元 |
|---|---:|
| 已证明：dui 绘制模型与 Chrome 相同 | 5921 |
| 已证明：dui 的绘制结果与平台宿主相同 | 1769 |
| 与 Chrome 的图片不同（`assertion-failed`） | 0 |
| 未证明：Chrome 无法绘制该值（`no-official-renderer-proof`） | 641 |
| 未证明：Web 渲染器尚未绘制该值（`no-official-renderer-proof`） | 0 |
| 未证明：Web 渲染器自身对该值的图片尚未证明（`no-official-renderer-proof`） | 47 |
| 未解析的值，绘制为占位符（`placeholder-only`） | 563 |
| **合计** | **8941** |

当 Web column 已将 Web 渲染器对该模型的图片与 Chrome 自身的绘制对照证明，并且 dui 绘制同一模型与 Chrome 经由 Web 渲染器绘制的相同时，单元即已证明。“未证明”表示没有图片证明该单元，并不表示 dui 什么都不画。Chrome 无法绘制的值改由平台宿主的图片证明（`compare-platform-pictures.mjs --proofs`）：dui 的图片必须与宿主的相同，模型必须声明该值，且去掉该值重新绘制时图片必须改变。以其他单位、`clamp`、令牌或继承写出的同一值，在用它重绘已证明的图片且逐字节相同时即已证明。其余此类单元的 detail 写明宿主的发现，或没有宿主图片使用该值。

常规 Chrome 比较允许最多 8 个像素在任一颜色通道上与另一张图片相邻像素取值范围的距离超过 24。通过比较的图片仍可能有抗锯齿或颜色差异。只有尺寸相同且每个坐标的所有通道值都相同，才算像素完全一致。[排版测量结果](../../.github/pr-evidence/web-type-controls/rgb.tsv)还列出同一坐标上任一 RGB 通道相差超过 2 的像素数量和百分比。数量为 0 时仍可能有更小的差异。每个 unsupported 行的 `detail` 用通俗的话说明原因以及 dui 对该模型的报告。`npm run check:column` 不绘制，逐行与判定核对。

两项比较均通过时，该单元只在平台宿主一栏计数一次。仍须通过 Chrome 比较。

[Android](../../.github/pr-evidence/android-shapes/README.md) 和 [SwiftUI](../../.github/pr-evidence/apple-treatments/README.md) 的配对程序检查圆角裁剪后哪些后代色块仍然可见。支持矩阵保留每个宿主的观测结果，重叠单元格只计一次。Android 还检查显式设置的虚线段长度和间隔。[AppKit](../../.github/pr-evidence/apple-lines/README.md) 在字体固有行距为零时检查显式行间距。这些结果不能证明支持源码提取、填充边缘平滑、默认虚线图案、项目符号、条纹行、玻璃效果或自动行距。

资料归档于 2026-12-27 KST。可选的复验使用 macOS 26.5 和基于 JDK 21 的 Android layoutlib 17.1.1。两个取值和省略值均须在 390×844 和 1440×920 下分别以 1× 和 2× 逐像素匹配。替换和删除各自都须产生超过八个像素的可见变化。检查器输出复验的 UTC 时间，并将模型和图像保留在所示的临时目录中。

没有单元的图片与 Chrome 的不同。
<!-- gpui-column:results:end -->

[未连接到窗口的 Mac Catalyst 对照样例](../../.github/pr-evidence/apple-arrows/README.md)直接在自定义 UIKit `Background` 上设置带符号的 `arrowOffset`。应用在黑色背景上绘制白色的 24×12 pt 三角形。在 390×844 和 1440×920 两种尺寸下，分别以 1× 和 2× 比较四条边，+14 pt、−18 pt 和省略值的结果均一致。35 种 `popoverArrowOffset` 形式只覆盖这一输入。存档保留了 56 个结果不同的直接对照样例，包括颜色和斜率差异以及省略宽度、高度和边的情况。验证边距所需的呈现容器缺失。这些结果不能证明自动定位、系统默认弹出框、iPhone 或 AppKit 的行为。

[离屏安全区域和浮层对照](../../.github/pr-evidence/apple-safe/README.md)在两种书写方向、390×844 和 1440×920 点、1× 和 2× 下覆盖 57 个模型值。SwiftUI 提供不对称的容器边距。子元素计算后的 `writingDirection` 决定 `start` 或 `end` 忽略哪条物理边。显式 `ltr` 覆盖继承的 `rtl`。未连接到窗口的 AppKit 视图使用显式锚点约束和物理边距。57 项对照中，15 项直接使用输入，42 项将等效模型值与同一图像比较。已有 5 项以其他宿主的验证为主。测试使用固定颜色和浅色外观，未验证自动定位、系统弹出框、键盘或设备。在 macOS 上运行 `cargo run --locked --quiet -p dui-check -- apple-safe`。

矢量检查为每个值绘制一个内联 SVG，并在与未设置该样式时结果不同的位置取色，例如各填充规则下的内部轮廓。`textShadow` 检查在同一张截图中比较字形实心区域、周围留白与各平移副本。模糊半径为零时，验证正负偏移、颜色、图层顺序和继承。`wordSpacing` 检查对比两行文字，确认只有空格后的字形移动了 24 px。

只有 fixture 在 390×844 和 1440×920 两种尺寸下都通过的单元才标记为 `supported`。通过的证明表示 exact window capture 具有预期 backing 尺寸，并且每个 assertion sample 与预期 sRGB 颜色的 RGB 通道最大差值不超过 2。geometry assertion 是从同一次 fixture 运行导出的 shared `dui-layout` box tree 具体化的 probe recipe；fixture 只提供 node 标识符、颜色、文本和非布局 paint 输入等已声明事实。每个被断言的直线 edge 在记录的 backing scale factor 2 下精确夹紧：最后一个 inside backing pixel 与第一个 outside backing pixel 是相邻 sample。曲线 radius assertion 会求 elliptical border-edge equation，并比较距离 antialiased transition 足够远的 normal-offset inside/outside sample 的精确颜色。

当前证明范围有意保持狭窄。它覆盖 width、height、width/height min/max constraint、LTR fixture 方向中的 logical row/column padding 和 margin、flex gap、简单 flex container alignment/distribution/wrapping/growth、按预计算 `dui-layout` 几何绘制的行内轴 `justifyItems`（`start`/`center`/`end`/`stretch`）与 `justifySelf`（`auto`/`start`/`center`/`end`/`stretch`；行内轴 `baseline` 仍显式标记为 unsupported，且因 GPUI 公开 `Style` API 未暴露 `justify_items`/`justify_self`，`--layout-mode legacy` 会报告回退标记）、solid uniform border、包括 percentage radius 在内的 border radius、opacity、line-height 驱动的文本布局，以及一个 sRGB background-color fixture 的 length 与 clamp 解析。border-width 和 border-color fixture 显式声明 `borderStyle: solid`，因为这些单元测试的是宽度或颜色，而不是缺失样式时的行为。它不表示支持 shorthand、intrinsic sizing keyword、RTL、grid track、transform、interaction 或 motion。

## 结构

| 路径 | 用途 |
|---|---|
| [`adapters/render-gpui/Cargo.toml`](../../adapters/render-gpui/Cargo.toml) | 独立 crate manifest。它有自己的空 `[workspace]` table 和 lockfile。 |
| [`adapters/render-gpui/src/main.rs`](../../adapters/render-gpui/src/main.rs) | 实验性 GPUI model viewer（`--input` 单帧捕获模式和 `--map` 交互式多项目界面地图）。 |
| [`adapters/render-gpui/src/bin/dui-render-gpui-web.rs`](../../adapters/render-gpui/src/bin/dui-render-gpui-web.rs) | 支持 `?manifest=`（`projects.json` / `runs.json`）、`?archive=`（`graph.json` / `overview.json` / `source-model.json`）、[深层链接](#deep-links-and-live-comments)（`?run=`、`?project=`、`?view=compare`、`?compare=`）及内置多项目展示的单线程 GPUI WebAssembly 查看器入口。 |
| [`adapters/render-gpui/src/viewer/`](../../adapters/render-gpui/src/viewer/) | 共享 GPUI 交互式查看器（桌面 + WASM）：多项目切换器、已声明状态/槽位/浮层切换、检查器标签页（`Inspect` / `Diff` / `Comments`）、镜头/筛选/搜索，以及基于 `dui-layout` 的画布绘制。 |
| [`crates/dui/src/chromium/replay_reference/viewer/gates.rs`](../../crates/dui/src/chromium/replay_reference/viewer/gates.rs) | 显式[查看器切换闸门](#viewer-switch-gates)检查：静态与 `dui open` 宿主、两种视口、键盘、韩语 IME、文本选择、无障碍、主题、深层链接、实时评论与重载信号。 |
| [`adapters/render-gpui/evidence/map-viewer.md`](../../adapters/render-gpui/evidence/map-viewer.md) | WebAssembly + 原生交互式地图查看器验证、展示证据及测量值（1440×920 与 390×844 下的 WebGPU 与 WebGL2）。 |
| [`adapters/render-gpui/src/bin/validate-fixture.rs`](../../adapters/render-gpui/src/bin/validate-fixture.rs) | 使用 `dui-core` parsing 和 validation 的 canonical fixture validator。 |
| [`adapters/render-gpui/fixtures/basic.json`](../../adapters/render-gpui/fixtures/basic.json) | capture harness 使用的 schema v1 smoke fixture。 |
| [`npm run check:column -- --list`](../../tools/check/src/column/mod.rs) | GPUI column 的 render cell 清单：`rules/render/web.json` 中 Web column 的 id。 |
| [`npm run generate:column`](../../tools/check/src/column/mod.rs) | 从 Web column、图片判定和平台宿主证明重新生成 `rules/render/gpui.json`。 |
| [`npm run check:column`](../../tools/check/src/column/mod.rs) | 根据 `rules/render/schema.json` 验证 column，检查缺失、重复或多余的单元，并在不绘制的情况下按判定重新计算每一行。 |
| [`tools/check/src/column/mod.rs`](../../tools/check/src/column/mod.rs) | 生成每个单元的行，并用通俗的话写明原因。 |
| [`gpui-pictures`](../../tools/check/examples/gpui-pictures/main.rs) | 用 `tools/draw-models` 和经由 Web 渲染器的 Chrome 绘制单元模型并比较图片；`--verdicts` 记录判定。 |
| [`adapters/render-gpui/fixtures/picture-verdicts.json`](../../adapters/render-gpui/fixtures/picture-verdicts.json) | 已提交的每张单元图片的判定，以及比较所用的 Chrome 和选项。 |
| [`adapters/render-gpui/scripts/platform-proofs.mjs`](../../adapters/render-gpui/scripts/platform-proofs.mjs) | 判断平台宿主的图片对 Chrome 无法绘制的值证明了什么（`compare-platform-pictures.mjs --proofs`）。 |
| [`adapters/render-gpui/fixtures/platform-verdicts.json`](../../adapters/render-gpui/fixtures/platform-verdicts.json) | 已提交的平台宿主证明，以及每个宿主的版本和选项。 |
| [`npm run docs:column`](../../tools/check/src/column/docs.rs) | 在 `gpui-column` 标记之间写入这些文档的生成部分；`--check` 在内容过期时失败。 |
| [`gpui-fixtures`](../../tools/check/examples/gpui-fixtures/main.rs) | 使用 `validate-fixture`（`GPUI_VALIDATOR`）检查源模型和查看器元数据。添加 `--layout` 后，`dui-render-gpui`（`GPUI_BINARY`）会打开原生窗口，使用在 390×844 下新记录的逻辑边界验证换行、最大宽度和链接继承。此检查不比较像素。 |
| [`adapters/render-gpui/scripts/capture.mjs`](../../adapters/render-gpui/scripts/capture.mjs) | macOS exact-window capture driver。需要已构建的 fixture binary 和 Screen Recording 权限。 |
| [`adapters/render-gpui/scripts/window-id.swift`](../../adapters/render-gpui/scripts/window-id.swift) | 用于识别该进程拥有的屏幕上 GPUI 窗口的 CoreGraphics window-list probe。 |
| [`adapters/render-gpui/scripts/oracle-assertions.mjs`](../../adapters/render-gpui/scripts/oracle-assertions.mjs) | 在 pixel 检查前，根据 shared-layout evidence 将紧凑 probe recipe 具体化。 |
| [`adapters/render-gpui/scripts/assert-capture.mjs`](../../adapters/render-gpui/scripts/assert-capture.mjs) | 已捕获 PNG 的 pixel assertion runner：检查 exact dimension 以及默认 channel tolerance ≤ 2 的 RGB sample/region。 |
| [`rules/render/gpui.json`](../../rules/render/gpui.json) | GPUI platform column：以 JSON 数据记录 renderer 环境和全部 cell 结果。 |

## 命令

先运行 `npm run build:native-map` 以准备文本转换器测试。离线命令 `gpui-pictures stripes RUNS HOST`、`gpui-pictures corners RUNS HOST_DIR` 和 `gpui-pictures text RUNS HOST` 检查已保存的平台比较结果，不启动 Chrome。对于 AppKit 文本，`--draw-omissions` 会单独绘制诊断对照图，不写入证据记录。

运行 `cargo test --locked -p dui-check --example gpui-pictures` 可在无显示器的环境中检查比较逻辑。要实际对比图片，请构建 `draw-models` 并安装 Web 渲染器的依赖。如有需要，可用 `DUI_CHROME` 指定参考浏览器。Rust 负责准备模型、运行两个工具、比较 PNG 和合并单元格判定。`adapters/render-web` 中现有的 Node 入口仍负责请求 Chrome 绘制参考图片。默认的查看器和映射命令不会启动浏览器。

首次运行时请为 `--out` 选择空目录。再次运行时，工具会先核对 `.dui-gpui-pictures.json`，再替换旧图片。如果文件被修改，或旧结果没有清单，请改用其他目录。将 `--json` 和 `--verdicts` 保存在 `models/`、`dui/` 和 `chrome/` 之外，并避开任务清单的路径。可以使用 `--out results --json results/rows.json`。请为 `--json` 和 `--verdicts` 指定不同的文件。如果两个名称指向同一文件或没有匹配的图片，命令会在绘制前停止。

<!-- gpui-column:commands:start -->
```sh
# Build the tool that draws models without a window.
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target

# Compare every cell model with Chrome and record the verdicts.
cargo run --locked -q -p dui-check --example gpui-pictures -- --line-height 24 --verdicts

# Compare selected models again and keep the other verdicts.
cargo run --locked -q -p dui-check --example gpui-pictures -- --line-height 24 --verdicts --filter style.wrapShape

# Record what a platform host's pictures prove of the values Chrome cannot draw
# (a whole run in the host's own look; see compare-platform-pictures.mjs for each host).
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host gtk --proofs

# Replay the AppKit alignment and Core Animation copy controls at both sizes and scales.
npm run build:native-map
node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host appkit-values --metric-lengths

# Optional offscreen Apple and Android publication, from the repository root.
# Use the native map and draw-models built above, with JDK 21 and macOS 26.5.
# Reuse a configured DUI_ANDROID_HOST or provision layoutlib in scratch.
if [ -z "$DUI_ANDROID_HOST" ]; then
  export DUI_ANDROID_HOST="$(mktemp -d)"
  sh scripts/platforms/android-host/setup.sh "$DUI_ANDROID_HOST"
fi
export DUI_DRAW_FONTS="$(mktemp -d)"
cp "$DUI_ANDROID_HOST/fonts/Roboto-Regular.ttf" adapters/render-gpui/fonts/DroidSansFallback.ttf adapters/render-gpui/fonts/RobotoMono.ttf "$DUI_DRAW_FONTS/"
cargo build --locked -p dui-core --example expand_controls --target-dir target
# Omit --record to replay without writing the platform ledger.
cargo run --locked --quiet -p dui-check -- shape-controls --record

# Regenerate and validate the GPUI column and these documents.
npm run generate:column
npm run docs:column
npm run support:matrix
npm run check:column
npm run docs:column -- --check
npm run support:matrix -- --check

# Build the standalone fixture crate and validate the models and viewer metadata.
cargo build --locked --manifest-path adapters/render-gpui/Cargo.toml
cargo run --locked -p dui-check --example gpui-fixtures

# Optional native windows for logical bounds at 390x844.
cargo run --locked -p dui-check --example gpui-fixtures -- --layout

# Capture the smoke fixture manually.
node adapters/render-gpui/scripts/capture.mjs \
  --input adapters/render-gpui/fixtures/basic.json \
  --width 390 --height 844 \
  --out adapters/render-gpui/target/basic-390x844.png
```
<!-- gpui-column:commands:end -->

比较的图片是 `adapters/render-gpui/target/` 下的构建产物，不会提交。已提交的判定、check 命令和 column 条目是可重复的证明输入。

## shared layout 模式

自 shared-layout rollout（[layout](layout.md) §10）以来，viewer 使用 `dui-layout` 而不是自己的 Taffy tree 计算 geometry。文本用 GPUI 自己的 text system 测量，因此 measuring 和 painting 使用一致的字体。binary 在一次 canvas pass 中把每个 box 和 `textLines` fragment 绘制在精确的 shared-layout 坐标上——没有 re-layout、re-wrapping 或 re-alignment——并直接从 box tree 写入 `--bounds-out`。导出的 evidence 包含 resolved border/padding edge 和 node-relative text fragment，因此 proof probe 会从 renderer 实际绘制的同一 geometry 具体化。CSS-styled control 按 CSS box 绘制；native-looking chrome 仅限于没有 author box styling 且 `appearance` 不是 `none` 的 control。readiness line 报告 `layoutMode`（`shared` 或 `legacy`）以及 `glyphCoverage` object；后者统计固定 Hangul/CJK/emoji probe 以及所有 measured/painted run 中缺失的 `.notdef` glyph。`--layout-mode legacy` 为 before/after evidence 保留 rollout 前路径；当 shared layout 失败时，renderer 会输出 stderr warning 并 fallback 到该路径。与 legacy recorder 和 web oracle 一样，placeholder strip 不导出 geometry box。

此 rollout 中的 `dui-layout` 变更（additive、minimal）把 placeholder node 建模为 renderer 实际绘制的 canonical height-fixed single-line strip（`nowrap`、一个 12px line box 加上 4px vertical inset，总计 16px），因为 canonical strip 的内容使用 absolute positioning 且不会 wrap。

## 已知实现缺口

- GPUI 提供基于 Taffy 的 flexbox/grid 子集，但不是浏览器 CSS 引擎。源模型中的许多 CSS-like 值没有直接的 GPUI API，必须先由适配器精确实现。
- percentage border width 仍为 unsupported，因为 CSS Backgrounds 3 没有为 `<line-width>` 定义 percentage 基准，source model 也没有单独定义。
- `fontSize` 和 `color` glyph 单元仍未证明，因为确定性的 glyph-pixel sample 需要 shared font contract。line-height geometry 证明不能填补这一缺口。
- GPUI 以计入 CSS `zoom` 的布局像素度量网页表单文字，先计算基线，再应用查看器的缩放比例。[控件文字测试](../../adapters/render-gpui/tools/draw-models/src/tests/control_rows.rs)使用 15 px Arial 字体，将行高为 18.999 px 的多行文本框、行高为 16 px 的单行输入框和行高为 `normal` 的多行文本框中绘制的文字像素位置与行内文字进行比较。运行 `cargo test --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml web_controls_keep_the_baseline_of_the_unscaled_line` 可同时检查直接绘制和在地图中绘制的结果。此样例尚未验证其他字体和字形。运行 `cargo run --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --example control-rows -- NEW_DIRECTORY` 创建[本地网页项目](../../adapters/render-gpui/tools/draw-models/examples/control-rows.rs)，然后在该目录中运行 `dui map .`。
- 一般 paint-order transform、RTL writing direction、独立 per-edge border style、dotted/dashed/double/groove/ridge/inset/outset border、table display、fixed/sticky positioning、backdrop blur、点阵背景、box-shadow parsing、letter spacing、独立 line spacing、optical font sizing、isolation、interaction condition 和 motion playback 尚未证明。
- logical margin 和 padding 目前只在 LTR fixture 方向中证明。RTL 正确性在单独实现并证明之前仍为 unsupported。
- 除非单个单元条目另有说明，grid track list、`minmax`、intrinsic sizing keyword、大多数 keyword 值、token inheritance/unresolved 行为、依赖状态的 `when` 条件、role、layer 和 motion 仍为 unsupported。
