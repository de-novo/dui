> 仅用于可选参考验证。默认查看器使用 GPUI。参见[运行约定](roadmap.md)。

# macOS 渲染器证明

> **过期翻译**：本页的英文原文已更新，包含 macOS 共享布局渲染路径。请以[英文原文](../en/render-macos.md)为准。


macOS 渲染器证明检查带版本的源模型在两个官方原生 UI 框架 SwiftUI 和 AppKit 中的绘制结果。它是验证工具，不是 dui 的默认绘制路径。

## 范围

证明工具位于 `adapters/render-macos`，并生成两个列文件：

- `rules/render/macos-swiftui.json`
- `rules/render/macos-appkit.json`

两个列都使用从源模型 schema 和 validator 派生的共享单元清单。每个单元是 `supported` 或 `unsupported`。部分实现视为 unsupported。unsupported 行带有机器可读原因。

覆盖的环境输入包括逻辑视口大小、字体缩放、颜色方案、交互状态和 motion 时间。证明视口是 390×844 和 1440×920 逻辑点。fixture 字体缩放为 1。

## 捕获方法

每个受检单元都在真实显示在屏幕上的无边框 floating `NSWindow` 中渲染。捕获 harness 精确识别这个进程拥有的窗口，并通过 `screencapture -l` 使用 macOS ScreenCaptureKit 捕获。证明不使用浏览器、模拟器、仿真器、占用大量内存的默认路径或仅离屏位图。

读取像素前，捕获会转换到 sRGB 色彩空间。Retina backing scale 是显式的：assertion 文件中的 sample 坐标是 backing pixel。RGB 比较允许每个通道最多相差 2。几何检查用相邻的 inside/outside sample 精确框定 backing pixel 边缘。

PNG 文件本身不是证明。只有当 fixture 通过 `dui-core` 验证、重复检查完成渲染，并且两个视口的全部像素和几何 assertion 都通过时，单元才是 supported。

## 原生渲染边界

`DuiMacModel` 解码 schema-v1 JSON，并计算确定性的模型布局和 paint primitive。`DuiSwiftUIRenderer` 与 `DuiAppKitRenderer` 把这些 primitive 翻译为原生 SwiftUI 和 AppKit 绘制。渲染器不读取源文件，也不包含源代码提取逻辑。

无法忠实表示的值保持 unresolved，或作为带标签的 placeholder 渲染，不计为语义支持。平台无法实现的单元会记录在列文件中，而不会隐藏。

## 命令

从仓库根目录运行命令。

构建原生捕获 host：

```sh
cd adapters/render-macos
swift build
```

构建独立 source-model validator：

```sh
cd adapters/render-macos/validator
cargo build --locked
```

在仓库根目录运行命令，将派生单元夹具生成到新目录中。清单保留相对于仓库的路径。在 `b9e984e8f` 上，生成器输出 1,133 个用例，已记录的清单包含 743 个。新增的 390 个用例不计入验证或支持成果。此命令保留现有证据。

```sh
out=$(mktemp -d)
cargo run --locked -p dui-check --example macos-cells -- "$out"
```

验证所有 fixture 模型：

```sh
python3 - <<'PY' >/tmp/render-macos-fixtures.args
import json
manifest=json.load(open('adapters/render-macos/fixtures/cells/manifest.json'))
print('\\n'.join(row['fixture'] for row in manifest['cells']))
PY
xargs adapters/render-macos/validator/target/debug/dui-render-macos-model-validator < /tmp/render-macos-fixtures.args
```

在 SwiftUI 中检查一个单元：

```sh
python3 adapters/render-macos/tools/check_cells.py --renderer swiftui --cell 'style.width=length:px'
```

在 AppKit 中检查一个单元：

```sh
python3 adapters/render-macos/tools/check_cells.py --renderer appkit --cell 'style.width=length:px'
```

在一个渲染器中运行所有生成的 fixture：

```sh
python3 adapters/render-macos/tools/check_cells.py --renderer swiftui
python3 adapters/render-macos/tools/check_cells.py --renderer appkit
```

运行端到端辅助对齐（secondary alignment）真机捕获证明与负向诊断测试套件（原生 SwiftUI、原生 AppKit、共享 `dui-layout` SwiftUI 与共享 `dui-layout` AppKit）：

```sh
python3 adapters/render-macos/tools/test_secondary_alignment.py
```

根据共享清单和列合同验证生成的列文件：

