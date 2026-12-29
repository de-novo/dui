[English](../en/flutter-branch-finite.md) | 简体中文 | [한국어](../ko/flutter-branch-finite.md)

# Flutter 有限取值与守卫用例

[分支查询](flutter-branches.md) · [字段指南](flutter-branch-fields.md) · [取值路径](flutter-switches.md) · [有限域用例](flutter-branch-finite.md) · [其他模式](flutter-branch-open.md) · [复核步骤](flutter-branch-runs.md) · [检查](flutter-guards.md)

[dui `096a34a4b`](https://github.com/de-novo/dui/tree/096a34a4b8012a86056bde36c13030c4a744c2d3) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

有限选择式中有 `21` 处的部分输入需要额外条件。结合[分支顺序](../evidence/flutter/3.50.4/branches/arms.tsv)读取[取值表](../evidence/flutter/3.50.4/branches/choices.tsv)中的 `37` 个条件行。下表以选择式 ID 标识用例。分子为不同的条件输入数。`35` 个有两个候选，`2` 个有三个。保留首个成立的分支。模式命中后才检查守卫。

| 源码 | 条件值 / 全部 | `guard` | 改变与检查 |
| --- | --- | --- | --- |
| [`cb02461`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/context_menu.dart#L840) · `CupertinoContextMenu` | 1 / 3 | `cp02648` | 保持菜单居中，旋转至横屏。按书写方向比较顶部居中与顶部起点。 |
| [`cb03362`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/list_tile.dart#L299) · `CupertinoListTile` | 2 / 2 | `cp03500` · `cp03501` | 省略显式内边距。切换普通条目的副标题和凹口条目的前置子项，对比内边距。 |
| [`cb03370`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/list_tile.dart#L316) · `CupertinoListTile` | 2 / 2 | `cp03506` · `cp03507` | 固定约束重复，再放大字体。分别记录最小高度和实测高度。 |
| [`cb04901`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/sliding_segmented_control.dart#L874) · `CupertinoSlidingSegmentedControl` | 2 / 2 | `cp05051` · `cp05052` · `cp05053` · `cp05054` | 分别用 `2` 和 `3` 个子项，保留选中键并反转书写方向。两端交换位置。只有 `1` 项时先检查构造失败。 |
| [`cb06466`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2216) · `FlagProperty` | 2 / 3 | `cp06577` · `cp06579` | 对每个布尔值分别省略和提供对应说明。省略时及 `null` 时检查继承的格式。 |
| [`cb06481`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2238) · `FlagProperty` | 2 / 3 | `cp06591` · `cp06592` | 同组输入检查诊断可见性。缺少对应标签可能隐藏诊断，不应据此隐藏组件。 |
| [`cb12748`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker.dart#L548) · `DatePickerDialog` | 2 / 4 | `cp12867` · `cp12868` | 交叉日历和输入模式及横竖屏。切换 `useMaterial3`。此处仅竖屏尺寸有守卫。另查安全区与最终边界。 |
| [`cb13110`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker.dart#L3038) · `DateRangePickerDialog` | 2 / 4 | `cp13207` · `cp13208` | 镜像区间起止高亮。对比单元格的绘制半区和共用主体。 |
| [`cb17071`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L137) · `ListTile` | 1 / 5 | `cp17081` | 对 `titleHeight` 测试小于、等于及大于 `72`。大于时两个偏移均为 `16`。相等时改变子项高度，观察前置上限和后置居中。 |
| [`cb17865`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/menu_anchor.dart#L2387) · `MenuAnchor` | 2 / 24 | `cp17870` · `cp17871` | 在竖向菜单尝试 `ltr` 的右键与 `rtl` 的左键。对比叶项与子菜单。下一帧前再次关闭以检查延迟焦点。 |
| [`cb18576`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_bar.dart#L1344) · `NavigationBar` | 2 / 4 | `cp18493` | 动画中途反转，完成后再次反转。检查完成前保留的方向和终点重置。 |
| [`cb20627`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/reorderable_list.dart#L482) · `ReorderableListView` | 2 / 2 | `cp20504` | 各轴先省略两端组件，再仅提供一端。对比两端边距和列表内边距的分配。 |
| [`cb22151`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L1735) · `Slider` | 1 / 2 | `cp21972` | 在 `rtl` 下先省略再提供次进度。检查两种情况下主位置的镜像，省略时不应生成次值。 |
| [`cb22303`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider_parts.dart#L612) · `RoundSliderTickMarkShape` | 2 / 2 | `cp22129` · `cp22130` | 双向比较负、零、正水平偏移。为零时两个严格比较都未选取非活动色对。 |
| [`cb25533`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time_picker.dart#L953) · `TimePickerDialog` | 2 / 2 | `cp25326` · `cp25327` | 仅移动方向轴上的命中坐标。在含边距的命中路径检查相等和两侧。相等时选负向修正。 |
| [`cb25814`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time_picker.dart#L2997) · `TimePickerDialog` | 2 / 3 | `cp25528` | 固定区域和解析后的小时格式。对 `H` 和 `HH` 切换主题，对比单环和双环。以 `h` 作对照。 |
| [`cb31233`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L235) · `Flex` | 2 / 6 | `cp31025` · `cp31026` | 尝试 `0`、`1`、`2` 个子项。`spaceBetween` 在少于 `2` 时回退，`spaceAround` 在 `0` 时回退。显式指定间距。 |
| [`cb31433`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L1290) · `RenderFlex` | 1 / 2 | `cp31182` | 对 `max` 用非弹性子项比较有界和无界约束。主轴无界时紧约束弹性子项可能提前失败。 |
| [`cb37246`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/wrap.dart#L103) · `Wrap` | 1 / 6 | `cp37380` | 对 `spaceBetween` 先每行 `1` 项再 `2` 项。固定总数，缩小宽度触发换行。 |
| [`cb42722`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L348) · `Dismissible` | 2 / 2 | `cp42578` · `cp42579` | 在相反书写方向下对比相同符号的横向拖动。在判断是否消除前单独检查零。 |
| [`cb53368`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_floating_header.dart#L213) · `SliverFloatingHeader` | 2 / 3 | `cp53649` · `cp53650` | 检查正向的 `0`、反向的子项范围边界，再移到内侧。区分可见性与滚动活动测试。 |
