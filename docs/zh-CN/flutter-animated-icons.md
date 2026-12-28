[English](../en/flutter-animated-icons.md) | 简体中文 | [한국어](../ko/flutter-animated-icons.md)

# Flutter 动画图标路径

[图标核对](flutter-icons.md) · [运动](flutter-motion.md) · [场景](flutter-resource-scenarios.md)

28 个端点中有 4 个缺路径命令。另有 4 个名称的 RTL 处理不同。即使端点一致，中间帧也需独立证据。这是源码与表的对照结果，本次未渲染图标。

## 帧清单


比较 [`AnimatedIcon` 契约](https://api.flutter.dev/flutter/material/AnimatedIcon-class.html)、[固定数据](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons_data.dart#L27) 与 [dui 端点](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json)。分析器求值全部 14 个常量后，两套[库](flutter-icons.md)的尺寸、路径、不透明度及坐标采样一致。72 条路径含 504 条命令、28,802 对偏移和 1,772 个不透明度采样。下表每条路径的采样数指等间隔输入，不规定帧率或时长。

| `AnimatedIcons` | 宽 × 高 | 路径 | 每条路径采样 | 0 时可见 | 1 时可见 | `matchTextDirection` |
| --- | --- | --- | --- | --- | --- | --- |
| [`add_event`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/add_event.g.dart#L9) | 48 × 48 | 5 | 22 | 2 | 1 | `false` |
| [`arrow_menu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/arrow_menu.g.dart#L9) | 48 × 48 | 3 | 21 | 3 | 3 | `true` |
| [`close_menu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/close_menu.g.dart#L9) | 48 × 48 | 3 | 21 | 3 | 3 | `false` |
| [`ellipsis_search`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/ellipsis_search.g.dart#L9) | 96 × 96 | 5 | 49 | 3 | 2 | `false` |
| [`event_add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/event_add.g.dart#L9) | 48 × 48 | 5 | 22 | 1 | 2 | `false` |
| [`home_menu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/home_menu.g.dart#L9) | 48 × 48 | 5 | 21 | 4 | 5 | `false` |
| [`list_view`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/list_view.g.dart#L9) | 48 × 48 | 12 | 20 | 6 | 6 | `true` |
| [`menu_arrow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/menu_arrow.g.dart#L9) | 48 × 48 | 3 | 21 | 3 | 3 | `true` |
| [`menu_close`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/menu_close.g.dart#L9) | 48 × 48 | 3 | 21 | 3 | 3 | `false` |
| [`menu_home`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/menu_home.g.dart#L9) | 48 × 48 | 5 | 21 | 5 | 4 | `false` |
| [`pause_play`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/pause_play.g.dart#L9) | 48 × 48 | 3 | 16 | 2 | 3 | `false` |
| [`play_pause`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/play_pause.g.dart#L9) | 48 × 48 | 3 | 16 | 3 | 2 | `false` |
| [`search_ellipsis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/search_ellipsis.g.dart#L9) | 96 × 96 | 5 | 49 | 2 | 3 | `false` |
| [`view_list`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/view_list.g.dart#L9) | 48 × 48 | 12 | 22 | 6 | 6 | `true` |

## 遗漏的子路径命令


每个端点保留不透明度非 0 的路径。这里端点不透明度均为 0 或 1。依序对照 92 条可见路径。SDK 有 624 条可见路径命令，表内为 618 条。[SVG 语法](https://www.w3.org/TR/SVG2/paths.html#PathDataBNF) 要求闭合后出现另一命令或结束。下列位置 SDK 在 `Z` 后以 `M` 开始子路径。表中 `Z` 后直接出现数字。

| SDK 首个受影响的移动 | 进度 | 表中行号 | 缺少 `M` |
| --- | --- | --- | --- |
| [`add_event`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/add_event.g.dart#L357) | 1 | [92](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json#L92) | 2 |
| [`ellipsis_search`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/ellipsis_search.g.dart#L1045) | 1 | [171](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json#L171) | 1 |
| [`event_add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/event_add.g.dart#L357) | 0 | [185](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json#L185) | 2 |
| [`search_ellipsis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/data/search_ellipsis.g.dart#L1045) | 0 | [432](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-animated-icons.v1.json#L432) | 1 |

命令与数值独立对照。计入缺失的 6 条移动后，其余操作均对齐，考虑[保留三位小数](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/icon-tables.mjs#L187)，全部 2,764 个数值字段误差在原始单位 0.000501 内。检查无坐标的闭合后接移动时的[命令分组](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/icon-tables.mjs#L195)。[渲染器](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/symbol.rs#L248) 将路径写入 SVG 再[解析](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/vector_image.rs#L126)。分别检查拒绝、截断、内部轮廓丢失。仅解析成功无法验证全部轮廓。

## 进度与方向


- [绘制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons.dart#L153) 将进度限制在 `[0,1]`。[插值器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons.dart#L291) 使用 `progress × (count − 1)` 的相邻采样。索引从 0 开始，进度 0.5 时，21 个采样取第 10 号，22 个取第 10、11 号之间的中点。除控制点外还检查不透明度。[验证读取器](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/icon-names.mjs#L55) 只选 0 或 1，[缺失进度默认取 0](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/icon-names.mjs#L99)。没有其他依据时仍将缺失记为未知。
- SDK [方向条件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons.dart#L121) 在 RTL 下对 `arrow_menu`、`list_view`、`menu_arrow` 和 `view_list` 执行[旋转和平移](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons.dart#L156)。边长 48 的正方形中 `(6, 10)` 变为 `(42, 38)`。[验证样式](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/content-actions.mjs#L142) 给出 `contentMirroring`。单看[符号调整](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/shared/symbol_image.rs#L66)，在 [RTL](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/shared/image_content.rs#L125) 下[水平翻转](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/shared/image_content.rs#L214) 为 `(42, 10)`。这是数学点位对照。需比较同一帧的非对称细节再判断可见差异。
