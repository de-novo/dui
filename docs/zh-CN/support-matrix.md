[English](../en/support-matrix.md) | 简体中文 | [한국어](../ko/support-matrix.md)

> ⚠️ 本译文可能已过时，请以[英文原文](../en/support-matrix.md)为准。
> 2026-12-27. 英文表已补充滚动逻辑简写、空白处理、换行和行数限制的 CSS 输入映射。
> 过时日期：2026-12-26。英文表 1 新增各平台的输入列，并分别列出 GPUI 与 Chrome 和原生宿主的比较结果。英文页还区分了具体值的占位符、仅通过 CSS 重置关联的属性，并按原因和独立规则统计原生输入。此前，2026-12-25。英文页新增一段：Chrome 图片能检验的 GPUI 样式单元数，以及按原因列出的其余单元。此前，2026-12-21：英文表新增由代码查询得到的 GPUI viewer 列，并随 `apps/canvas` 删除移除了 Canvas viewer 列。本译文未同步该表。

# 样式支持矩阵

表中的内容和数值由代码及受版本管理的规则数据生成。生成结果只维护一种语言，因此最新表见[英文样式支持矩阵](../en/support-matrix.md)。

[项目对比](state-machine.md#project-replay)在 `projectReplayCases` 中列出固定的输入与预期路径。显式运行检查会将观测结果保存到独立的私有目录。

## 当前数据

`gpui-pictures cells` 写入 Web 列的判定。它将 dui 的图片直接与 Chrome 绘制的参考页面比较。

- 受支持：Web 列 8,941 个单元中的 4,974 个。
- 仅验证相同（equality only）：764 个。图片与 Chrome 的相同，但场景未显示该值的效果。这不表示功能减少；它们不计为受支持，也不满足 Web 发布门槛。
- 未验证的属性和角色：6 个，即 `gridRowSpan`、`fontFeatures`、`fontVariationAxes`、`strokeDashOffset`、`strokeMiterlimit` 和 `role.list`。它们没有任何证明。
- 不受支持：新比较中失败的 194 个。原因和 issue 见 [`picture-check.json`](../../adapters/render-web/model-validator/picture-check.json)。其中 79 个属于已决定移除的属性（[#2931](https://github.com/de-novo/dui/issues/2931)）。其余 115 个见 [#3041](https://github.com/de-novo/dui/issues/3041)。

对于只有“仅验证相同”单元的属性和角色，有 25 个由指定名称的测试证明效果。变换原点只在 SVG 图形中得到证明，`tileHeight` 只验证到交给绘制步骤的值。其中 7 个属性的测试不在 CI 中运行。按属性分组的列表见[英文表格](../en/support-matrix.md#equality-only-cells)。
