[English](../en/render-web.md) | 简体中文 | [한국어](../ko/render-web.md)

> ⚠️ 本译文可能已过时，请以[英文原文](../en/render-web.md)为准。

> 仅用于可选参考验证。默认查看器使用 GPUI。参见[运行约定](roadmap.md)。

# Web 渲染适配器

`adapters/render-web` 在 `web` 平台上将 schema v1 源模型绘制为 DOM 和 CSS。

当模型没有已证明的父级颜色时，`color: inherit` 会保留为真实的 CSS 继承声明。因此被渲染的子元素使用父元素实际采用的回退颜色，而不是链接或按钮颜色等 UA 覆盖；由于缺失的父级声明仍然未知，子元素仍标记为 unresolved。已证明的文档 `color` 声明会初始化这条继承链。

## 渲染器

此平台列的官方渲染器是 Google Chrome。检查装置会在 `rules/render/web.json` 中记录准确的 Chrome 版本和机器环境。夹具在设备缩放因子 1 的无头 390×844 和 1440×920 视口中捕获。这里使用 Chrome 是因为它是 Web 平台渲染器；此路径与 #502 比较路径分离。

每次渲染在导航前都会通过 Chrome DevTools Protocol 固定 `prefers-color-scheme`。模拟值依次取调用方显式给出的 `colorScheme`、扩展证明的文档色彩方案，以及文档色彩方案无法证明时渲染器记录的同一个可见 light 回退。因此渲染不会跟随宿主机 OS 外观。几何比较按其 Chrome 参考记录的色彩方案渲染；如果既有参考没有序列化该输入，测量装置会说明已知的参考捕获默认值（light）。绘制成渲染器 placeholder（`.dui-placeholder`）的盒子会带着 placeholder 原因记为 background-not-comparable，而不是背景不匹配。

## 证明方式

每个生成的夹具都通过 Rust crate `adapters/render-web/model-validator` 接受 `dui-core` 验证。随后 `src/browser/`（由 `src/join-browser.ts` 合并为一个页面脚本 `dist/browser.js`）中的 DOM 渲染器在 Chrome 中绘制模型。装置在每个视口通过 Chrome DevTools Protocol 捕获 PNG，并把适配器输出与独立的静态 HTML 参考区域比较。颜色比较允许 RGB 通道最大差异为 2；几何在捕获比例下精确比较。条件、role、layer、motion、token、继承、unresolved placeholder、长度单位、网格轨道和 transform 夹具会添加该单元所需的交互或环境输入。

`rules/render/web.json` 的判定来自另一项检查。`gpui-pictures cells` 在两种尺寸下，将 dui 自身绘制的单元与 Chrome 绘制的同一参考页面比较。最多允许 8 个像素的颜色通道差异超过 24。去掉该值后参考图片必须改变，dui 也不得报告有未绘制的值。该检查还会绘制六张故意出错的图片，只要有一张未被发现就会失败。[`picture-check.json`](../../adapters/render-web/model-validator/picture-check.json) 列出未通过的单元：

- `failing`：194 个单元不受支持（`picture-check-failed`），每组都有原因和 issue。其中任何一个通过时，检查会失败。
- `equalityOnly`：764 个单元仅验证相同（equality only）。dui 的图片与 Chrome 的相同，但场景未显示该值的效果。它们以 `unverified` 和原因 `equality-only` 存储。这不表示功能减少；它们不计为受支持，也不满足发布门槛。其中任何一个显示出效果时，检查会失败。
- `provenByTest`：在只有此类单元的属性和角色中，有 25 个由指定名称的测试在其限度内证明效果。另外六个没有证明，属于未验证：`gridRowSpan`、`fontFeatures`、`fontVariationAxes`、`strokeDashOffset`、`strokeMiterlimit` 和 `role.list`。

