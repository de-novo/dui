[English](../en/support-matrix.md) | 简体中文 | [한국어](../ko/support-matrix.md)

> ⚠️ 本译文可能已过时，请以[英文原文](../en/support-matrix.md)为准。
> 2026-12-27. 英文表已补充滚动逻辑简写、空白处理、换行和行数限制的 CSS 输入映射。
> 过时日期：2026-12-26。英文表 1 新增各平台的输入列，并分别列出 GPUI 与 Chrome 和原生宿主的比较结果。英文页还区分了具体值的占位符、仅通过 CSS 重置关联的属性，并按原因和独立规则统计原生输入。此前，2026-12-25。英文页新增一段：Chrome 图片能检验的 GPUI 样式单元数，以及按原因列出的其余单元。此前，2026-12-21：英文表新增由代码查询得到的 GPUI viewer 列，并随 `apps/canvas` 删除移除了 Canvas viewer 列。本译文未同步该表。

# 样式支持矩阵

表中的内容和数值由代码及受版本管理的规则数据生成。生成结果只维护一种语言，因此最新表见[英文样式支持矩阵](../en/support-matrix.md)。

[项目对比](state-machine.md#project-replay)在 `projectReplayCases` 中列出固定的输入与预期路径。显式运行检查会将观测结果保存到独立的私有目录。

## 当前数据

`gpui-pictures cells` 写入 Web 列的判定。它将 dui 的图片直接与 Chrome 绘制的参考页面比较。

- 受支持：Web 列 8,942 个单元中的 5,719 个。每个单元的值都在图片中显示出效果。例外是按定义不会改变任何像素的 `role.list` 和 `role.routeOutlet`，其原因和测试见[英文表格](../en/support-matrix.md#non-style-renderer-cells)下方。
- 不受支持：新比较中失败的 214 个。原因和 issue 见 [`picture-check.json`](../../adapters/render-web/model-validator/picture-check.json)。其中 86 个属于已决定移除的属性（[#2931](https://github.com/de-novo/dui/issues/2931)）。118 个见 [#3041](https://github.com/de-novo/dui/issues/3041)，其余 10 个见 [#3169](https://github.com/de-novo/dui/issues/3169)、[#3170](https://github.com/de-novo/dui/issues/3170) 和 [#3171](https://github.com/de-novo/dui/issues/3171)。
