# iOS 渲染适配器

iOS 渲染适配器是 source model schema v1 的平台像素验证适配器。它不属于默认的 `dui map` 或 `dui open` 路径。只有显式调用 iOS 渲染检查时才会运行：构建一个小型 SwiftUI 宿主，在 iPhone Simulator 上通过 UIKit/Core Graphics 渲染每个 fixture，用 `xcrun simctl io screenshot` 捕获官方平台输出，并检查像素断言。

## 结构

适配器位于 `adapters/render-ios/`：

- `app/` — SwiftUI/UIKit 宿主。它解码版本化 source model，计算条件和继承样式，布局盒子并绘制；在 Simulator 容器内提供基于文件的 fixture 播放。
- `tools/generate_fixtures.py` — 从已检入 schema 和 validator 行为推导完整单元格列表，并为每个单元格生成 schema 有效的 source-model JSON fixture 和确定性像素断言。
- `tools/check.py` — 用平台 Swift 编译器构建应用，启动或复用 iPhone Simulator，安装应用，渲染所有 fixture，为每个单元格捕获 PNG，并评估断言。
- `tools/png.py` — 断言使用的无依赖 PNG 解码器。
- `fixtures/` — 生成的 schema-v1 fixture 模型和 `manifest.json`。
- `validator/` — 一个把语义验证委托给 `dui-core` 的小型 Rust 验证/推导工具。

渲染器只读取版本化模型，不包含提取器或业务逻辑。不支持或有损耗的行为记录在 `rules/render/ios.json` 中，测试工具不会隐藏它们。

## 单元格覆盖

生成矩阵覆盖推导出的全部 1,382 个单元格：95 个 schema-v1 style property 的所有接受值、包括 `sp` 在内的所有 length unit、条件形式、layer 节点、所有 element role、motion trigger 和 motion easing 值。没有像素证明的单元格不计为 supported。平台真值表根据实际断言结果生成到 `rules/render/ios.json`。

## 本地运行

在装有 Xcode 和 iOS Simulator runtime 的 macOS 上，从仓库根目录运行：

```sh
python3 adapters/render-ios/tools/generate_fixtures.py
python3 adapters/render-ios/tools/check.py --output adapters/render-ios/build/captures
```

可以用 `DUI_RENDER_IOS_UDID` 指定已有的可启动 Simulator。未指定时，检查会复用仓库的 reference device，或创建临时 iPhone 17 Pro device。构建和捕获输出保留在 `adapters/render-ios/build/` 或所选输出目录中。

## 证据和规则数据

每个单元格都有生成的 schema-v1 fixture。每个已执行单元格也都有真实 Simulator screenshot 和机器评估的断言输出。`rules/render/ios.json` 符合 `rules/render/schema.json`，并把每条记录连接到 schema-v1 field path、read/draw/loss 行为、capability 要求和静态 fallback，以及 evidence 状态。

已知渲染器限制必须保留在这些数据中。特别是，原生 iOS 没有直接的 DOM、CSS grid、CSS table 或 CSS box-shadow primitive；除非像素证据证明完全支持，否则这些行是 `approximate`、`lossy`、`not-implemented` 或 `unrenderable`。v1 的增量决定保持不变：不为缺失的 `boxSizing` 和 `writingDirection` 发明默认值，不重载 `direction`，`fontFamily` 仍为文本，`lineSpacing` 与 `lineHeight` 分离，两种 shadow 形式都保留在 schema v1 中并记录优先级。

## CI

`.github/workflows/render-ios.yml` 在 `adapters/render-ios/`、`rules/render/` 或 workflow 发生变化时，在 `macos-26` 上运行相同检查。它上传捕获目录和 `results.json` 作为证据。该 workflow 只用于验证，不执行合并或发布。
