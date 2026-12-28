[English](../en/flutter-input.md) | 简体中文 | [한국어](../ko/flutter-input.md)

# Flutter 输入与辅助交互检查

[交互跟踪](flutter-interaction.md)将移动指针、键盘和焦点判定关联到[场景](flutter-interaction-scenarios.md)。

[移动编辑](flutter-editing.md)通过[编辑场景](flutter-edit-scenarios.md)跟踪控制器、IME 连接、表单、选择和撤销。

各用例采用 [Flutter 3.50.4](flutter-audit.md) 与[场景记录](flutter-scenarios.md)。以下均为拟议检查。分别观察初始帧、原始事件、目标、获胜识别器或意图、回调、接受的模型变化、下一帧与[语义](flutter-semantics.md)。提供的操作可能没有处理器，处理器可以拒绝变化，已接受的变化也可能不可见。

## 输入变量

逐手势保留设备、视图 ID、时间、指针 ID、按键、坐标及其空间。记录键标识、重复、修饰键与合成事件。编辑时对前后值脱敏并记录范围、方向和亲和性。只改变所选宿主和源码支持的值。

| 取值域 | Σ | SDK 名称 |
| --- | --- | --- |
| `dart:ui.PointerDeviceKind` | 6 | `touch`, `mouse`, `stylus`, `invertedStylus`, `trackpad`, `unknown` |
| `dart:ui.PointerChange` | 10 | `cancel`, `add`, `remove`, `hover`, `down`, `move`, `up`, `panZoomStart`, `panZoomUpdate`, `panZoomEnd` |
| `dart:ui.PointerSignalKind` | 5 | `none`, `scroll`, `scrollInertiaCancel`, `scale`, `unknown` |
| `gestures.DragStartBehavior` | 2 | `down`, `start` |
| `rendering.HitTestBehavior` | 3 | `deferToChild`, `opaque`, `translucent` |
| `rendering.PlatformViewHitTestBehavior` | 3 | `opaque`, `translucent`, `transparent` |
| `dart:ui.SemanticsHitTestBehavior` | 3 | `defer`, `opaque`, `transparent` |
| `dart:ui.KeyEventDeviceType` | 5 | `keyboard`, `directionalPad`, `gamepad`, `joystick`, `hdmi` |
| `widgets.KeyEventResult` | 3 | `handled`, `ignored`, `skipRemainingHandlers` |
| `widgets.FocusHighlightMode` | 2 | `touch`, `traditional` |
| `widgets.FocusHighlightStrategy` | 3 | `automatic`, `alwaysTouch`, `alwaysTraditional` |
| `widgets.TraversalDirection` | 4 | `up`, `right`, `down`, `left` |
| `widgets.TraversalEdgeBehavior` | 4 | `closedLoop`, `leaveFlutterView`, `parentScope`, `stop` |
| `dart:ui.ViewFocusState` | 2 | `unfocused`, `focused` |
| `dart:ui.ViewFocusDirection` | 3 | `undefined`, `forward`, `backward` |
| `dart:ui.TextAffinity` | 2 | `upstream`, `downstream` |
| `services.TextInputAction` | 13 | `none`, `unspecified`, `done`, `go`, `search`, `send`, `next`, `previous`, `continueAction`, `join`, `route`, `emergencyCall`, `newline` |
| `services.TextCapitalization` | 4 | `words`, `sentences`, `characters`, `none` |
| `services.SelectionChangedCause` | 8 | `tap`, `doubleTap`, `longPress`, `forcePress`, `keyboard`, `toolbar`, `drag`, `stylusHandwriting` |
| `services.MaxLengthEnforcement` | 3 | `none`, `enforced`, `truncateAfterCompositionEnds` |
| `services.TextInputType` | 13 | `text`, `multiline`, `number`, `phone`, `datetime`, `emailAddress`, `url`, `visiblePassword`, `name`, `streetAddress`, `none`, `webSearch`, `twitter` |

[文本输入类型](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L96)行列出 13 个该类型常量。数字构造还有 `signed`、`decimal` 和 `password`，各默认 `false`。将 8 种布尔组合与实际键盘可用性核对。[硬件事件处理](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L411)还需要[逻辑和物理键标识](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart)。SDK 声明 444 个逻辑与 269 个物理键常量。保留未知键与重映射。避免将各列表直接做笛卡尔积。

