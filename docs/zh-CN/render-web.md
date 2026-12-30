[English](../en/render-web.md) | 简体中文 | [한국어](../ko/render-web.md)

> ⚠️ 本译文可能已过时，请以[英文原文](../en/render-web.md)为准。

> 仅用于可选参考验证。默认查看器使用 GPUI。参见[运行约定](roadmap.md)。

# Web 单元与参考页面

`adapters/render-web` 保存 `web` 平台列的单元。每个单元都有一个模型和一个用 HTML 与 CSS 编写的参考页面。dui 绘制模型，Chrome 绘制参考页面，然后比较两张图片。

## 渲染器

此平台列的官方渲染器是 Google Chrome。生成器会在 `rules/render/web.json` 中记录准确的 Chrome 版本和机器环境。Chrome 以无头方式在设备缩放因子 1 的 390×844 和 1440×920 视口中绘制参考页面。

## 证明方式

每个生成的夹具都通过 Rust crate `adapters/render-web/model-validator` 接受 `dui-core` 验证。参考页面只用 CSS 编写，不从 dui 的渲染器取用任何内容。条件、role、layer、motion、token、继承、unresolved placeholder、长度单位、网格轨道和 transform 夹具会添加该单元所需的交互或环境输入。

`rules/render/web.json` 的判定来自 `gpui-pictures cells`。它在两种尺寸下，将 dui 自身绘制的单元与 Chrome 绘制的同一参考页面比较。最多允许 8 个像素的颜色通道差异超过 24。该值必须可见：去掉它后，参考图片和 dui 绘制的图片都必须与原参考图片相差超过这一限度。dui 也不得报告有未绘制的值。该检查还会绘制六张故意出错的图片，只要有一张未被发现就会失败。[`picture-check.json`](../../adapters/render-web/model-validator/picture-check.json) 列出未通过的单元：

- `failing`：148 个单元不受支持（`picture-check-failed`），每组都有原因和 issue。其中任何一个通过时，检查会失败。
- `cannotShow`：`role.list` 和 `role.routeOutlet` 这两个单元按定义不会改变任何像素。它们受支持，原因写在各自的行中。每个单元都指定了一个测试；测试消失或单元确实改变图片时，检查会失败。

因此 8,719 个单元中有 5,583 个受支持。

仅有 PNG 文件不是证明。`gpui-pictures cells` 命令才是证明入口，并逐单元记录在 `rules/render/web.json` 中。

## 命令

```sh
npm --prefix adapters/render-web run generate
npm --prefix adapters/render-web run check:fixtures
```

写入判定的比较从仓库根目录运行。用 `DUI_CHROME` 指定浏览器。

```sh
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells
cargo run --locked --release -q -p dui-check --example gpui-pictures -- cells --cell style.width=length:px
```

`generate` 从 `schemas/source-model.v1.schema.json` 和 `dui-core` 接受的值推导完整单元列表，在 `adapters/render-web/fixtures` 下写入夹具，并重新生成 `rules/render/web.json`。如果已提交的 `web.json` 中有单元不再被推导出来，它会在写入任何内容之前失败，除非调用用 `--drop <cell>` 指明该单元。`check:fixtures` 会重新生成它们，若与已提交的文件不同则失败。已有独立文件的单元仍把模型放在 `fixtures/cells`、把截图规格放在 `fixtures/specs`。其他所有单元都是 `fixtures/cell-sets` 中其属性族单元集的条目（例如 `style.border*` 单元在 `style.border.json` 中），列中的行以 `<单元集文件>#<单元>` 指向它。若一个单元同时以两种形式存储，生成器会失败。Chrome 会按页面位置对 3D 旋转的盒子做略有不同的光栅化，因此规格中设置了 `capture.stagesInTurn` 的单元会依次在目标的位置截取参考和基线，再比较这些像素。

Rust crate `model-validator` 推导单元、确定列的顺序并存储夹具。每个单元的模型和截图规格由 TypeScript 场景（`dist/generate.js`）提供。共用场景无法显示的值，其场景用 Rust 写在 [`shown/scenes.rs`](../../adapters/render-web/model-validator/src/shown/scenes.rs) 中。这些场景在被测值之下放有另一个值，因此去掉被测值后图片会改变。没有 Chrome 图片能够证明的单元连同原因列在 [`unproven-cells.json`](../../adapters/render-web/model-validator/unproven-cells.json) 中；新的此类单元也写在这里。其中一些还记录了 Chrome 无法解析的 CSS 声明。`cargo run --locked -p dui-check --example gpui-pictures -- unparsed` 会再次询问 Chrome；只要有一条能够解析就会失败，因为该单元此时可以得到证明。`keywords`、`probe` 和 `validate` 命令供其他工具使用：`keywords` 输出每个属性的单词，`probe` 说明属性接受哪些值。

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

unresolved 值绘制成带标签的 placeholder。它们作为 placeholder 得到证明，而不是算作原生属性支持。

图像适配/声明宽高比和命中测试仍在设计笔记记录的 maintainer 决策之外，因此不在 单元列表中。
