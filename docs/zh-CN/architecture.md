# dui 架构

[English](../en/architecture.md) | 简体中文 | [한국어](../ko/architecture.md)

> 译文更新中。详细规则与检查命令以[英文原文](../en/architecture.md)为准。

[运行约定](roadmap.md)区分当前行为和迁移目标。`dui-core` 不执行 I/O，相同输入产生相同结果。`dui-ports` 定义边界，CLI 连接适配器。`dui-layout` 计算几何与文字位置，GPUI 绘制模型。

[决策](../en/architecture.md#4-finalized-decisions-2026-11-20) · [依赖与检查](../en/architecture.md#6-dependency-direction-and-enforcement) · [工作流程](workflow.md)
