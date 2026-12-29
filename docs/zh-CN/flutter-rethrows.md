[English](../en/flutter-rethrows.md) | 简体中文 | [한국어](../ko/flutter-rethrows.md)

# Flutter 重新抛出与断言退出

[检查位置查询](flutter-guards.md) · [列与规则](flutter-guard-fields.md) · [对照用例](flutter-guard-runs.md) · [重新抛出](flutter-rethrows.md) · [构造检查](flutter-predicates.md)

[dui `1620d9deb`](https://github.com/de-novo/dui/tree/1620d9deb64b0aa56e2f20b23b3c8529b5359647) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`sites.tsv`](../evidence/flutter/3.50.4/guards/sites.tsv) · [`nested.tsv`](../evidence/flutter/3.50.4/guards/nested.tsv) · [`expressions.tsv`](../evidence/flutter/3.50.4/guards/expressions.tsv) · [`atoms.tsv`](../evidence/flutter/3.50.4/guards/atoms.tsv) · [`numbers.tsv`](../evidence/flutter/3.50.4/guards/numbers.tsv)

[Dart 重新抛出](https://dart.dev/language/error-handling#catch)传播捕获的失败。保留原始错误与栈、新观测位置和期间的清理。清理时的新错误可能中断此路径。区分尝试动作和结果。下列是未来受控运行的预测。

## 全部九处重新抛出

| 位置 | 单一变化 | 核查首次退出及效果顺序 |
| --- | --- | --- |
| <a id="gx0328"></a> [gx0328](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_isolate.dart#L105) · `_spawnPlatformIsolate` | 在原生创建边界对照成功请求与同步失败。 | 捕获后先关闭接收器再传播。已返回任务的后续完成属于另一步。 |
| <a id="gx1771"></a> [gx1771](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L380) · `material.ScaffoldMessengerState.showSnackBar` | 提供有效的后代脚手架。分别从操作和构建中请求提示条。 | 匹配的构建期失败可能在断言内产生替代诊断。处理结束仍继续时保留原异常。另查队列。 |
| <a id="gx2114"></a> [gx2114](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_io.dart#L157) · `NetworkImage._loadAsync` | 为 IO 图像路径提供本地响应字节。分别令传递和解码失败。 | 驱逐被调度为微任务。区分调度、重新抛出、清理请求和实际驱逐。 |
| <a id="gx2240"></a> [gx2240](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L384) · `painting.ImageCache.putIfAbsent` | 让新缓存键的加载器同步抛错。添加记录错误的回调再试。 | 无处理器时重新抛出。处理器正常返回时先传递错误与栈，再返回 `null`。另查后续图像流错误。 |
| <a id="gx2254"></a> [gx2254](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L791) · `AssetBundleImageProvider._loadAsync` | 使资源包缓冲加载抛出 `FlutterError`，再试成功加载后解码失败。 | 指定类型的捕获分支先驱逐键再重新抛出加载错误。解码位于保护块之后。检查两处边界的缓存状态。 |
| <a id="gx4084"></a> [gx4084](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2182) · `TextInput._loudlyHandleTextInputInvocation` | 提供模拟文本输入调用和失败响应。日志排除内容和个人数据。 | 检查等待的失败传播前的错误报告。报告和传播的错误可对应同一事件。 |
| <a id="gx4670"></a> [gx4670](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L2146) · `_InactiveElements._deactivateRecursively` | 让指定子树停用失败。对照正常递归停用。 | 失败子树清理先于传播。核查普通遍历是否继续及哪些后代改变。 |
| <a id="gx4786"></a> [gx4786](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L4613) · `widgets.Element.inflateWidget` | 分别令新元素挂载和带键非活动子项重新激活失败。 | 受保护子项先清理再传播。核查外层收尾与剩余父槽。较早的元素创建有不同边界。 |
| <a id="gx5957"></a> [gx5957](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1592) · `RawScrollbarState._debugCheckHasValidScrollPosition` | 在断言下对照多位置控制器与无关的位置读取失败。考虑前面的缺失客户端检查。 | 控制器缺失或至多一个位置时重新抛出。多个位置进入新诊断。外层断言本身可能跳过。 |

## 条件类型为 `Never` 的断言

其余 `5806` 个断言操作数静态类型为 `bool`。以下五个内联调用无法正常返回布尔值。核查断言前的可达性及关闭断言后的下一条语句。

| 位置 | 单一变化 | 核查首次退出及效果顺序 |
| --- | --- | --- |
| <a id="gx2478"></a> [gx2478](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/binding.dart#L911) · `_DefaultRootPipelineOwner.rootNode` | 尝试设置默认根管线所属方的节点。对照单独配置的所属方。 | 预计断言产生诊断。跳过时此设置器内没有剩余赋值。 |
| <a id="gx3160"></a> [gx3160](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L224) · `rendering.RenderInlineChildrenContainerDefaults.positionInlineChildren` | 提供比行内子项更多的框，对照数量相等。 | 检查首个子项不足处。即使跳过诊断仍到达提前返回。 |
| <a id="gx3360"></a> [gx3360](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1640) · `rendering.RenderSliver.childMainAxisPosition` | 到达分片基础主轴查询，比较具体覆盖。 | 跳过断言后剩 `0.0`。作为几何值采用前先记录实际实现。 |
| <a id="gx3363"></a> [gx3363](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1683) · `rendering.RenderSliver.applyPaintTransform` | 用已知矩阵检查基础分片绘制变换。 | 对照断言诊断与跳过后基础方法留下的矩阵。具体渲染对象可能覆盖。 |
| <a id="gx4214"></a> [gx4214](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L918) · `widgets.Actions.maybeFind` | 对照缺失动作、兼容动作和找到但不兼容请求泛型的动作。 | 可空模式可能先返回。若不匹配到达此处，对照诊断和之后的 `null` 返回。 |
