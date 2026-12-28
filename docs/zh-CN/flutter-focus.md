[English](../en/flutter-focus.md) | 简体中文 | [한국어](../ko/flutter-focus.md)

# Flutter 焦点与遍历

[交互](flutter-interaction.md) · [快捷键](flutter-shortcuts.md) · [场景](flutter-interaction-scenarios.md) · [官方焦点指南](https://docs.flutter.dev/ui/interactivity/focus)

## 状态与时序

Flutter 3.50.4 中区分焦点节点、附着、组件、所属范围、获焦子项历史、主节点与语义焦点。分别在当下、待处理焦点更新后和布局后读取。

| 类型 | 取值 |
| --- | --- |
| `widgets.UnfocusDisposition` | `scope`, `previouslyFocusedChild` |
| `widgets.KeyEventResult` | `handled`, `ignored`, `skipRemainingHandlers` |
| `widgets.FocusHighlightMode` | `touch`, `traditional` |
| `widgets.FocusHighlightStrategy` | `automatic`, `alwaysTouch`, `alwaysTraditional` |
| `widgets.TraversalDirection` | `up`, `right`, `down`, `left` |
| `widgets.TraversalEdgeBehavior` | `closedLoop`, `leaveFlutterView`, `parentScope`, `stop` |

| 来源 | 待查预测 |
| --- | --- |
| [`Focus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L567) | 外部提供的节点仍可能收到组件设置。比较专用外部节点构造函数、[更新](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L655)、[换父](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L273)、[分离](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L223)与[内部释放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L610)。移动有键子树时保留标识。 |
| [`canRequestFocus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L541) · [`skipTraversal`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L494) | 直接请求需要本地标志和祖先许可。本地跳过或祖先禁止遍历后代会排除遍历候选，仍可能允许直接请求。获焦时关闭请求许可可恢复之前子项。 |
| [`requestFocus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1174) · [`autofocus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L166) | 无父且可请求的节点可推迟至换父。检查待定目标、键盘令牌、范围归属与已有焦点子项。[调度微任务](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1944)应用待处理自动聚焦，可能[回到根](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1973)并通知变化路径。 |
| [`unfocus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L921) | 默认范围释放可清空子项历史。上一子项方式移除当前节点并沿此前有效路径查找。原生 [Android 和 iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1673)排除[管理器挂起路径](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1865)。另记真实视图与输入连接生命周期。 |

## 顺序与方向移动

- [应用默认策略](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1833)使用阅读顺序。[顶部带](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1690)按矩形相交判定。比较同行 LTR 与 RTL、嵌套方向、零高节点及文字缩放后的几何。[组件顺序](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1440)保持后代顺序。[指定遍历](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1963)先次级排序，再将显式排序项置于无序项之前。核查同序值、数字和字典序组，以及混用类型时的调试断言。
- [范围默认值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1365)为顺序 `closedLoop`、方向 `stop`。分别检查[下一个与上一个](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L612)和[方向边缘](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1296)。离开视图会失焦并返回假。有无非根父级时测试向上委托。方向移动记录[候选几何](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L811)、[反转历史](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1122)、聚焦请求与[滚动至可见](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L205)。[文本字段](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2520)可阻止方向请求。

## 消息传递范围

有[主焦点](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2238)时分阶段合并结果。组内[已处理](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L98)优先于跳过，跳过优先于忽略。焦点管理器向[按键事件管理器](flutter-key-events.md)返回布尔值。记录两项结果。没有主焦点时在早期处理器之前返回假。

| 步骤 | `handled` | `ignored` | `skipRemainingHandlers` |
| --- | --- | --- | --- |
| [早期](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2246) | `true` | 主节点 | [仍进入节点循环](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2265) |
| [节点](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2275) | `true` | 下一祖先，随后晚期处理器 | [退出循环，仍可调用晚期处理器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2291) |
| [晚期](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2302) | `true` | `false` | `false` |

## 焦点、高亮与无障碍

移动端[初始高亮模式](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2377)取决于鼠标连接。对照[触摸与笔](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2192)、[Android 软键识别](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2206)、物理键及[强制策略](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2339)。在 [FocusableActionDetector](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1278)中分别检查焦点、悬停高亮、焦点高亮、[方向资格](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1377)和[启用的操作与快捷键](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1408)。独立于输入焦点读取语义树的无障碍焦点。
