[English](../en/flutter-edit-actions.md) | 简体中文 | [한국어](../ko/flutter-edit-actions.md)

# Flutter 编辑操作与异步结果

[编辑](flutter-editing.md) · [场景](flutter-edit-scenarios.md) · [服务](flutter-channels.md)

## 选择、菜单与剪贴板

在 Flutter 3.50.4 中，布局和滚动后对照[选择控制器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L330)与[浮层条目](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L1090)。记录两端手柄、工具栏、放大镜、选中文本边界、点按区域与命中结果。自定义构建器或系统菜单改变可用性。[操作条件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L2700)区分手柄控件与旧工具栏选项。前者有以下分支。

| 操作 | 可用性与待查结果 |
| --- | --- |
| [`copySelection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L2817) | 要求非折叠且未遮蔽的选区。工具栏复制后 Android 在有序终点折叠，iOS 在此分支保留选区。分别检查剪贴板写入与关闭工具栏。 |
| [`cutSelection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L2852) | 还需可写。剪贴板写入异步报告错误。失败报告前本地替换可能已发生。 |
| [`pasteText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L2889) | 菜单检查可写状态与剪贴板状态。操作在等待文本前后均检查可写及选区有效性。期间改变选择并核对实际替换范围。 |
| [`selectAllEnabled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L2724) | 要求可交互选择且内容非空。只读且遮蔽时排除。iOS 要求折叠选区，Android 排除已经全选的情况。 |
| [`CupertinoTextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1263) | 附加项模式取决于是否有文本。两者均显示时，若有[自定义后缀](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1386)则优先。有无文本时分别核查[清除](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1293)。点按处理器依赖启用状态。另测只读。 |

## 撤销和重做

1. [历史记录](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/undo_history.dart#L105)的间隔为 500 ms。[调度](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/undo_history.dart#L502)保留最新参数且不延长活动计时器。等[首次压栈](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/undo_history.dart#L233)完成，再于 0 和 499 ms 编辑。观察 500 ms 前、当时与之后。同一时间固定事件顺序。
2. 有当前记录时，[等待期间撤销](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/undo_history.dart#L118)取消待入栈操作并回到该项。计时结束后检查普通撤销与重做。[撤销后不同的新编辑](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/undo_history.dart#L427)丢弃前进分支。检查控制器标志、[iOS 管理器状态](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/undo_history.dart#L147)与焦点归属。
3. [编辑策略](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5923)拒绝无效选区。首次接受后仅改变选择不创建记录。iOS 此处跳过非折叠组合。Android 可接受并在[保存时清除组合](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5952)。回放经过用户编辑路径。重新检查过滤器和结果文本。

## 延迟到达的结果

| 来源 | 独立观测 |
| --- | --- |
| [`RawAutocomplete`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L484) · [`SearchAnchor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1030) | 让第二次查询先完成。前者等待后检查调用 ID 和文本变更，后者在此路径检查挂载状态。分开检查[调度查询](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L981)、所选项、控制器及浮层。旧结果覆盖是待测假设。 |
| [`CupertinoSearchTextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/search_field.dart#L458) | 默认清除仅在之前有文本时发送变更。对照自定义后缀回调与待完成的搜索。 |
| [拼写检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3106) | 检查[敏感字段排除](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3159)、服务可用性及显式或继承区域。返回空值、空结果、延迟及变化的区段。对照[结果源文本](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4709)、当前文本、装饰、菜单和选择。 |
| [手写](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L2504) | 比较手写笔、倒置笔和手指。区分 [Android 可用性](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/ScribePlugin.java#L100)、手势与请求以及 iOS [焦点](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L6446)、[占位符](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5363)与[标记文本](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterTextInputPlugin.mm#L1637)。识别需设备证据。 |
| [`commitContent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/InputConnectionAdaptor.java#L496) | 检查 API 25、权限、声明的 MIME 类型、可读数据和拒绝。[分派](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2303)在普通操作解码前选择插入。[回调](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3822)有 MIME 断言。观察应用自身响应。证据中省略内容字节和私有 URI。 |
