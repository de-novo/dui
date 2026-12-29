[English](../en/flutter-replay-saves.md) | 简体中文 | [한국어](../ko/flutter-replay-saves.md)

# Flutter · Compass · 主题、字号与源码保存

[首次重放](flutter-screen-replay.md) · [顺序](flutter-replay-order.md) · [操作](flutter-replay-actions.md) · [数据](flutter-replay-results.md) · [几何](flutter-replay-geometry.md) · [验证](flutter-replay-evidence.md)

[dui `bfec6f747`](https://github.com/de-novo/dui/tree/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e) · [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) · [Flutter `3.50.4`](flutter-builds.md) · [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml) · [`go_router 16.3.0`](https://github.com/flutter/packages/blob/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router/pubspec.yaml)

以下变体均为提案。所查原始样例列间距为 8。没有执行保存、重启、更新或帧。分开三类变化。[提交表单](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/view_models/search_form_viewmodel.dart#L135)替换应用数据。系统设置改变现有应用的输入。保存源码产生候选代码版本。三者不能互相推断。

## 保持操作链

| ID | 改变 | 预期对照 |
| --- | --- | --- |
| <a id="re01"></a> [`RE01`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/main.dart#L36) | 分别在 `FR10` 和 `FR11` 以原始缩放从亮到暗再到亮。 | 检查[亮色](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L43)与[暗色](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L56)、继承覆盖、[实际状态色](flutter-search-layout.md)、禁用对比及焦点遮层。保持人数和操作可用性。分别记录首个变化、过渡与稳定帧。 |
| <a id="re02"></a> [`RE02`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L27) | `FR11` · 保持亮色，将缩放函数在 18 处的输出依次设为 18 → 28 → 36 → 42 → 18。 | 按[参考计算](flutter-search-layout.md)对照单侧内边距 `144/7`、12、`60/7`、6 和 `144/7`。记录完整缩放函数及 14、18 处输出。检查高度 52 内字形、基线、换行、命中区、焦点、语义及下一有效操作。 |
| <a id="re03"></a> [`RE03`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L42) | `FR16` · 滚到整组标签可见，再只改亮度。固定亮度后用大字重复。 | 检查[主题扩展](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/tag_chip.dart#L39)、标签填充、换行及各图片结果下的文字。保留目的地标识并记录滚动变化。在相同逻辑卡片上重复 `FR17`。 |
| <a id="re04"></a> [`RE04`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/custom_checkbox.dart#L31) | `FR19` · 保留一个选中行，在暗色中增大文字。另固定逻辑视口，将 DPR 从 1 改为 2。 | 比较勾选绘制、[数量与确认](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_screen.dart#L164)、可见操作和行截断。逻辑坐标不能重复缩放。恢复后与同路径全新重放对照。 |

## 保存、取代与恢复

从 [`FR16`](flutter-replay-order.md#fr16) 欧洲、偏移 0 重新开始。只改[横向间距](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L153)。保持其他输入和[几何规则](flutter-replay-geometry.md)不变。即使字节与以前相同，各请求也要有新的代次。

| ID | 输入 | 所需证据 |
| --- | --- | --- |
| <a id="r0"></a> `R0` | 打开固定源码。 | 要求首个成功模型、所选路径与两个查看器帧。单独保存参考界面与下一操作。 |
| <a id="r1"></a> `R1` | 保存间距 12 并延迟完成。 | 记录接受和等待状态。另无延迟执行一次作为对照。 |
| <a id="r2"></a> `R2` | 保存间距 16 并先完成，再放行旧工作。 | 在模型提交、查看器选择及可见帧确认最新结果。分别延迟旧模型与旧绘制完成。新结果必须保持。复查卡片交互。 |
| <a id="r3"></a> `R3` | 在将来的临时样例同一位置引入非法表达式。 | 须显示诊断和失败版本。保留的 `R2` 要显示自己的版本和过期状态。无旧帧则显示未解决状态。新操作不能归到失败版本。 |
| <a id="r4"></a> `R4` | 恢复间距 8。另用新进程和空应用存储重复。 | 仅接受恢复后清除旧错误。重放相同输入后与 `R0` 比较。保留路径、视口、字体、资源与时钟来源。注明有意的重置。 |

| ID | 间距 | 第二列 x | 宽 | 高 | 最大偏移 |
| --- | --- | --- | --- | --- | --- |
| L01 | 8 | 199 | 171 | 208.582418 | 3591.648352 |
| L01 | 12 | 201 | 169 | 206.142857 | 3542.857143 |
| L01 | 16 | 203 | 167 | 203.703297 | 3494.065934 |
| L02 | 8 | 724 | 696 | 848.967033 | 16323.340659 |
| L02 | 12 | 726 | 694 | 846.527473 | 16274.549451 |
| L02 | 16 | 728 | 692 | 844.087912 | 16225.758242 |

[`grid`](../evidence/flutter/3.50.4/replay/grid.tsv)

在[受支持的开发运行器](https://docs.flutter.dev/tools/hot-reload)中区分[重载](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L176)、[重组](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L1323)、[重启](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L191)与冷启动。重载通常保留状态并重建，不重新执行 `main` 或 `initState`。现有静态初值可能保留。分别测试[主题初始化](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/theme.dart#L43)与构建方法中的字面值变化。重载被拒、需要重启、保留状态和新进程各记结果。未假定[组件测试宿主](flutter-host.md)自动重载。

每次只改变一项，分别测试缺失一项资源、字体变化、视口变化以及迟到事件送达已销毁的监听器。新代码代次、应用命令完成和查看器绘制完成各有时序。显式关联标识。归档更新只证明已写出结果。可见帧须[独立检查](flutter-replay-evidence.md)。
