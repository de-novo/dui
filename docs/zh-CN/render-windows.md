English | [简体中文](../zh-CN/render-windows.md) | [한국어](../ko/render-windows.md)

# Windows 渲染适配器：WinUI 3 和 WPF

`adapters/render-windows` 是两个 Windows 平台 `windows-winui` 与 `windows-wpf` 的 dui 0.4 G3 适配器。它读取 schema v1 源模型，并把它投影到平台的官方 UI 框架。它不从 Windows 源代码提取模型。

## 状态

本变更在 macOS（`Darwin 25.5.0`，arm64）上编写并通过编译检查。macOS 主机不能运行两个官方渲染器，因此没有任何单元具有官方渲染器像素证明。所以两个列文件把全部 **1,382** 个单元标记为 `unsupported`，原因是 `no-official-renderer-proof`。没有任何单元被声明为 supported。

`windows-winui` 和 `windows-wpf` 各自的分组数量：

| 分组 | 支持 | 不支持 |
|---|---:|---:|
| style | 0 | 1,357 |
| when | 0 | 5 |
| node | 0 | 1 |
| role | 0 | 9 |
| motion | 0 | 10 |
| **合计** | **0** | **1,382** |

列中记录的目标证明环境是 Windows 11、.NET 10.0 SDK/运行时、缩放因子 1.0、字体缩放 1.0；WinUI 证明还需要 Windows App SDK 2.7.0。此环境中断**不可用**，也没有生成像素捕获。

## 结构

| 路径 | 用途 |
|---|---|
| `src/Dui.RenderWindows.Core` | 可移植模型读取器、样式解析、表达式子集、布局投影和 motion 投影 |
| `src/Dui.RenderWindows.Wpf` | WPF visual-tree 投影和 WPF 文本测量 |
| `src/Dui.RenderWindows.Wpf.Capture` | 真实 Windows 机器使用的 WPF `RenderTargetBitmap` 捕获命令 |
| `src/Dui.RenderWindows.WinUI` | WinUI 3 visual-tree 投影和 WinUI 文本测量 |
| `src/Dui.RenderWindows.WinUI.Capture` | 真实 Windows 机器使用的 WinUI `RenderTargetBitmap` 捕获命令 |
| `fixtures/` | schema v1 渲染器夹具 |
| `tools/` | 单元推导、列生成、平台验证和夹具生成 |
| `tools/model-validator` | 通过 `dui-core` 检查夹具的小型独立 workspace Rust 验证器 |

核心布局投影处理模型 direction、类似 flex 的排序和 growth、基本 grid 轨道与放置、block/inline/table 近似、依赖书写方向的 padding 与 margin、尺寸限制、定位框、token、inheritance、condition、unresolved placeholder、role、layer 和 transform 数据。它是实现基础，不是支持证明。仍留有平台差异，包括精确的浏览器兼容 flex/grid 行为、逐边框线样式、box-shadow 列表、backdrop blur、精确文本整形、光学字体大小、滚动行为、平台原生 motion 播放和像素断言。

## 命令

平台数据检查会从 `schemas/source-model.v1.schema.json` 和 `crates/dui-core/src/source_model/validate.rs` 再次推导完整单元列表，根据 `rules/render/schema.json` 验证两个列文件，并根据源模型 schema 与 `dui-core` 验证所有夹具：

```sh
node adapters/render-windows/tools/check.mts
```

当 schema 或 acceptance table 变化时，重新生成确定性夹具和列：

```sh
node adapters/render-windows/tools/write-fixtures.mts
node adapters/render-windows/tools/write-columns.mts
node adapters/render-windows/tools/check.mts
```

构建所有 .NET 项目。在非 Windows 机器上这只是编译覆盖：

```sh
dotnet build adapters/render-windows/Dui.RenderWindows.slnx
```

运行可移植核心冒烟测试：

```sh
dotnet run --project adapters/render-windows/tests/Dui.RenderWindows.Core.Tests/Dui.RenderWindows.Core.Tests.csproj -- adapters/render-windows/fixtures/*.fixture.json
```

在真实 Windows 机器上，捕获命令是官方证明的起点。它们是显式 opt-in 验证工具，不属于默认 dui 渲染路径：

```sh
dotnet run --project adapters/render-windows/src/Dui.RenderWindows.Wpf.Capture/Dui.RenderWindows.Wpf.Capture.csproj -- adapters/render-windows/fixtures/paint.fixture.json paint-wpf.png 390 844 1
dotnet run --project adapters/render-windows/src/Dui.RenderWindows.WinUI.Capture/Dui.RenderWindows.WinUI.Capture.csproj -- adapters/render-windows/fixtures/paint.fixture.json paint-winui.png 390 844 1
```

只有在相应官方渲染器中以 390×844 和 1440×920 绘制夹具，并且自动化几何/颜色断言通过后，单元才能改为 `supported`。RGB 通道差最多为 2；几何在捕获比例下必须精确。届时列条目必须写明 mapping、fixture 和精确的 check 命令。
