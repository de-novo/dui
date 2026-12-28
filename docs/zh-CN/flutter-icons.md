[English](../en/flutter-icons.md) | 简体中文 | [한국어](../ko/flutter-icons.md)

# Flutter 图标标识、字体与变体

[字体](flutter-fonts.md) · [动画路径](flutter-animated-icons.md) · [包](flutter-packages.md) · [场景](flutter-resource-scenarios.md)

即便两个名称绘制相同，也保留原名。名称选择常量、平台取值器或图形。字体和码位可选出字形。这些信息都不能证明所选构建包含该字形或像素一致。

## 范围和标识核对


用[官方分析器](flutter-declarations.md) 求值 [`Icons`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart#L167)、[`CupertinoIcons`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/icons.dart#L63) 和 [`AnimatedIcons`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons_data.dart#L27) 的公开静态常量。比较 Flutter 3.50.4 的 `fd84ba6db81a704a5cc59ea539c3ecc244c930b3` 与 `material_ui` 1.5.0、`cupertino_ui` 1.1.1，两套库的 10,163 个名称及对照字段全部一致。其中 `IconData` 10,147 个、Cupertino 字符串常量 2 个、动画常量 14 个。检查 `IconData` 的字体族、包、回退、整数码位和方向标志，动画采样[另查](flutter-animated-icons.md)。另有 20 个自适应取值器。

| 指标 | [Material](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-material-icons.v1.json) | [Cupertino](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/cupertino-icons.v1.json) |
| --- | --- | --- |
| 字体族 | `MaterialIcons` | `packages/cupertino_icons/CupertinoIcons` |
| 名称 · 不同码位 · 不同字形 ID | 8,825 · 8,622 · 8,622 | 1,322 · 1,234 · 1,214 |
| 镜像名称 · 基本多文种平面外的名称 | 303 · 2,254 | 4 · 0 |
| 有别名的码位 · 组内名称 · 最大组 | 203 · 406 · 2 | 84 · 172 · 4 |
| 完整字体 `cmap` · 超出常量 · 所需码位缺失 | 8,667 · 45 · 0 | 1,274 · 40 · 0 |
| 含字形 0 的 `maxp.numGlyphs` | 8,661 | 1,257 |
| 与表中名称、码位或 RTL 不一致 | 0 | 0 |

[dui 表](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/icon-tables.mjs#L137) 的来源为 `31362466d292b7be3d21fdc77555391dcde00c32`。包括动画数据在内的 16 个记录哈希均与固定版 Flutter 文件一致。将每个非空样式列还原成常量名，双向核对。区分 `class_` 与 `class`。Material 的 2,235 个基础键中填充、轮廓、圆角、直角分别为 2,231、2,194、2,200、2,200。其余 115 项为不存在的组合。不可为填满笛卡尔积而生成不存在的名称。

Cupertino 中 `share` 和 `square_arrow_up` 共用 `U+F4CA`。[`share_up`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/icons.dart#L423) 使用 `U+F220`。在此文件中两个码位均到达字形 941。Material 有 2,230 个不同码位超过 `U+FFFF`。比较 Unicode 标量，保留准确的字体摘要，切勿在另一文件中复用字形索引。

## 独立文件核对


使用 [Material 归档版本](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/bin/internal/material_fonts.version) 及 [`cupertino_icons` 1.0.9](https://pub.dev/packages/cupertino_icons/versions/1.0.9) 的 [Cupertino 锁定项](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L229)。提取完整字体前后记录 SHA-256。此处不含字体文件。

| 输入 | SHA-256 |
| --- | --- |
| `fonts.zip` | `e56fa8e9bb4589fde964be3de451f3e5b251e4a1eafb1dc98d94add034dd5a86` |
| `MaterialIcons-Regular.otf` | `d9865b671a09d683d13a863089d8825e0f61a37696ce5d7d448bc8023aa62453` |
| `cupertino_icons-1.0.9.tar.gz` | `41e005c33bd814be4d3096aff55b1908d419fde52ca656c8c47719ec745873cd` |
| `CupertinoIcons.ttf` | `67c44fe9183b002e79dde7f6977e2988661c9a3e4a3c5fce968787efdbed823c` |

读取每个文件中存在的 Unicode [`cmap`](https://learn.microsoft.com/en-us/typography/opentype/spec/cmap) 格式 4 与 12 子表。排除字形 0，要求重叠项一致，并核对 [`maxp`](https://learn.microsoft.com/en-us/typography/opentype/spec/maxp) 的索引边界。两个文件的码位集合均与独立的 `fc-query` 字符集读取结果一致。轮廓、运行时选择、内嵌子集和渲染仍未验证。

## 平台选择与样式


每行三列都比较基本形式和后缀 `_outlined`、`_rounded`、`_sharp`。20 个 [SDK 取值器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart#L20) 的两个分支均与[验证表展开](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/icon-names.mjs#L43) 一致。取值器读取 `defaultTargetPlatform`。分别记录实际目标和主题平台。[判定脚本](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/content-verdicts.mjs#L141) 提供 `apple: false`，无法据此验证两个分支。

| `Icons.adaptive` | Android · Fuchsia · Linux · Windows | iOS · macOS |
| --- | --- | --- |
| `arrow_back` | `arrow_back` | `arrow_back_ios` |
| `arrow_forward` | `arrow_forward` | `arrow_forward_ios` |
| `flip_camera` | `flip_camera_android` | `flip_camera_ios` |
| `more` | `more_vert` | `more_horiz` |
| `share` | `share` | `ios_share` |

| 阶段 | 读取和验证 |
| --- | --- |
| [`Icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L76) · [主题](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_theme.dart#L64) | 先记录显式覆盖。[主题回退值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_theme_data.dart#L50) 为大小 24、填充 0、字重 400、等级 0、光学尺寸 48、黑色、不透明度 1、无阴影、关闭文字缩放。指定时断言填充在 `[0,1]`，字重和光学尺寸大于 0。`fontWeight` 和 `weight` 是独立输入。 |
| [缩放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L267) · [颜色](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L293) · [轴](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L307) | 启用缩放时由局部文字缩放器处理选定大小。空图标也保留可带标签的方框。字形颜色应用主题不透明度，指定混合模式时使用前景画笔。通用变体构造器传入 `FILL`、`wght`、`GRAD`、`opsz`。另查标签及字体范围。 |
| [方向](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L333) · [验证工具](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/icon-names.mjs#L35) | 在 RTL 中方向标志为真的字形绕中心水平翻转。保留外层语义标签和字形排除。验证工具将未限定的 Cupertino 族置于包限定名称前。用 SDK 请求的包限定名核对冲突。 |
| [模型](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/docs/en/source-model.md#L1085) · [读取器](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/crates/dui-native-map/src/content/widgets/values/styles.rs#L163) · [绘制](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/symbol/glyph.rs#L37) | 区分名称验证表与 Rust 自定义字形读取器。比较 `symbol` 标识、字符、字体族顺序和附带字节。先看文件分支再查已安装字体。[轴校验](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/symbol/glyph.rs#L57) 将已有轴约束到范围内，可拒绝可变字体不含的轴。缺字形、缺字体和空轮廓是不同结果。 |

## 构建时的字形子集决策


1. [工具](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L95) 要求字体清单、值为 `true` 的裁剪标志和非调试模式。[输入文件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L188) 必须存在、至少 12 字节且为支持的 MIME 类型。逐文件确认[裁剪或复制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/assets.dart#L156)。
2. 将[使用记录](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L106) 与包限定字体族和码位比较。缺少记录、[非常量使用](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L381)、[多文件图标字体族](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L305) 有失败路径。[字体族缺失](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L141) 单独记录。
3. 已包含但无使用记录的[已知字体族](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L277) 可能对 `MaterialIcons` 保留 57415，对 `packages/cupertino_icons/CupertinoIcons` 保留 62418。单有码位无法证明应用引用。独立于开发者安装的字体，对所选构建文件作同样的码位检查。
