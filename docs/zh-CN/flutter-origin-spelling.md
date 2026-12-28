[English](../en/flutter-origin-spelling.md) | 简体中文 | [한국어](../ko/flutter-origin-spelling.md)

# Flutter 仅同名的构造参数对

[分析结果](flutter-origins.md) · [表格说明](flutter-origin-fields.md) · [系统和引擎](flutter-origin-system.md) · [对象值](flutter-origin-objects.md) · [几何与布局](flutter-origin-geometry.md) · [时序变化](flutter-origin-session.md)

[dui `448fb8562`](https://github.com/de-novo/dui/tree/448fb856256a5aec3d160c156a64726b565a467c) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

核对 `39` 个键的 `49` 对比较。由 [`spelling`](../evidence/flutter/3.50.4/origins/spelling.tsv) 的 `fs` 开始，从参数沿 [`steps`](../evidence/flutter/3.50.4/origins/steps.tsv) 的 `give`，再由候选成员沿 [`uses`](../evidence/flutter/3.50.4/origins/uses.tsv) 的 `take` 追踪。`33` 对两侧到达同一字段声明。其余 `16` 对要核对以下运算或平台选择。运行检查仍为 `unverified`。

[`keys`](../evidence/flutter/3.50.4/origins/keys.tsv) · [`dispatch`](../evidence/flutter/3.50.4/origins/dispatch.tsv) · [`bindings`](../evidence/flutter/3.50.4/origins/bindings.tsv) · [`members`](../evidence/flutter/3.50.4/origins/members.tsv) · [`writes`](../evidence/flutter/3.50.4/origins/writes.tsv) · [`uses`](../evidence/flutter/3.50.4/origins/uses.tsv) · [`spelling`](../evidence/flutter/3.50.4/origins/spelling.tsv) · [`steps`](../evidence/flutter/3.50.4/origins/steps.tsv)

## 读回前的转换

| ID | `fr` | `fs` | 来源与限制 | 核对建议 |
| --- | --- | --- | --- | --- |
| `FO58` | `fr0286` | `fs00005` | 弧度[方向](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L125)与距离生成两个分量。取值器用 `atan2(dy, dx)`。 | 组合 `0, π/2, 2π` 与距离 `1, 0, −1`。按容差比较分量与归一化角度。保留有符号零，避免推断零向量方向。 |
| `FO59` | `fr0259`, `fr0261–0262` | `fs00344`, `fs00347`, `fs00352` | `Color.from` 将 `a` 与 `g` 存为双精度值。旧取值器经[舍入和限幅](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L221)提取字节。`fromRGBO` 的不透明度经透明度字节读回。 | 固定色彩空间，对照 `0, 0.5, 1`。中点字节为 `128`，不透明度读回 `128/255`。独立检查原浮点值。 |
| `FO60` | `fr0278–0279` | `fs00363–00364` | 原始描述符在[原生初始化](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/image_descriptor.cc#L154)前[存储尺寸](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L9057)。[延迟读取](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L9085)可填充空缓存。 | 使用尺寸相同的有效原始与编码样本。成功构造后比较首次与重复读取。区分创建失败与缓存值。 |
| `FO61` | `fr1232–1233` | `fs02910–02911` | [InkDecoration](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_decoration.dart#L337) 在构造体内使用设值器。装饰必传且可空。可见性默认 `true`。相等时可跳过写入。 | 传入 `null`，替换两次装饰并隐藏。只在实际改变时核对绘制器释放及重绘请求。 |
| `FO62` | `fr1860` | `fs03634` | [RefreshProgressIndicator](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L1312) 经 `CircularProgressIndicator` 向 `ProgressIndicator` 转交可选参数。取值器也经过两层父级读取。 | 在浅色和深色主题下比较省略、显式 `null` 与指定颜色。分别核对绘制的轨道和周围背景。 |

## 选择与构造

| ID | `fr` | `fs` | 来源与限制 | 核对建议 |
| --- | --- | --- | --- | --- |
| `FO63` | `fr2314` | `fs04384` | [亮度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L435)依次回退到传入配色和 `light`。冲突触发断言。取值器读取最终配色，也可能由种子生成。 | 分别试均省略、仅深色方案、仅请求深色、匹配和冲突。种子冲突与叠加决定分开检查。 |
| `FO64` | `fr2469`, `fr2473` | `fs04702–04703`, `fs04707–04708`, `fs04712–04713`, `fs04717–04718` | 无名工厂重定向至 `material2018`。[平台选择](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L217)分别填补缺项。平台为空时需两套主题。[`material2021`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/typography.dart#L195) 在选择后应用方案色。 | 在 Android 与 iOS 交叉 `2014, 2018, 2021`，再测 `null` 平台的单侧与双侧覆盖。反转亮度后核对字体、展示、正文与装饰颜色。 |
| `FO65` | `fr2593` | `fs04727–04728`, `fs05107` | 公开图像提供者重定向到[移动实现](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_io.dart#L25)。两者默认 `1.0`。`fs04728` 属于排除文件。 | 在固定密度下对同一本地样本比较 `1, 2`。分别检查提供者缩放、设备密度、解码像素与网络可用性。 |
| `FO66` | `fr2520–2521` | `fs04820`, `fs04823`, `fs04838`, `fs04842` | `fromLTRB` 创建 `Border`，`fromSTEB` 创建 `BorderDirectional`。均转交[上下边](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_border.dart#L76)，默认 `BorderSide.none`。 | 各边赋不同色。反转方向，核对仅方向边对调且上下边保持。 |
| `FO67` | `fr2562–2563` | `fs04930`, `fs04937` | [对称边距](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/edge_insets.dart#L428)将纵横值分别复制到相对边。取值器求各边之和。默认均为 `0`。 | 纵向 `3`、横向 `5` 应得 `6` 和 `10`。传给要求非负内边距的组件前先逐边比较。 |
| `FO68` | `fr2645`, `fr2649`, `fr3379` | `fs05215`, `fs05222`, `fs06767` | `TextScaler.linear` [断言系数非负](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_scaler.dart#L79)。[绘制器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L648)与[媒体数据](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L248)断言指定缩放器时旧系数应为 `1.0`。两者都读取所选缩放器。 | 测试系数 `0, 1, 2`，再试冲突组合及单独的非线性缩放器。分别核对 `scale(12)`、`scale(32)` 和布局。条件中的字段读取无法确定返回值。 |

## 构造后更新

| ID | `fr` | `fs` | 来源与限制 | 核对建议 |
| --- | --- | --- | --- | --- |
| `FO69` | `fr2753`, `fr2755`, `fr2757–2758`, `fr2769–2772` | `fs05321`, `fs05382`, `fs05393–05396`, `fs05398–05399` | [八次赋值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L377)配置三个绘制器。光标初始偏移为 `Offset.zero`，选择样式为 `max` 与 `tight`。选择与自动纠正绘制器共用字段声明。 | 给 `selectionColor` 和 `promptRectColor` 赋不同值。交换再清空一项。保留两个接收者路径。有光标颜色时才开启光标显示。 |
| `FO70` | `fr2700`, `fr2720` | `fs05428`, `fs05608` | [直接配置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/image_filter_config.dart#L152)存储滤镜，其他配置可返回 `null`。[背景创建](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1226)断言 `filter` 与 `filterConfig` 恰有一项。 | 分别检查单项、全无和全有。只有解析器时记录上下文及结果。单独检查[旧取值器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1270)的断言与强制读取。 |
| `FO71` | `fr2917–2921` | `fs05725–05729` | [五次写入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2537)处理矩阵、原点、对齐、方向及滤镜质量。仅 `transform` 只写。[设值器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2617)复制变化的矩阵。 | 赋值后修改原矩阵再赋值。固定几何并反转方向对齐。分别检查有效变换、语义与命中。 |
| `FO72` | `fr2914` | `fs05850` | [行装饰](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L537)接受 `null` 并提供不可修改列表，缺省时为空。替换时释放旧绘制器并同步缓存长度。 | 比较缺失、空列表、空项和短于行数的列表。核对[末端检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L1488)，区分替换与原地修改。 |
| `FO73` | `fr3695` | `fs06952` | [追踪](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L419)优先用最近报告的偏移，再取继承的初值，默认 `0`。移除全部位置监听器时清除保存的偏移。 | 设初始 `12`。两个客户端依次报告 `40`、`80`。先移除后者再移除前者。余一个时应为 `80`，之后为 `12`。 |
| `FO74` | `fr3524`, `fr3533` | `fs07250`, `fs07258` | 两种动画经 `MatrixTransition` 到达 `AnimatedWidget.listenable`。[缩放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L363)把值应用到两轴，[旋转](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L402)乘以 `2π`。 | 在 `0, 0.25, 1` 对照矩阵、中心与命中。即使数值相同也记录动画期间和完成后的[滤镜质量](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L323)。 |
