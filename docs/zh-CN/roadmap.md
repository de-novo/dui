# dui 运行约定与路线图

[English](../en/roadmap.md) · [한국어](../ko/roadmap.md) · [简体中文](../zh-CN/roadmap.md)

从这里开始。目标是复现构建或保存后的界面，说明状态、输入与缺失证据。英文文档记录决策，GitHub 跟踪工作。里程碑定义验收条件，实际支持范围需另行验证。

<a id="default-pipeline"></a>
<a id="execute-built-js"></a>
<a id="compile-level"></a>
<a id="never"></a>

## 执行与证据

1. 读取构建产物或开发者启动的本地服务器响应。使用编译后的 CSS。源码分析提供位置、候选状态与有标记的静态预览。类型只取自项目的官方工具。

2. 使用固定时钟、种子、受控资源、取消机制和内存与时间限制执行网页构建。仅当前版本的成功结果可替换预览。保留失败原因。禁止为填充卡片启动浏览器、模拟器或仿真器。显式验证单独运行。

<a id="swappable-renderers"></a>
<a id="gpui-app-boundary"></a>
<a id="swiftui-screen-discovery"></a>

3. 为每项观测保留节点、部件、状态、单位、顺序、环境和来源。Rust 解析语义并写入统一的版本化模型。无法表示的最终值保留在 `unmodeledStyle`。由 `dui-layout` 计算几何与文字位置，GPUI 绘制。发现 SwiftUI 路由仅证明声明存在。

4. 按起始状态、动作、给定响应和结果状态记录转移。区分候选与观测到的边。仅凭像素相同不能合并状态。保存时更新受影响的状态和视口，丢弃迟到的旧结果。

## 实现基线 `33208a58f`

网页工作进程仍使用 Node，客户端依赖 jsdom。内嵌 V8 是迁移目标。原生 Rust 转换器用于验证工具，CLI 依赖图中尚无此项。已有矩阵统计登记用例，实际应用支持需单独验证。更新基线时重新核实。

<a id="v030"></a>

## v0.3.0 · 网页执行与验证

先独立推进 [#2037](https://github.com/de-novo/dui/issues/2037) 和 [#2040](https://github.com/de-novo/dui/issues/2040)。将工作进程行为迁入 Rust 前固定输入，对比客户端、服务端结果、失败和资源限制。在 390×844 和 1440×920 验证状态转移（[#1753](https://github.com/de-novo/dui/issues/1753)）、连续保存（[#1931](https://github.com/de-novo/dui/issues/1931)）与桌面和网页输出（[#2039](https://github.com/de-novo/dui/issues/2039)）。报告从保存到绘制的中位数、p95 和遗漏次数。迁移路径必须可脱离外部 Node 运行。证实等价后移除旧实现。

在 Rust 矩阵中加入稳定用例 ID（[#2040](https://github.com/de-novo/dui/issues/2040)），关联可运行示例（[#2041](https://github.com/de-novo/dui/issues/2041)），并在 CI 检查一致性（[#2042](https://github.com/de-novo/dui/issues/2042)）。先覆盖圆角、文字继承、裁剪、禁用控件和一个不支持的值。以三种语言提供准确命令和预期结果。

按照 [#1745](https://github.com/de-novo/dui/issues/1745) 实现服务器协议。用例 ID 稳定后，在 [#2043](https://github.com/de-novo/dui/issues/2043) 验证重放与状态身份。CLI 子进程迁移由 [#2044](https://github.com/de-novo/dui/issues/2044) 跟踪。按 [#393](https://github.com/de-novo/dui/issues/393) 对比编译后的 CSS。

<a id="v040"></a>

## v0.4.0 · 原生执行与分发

先确认官方宿主能提供的信息（[#1495](https://github.com/de-novo/dui/issues/1495)），首先把 Flutter 接入发布版 CLI（[#2038](https://github.com/de-novo/dui/issues/2038)）。对照原生输出验证初始状态、交互以及主题或文字缩放变化。在 Android Views、Compose、iOS、macOS、React Native、GPUI 复用这些用例。随后逐一验证 GTK、Qt 和 WinUI。单独验证安装（[#176](https://github.com/de-novo/dui/issues/176)）。发布需明确批准。

## 每次变更的证据

每项交付对应一个议题和分支。编辑前注明负责的文件、用例 ID、依赖议题和基线提交。在同一 PR 更新相关规则、测试、示例、矩阵和文档。生成器尚未覆盖时链接可运行的测试样例并记录缺口。分别记录声明、观测、转换、绘制、独立比对和回归验证。注明未解决用例和下一步复现方法。

[Architecture](../en/architecture.md) · [SDK](platform-inventory.md) · [Matrix](support-matrix.md) · [Model](source-model.md) · [Workflow](workflow.md)