```sh
python3 adapters/render-macos/tools/check_columns.py
```

重新生成列文件：

```sh
python3 adapters/render-macos/tools/generate_column.py --renderer swiftui
python3 adapters/render-macos/tools/generate_column.py --renderer appkit
```

## 仓库布局

- `Sources/DuiMacRenderHost`：capture host 可执行文件
- `Sources/DuiMacModel`：schema-v1 解码、布局、文本测量和 paint primitive
- `Sources/DuiSwiftUIRenderer`：SwiftUI primitive 绘制
- `Sources/DuiAppKitRenderer`：AppKit primitive 绘制
- `fixtures/cells`：schema-v1 fixture 和按视口划分的 assertion
- `scripts`：确定性单元派生和 fixture 生成
- `tools`：捕获检查、PNG 工具和列生成
- `validator`：使用 `dui-core` 的独立 Rust validator crate

构建产物、捕获输出、日志和 validator 构建输出不会提交。

## 布局路径

几何结果由框架布局 API 生成，而不是由适配器之前的共享 frame engine 生成。SwiftUI 使用 `HStack(spacing:)`、`VStack(spacing:)`、`ZStack`、`.frame(width:height:minWidth:maxWidth:minHeight:maxHeight)`、`.padding`、alignment，并对 relative-position offset 使用 `.offset`。AppKit 在真实 `NSView` 上使用 `NSLayoutConstraint` 和 anchor 关系，包括 spacing、padding、margin、size 和 relative-offset constant，并使用 layer-backed drawing。共享适配器代码只解码模型，并把 `rem`、`em`、viewport unit、`sp`、percentage 和 `clamp` 等标量单位解析成数字后传给这些原生 API。capture host 不调用 `DuiMacModel/Layout.swift`。

当前没有对任何 supported 单元声明 custom adapter frame layout 例外。如果未来的值没有原生等价 API，mapping 必须明确写出缺失的 API，否则该单元保持 unsupported。

## 辅助对齐

`DuiSwiftUIRenderer` 与 `DuiAppKitRenderer` 在两条渲染路径上均支持 `justifyItems`（`start`、`center`、`end`、`stretch`）、`justifySelf`（`auto`、`start`、`center`、`end`、`stretch`）、`alignSelf`（`auto`、`start`、`center`、`end`、`stretch`）与 `alignContent`（`start`、`center`、`end`、`stretch`、`spaceBetween`、`spaceAround`、`spaceEvenly`）：

- **共享 `dui-layout` 路径**（`SharedLayoutView` 与 `SwiftUISharedLayoutView`）：直接按预计算的 `dui-layout` 盒几何绘制而不重新布局，将 `unresolved` 与 `unrenderable` 辅助对齐诊断输出至 `DuiDiagnosticStore` / `diagnosticsOutput`，并在不改变盒几何的前提下绘制橙色虚线轮廓（`#d97706`）。
- **原生 SwiftUI 路径**（`SwiftUINativeModelView`、`DuiFlexLayout`）：在网格容器中应用单元格级 `justifyItems` / `justifySelf` 行内对齐与 `alignItems` / `alignSelf` 交叉轴定位，在弹性容器中应用子项 `alignSelf` 交叉轴定位，并在换行弹性容器中应用 `alignContent` 交叉轴行分配（`start`、`center`、`end`、`stretch`、`spaceBetween`、`spaceAround`、`spaceEvenly`）。
- **原生 AppKit 路径**（`AppKitNativeModelView`、`DuiFlexContainerView`）：在网格容器中通过 `NSGridView` 单元格 `xPlacement` / `yPlacement` 与 Auto Layout 约束应用 `justifyItems` / `justifySelf` / `alignSelf`，并在 `DuiFlexContainerView` 中处理弹性交叉轴 `alignSelf` 与换行 `alignContent` 行分配。

不支持的值绝不猜测或静默近似：

- `baseline` 在 `rules/render/macos-swiftui.json` 与 `rules/render/macos-appkit.json` 中以 `platform-lacks` 原因记录为 `unsupported`，并发出显式 `unrenderable` 诊断。
- 未知关键字与不适用的原生容器（例如非网格容器上的 `justifyItems`/`justifySelf` 或非弹性容器上的 `alignContent`）发出显式 `unrenderable` 诊断并显示橙色虚线回退轮廓。
- `unresolved` 声明在规则列中保持 `placeholder-only`，并在不改变布局几何的前提下发出显式 `unresolved` 诊断。
