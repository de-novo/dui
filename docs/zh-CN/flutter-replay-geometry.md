[English](../en/flutter-replay-geometry.md) | 简体中文 | [한국어](../ko/flutter-replay-geometry.md)

# Flutter · Compass · 定位下一操作目标

[首次重放](flutter-screen-replay.md) · [顺序](flutter-replay-order.md) · [操作](flutter-replay-actions.md) · [数据](flutter-replay-results.md) · [源码保存](flutter-replay-saves.md) · [验证](flutter-replay-evidence.md)

[dui `bfec6f747`](https://github.com/de-novo/dui/tree/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e) · [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) · [Flutter `3.50.4`](flutter-builds.md) · [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml) · [`go_router 16.3.0`](https://github.com/flutter/packages/blob/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router/pubspec.yaml)

所有数值均为栅格化前计算的有条件逻辑像素。按[表单推导](flutter-search-layout.md)，媒体和主体同宽 `W`，主体可用高度 `H`，顶部安全空间 `T`，其余边衬为 0，方向 LTR。每次转换都重新测量实际约束与偏移。采集 [`FR03–19`](flutter-replay-order.md#fr03)。

## 表单与页头

[屏幕边距](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/themes/dimens.dart#L38)给出水平 `X` 与垂直 `V`。[主体](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_screen.dart#L36)内宽 `B = W − 2X`。页头底边 `Z = T + V + 64 + 24` 也是静止横向列表或[完成结果网格](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L87)的起点。[最小高度](flutter-search-layout.md) `F = T + 480 + 2V` 在 `H > F` 时有剩余空间。表中分别报告超出量 `max(0, F − H)` 和预期提交顶边 `Y`。

| ID | W | H | T | X | V | B | Z | F | 超出 | Y |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L01 | 390 | 844 | 0 | 20 | 24 | 350 | 112 | 528 | 0 | 768 |
| L02 | 1440 | 920 | 0 | 20 | 24 | 1400 | 112 | 528 | 0 | 844 |
| L03 | 600 | 844 | 0 | 20 | 24 | 560 | 112 | 528 | 0 | 768 |
| L04 | 601 | 844 | 0 | 100 | 64 | 401 | 152 | 608 | 0 | 728 |
| L05 | 839 | 844 | 0 | 100 | 64 | 639 | 152 | 608 | 0 | 728 |
| L06 | 840 | 844 | 0 | 20 | 24 | 800 | 112 | 528 | 0 | 768 |
| L07 | 390 | 844 | 47 | 20 | 24 | 350 | 159 | 575 | 0 | 768 |
| L08 | 390 | 528 | 0 | 20 | 24 | 350 | 112 | 528 | 0 | 452 |
| L09 | 390 | 527 | 0 | 20 | 24 | 350 | 112 | 528 | 1 | 452 |
| L10 | 601 | 608 | 0 | 100 | 64 | 401 | 152 | 608 | 0 | 492 |
| L11 | 601 | 607 | 0 | 100 | 64 | 401 | 152 | 608 | 1 | 492 |
| L12 | 390 | 574 | 47 | 20 | 24 | 350 | 159 | 575 | 1 | 499 |

[`bounds`](../evidence/flutter/3.50.4/replay/bounds.tsv)

[日期](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_date.dart#L25)与[人数](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_guests.dart#L27)从 `Z + 164` 与 `Z + 252` 开始。[横向列表](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L51)在初始偏移 0 时将宽 140 的第 `i` 项放在 `X + 148i`。`L01` 前两项完整。第三项从 316 开始，与视口相交 74。核查视口实际裁剪及遮挡层。水平列表边距不会持续遮盖右边缘。

[查询框](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/search_bar.dart#L28)与间距 10 和宽 40 的[首页控件](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/home_button.dart#L20)同排。其在表单和完成结果中的外宽是 `B − 50`，[加载或错误分支](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L59)为 `W − 50`。测量文字前再扣除[内边距和边框](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/search_bar.dart#L35)。分开检查提示图标和完整查询。固定高度 64 内换行时检查字形区域和命中范围。

## 滚动与裁剪

[网格](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L150)固定 2 列。横间距 `g = 8`、纵间距 8 时，这些条件下[卡片大小](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L392)为 `w = (B − g) / 2` 和 `h = 222w / 182`。[条目](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L158) `i` 的列 `c = i mod 2`，行 `r = floor(i / 2)`。[位置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L247)为 `x = X + c(w + g)` 和 `y = Z + r(h + 8) − offset`。页头一同滚动。非空数据用 `n = ceil(items / 2)` 与[网格长度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L257) `E = n(h + 8) − 8`。理论末端偏移为 `max(0, Z + E − H)`。独立比较宿主的临时估计和最终范围。

| ID | 区域 | w | h | 末端偏移 | 完整 | 部分 | 末个相交 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L01 | Europe | 171 | 208.582418 | 3591.648352 | 6 | 2 | D029 |
| L01 | Australia | 171 | 208.582418 | 0 | 2 | 0 | D133 |
| L02 | Europe | 696 | 848.967033 | 16323.340659 | 0 | 2 | D009 |
| L02 | Australia | 696 | 848.967033 | 40.967033 | 0 | 2 | D133 |
| L04 | Europe | 196.5 | 239.686813 | 4253.736264 | 4 | 2 | D024 |
| L04 | Australia | 196.5 | 239.686813 | 0 | 2 | 0 | D133 |

[`grid`](../evidence/flutter/3.50.4/replay/grid.tsv)

静止时 `y < H` 且 `y + h > 0` 算相交，矩形完全包含才算完整。刚好接触边缘时面积为零。检查边界两侧和奇数项末行。分开比较绘制片段、惰性缓存、语义与指针命中。在 `L02` 欧洲首行延伸到视口下方。瞄准裁剪后可见的内部并核实命中。屏外文字或已缓存后代无法证明可见。

## 绘制、选择和触摸

| ID | 表面 | 探针 |
| --- | --- | --- |
| <a id="rg01"></a> [`RG01`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L21) | [图片](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L26)，半径 10，按高度适配。 | 分别比较字节缺失、受控解码失败和字节可用。记录适配、对齐、前景、墨迹、裁剪及错误符号。核查覆盖图片与标签的[点击层](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L54)。 |
| <a id="rg02"></a> [`RG02`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L32) | 卡片内容。 | 两侧和底部留 12，再测标题、间距 6 和两个间距均为 4 的[标签折行](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L42)。分开检查文字裁剪与点击是否可达。点击成功时也可能缺像素。 |
| <a id="rg03"></a> [`RG03`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L26) | 活动行。 | `B` 内高度 80、缩略图 80、各间距 20、选择区域 24。文字宽 `B − 144`。比较时间标签及[2 行和省略](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L52)。[行间](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L39)加 20，末行后不加。独立测量标题和边距。 |
| <a id="rg04"></a> [`RG04`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/custom_checkbox.dart#L21) | 自绘勾选。 | 声明的 24 × 24 区域从 `W − X − 24` 开始。测中心及边缘内外。墨迹半径 24 与[标记大小](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/custom_checkbox.dart#L41) 14 分开。分别测量命中区、[切换](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L44)、角色、名称、勾选状态、焦点、键盘和无障碍操作。 |
| <a id="rg05"></a> [`RG05`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_screen.dart#L155) | 滚动区域之外的确认行。 | 左边距 `X`，右边距 `V`。`L01` 用 20 和 24，`L04` 用 100 和 64。预期右边界 `W − V` 假设整行容纳得下。独立检查底部安全区域及阴影高度。再用大字与 RTL 重测。 |
