> 仅用于可选参考验证。默认查看器使用 GPUI。参见[运行约定](roadmap.md)。

# iOS 渲染适配器

iOS 渲染适配器是 source model schema v1 的显式像素验证适配器。它不属于默认的 `dui map` 或 `dui open` 路径。它构建一个小型 SwiftUI 宿主，在 iPhone Simulator 上通过 UIKit/Core Graphics 渲染 fixture，用 `xcrun simctl io screenshot` 捕获官方平台输出，并评估像素断言。

## 结构

适配器位于 `adapters/render-ios/`：

- `app/` — SwiftUI/UIKit 宿主。它解码版本化 source model，计算条件和继承样式，布局并绘制盒子，并在 Simulator 容器内提供基于文件的 fixture 播放。
- `tools/generate_fixtures.py` — 派生单元格列表并写入 schema-valid source-model fixture 和确定性断言。
- `tools/check.py` — 所有 fixture 的广泛探索性捕获 harness。
- `tools/prove.py` — 对标记为 `supported` 的单元格进行严格、可重复的证明。
- `tools/test_secondary_alignment.py` — 在 shared `dui-layout` 与原生 SwiftUI 两条路径上验证全部 21 个受支持的二级对齐值，并对 `baseline`、未知关键字与 `unresolved` 标记运行负向测试的模拟器集成测试。
- `tools/generate_rules.py` 和 `tools/validate_rules.py` — 生成并检查平台 column。
- `proof-report.json` — 已提交的小型 proof report，包含 pass/fail 结果和 PNG SHA-256 digest。大 PNG 保留在被忽略的 build output 中。
- `validator/` — Rust validation/derivation helper，将语义验证委托给 `dui-core`。

渲染器只读取版本化 model，不包含 extractor 或 business logic。

## 覆盖范围与当前状态

`rules/render/ios.json` 中的矩阵当前包含 **1,614** 个 schema-v1 单元格。当前真值表刻意保持保守：

- **24** 个单元格因通过 locked strict proof 而为 `supported`（`style.width=length:px`、`style.height=length:px`、`style.background=color`，以及 21 个二级对齐单元格：`justifyItems` 的 `start`/`center`/`end`/`stretch`、`justifySelf` 的 `auto`/`start`/`center`/`end`/`stretch`、`alignSelf` 的 `auto`/`start`/`center`/`end`/`stretch`，以及 `alignContent` 的 `start`/`center`/`end`/`stretch`/`spaceBetween`/`spaceAround`/`spaceEvenly`）。
- **1,590** 个单元格为 `unsupported`。
- unsupported reason 明确为 1,153 个 `not-implemented`、248 个 `partial`、94 个 `placeholder-only`、91 个 `assertion-failed` 和 4 个 `platform-lacks`（`justifyItems`、`justifySelf`、`alignSelf`、`alignContent` 的行内/交叉轴/行级 `baseline` 对齐）。

部分支持不是支持。因此 approximate、lossy 以及探索性失败的单元格在 `rules/render/ios.json` 中均为 `unsupported`。

## Layout path

显式 expanded-model capture harness 有两种模式。没有 `layoutTree` 的 job 保留 legacy native-layout path：适配器将 schema 单位解析为数字，然后把这些数字传给 SwiftUI `.frame`、`.padding`、`HStack`/`VStack` spacing 与 alignment、`Grid`、`.offset` 和 `.zIndex`（以及用于换行、弹性伸缩、`alignSelf` 和 `alignContent` 的 `DuiFlexLayout`）。3 个原生几何/颜色 proof 单元格使用 `.frame(width:)`、`.frame(height:)`、`.background(Color)` 以及用于 absolute fixture 放置的 `.offset`。广泛的探索性渲染也使用这些原生 primitive；不受支持的对齐关键字（`baseline` 和未知关键字）、不适用的原生容器以及 `unresolved` 声明会发出显式 `RenderIssue` 诊断和橙色回退轮廓，而不是静默近似。

带有 `layoutTree` 的 job 使用 shared-layout verification path。`dui layout-boxes` 在 simulator 外计算该 tree（由 Taffy 处理包含 21 个受支持的 `justifyItems`、`justifySelf`、`alignSelf`、`alignContent` 值在内的 flex/grid 几何，并在需要文本测量时使用 `adapters/render-macos/.build/debug/dui-coretext-measurer` 作为 JSON-lines measurer）。21 个二级对齐 proof 单元格运行在该路径上，使 `IOSSharedLayoutView` 直接绘制预计算盒子而不重新布局，同时将 `baseline`、未知关键字和 `unresolved` 值明确诊断为 `unrenderable` / `unresolved` 问题。iOS host 编译与 macOS verification renderer 相同的 Apple `CoreTextMeasure.swift` 实现和相同 shared-layout schema 类型，而不是 fork 成 UIKit copy。它在给定坐标绘制每个给定 box 和每个 `textLines` fragment；不会对 CSS box 或 text fragment 重新 layout、重新 wrap 或重新 align。CSS-styled control 作为 CSS box 绘制。只有被证明未设置样式且为 `appearance: auto`（或平台原生 appearance keyword）的 control 才使用原生 UIKit chrome。这仍然是显式 simulator verification，绝不属于默认 `dui map` 或 `dui open` 路径。

iOS 和 macOS 共享 Core Text font resolution 与 fallback，但没有完全相同的 font environment：simulator 使用 UIKit system font，而 macOS 使用 AppKit system font，并且平台字体版本可能不同。因此该共享实现不声明跨平台像素相等。glyph probe 会在 PR evidence 中把 iOS measurement 与 macOS measurer output 并列记录，而不是隐藏这个差异。

`python3 adapters/render-ios/tools/test_glyph_coverage.py` 是 simulator glyph-coverage proof。它用故意缺失的第一个 family 测量并绘制 `한국어 中文 😀`，要求两个操作都为零 missing glyph，并要求可见的非背景 glyph 像素。

`python3 adapters/render-ios/tools/test_secondary_alignment.py` 在 shared `dui-layout` 和原生 SwiftUI 两条路径上验证全部 21 个受支持的二级对齐值、`place-items: center` 网格卡片居中模式，以及 12 个负向用例（`baseline`、未知关键字和 `unresolved` 声明）。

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