因此 8,941 个单元中有 4,974 个受支持。DOM 渲染器的检查会与新检查一起运行，直到该渲染器被移除（[#2903](https://github.com/de-novo/dui/issues/2903)）。它不写入判定。

仅有 PNG 文件不是证明。`gpui-pictures cells` 命令才是证明入口，并逐单元记录在 `rules/render/web.json` 中。

## 命令

```sh
npm --prefix adapters/render-web run generate
npm --prefix adapters/render-web run check:fixtures
npm --prefix adapters/render-web run check
npm --prefix adapters/render-web run check:cell -- style.width=length:px
```

写入判定的比较从仓库根目录运行。用 `DUI_CHROME` 指定浏览器。

```sh
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells --cell style.width=length:px
```

`generate` 从 `schemas/source-model.v1.schema.json` 和 `dui-core` 接受的值推导完整单元列表，在 `adapters/render-web/fixtures` 下写入夹具，并重新生成 `rules/render/web.json`。如果已提交的 `web.json` 中有单元不再被推导出来，它会在写入任何内容之前失败，除非调用用 `--drop <cell>` 指明该单元。`check` 验证所有夹具，根据 `rules/render/schema.json` 验证列文件，确认每个单元恰好出现一次，在 Chrome 中渲染受支持单元，并评估其像素断言。已有独立文件的单元仍把模型放在 `fixtures/cells`、把截图规格放在 `fixtures/specs`。其他所有单元都是 `fixtures/cell-sets` 中其属性族单元集的条目（例如 `style.border*` 单元在 `style.border.json` 中），列中的行以 `<单元集文件>#<单元>` 指向它。若一个单元同时以两种形式存储，或某个已存储的夹具没有列行指向它，`check` 失败。Chrome 会按页面位置对 3D 旋转的盒子做略有不同的光栅化，因此规格中设置了 `capture.stagesInTurn` 的单元会依次在目标的位置截取参考和基线，再比较这些像素。

Rust crate `model-validator` 推导单元、确定列的顺序并存储夹具。每个单元的模型和截图规格由 TypeScript 场景（`dist/generate.js`）提供。没有 Chrome 图片能够证明的单元连同原因列在 [`unproven-cells.json`](../../adapters/render-web/model-validator/unproven-cells.json) 中；新的此类单元也写在这里。其中一些还记录了 Chrome 无法解析的 CSS 声明。`cargo run --locked -p dui-check --example gpui-pictures -- unparsed` 会再次询问 Chrome；只要有一条能够解析就会失败，因为该单元此时可以得到证明。`keywords`、`probe` 和 `validate` 命令供其他工具使用：`keywords` 输出每个属性的单词，`probe` 说明属性接受哪些值。

该 crate 有意位于根 Cargo workspace 之外，并有自己的 lock 文件。TypeScript 包也有自己的 lock 文件；依赖版本是精确版本，并表示在 `dependency-catalog.json` 中。

## 继承结构化值

`filter`、`transform`、`fillLayers`、`maskLayers`、`gridAutoRows`、`gridAutoColumns`、`gridTemplateRows` 和 `gridTemplateColumns` 的 `inherit` 单元在父元素上指定非空列表。子元素仅声明一次待测属性。Chrome 参考图将父元素的字面值直接指定给子元素。基线图仅移除子元素的这条声明。

[离线比较工具](../../tools/check/examples/gpui-pictures/cells/inherit.rs) 用 dui 以 390×844 和 1440×920 将单元绘制三次：使用 `inherit`、直接指定字面值、去掉该声明。继承与直接赋值的图片必须完全相同。Chrome 绘制该单元的参考页面和基线页面。在两边，去掉声明后至少 256 个像素的某个 RGB 通道差值必须大于 2。无论有无该值，dui 与 Chrome 在相同坐标处的各个 RGBA 通道差值都不得超过 2。dui 报告有未绘制的值时，比较失败。结果表列出最大的通道差值。

用 `DUI_CHROME` 指定 Chrome 版本，从仓库根目录执行以下命令。

```sh
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target --bin draw-models
cargo run --locked --release -p dui-check --example gpui-pictures -- inherit \
  --tool adapters/render-gpui/target/debug/draw-models
```

## 范围说明

在 Web 没有单一原生 API 的地方，适配器自行实现平台语义：中立 flex/grid 映射、点图案、五部分阴影字段、使用夹具字体缩放的 `sp` 长度、有序 transform 操作、`lineSpacing`、layer 顺序、role、条件声明以及 motion 触发器/easing。unresolved 值绘制成带标签的 placeholder。它们作为 placeholder 得到证明，而不是算作原生属性支持。

在捕获之前（`render-model`、其 geometry 盒子以及 `check`），render-web 通过 Web Animations（`document.getAnimations()`，对每个 `CSSTransition` 和 `CSSAnimation` 调用 `finish()`）把样式表中的 CSS transition 和有限 CSS animation 推进到结束状态，因此捕获显示 Chrome 参考和模型所描述的稳定页面，相同模型得到相同测量（[#942](https://github.com/de-novo/dui/issues/942)）。样式表文本从不改写。样式表保持暂停的 animation 保持原位。无限 CSS animation 没有结束状态：它被固定在开始时间，并在 `render-model` 输出及其 geometry 盒子（`styleAnimation`）上带原因报告为 unresolved。dui 自己的 motion 记录是由夹具控制时间的普通 Web Animations，不会被改动。

图像适配/声明宽高比和命中测试仍在设计笔记记录的 maintainer 决策之外，因此不在 单元列表中。
