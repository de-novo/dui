[English](../en/flutter-images.md) | 简体中文 | [한국어](../ko/flutter-images.md)

# Flutter 图片选择、解码与缓存证据

[资源包含](flutter-assets.md) · [绘制](flutter-paint.md) · [布局](flutter-layout.md) · [场景](flutter-resource-scenarios.md)

[`Image.asset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L736) 提供 `scale` 时选用 [`ExactAssetImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1890)，否则由 [`AssetImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L272) 读取元数据。指定包时添加键前缀。按显式包、配置包再根包的顺序选择。[局部配置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L68) 使用周围资源包及设备像素比，缺少比率时取 1.0。记录包、选中键与缩放比例构成的[解析缓存键](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L710)。

## 密度选择


1. [工具](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L954) 从直接父目录提取比率。[目录匹配](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L111) 使用以小写 `x` 结尾的数值后缀。记录实际匹配，包括非常规后缀。不要从文件名或任意祖先推断比率。
2. [候选映射](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L328) 中缺少候选比率表示 1.0。相同比率的后项替换前项。无候选列表、空列表或配置比率为空时以 1.0 请求主键。加载该键仍可能失败。
3. [精确匹配](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L360) 优先。范围外选唯一相邻端点。位于两个值之间且设备比率小于 2.0 时选上限。达到或超过 2.0 时选择最近端点，距离相等取下限。设备密度提高时也可能选到较小资源。

| 变体 / DPR | 0.5 | 1 | 1.01 | 1.5 | 1.99 | 2 | 2.01 | 2.5 | 2.51 | 3 | 5 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `1, 3` | 1 | 1 | 3 | 3 | 3 | 1 | 3 | 3 | 3 | 3 | 3 |
| `1, 4` | 1 | 1 | 4 | 4 | 4 | 1 | 1 | 1 | 4 | 4 | 4 |
| `1, 1.5, 2, 3, 4` | 1 | 1 | 1.5 | 1.5 | 2 | 2 | 2 | 2 | 3 | 3 | 4 |
| `2, 3` | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 3 | 3 | 3 |
| `1, 2.5, 3` | 1 | 1 | 2.5 | 2.5 | 2.5 | 2.5 | 2.5 | 2.5 | 2.5 | 3 | 3 |

在固定版本中用有序向上取值或距离最小化独立核对区间选择。`0.5, 1, 1.5, 2, 2.5, 3, 3.5, 4` 的 255 个非空子集在从 0.25 到 5、间隔 0.25 的 20 个比率下共做 5,100 次静态比较，均一致。精确匹配 1,024 次，低于下限 749 次，高于上限 1,514 次，低密度区间内 689 次，其余区间内 1,124 次。另与已发布的 6 个[双变体预期](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/painting/image_resolution_test.dart#L211) 一致。此次核对没有运行 Flutter。

## 解码目标与几何


[`ResizeImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1269) 通过断言要求至少一个维度。`Image.asset`、`Image.file`、`Image.memory` 和 `Image.network` 可传入正缓存尺寸，`useLogicalCacheSize` 默认为假。两维均省略时[辅助方法](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1329) 返回底层提供者。使用逻辑尺寸时，[有效尺寸](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1477) 乘以配置比率或 1.0 后向上取整。键包括提供者键、有效尺寸、策略及放大选项。

| 原始 | 请求 | 计算目标 | 原因 |
| --- | --- | --- | --- |
| `400 × 200` | `exact · 600 × 100` | `400 × 100` | [默认](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1400) 关闭放大时分别限制各指定维度。 |
| `400 × 200` | `fit · 600 × 100` | `200 × 100` | [适配](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1414) 在舍入误差内保持比例。 |
| `400 × 200` | `fit · 600 × 600 · allowUpscaling` | `600 × 300` | [两个上限](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1431) 共同限制结果。 |
| `400 × 200` | `exact · 41 × ∅ · DPR 2.5 · useLogicalSize` | `103 × 51` | `102.5 → 103` 后截断缺失高度的小数部分。 |
| `300 × 200` | `exact · ∅ × 51` | `77 × 51` | [描述符](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L9113) 对缺失宽度 76.5 四舍五入。 |
| `400 × 1` | `fit · 1 × ∅` | `1 × 0` | 截断可能在[正目标断言](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2580) 前产生零。单独记录该诊断及禁用断言时的行为。 |

计算目标来自源码算术。独立检查解码器实际尺寸及[渲染约束](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/image.dart#L353)。无约束时，解码为 300 × 150 且比例为 3 的资源可请求 100 × 50 逻辑单位。绘制适配及裁剪随后由[目标区域](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/image.dart#L424) 决定。

## 提供者与帧寿命

| 层级 | 依据与反例 |
| --- | --- |
| [`FileImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1686) · [`MemoryImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1766) · [`NetworkImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_io.dart#L175) | 类型检查后分别比较文件路径与比例、字节列表相等性与比例、URL 与比例及请求头映射相等性。同一路径可对应改变的字节。内容相同的不同字节列表可以不相等。单独保留内容身份。不要记录私密请求头或为补缺发起网络请求。 |
| [`ScrollAwareImageProvider`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_aware_image_provider.dart#L85) · [`ImageCache`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L320) | 已有结果的流或 `containsKey` 查到的键可直接交给提供者。上下文消失后可停止新请求。快速滚动时新解析可能延至后续帧。比较挂接监听前后的缓存状态。 |
| [限制](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L18) · [标志](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L447) | 默认保留上限为 1,000 项及 100 MiB。[计量](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L113) 按宽 × 高 × 4。分别检查 `pending`、`keepAlive` 及 `live`。仅存活的条目可由 `putIfAbsent` 复用但 `containsKey` 不包含。[大图片](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L285) 可能显示而不保留。这些限制不能约束整个进程内存。 |
| [流替换](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L1318) · [构建器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L1476) | 流键相同时可跳过替换。`gaplessPlayback` 默认为假。新流可清除显示图像或按要求保留旧内容。记录首帧、同步交付及数据块。先调用帧构建器再调用加载构建器。[错误构建器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L1418) 可以返回另一子树。 |

[多帧图片](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L1059) 应采集编解码帧数、重复次数、解码帧时长、监听器、经过时间及展示索引。重复次数 -1 允许无限循环。解码可在[测试时钟](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/flutter-host/test/host_test.dart#L89) 外完成。仅有稳定组件树不足以确定显示帧。

## dui 验证工具的传递范围


在[固定内容表](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/input/content.v1.json#L26) 中图片输入经提供者和包装器传递。[验证读取器](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/content-actions.mjs#L119) 处理嵌套图片或非空文本来源。表内对资源包、包名、显式比例、网络请求头、调整尺寸或无缝播放标志没有独立操作。该提供者行还缺少 `ResizeImage.useLogicalSize`。`FadeInImage` 占位及图片语义也需独立证据。此处空操作只针对该表，报告丢失前须核对其他证据路径。

[转换](flutter-conversion.md) 反例为两个包以不同密度提供同名资源。比较不同字节与比例、版本化模型中的图片引用、[布局](flutter-layout.md)、[GPUI](flutter-traces.md) 及独立宿主图像。若仅保留源字符串，变体身份保持未解析。捕获的帧无法还原丢弃的选择过程。
