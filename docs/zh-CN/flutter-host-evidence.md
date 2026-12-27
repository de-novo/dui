[English](../en/flutter-host-evidence.md) | 简体中文 | [한국어](../ko/flutter-host-evidence.md)

# Flutter 参照宿主与存档对照

[dui 0fe27945f](https://github.com/de-novo/dui/tree/0fe27945f940c353290b38ff82fcdfd32a3bd306) 的[宿主包](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/pubspec.yaml)含 17 个测试文件，仓库还保存了 9 个 Flutter 证据目录。所选测试场景可用作 [#2038](https://github.com/de-novo/dui/issues/2038) 的对照，不能证明任意应用已通过 CLI 运行或重载。本次独立文件审查没有运行 Flutter 测试、渲染器、应用或构建。

## 主要探针记录的内容

- 缺少 `SFNS.ttf` 时，[运行器](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-controls.mjs#L34)把普通控件测试限制到 `material3`。样式使用单独分支。记录筛选器和解析后的包。[宿主](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L100)显式加载字体，有条件地加载 Cupertino 字体。因字体缺失跳过的样例仍缺少证据。
- [设置](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L113)固定视图密度为 1，使用传统焦点高亮并启用实际阴影，样式案例还会固定光标。1× 和 2× 的[裁剪图](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L85)只改变输出采样比例。它们无法替代设备像素比变化。保留裁剪边界、部位、边距和变换。
- [状态集合](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L126)传入场景构建器。部分案例执行动作或保持按下。逐个核实事件。[主题循环](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L133)使用新键依次访问亮色、暗色。每次赋值[边框和标签](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L152)，循环后保存[一份几何和部位记录](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L187)。最终值来自暗色。尽管保留了各主题的测量值和图片，仍无法推出两者几何相等。先分别记录，再在同一已挂载子树上改变亮度。

## 测试文件与范围

| 文件 | 探测对象 | 文件中的 `DUI_` 后缀 |
| --- | --- | --- |
| [caret_controls_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/caret_controls_test.dart) | 聚焦后的插入矩形与显式设置 | `CARET_OUT`, `DRAW_FONTS` |
| [caret_layers_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/caret_layers_test.dart) | 各视图密度的编辑层 | `CARET_LAYERS_OUT`, `DRAW_FONTS` |
| [drawing_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/drawing_test.dart) | 圆角超椭圆路径采样 | `FLUTTER_OUT` |
| [focus_controls_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/focus_controls_test.dart) | 放大镜偏移、光标圆角及对照 | `DRAW_FONTS`, `FOCUS_OUT` |
| [host_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart) | 控件与样式事实、图片和状态 | `CUPERTINO_ICONS`, `FLUTTER_FONTS`, `FLUTTER_KINDS`, `FLUTTER_LOOKS`, `FLUTTER_OUT`, `FLUTTER_STYLES` |
| [layer_blend_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/layer_blend_test.dart) | 裁剪的离屏层、混合和输入画笔 | `FLUTTER_BLEND_OUT` |
| [line_metrics_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/line_metrics_test.dart) | 段落行高与行间附加空间 | `FLUTTER_FONTS` |
| [material_caret_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/material_caret_test.dart) | Material 输入框光标宽度与禁用对照 | `CARET_METRICS_OUT`, `DRAW_FONTS`, `FLUTTER_FONTS`, `MATERIAL_CARET_OUT` |
| [metric_controls_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/metric_controls_test.dart) | 已知字体中的滚动条、放大镜与光标 | `DRAW_FONTS`, `METRIC_OUT` |
| [metric_lengths_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/metric_lengths_test.dart) | 各字体上下文的宽高步长 | `DRAW_FONTS`, `METRIC_OUT` |
| [motion_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/motion_test.dart) | 弧线、模拟与组件过渡采样 | `MOTION_OUT` |
| [physics_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/physics_test.dart) | 松手后的滚动物理 | `PHYSICS_OUT` |
| [routes_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/routes_test.dart) | Android Material 路由压栈与出栈采样 | `ROUTES_OUT` |
| [sparkle_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/sparkle_test.dart) | 墨水闪光像素采样 | `SPARKLE_OUT` |
| [stretch_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/stretch_test.dart) | Impeller 拉伸着色器采样 | — |
| [strut_resets_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/strut_resets_test.dart) | 段落更新、恢复与全新对照 | `DRAW_FONTS`, `RESET_FIRST`, `STRUT_RESETS` |
| [theme_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/theme_test.dart) | 环境主题角色与纸片标签度量 | `FLUTTER_FONTS`, `FLUTTER_SEED`, `FLUTTER_THEME` |

## 独立核查存档

1,267 个文件包含 770 个 PNG、451 个 JSON 文件、2 个 JSONL 文件和 10 个 MP4。解析 JSON 和非空 JSONL 记录，检查 PNG 块及解压结果，用 libpng 1.6.59 解码图片，读取视频流元数据。未回放视频内容。表中链接指向各目录的原始方法和版本。摘要按路径分量排序相对路径，将每个 POSIX 路径、制表符、文件的小写 SHA-256 和换行以 UTF-8 拼接，再取整体 SHA-256 的前 16 位十六进制数。

每对在原始坐标比较相同尺寸的存档参照图和候选图。**完全相同**要求解码后的所有 RGBA8 值一致。**RGB ≤ 2**包含完全相同的图片对，每个 RGB 通道绝对差异均不超过 2。单独核查透明度。没有缩放、对齐搜索、调整裁剪或邻域容差。这些标准不代表产品的验收阈值。

| 存档 | 文件 | PNG | 图片对 | 完全相同 | RGB ≤ 2 | 最大 RGB 差 | 透明度不同的对数 | SHA-256 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [flutter-caret](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-caret/README.md) | 21 | 12 | 4 | 4 | 4 | 0 | 0 | `2eede678fdde9e7b` |
| [flutter-caret-proof](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-caret-proof/README.md) | 56 | 24 | 12 | 12 | 12 | 0 | 0 | `ebcf70fb677767b0` |
| [flutter-chip-avatar](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-chip-avatar/README.md) | 38 | 30 | 10 | 0 | 0 | 116 | 6 | `9e772e67f3a43367` |
| [flutter-focus-controls](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-focus-controls/README.md) | 231 | 160 | 92 | 60 | 60 | 176 | 0 | `52e84e7c69ed42a7` |
| [flutter-layer-blend](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-layer-blend/README.md) | 63 | 44 | 20 | 0 | 20 | 2 | 0 | `74dae746bec3d244` |
| [flutter-metric-lengths](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-metric-lengths/README.md) | 283 | 164 | 48 | 40 | 40 | 176 | 0 | `3a8859016365f83a` |
| [flutter-strut](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-strut/README.md) | 69 | 48 | 16 | 0 | 0 | 210 | 0 | `b7c5409adc23888e` |
| [flutter-strut-resets](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-strut-resets/README.md) | 496 | 280 | 112 | 0 | 0 | 210 | 0 | `2fe13028f7a657dc` |
| [flutter-theme](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-theme/README.md) | 10 | 8 | 2 | 0 | 0 | 176 | 0 | `fb9b08d17390abb9` |
| 合计 | 1267 | 770 | 316 | 116 | 136 | 210 | 6 | — |

对照涉及 580 个不同的 PNG 路径。其余 190 个包含旧候选图、无对应图的输入、顺序对照和合成示例。按尺寸与解码后的像素归并后，316 对路径得到 202 个不同的有序图片对，其中 86 对两侧相同。不同版本的观测相关，字体、视图及评分规则也不同。不能将完全相同的对数除以总对数当作覆盖率。

## 配对与诊断

| 目录后缀 | 参照与候选 | 应保留的结论 |
| --- | --- | --- |
| `caret`, `caret-proof` | `sdk` → `after`，`row-sdk` → `row-after`。证明数据按 `sdk` 与 `dui` 下相同的路径配对。 | 空输入框可以一致。[文本案例](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-caret/README.md)记录了包含字形时仍有差异。 |
| `chip-avatar`, `theme` | 相同名称的 `-flutter` 或 `-official` → `-gpui`。 | 6 个纸片样本的透明度也不同。分开图标槽位、字形和合成。此处仅有 2 对主题图。原始 134 张图片的报告范围更大。 |
| `focus-controls` | 依照[案例名](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/adapters/render-gpui/scripts/flutter-focus/controls.mts#L12)和[配对规则](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/adapters/render-gpui/scripts/flutter-focus/measure.mts#L49)，将指定、更改和缺省对应到直接值、更改值和移除值。除厚度外再比较缺省与对照。 | 92 次 RGB 差异像素数、超过 2 的数量及峰值均与[存档](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-focus-controls/direct.json)一致。放大镜 X 与光标高度全部相同。光标宽度和滚动条厚度移除后存在差异。圆角光标变体仍有差异。 |
| `layer-blend`, `strut` | `native` 和 `dui` 下相同的名称。 | 复核 `history.tsv` 和 `windows.tsv` 中 20 对图层和 16 对支撑行图的两侧文件哈希及窗口 RGB 计数。所有图层对都有小于等于容差却不为 0 的误差。段落行度量与字形像素分开。 |
| `metric-lengths` | 将 `native` 或 `controls` 与 `dui` 同名配对，每种尺寸和比例增加[三项删除对照](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/adapters/render-gpui/scripts/flutter-focus.test.mts#L44)。 | 8 处差异来自 `caretNoWidth` 与 `leftNoWidth`。不可从显式设置推断删除行为。 |
| `strut-resets` | [对照](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/adapters/render-gpui/scripts/strut-resets/measure.mts#L138)使用同名的 `before` 与 `given`，另有 `cold` → `given`、`absent` → `omitted`。 | 全部 490 个[文件哈希](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-strut-resets/results.json)一致。文件身份稳定，即使布局和绘制存在差异也可对照。分别保留全新运行和更新运行。 |

将其作为各自版本的回归示例。[新宿主对照](flutter-host-scenarios.md)应独立固定输入。禁止将参照几何、图片和评分输入转换或布局。
