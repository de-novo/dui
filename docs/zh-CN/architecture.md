# dui 架构

[English](../en/architecture.md) | 简体中文 | [한국어](../ko/architecture.md)

> 译文更新中。详细规则与检查命令以[英文原文](../en/architecture.md)为准。

<a id="rust-policy"></a>

**DUI 内部凡是能用 Rust 实现的部分，一律使用 Rust。** 这包括产品代码、运行时行为、适配器、开发工具、生成器、验证、测试和测试夹具。可行时将 Rust 编译为 WebAssembly。优先使用自动生成的绑定。如果宿主或官方工具链要求其他语言，仅用该语言实现入口与数据传递，在 PR 中说明原因。现有非 Rust 代码仍是迁移目标。移除旧路径前验证结果等价，并对照真实平台检查已知差异。开发者的应用仍执行自己的构建产物。

运行 `cargo run --locked -p dui-check -- rust-policy origin/main` 比较当前提交和基准分支。PR 检查会拒绝新增的 `.mjs` 路径，包括重命名产生的路径。审查者仍须确认宿主绑定是否必要，以及是否有应由 Rust 实现的逻辑。

[运行约定](roadmap.md)区分当前行为和迁移目标。`dui-core` 不执行 I/O，相同输入产生相同结果。`dui-ports` 定义边界，CLI 连接适配器。`dui-layout` 计算几何与文字位置，GPUI 绘制模型。

[决策](../en/architecture.md#4-finalized-decisions-2026-11-20) · [依赖与检查](../en/architecture.md#6-dependency-direction-and-enforcement) · [工作流程](workflow.md)
