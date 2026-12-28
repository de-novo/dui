# dui 架构

[English](../en/architecture.md) | 简体中文 | [한국어](../ko/architecture.md)

> 译文更新中。详细规则与检查命令以[英文原文](../en/architecture.md)为准。

<a id="rust-policy"></a>

**DUI 内部凡是能用 Rust 实现的部分，一律使用 Rust。** 这包括产品代码、运行时行为、适配器、开发工具、生成器、验证、测试和测试夹具。可行时将 Rust 编译为 WebAssembly。优先使用自动生成的绑定。如果宿主或官方工具链要求其他语言，仅用该语言实现入口与数据传递，在 PR 中说明原因。现有非 Rust 代码仍是迁移目标。移除旧路径前验证结果等价，并对照真实平台检查已知差异。开发者的应用仍执行自己的构建产物。

运行 `cargo run --locked -p dui-check -- rust-policy origin/main` 比较当前提交和基准分支。PR 检查会拒绝新增的 `.mjs` 路径，包括重命名产生的路径。审查者仍须确认宿主绑定是否必要，以及是否有应由 Rust 实现的逻辑。

<a id="web-dependencies"></a>

**Web 行为默认由 dui 用 Rust 实现（2026-12-28 决定）。** 保留现有依赖。常规 Web API 工作无需逐项调研外部替代方案。dui 负责 Web API 绑定与行为、DOM 和事件生命周期、状态转换、CSS 解释与模型转换、布局与渲染模型、构建与热重载集成、确定性和执行控制。

只在独立组件的实现和维护成本极高、且输入输出已标准化时考虑新增依赖。例如 GPU 与着色器处理、字体塑形、编解码器、国际化和 JavaScript 引擎。GPU 后端可以执行绘制操作，dui 仍负责 WebGL 和 WebGPU 的绑定、状态、校验、错误和读回行为。

只有在上游维护可靠，且集成、升级和兼容性维护的长期成本低于自行实现和维护时，才引入新依赖。在 PR 中附上注明日期的证据链接，例如受支持的版本或维护分支、对重大缺陷和安全问题的响应，以及工具链和平台兼容性记录。流行程度或单次近期提交不足以证明维护质量。没有统一的时间门槛。上游维护不佳、证据不足或自行维护更容易时，用 Rust 自行实现。

提议新增依赖时，说明边界与成本，测量性能，核查[净室合规与来源](../../CONTRIBUTING.md#2-clean-room-rule)和[直接及传递依赖的许可证](../en/architecture.md#62-automated-checks-ci-fails-on-any-violation)。保留固定输入、隔离、网络阻断、资源限制、默认无浏览器执行以及无需外部 Node 的单一二进制目标。使用交付的 CLI 和独立浏览器验证行为。仍须满足 [Web 全面验收标准](roadmap.md#v030)。库或演示都不能证明支持。这些示例不代表批准引入任何库或授予许可例外。

[运行约定](roadmap.md)区分当前行为和迁移目标。`dui-core` 不执行 I/O，相同输入产生相同结果。`dui-ports` 定义边界，CLI 连接适配器。`dui-layout` 计算几何与文字位置，GPUI 绘制模型。

[决策](../en/architecture.md#4-finalized-decisions-2026-11-20) · [依赖与检查](../en/architecture.md#6-dependency-direction-and-enforcement) · [工作流程](workflow.md)
