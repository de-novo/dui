[English](../en/flutter-callback-scenarios.md) | 简体中文 | [한국어](../ko/flutter-callback-scenarios.md)

# Flutter 回调场景

结合[回调形状](flutter-callables.md)与[宿主限制](flutter-host.md)。以下为固定源码的预期。交互、时序、像素及无障碍效果均未验证。仅使用受控的本地数据。任意闭包或不可用依赖保留为未解析。

每例记录源码位置、初始所有者和帧、触发、调用顺序及次数、去敏参数结构、返回或失败、完成顺序、挂载状态、下次所有者输入、帧及语义。与无动作对照比较。尽可能固定时钟及调度阶段。组件重建、回调调用和应用效果分别取证。

## 同步控制和归属

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| J01 | [`ButtonStyleButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L242) · `onPressed` × `onLongPress` | 分别组合缺省及提供，再点击和长按。任一回调存在即启用按钮。短按不能证明长按回调执行。 |
| J02 | [`ToggleableStateMixin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/toggleable.dart#L243) · `tristate = true`, `false → true → null → false` | 依次移除回调、设置记录器、从父级回送请求值。记录器本身不足以证明值已提交。对比选中、混合及禁用语义。 |
| J03 | [`FormFieldState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L733) · [`validate`](https://api.flutter.dev/flutter/widgets/FormFieldState/validate.html) · `forceErrorText`, `validator`, [`onSaved`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L683) | 对比空值、空字符串、消息及强制错误。强制值绕过验证器。区分空错误字符串和空值，另行调用保存。 |
| J04 | [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3964) · [`onSubmitted`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4006) · [`onChanged`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4816) | 编辑、仅改变选择、提交。对比默认完成与修改文本的完成回调。分别检查完成后提交时的文本及焦点变化。使用合成非敏感文本。 |
| J05 | [`NotificationListener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/notification_listener.dart#L132) · [`dispatchNotification`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L3512) | 嵌套两个监听器。改变最近监听器的类型、存在性和布尔结果。仅匹配且返回真的处理函数停止这条冒泡路径。独立检查外层次数。 |
| J06 | [`FocusManager`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2276) · [`KeyEventResult`](https://api.flutter.dev/flutter/widgets/KeyEventResult.html) | 比较 `ignored`、`handled` 和 `skipRemainingHandlers`。分开追踪祖先遍历、后期处理及最终处理标记。焦点链中止仍可能允许后续处理。 |
| J07 | [`CallbackShortcuts`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L1220) · `0`, `1`, `2` | 让零个、一个和两个不同激活条件匹配同一事件。常规路径尝试所有匹配绑定。记录遍历顺序和调用。单个已处理结果可能包含多次调用。 |
| J08 | [`DragTarget`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L758) · [`didDrop`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L794) | 使用兼容的合成数据，进入时接受或拒绝，再离开或放下。分开记录候选成员、拒绝、离开及接受。允许进入不能证明已完成放下。 |

## 构建器、延迟完成和替换

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| J09 | [`SliverChildBuilderDelegate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L548) · [`NullableIndexedWidgetBuilder`](https://api.flutter.dev/flutter/widgets/NullableIndexedWidgetBuilder.html) | 测试负索引、范围内子项、空值、抛错构建器及等于显式总数的索引。区分未调用、子项、空结果和错误组件。未请求的延迟子项未知。 |
| J10 | [`WidgetsApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1557) · `routes`, `pageRouteBuilder`, `onGenerateRoute`, [`onUnknownRoute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1593) | 对非根名称使用受控处理器比较命中和未命中。分别记录查询、路由工厂、页面构建器及首个绘制子项。假定回退前先比较[初始路由处理](flutter-routes.md)。 |
| J11 | [`RawAutocomplete`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L494) · [`AutocompleteOptionsBuilder`](https://api.flutter.dev/flutter/widgets/AutocompleteOptionsBuilder.html) | 文本改变两次，后请求先完成，早请求后完成。仅选择变化及销毁时重试。对比调用与实际应用的选项。等待后核查请求代次、文本变化和挂载条件。 |
| J12 | [`Dismissible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L548) · `confirmDismiss` | 阈值低于 1 时对已完成移动测试无处理器、真、假、空值或错误。缺省允许下一步，空结果否决。抛错另记。阈值为 1 时预期在确认前反向。 |
| J13 | [`RefreshIndicatorState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/refresh_indicator.dart#L566) · [`show`](https://api.flutter.dev/flutter/material/RefreshIndicatorState/show.html) | 吸附或刷新中调用两次再完成受控任务。比较等待对象身份、调用次数、指示器消失和错误传播。成功、失败和销毁分别运行。 |
| J14 | [`CupertinoSliverRefreshControl`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/refresh.dart#L500) · [`0.1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/refresh.dart#L448) · [`done`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/refresh.dart#L551) | 从拖动达到精确触发距离，分别提供或省略处理器。分开布局及帧后调用。完成后比较回缩至超过及等于触发距离十分之一的情况。触觉能力缺失记为宿主限制。 |
| J15 | [`FutureBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L612) · [`callbackIdentity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L639) | 替换等待中的异步对象，再以数据或错误完成旧对象。比较当前回调身份及销毁后可能的快照。忽略过期完成无法证明底层操作已取消。 |
| J16 | [`StreamBuilderBase`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L111) · [`afterData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L136) | 比较无流、连接、连续数据、错误、替换及关闭。记录订阅、摘要更新、取消及实际构建帧。一帧可汇总多个事件。 |
