English | [简体中文](../zh-CN/render-windows.md) | [한국어](../ko/render-windows.md)

# Windows render adapters: WinUI 3 and WPF

`adapters/render-windows` is the dui 0.4 G3 adapter for the two Windows platforms `windows-winui` and `windows-wpf`. It reads a schema-v1 source model and projects it toward the platform's official UI framework. It does not extract a model from Windows source code.

## Status

This change was written and compile-checked on macOS (`Darwin 25.5.0`, arm64). A macOS host cannot run either official renderer, so no cell has official-renderer pixel proof. Both column files therefore mark all **1,382** cells `unsupported` with reason `no-official-renderer-proof`. No cell is claimed as supported.

Per group, for each of `windows-winui` and `windows-wpf`:

| Group | Supported | Unsupported |
|---|---:|---:|
| style | 0 | 1,357 |
| when | 0 | 5 |
| node | 0 | 1 |
| role | 0 | 9 |
| motion | 0 | 10 |
| **Total** | **0** | **1,382** |

The intended proof environment recorded in the columns is Windows 11, the .NET 10.0 SDK/runtime, scale factor 1.0 and font scale 1.0; WinUI proof also requires Windows App SDK 2.7.0. That environment was **not** available here and no pixel capture was produced.

## Layout

| Path | Purpose |
|---|---|
| `src/Dui.RenderWindows.Core` | Portable model reader, style resolver, expression subset, layout projection and motion projection |
| `src/Dui.RenderWindows.Wpf` | WPF visual-tree projection and WPF text measurement |
| `src/Dui.RenderWindows.Wpf.Capture` | WPF `RenderTargetBitmap` capture command for a real Windows machine |
| `src/Dui.RenderWindows.WinUI` | WinUI 3 visual-tree projection and WinUI text measurement |
| `src/Dui.RenderWindows.WinUI.Capture` | WinUI `RenderTargetBitmap` capture command for a real Windows machine |
| `fixtures/` | Schema-v1 renderer fixtures |
| `tools/` | Cell derivation, column generation, platform validation and fixture generation |
| `tools/model-validator` | Small out-of-workspace Rust validator that checks fixtures through `dui-core` |

The core layout projection covers the model direction, flex-like ordering and growth, basic grid tracks and placement, block/inline/table approximations, writing-direction-dependent padding and margins, size limits, positioned boxes, tokens, inheritance, conditions, unresolved placeholders, roles, layers and transform data. It is implementation groundwork, not proof of support. Platform-specific gaps remain, including exact browser-compatible flex/grid behavior, rich per-edge border styles, box-shadow lists, backdrop blur, precise text shaping, optical font sizing, scroll behavior, platform-native motion playback and pixel assertions.

## Layout path

The renderers no longer use adapter-computed child frames for normal flow. WinUI maps flow to `StackPanel` with `Orientation` and `Spacing`, `Grid` row/column definitions, `VariableSizedWrapGrid` for wrapping, `RelativePanel` for overlays, and `FrameworkElement` margin/size/alignment APIs. WPF maps flow to `StackPanel`, `Grid`, `WrapPanel`, and framework margin/size/alignment APIs. `Canvas` is reserved for explicit `absolute`/`fixed` positioned nodes, where absolute placement is the model meaning. Gaps in WPF are fed through native margin APIs because WPF panels do not expose a general spacing property; exact distribution, grow/shrink and several grid track forms remain unproven and unsupported.

## Commands

The platform data check derives the full cell list again from `schemas/source-model.v1.schema.json` and `crates/dui-core/src/source_model/validate.rs`, validates both columns against `rules/render/schema.json`, validates every fixture against the source-model schema, and validates every fixture with `dui-core`:

```sh
node adapters/render-windows/tools/check.mts
```

Regenerate deterministic fixtures and columns when the schema or acceptance table changes:

```sh
node adapters/render-windows/tools/write-fixtures.mts
node adapters/render-windows/tools/write-columns.mts
node adapters/render-windows/tools/check.mts
```

Build all .NET projects. On a non-Windows machine this is compile coverage only:

```sh
dotnet build adapters/render-windows/Dui.RenderWindows.slnx
```

Run the portable core smoke test:

```sh
dotnet run --project adapters/render-windows/tests/Dui.RenderWindows.Core.Tests/Dui.RenderWindows.Core.Tests.csproj -- adapters/render-windows/fixtures/*.fixture.json
```

On a real Windows machine, the capture commands are the starting point for official proof. They are explicit opt-in verification tools, not part of the default dui render path:

```sh
dotnet run --project adapters/render-windows/src/Dui.RenderWindows.Wpf.Capture/Dui.RenderWindows.Wpf.Capture.csproj -- adapters/render-windows/fixtures/paint.fixture.json paint-wpf.png 390 844 1
dotnet run --project adapters/render-windows/src/Dui.RenderWindows.WinUI.Capture/Dui.RenderWindows.WinUI.Capture.csproj -- adapters/render-windows/fixtures/paint.fixture.json paint-winui.png 390 844 1
```

A cell may move to `supported` only after its fixture renders in the relevant official renderer at 390×844 and 1440×920 and an automated geometry/colour assertion passes. RGB channels may differ by at most 2; geometry must be exact at the capture scale. The column entry must then name the mapping, fixture and exact check command.