## 初始条件与分派

- [`Listener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7187) 的 12 项输入含 9 个原始回调，命中策略默认 `deferToChild`。[`MouseRegion`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7329) 初始为 `opaque = true` 和 `MouseCursor.defer`。光标与鼠标区域遮挡独立于指针命中行为检查。
- [`GestureDetector`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L238) 的 66 个参数含 58 个回调名称。省略[命中策略](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1572)时无子项为 `translucent`，有子项为 `deferToChild`。拖动默认 `start`。语义排除和触控板滚动缩放默认关闭。[识别器检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L309)拒绝平移与缩放并存，或双轴拖动与平移或缩放并存。核对检查所用的开始、更新和结束回调。
- [`Focus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L126) 默认不自动聚焦并包含语义。[`FocusNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L456) 默认接受请求、参与遍历并允许后代执行二者。作用域的顺序遍历默认 `closedLoop`，方向遍历默认 `stop`。核对祖先有效限制与[策略组](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2099)。
- [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L839) 的 77 个参数中必须有 `controller`、`focusNode`、`style`、`cursorColor` 与 `backgroundCursorColor`。从可编辑、未遮蔽文本开始。区分[编辑值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1000)与[插入、删除、替换和非文本增量](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing_delta.dart)。

## 输入用例

| ID | 入口 | 刺激 | 对照 |
| --- | --- | --- | --- |
| A01 | [`GestureBinding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/binding.dart#L407) | 在内部按下，移动目标，移到外部释放，再以取消复测。 | 记录按下时选中路径、移动复用及释放或取消时清除，对比移动后新指针。 <a id="case-a01"></a> |
| A02 | [`GestureArenaManager`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart#L117) | 在滚动中嵌套两个点击目标，围绕拖动阈值移动并插入保持。 | 追踪参与、关闭、接受、拒绝、待处理清扫与释放。按下本身不能证明点击。 <a id="case-a02"></a> |
| A03 | [`PointerSignalResolver`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/pointer_signal_resolver.dart#L62) | 在嵌套滚动边缘滚轮，再注入触控板平移缩放序列。 | 分开首个匹配信号处理器、连续手势归属、滚动增量单位与缩放因子。 <a id="case-a03"></a> |
| A04 | [`TapRegion`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/tap_region.dart) | 设置同组字段及外部按钮，切换内外、消费与禁用点击。 | 比较外部按下与释放回调、焦点和下层手势。外部消费默认关闭。 <a id="case-a04"></a> |
| A05 | [`FocusNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1158) | 附加前请求，附加后遍历，跳过遍历后直接请求。移除聚焦子项。 | 核对待处理请求、主焦点、祖先焦点及更新后的恢复。跳过遍历后仍可能接受直接请求。 <a id="case-a05"></a> |
| A06 | [`FocusManager`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2219) | 聚焦子项返回各种按键结果，加入祖先及前置、后置处理器。 | 核对子项到根的顺序。`ignored` 继续，`handled` 消费，`skipRemainingHandlers` 中断该链。此版本未处理时仍可能执行后置处理器。 <a id="case-a06"></a> |
| A07 | [`Shortcuts`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L824) · [`Actions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L729) | 重映射逻辑键，以其他物理键复测并禁用局部操作。 | 记录触发条件、解析意图、分发器、启用检查、调用次数及字段是否接受文本。 <a id="case-a07"></a> |
| A08 | [`TextEditingController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L231) | 设置完整编辑值，只替换文本，移动选区，再试超长端点。 | 核对监听通知、选区方向、组合清除及[范围拒绝](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L363)。分开程序更改和用户回调。 <a id="case-a08"></a> |
| A09 | [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4753) | 以组合区间输入韩文，仅改变区间，提交再撤销。 | 追踪前后文本、组合收起、格式化器顺序与更改回调次数。区分已提交与组合中文本。 <a id="case-a09"></a> |
| A10 | [`LengthLimitingTextInputFormatter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L447) | 在上限使用连接表情和组合符，再粘贴覆盖反向选区。 | 逐策略比较字素数、UTF-16 选区偏移及截断时机。 <a id="case-a10"></a> |
| A11 | [`TextInputAction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3964) | 测试提交、前进、后退与换行。用自定义完成处理和只读字段复测。 | 测量回调顺序、组合、焦点变化、连接状态及实际文本。记录不支持的平台操作组合。 <a id="case-a11"></a> |
| A12 | [`SemanticsController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L392) | 分别以指针、键盘和语义激活同一按钮，禁用及阻止用户操作后复测。 | 分派前核对可用操作、处理次数、状态变化和焦点。阻止语义操作不能判定指针送达。 <a id="case-a12"></a> |
| A13 | [`MergeSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7988) | 组合带标签控件与文本，再引入冲突的子操作。 | 记录合并标签、剩余标志、操作归属与歧义。合并节点可表示多个渲染对象。 <a id="case-a13"></a> |
| A14 | [`BlockSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8008) · [`ExcludeSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8046) | 内容上打开模态层，再将子项标为装饰。用透明绘制复测。 | 核对范围内前序兄弟、被排除后代、保留焦点目标和命中路径。绘制列表本身不足以证明这些。 <a id="case-a14"></a> |
| A15 | [`IndexedSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8101) | 插入无编号分隔符与第二个委托，滚出、返回并反转。 | 比较构建索引、语义偏移、可见范围、总数和遍历顺序，检查遗漏和重复。 <a id="case-a15"></a> |
| A16 | [`SemanticsNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L4212) | 把带遍历标识的子项移入叠层，反向排序后分离遍历父项。 | 对照实际父项、遍历父项、命中顺序、变换和节点丢失，标明不可用查询。 <a id="case-a16"></a> |
| A17 | [`SemanticsProperties`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1806) | 尝试级别 0、1、6 和 7。分别提供两种标签、遗漏链接标志或使用空链接目标。 | 记录触发的断言与阶段，区分无链接与空 URI。 <a id="case-a17"></a> |
| A18 | [`SemanticsRole`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L162) | 破坏标签归属、选中两个单选项、重复地标标签，再给出正常及异常进度范围。 | 比较更新断言、诊断、节点存在及保留值。只查非空会遗漏重复标签。 <a id="case-a18"></a> |
| A19 | [`MinimumTapTargetGuideline`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/accessibility.dart#L116) | 分别置于中心与滚动边界，逐轴独立测试 43、44、47、48。 | 记录逻辑尺寸、适用指南、已评估或跳过状态与原因。旋转和文字放大后复测。 <a id="case-a19"></a> |
| A20 | [`LabeledTapTargetGuideline`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/accessibility.dart#L230) | 保持像素不变，改变语义标签与实时更新，再改变主题和字号。 | 分别检查标签存在、描述质量、实际播报、文字对比度和焦点框裁切。 <a id="case-a20"></a> |

## 独立证据

1. 在固定帧，所选版本的 [`testWidgets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L153) 默认启用语义。记录实际句柄和视图。使用 [`TestGesture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_pointer.dart#L446) 与 [`TestTextInput`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L40) 合成输入。区分[模拟遍历](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L117)与设备焦点顺序。
2. Flutter [测试指南](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/accessibility.dart#L785)使用逻辑单位，Android 为 48 × 48，iOS 为 44 × 44。[尺寸评估器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/accessibility.dart#L140)可跳过合并、隐藏、链接、不可点击及边界节点。检查实际变换并报告每项跳过原因。固定字体、缩放和主题后单测文字对比度。跳过不能计为通过。
3. [Android 桥接](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/view/AccessibilityBridge.java#L841)结合[角色配置](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/view/RoleConfiguratorFactory.java#L28)映射标识、遍历和边界。[iOS 对象](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/SemanticsObject.mm#L990)组合特征并提供[激活和调整](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/SemanticsObject.mm#L866)。分别在各目标上核对真实播报、键盘或开关导航、平台视图与输入法。缺少这些证据时保持未验证。

使用官方[无障碍测试指南](https://docs.flutter.dev/ui/accessibility/accessibility-testing)与[焦点指南](https://docs.flutter.dev/ui/interactivity/focus)作为流程。出现冲突时核对固定 SDK 与所选应用。
