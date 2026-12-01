# iOS 渲染适配器

iOS 渲染适配器是 source model schema v1 的显式像素验证适配器。它不属于默认的 `dui map` 或 `dui open` 路径。它构建一个小型 SwiftUI 宿主，在 iPhone Simulator 上通过 UIKit/Core Graphics 渲染 fixture，用 `xcrun simctl io screenshot` 捕获官方平台输出，并评估像素断言。

## 结构

适配器位于 `adapters/render-ios/`：

- `app/` — SwiftUI/UIKit 宿主。它解码版本化 source model，计算条件和继承样式，布局并绘制盒子，并在 Simulator 容器内提供基于文件的 fixture 播放。
- `tools/generate_fixtures.py` — 派生单元格列表并写入 schema-valid source-model fixture 和确定性断言。
- `tools/check.py` — 所有 fixture 的广泛探索性捕获 harness。
- `tools/prove.py` — 对标记为 `supported` 的单元格进行严格、可重复的证明。
- `tools/generate_rules.py` 和 `tools/validate_rules.py` — 生成并检查平台 column。
- `proof-report.json` — 已提交的小型 proof report，包含 pass/fail 结果和 PNG SHA-256 digest。大 PNG 保留在被忽略的 build output 中。
- `validator/` — Rust validation/derivation helper，将语义验证委托给 `dui-core`。

渲染器只读取版本化 model，不包含 extractor 或 business logic。

## 覆盖范围与当前状态

矩阵包含与 `rules/render/web.json` 相同顺序的全部 1,382 个共享 schema-v1 单元格。当前真值表刻意保持保守：

- 3 个单元格因通过 locked strict proof 而为 `supported`。
- 1,379 个单元格为 `unsupported`。
- unsupported reason 明确为 950 个 `not-implemented`、248 个 `partial`、91 个 `assertion-failed` 和 90 个 `placeholder-only`。

部分支持不是支持。因此 approximate、lossy 以及探索性失败的单元格在 `rules/render/ios.json` 中均为 `unsupported`。

## Layout path

几何由原生 SwiftUI layout API 生成。适配器将 schema 单位解析为数字，然后把这些数字传给 SwiftUI `.frame`、`.padding`、`HStack`/`VStack` spacing 与 alignment、`Grid`、`.offset`、`.position` 和 `.zIndex`。当前 3 个 supported proof 单元格使用 `.frame(width:)`、`.frame(height:)`、`.background(Color)` 以及用于 absolute fixture 放置的 `.position`。supported 单元格没有 custom adapter layout 例外。广泛的探索性渲染也使用这些原生 primitive；没有已验证原生映射的 property 保持 `unsupported`。

## locked proof metric

supported 单元格必须在真实 iPhone Simulator 上同时通过两个 logical viewport 输入：390×844 和 1440×920。proof assertion 使用 exact interior rectangle geometry、immediate exterior absence probe，以及最大为 2 的 RGB channel tolerance。捕获是 device scale factor 3 下 1206×2622 像素的官方 Simulator 截图。每个 supported 单元格都有以下可重复命令：

```sh
python3 adapters/render-ios/tools/prove.py --cell <cell-id>
```

运行当前全部 supported proof 单元格：

```sh
python3 adapters/render-ios/tools/prove.py
```

仍可重新运行更广泛的探索性矩阵：

```sh
python3 adapters/render-ios/tools/generate_fixtures.py
python3 adapters/render-ios/tools/check.py --output adapters/render-ios/build/captures
```

`DUI_RENDER_IOS_UDID` 可以指定现有 bootable Simulator。build output 位于 `adapters/render-ios/build/` 并被忽略。

## CI proposal

此更改不提交 workflow。未来的 CI job 可以在 macOS runner 上运行 fixture validation、`tools/prove.py` 和 broad capture matrix，然后上传 PNG evidence artifact。该 proposal 写在 PR 中，而不是添加到 `.github/`。
