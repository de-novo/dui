English | [简体中文](../zh-CN/flutter-args-widgets-l-p.md) | [한국어](../ko/flutter-args-widgets-l-p.md)

# Flutter arguments · `widgets L–P`

[Lookup and notation](flutter-arguments.md) · [Callback IDs](flutter-signatures.md) · [Enums](flutter-enums.md) · [Checks](flutter-checks.md)

Flutter 3.50.4. Each group links its first declaration. Read lines and columns in that file. `N` and `P` are required named and positional inputs. `n` and `p` are optional. `↑` follows a super parameter, `→` a factory target, `∅` no expression there, `?` an implementation to inspect. `a` and `t` in the last column locate assertions and throws.

## widgets · L

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`LabeledGlobalKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L205) | `C L205C3` | `P _debugLabel String?` | — |
| `LabeledGlobalKey.toString` | `M L213C3` | — | — |
| [`LabeledTapTargetEvaluation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart#L233) | `Cu L233C3` | — | — |
| `LabeledTapTargetEvaluation.evaluate` | `Mu L238C3` | `P binding WidgetsBinding` | — |
| [`LayoutBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/layout_builder.dart#L382) | <a id="args-layoutbuilder"></a> `C L382C3` | `n key Key? ↑∅` · `N builder Widget Function(BuildContext, BoxConstraints) F242` | — |
| `LayoutBuilder.createRenderObject` | `M L385C3` | `P context BuildContext` | — |
| [`LayoutChangedNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/notification_listener.dart#L175) | `C L175C3` | — | — |
| [`LayoutId.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2627) | <a id="args-layoutid"></a> `C L2627C3` | `n key Key?` · `N id Object` · `N child Widget` | — |
| `LayoutId.applyParentData` | `M L2637C3` | `P renderObject RenderObject` | `a2639C5` |
| `LayoutId.debugFillProperties` | `M L2650C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`LeafRenderObjectElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L7079) | `C L7079C3` | `P widget LeafRenderObjectWidget` | — |
| `LeafRenderObjectElement.forgetChild` | `M L7082C3` | `P child Element` | `a7084C5` |
| `LeafRenderObjectElement.insertRenderObjectChild` | `M L7088C3` | `P child RenderObject` · `P slot Object?` | `a7090C5` |
| `LeafRenderObjectElement.moveRenderObjectChild` | `M L7093C3` | `P child RenderObject` · `P oldSlot Object?` · `P newSlot Object?` | `a7095C5` |
| `LeafRenderObjectElement.removeRenderObjectChild` | `M L7098C3` | `P child RenderObject` · `P slot Object?` | `a7100C5` |
| `LeafRenderObjectElement.debugDescribeChildren` | `M L7103C3` | — | — |
| [`LeafRenderObjectWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1946) | `C L1946C3` | `n key Key? ↑∅` | — |
| `LeafRenderObjectWidget.createElement` | `M L1950C3` | — | — |
| [`LexicalFocusOrder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1885) | `C L1885C3` | `P order String` | — |
| `LexicalFocusOrder.doCompare` | `M L1897C3` | `P other LexicalFocusOrder` | — |
| `LexicalFocusOrder.debugFillProperties` | `M L1900C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`LimitedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3380) | <a id="args-limitedbox"></a> `C L3380C3` | `n key Key? ↑∅` · `n maxWidth double =double.infinity→Infinity` · `n maxHeight double =double.infinity→Infinity` · `n child Widget? ↑∅` | `a3388C8 a3389C8` |
| `LimitedBox.createRenderObject` | `M L3399C3` | `P context BuildContext` | — |
| `LimitedBox.updateRenderObject` | `M L3404C3` | `P context BuildContext` · `P renderObject RenderLimitedBox` | — |
| `LimitedBox.debugFillProperties` | `M L3411C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`LinuxWindowRegistrar.register`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_linux.dart#L239) | `Mu L239C3` | `N viewId int` · `N windowHandle Pointer<Void>` · `N viewHandle Pointer<Void>` | — |
| `LinuxWindowRegistrar.unregister` | `Mu L261C3` | `P viewId int` | — |
| [`ListBody.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4609) | <a id="args-listbody"></a> `C L4609C3` | `n key Key? ↑∅` · `n mainAxis Axis =Axis.vertical` · `n reverse bool =false` · `n children List<Widget> ↑=list[]` | — |
| `ListBody.createRenderObject` | `M L4636C3` | `P context BuildContext` | — |
| `ListBody.updateRenderObject` | `M L4641C3` | `P context BuildContext` · `P renderObject RenderListBody` | — |
| [`ListenableBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L1132) | <a id="args-listenablebuilder"></a> `C L1132C3` | `n key Key? ↑∅` · `N listenable Listenable` · `N builder TransitionBuilder Widget Function(BuildContext, Widget?) F143` · `n child Widget?` | — |
| `ListenableBuilder.build` | `M L1171C3` | `P context BuildContext` | — |
| [`Listener.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7188) | <a id="args-listener"></a> `C L7188C3` | `n key Key? ↑∅` · `n onPointerDown PointerDownEventListener void Function(PointerDownEvent)? F011` · `n onPointerMove PointerMoveEventListener void Function(PointerMoveEvent)? F169` · `n onPointerUp PointerUpEventListener void Function(PointerUpEvent)? F021` · `n onPointerHover PointerHoverEventListener void Function(PointerHoverEvent)? F076` · `n onPointerCancel PointerCancelEventListener void Function(PointerCancelEvent)? F167` · `n onPointerPanZoomStart PointerPanZoomStartEventListener void Function(PointerPanZoomStartEvent)? F171` · `n onPointerPanZoomUpdate PointerPanZoomUpdateEventListener void Function(PointerPanZoomUpdateEvent)? F172` · `n onPointerPanZoomEnd PointerPanZoomEndEventListener void Function(PointerPanZoomEndEvent)? F170` · `n onPointerSignal PointerSignalEventListener void Function(PointerSignalEvent)? F173` · `n behavior HitTestBehavior =HitTestBehavior.deferToChild` · `n child Widget? ↑∅` | — |
| `Listener.createRenderObject` | `M L7249C3` | `P context BuildContext` | — |
| `Listener.updateRenderObject` | `M L7265C3` | `P context BuildContext` · `P renderObject RenderPointerListener` | — |
| `Listener.debugFillProperties` | `M L7280C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ListView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1308) | <a id="args-listview"></a> `C L1308C3` | `n key Key? ↑∅` · `n scrollDirection Axis ↑=Axis.vertical` · `n reverse bool ↑=false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n shrinkWrap bool ↑=false` · `n padding EdgeInsetsGeometry? ↑∅` · `n itemExtent double?` · `n itemExtentBuilder ItemExtentBuilder double? Function(int, SliverLayoutDimensions)? F035` · `n prototypeItem Widget?` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `nd cacheExtent double? ↑∅` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` · `n children List<Widget> =list[]` · `n semanticChildCount int?` · `n dragStartBehavior DragStartBehavior ↑=DragStartBehavior.start` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior? ↑∅` · `n restorationId String? ↑∅` · `n clipBehavior Clip ↑=Clip.hardEdge` · `n hitTestBehavior HitTestBehavior ↑=HitTestBehavior.opaque` | `a1357C8` |
| `ListView.builder` | `C L1371C3` | `n key Key? ↑∅` · `n scrollDirection Axis ↑=Axis.vertical` · `n reverse bool ↑=false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n shrinkWrap bool ↑=false` · `n padding EdgeInsetsGeometry? ↑∅` · `n itemExtent double?` · `n itemExtentBuilder ItemExtentBuilder double? Function(int, SliverLayoutDimensions)? F035` · `n prototypeItem Widget?` · `N itemBuilder NullableIndexedWidgetBuilder Widget? Function(BuildContext, int) F014` · `n findChildIndexCallback ChildIndexGetter int? Function(Key)? F009` · `n itemCount int?` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `nd cacheExtent double? ↑∅` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` · `n semanticChildCount int?` · `n dragStartBehavior DragStartBehavior ↑=DragStartBehavior.start` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior? ↑∅` · `n restorationId String? ↑∅` · `n clipBehavior Clip ↑=Clip.hardEdge` · `n hitTestBehavior HitTestBehavior ↑=HitTestBehavior.opaque` | `a1439C8 a1440C8 a1441C8` |
| `ListView.separated` | `C L1457C3` | `n key Key? ↑∅` · `n scrollDirection Axis ↑=Axis.vertical` · `n reverse bool ↑=false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n shrinkWrap bool ↑=false` · `n padding EdgeInsetsGeometry? ↑∅` · `n itemExtentBuilder ItemExtentBuilder double? Function(int, SliverLayoutDimensions)? F035` · `N itemBuilder NullableIndexedWidgetBuilder Widget? Function(BuildContext, int) F014` · `nd findChildIndexCallback ChildIndexGetter int? Function(Key)? F009` · `n findItemIndexCallback ChildIndexGetter int? Function(Key)? F009` · `N separatorBuilder IndexedWidgetBuilder Widget Function(BuildContext, int) F058` · `N itemCount int` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `nd cacheExtent double? ↑∅` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` · `n dragStartBehavior DragStartBehavior ↑=DragStartBehavior.start` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior? ↑∅` · `n restorationId String? ↑∅` · `n clipBehavior Clip ↑=Clip.hardEdge` · `n hitTestBehavior HitTestBehavior ↑=HitTestBehavior.opaque` | `a1565C8 a1566C8` |
| `ListView.custom` | `C L1597C3` | `n key Key? ↑∅` · `n scrollDirection Axis ↑=Axis.vertical` · `n reverse bool ↑=false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n shrinkWrap bool ↑=false` · `n padding EdgeInsetsGeometry? ↑∅` · `n itemExtent double?` · `n prototypeItem Widget?` · `n itemExtentBuilder ItemExtentBuilder double? Function(int, SliverLayoutDimensions)? F035` · `N childrenDelegate SliverChildDelegate` · `nd cacheExtent double? ↑∅` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` · `n semanticChildCount int? ↑∅` · `n dragStartBehavior DragStartBehavior ↑=DragStartBehavior.start` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior? ↑∅` · `n restorationId String? ↑∅` · `n clipBehavior Clip ↑=Clip.hardEdge` · `n hitTestBehavior HitTestBehavior ↑=HitTestBehavior.opaque` | `a1633C8` |
| `ListView.buildChildLayout` | `M L1728C3` | `P context BuildContext` | — |
| `ListView.debugFillProperties` | `M L1743C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ListWheelChildBuilderDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L179) | `C L179C3` | `N builder NullableIndexedWidgetBuilder Widget? Function(BuildContext, int) F014` · `n childCount int?` | — |
| `ListWheelChildBuilderDelegate.build` | `M L198C3` | `P context BuildContext` · `P index int` | — |
| `ListWheelChildBuilderDelegate.shouldRebuild` | `M L210C3` | `P oldDelegate ListWheelChildBuilderDelegate` | — |
| [`ListWheelChildDelegate.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L59) | `Ma L59C3` | `P context BuildContext` · `P index int` | — |
| `ListWheelChildDelegate.trueIndexOf` | `M L66C3` | `P index int` | — |
| `ListWheelChildDelegate.shouldRebuild` | `Ma L75C3` | `P oldDelegate ListWheelChildDelegate` | — |
| [`ListWheelChildListDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L101) | `C L101C3` | `N children List<Widget>` | — |
| `ListWheelChildListDelegate.build` | `M L110C3` | `P context BuildContext` · `P index int` | — |
| `ListWheelChildListDelegate.shouldRebuild` | `M L118C3` | `P oldDelegate ListWheelChildListDelegate` | — |
| [`ListWheelChildLoopingListDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L145) | `C L145C3` | `N children List<Widget>` | — |
| `ListWheelChildLoopingListDelegate.trueIndexOf` | `M L154C3` | `P index int` | — |
| `ListWheelChildLoopingListDelegate.build` | `M L157C3` | `P context BuildContext` · `P index int` | — |
| `ListWheelChildLoopingListDelegate.shouldRebuild` | `M L165C3` | `P oldDelegate ListWheelChildLoopingListDelegate` | — |
| [`ListWheelElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L837) | `C L837C3` | `P widget ListWheelViewport` | — |
| `ListWheelElement.update` | `M L857C3` | `P newWidget ListWheelViewport` | — |
| `ListWheelElement.performRebuild` | `M L874C3` | — | — |
| `ListWheelElement.retrieveWidget` | `M L895C3` | `P index int` | — |
| `ListWheelElement.childExistsAt` | `M L907C3` | `P index int` | — |
| `ListWheelElement.createChild` | `M L910C3` | `P index int` · `N after RenderBox?` | `a+914C7` |
| `ListWheelElement.removeChild` | `M L924C3` | `P child RenderBox` | `a+928C7 a+930C7 a+932C7` |
| `ListWheelElement.updateChild` | `M L936C3` | `P child Element?` · `P newWidget Widget?` · `P newSlot Object?` | — |
| `ListWheelElement.insertRenderObjectChild` | `M L951C3` | `P child RenderObject` · `P slot int` | `a954C5 a959C5` |
| `ListWheelElement.moveRenderObjectChild` | `M L962C3` | `P child RenderObject` · `P oldSlot int` · `P newSlot int` | `a967C5` |
| `ListWheelElement.removeRenderObjectChild` | `M L970C3` | `P child RenderObject` · `P slot int` | `a972C5` |
| `ListWheelElement.visitChildren` | `M L976C3` | `P visitor ElementVisitor void Function(Element) F015` | — |
| `ListWheelElement.forgetChild` | `M L983C3` | `P child Element` | — |
| [`ListWheelScrollView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L580) | <a id="args-listwheelscrollview"></a> `C L580C3` | `n key Key? ↑∅` · `n controller ScrollController?` · `n physics ScrollPhysics?` · `n diameterRatio double =RenderListWheelViewport.defaultDiameterRatio→2.0` · `n perspective double =RenderListWheelViewport.defaultPerspective→0.003` · `n offAxisFraction double =0.0` · `n useMagnifier bool =false` · `n magnification double =1.0` · `n overAndUnderCenterOpacity double =1.0` · `N itemExtent double` · `n squeeze double =1.0` · `n onSelectedItemChanged ValueChanged void Function(int)? F004` · `n renderChildrenOutsideViewport bool =false` · `n clipBehavior Clip =Clip.hardEdge` · `n hitTestBehavior HitTestBehavior =HitTestBehavior.opaque` · `n restorationId String?` · `n scrollBehavior ScrollBehavior?` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n changeReportingBehavior ChangeReportingBehavior =ChangeReportingBehavior.onScrollUpdate` · `N children List<Widget>` | `a603C8 a604C8 a605C8 a606C8 a607C8 a608C8 a609C8 a610C8` |
| `ListWheelScrollView.useDelegate` | `C L616C3` | `n key Key? ↑∅` · `n controller ScrollController?` · `n physics ScrollPhysics?` · `n diameterRatio double =RenderListWheelViewport.defaultDiameterRatio→2.0` · `n perspective double =RenderListWheelViewport.defaultPerspective→0.003` · `n offAxisFraction double =0.0` · `n useMagnifier bool =false` · `n magnification double =1.0` · `n overAndUnderCenterOpacity double =1.0` · `N itemExtent double` · `n squeeze double =1.0` · `n onSelectedItemChanged ValueChanged void Function(int)? F004` · `n renderChildrenOutsideViewport bool =false` · `n clipBehavior Clip =Clip.hardEdge` · `n hitTestBehavior HitTestBehavior =HitTestBehavior.opaque` · `n restorationId String?` · `n scrollBehavior ScrollBehavior?` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n changeReportingBehavior ChangeReportingBehavior =ChangeReportingBehavior.onScrollUpdate` · `N childDelegate ListWheelChildDelegate` | `a639C8 a640C8 a641C8 a642C8 a643C8 a644C8 a645C8 a646C8` |
| `ListWheelScrollView.createState` | `M L745C3` | — | — |
| [`ListWheelViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L1003) | <a id="args-listwheelviewport"></a> `C L1003C3` | `n key Key? ↑∅` · `n diameterRatio double =RenderListWheelViewport.defaultDiameterRatio→2.0` · `n perspective double =RenderListWheelViewport.defaultPerspective→0.003` · `n offAxisFraction double =0.0` · `n useMagnifier bool =false` · `n magnification double =1.0` · `n overAndUnderCenterOpacity double =1.0` · `N itemExtent double` · `n squeeze double =1.0` · `n renderChildrenOutsideViewport bool =false` · `N offset ViewportOffset` · `N childDelegate ListWheelChildDelegate` · `n clipBehavior Clip =Clip.hardEdge` | `a1031C8 a1032C8 a1033C8 a1034C8 a1035C8 a1036C8 a1037C8` |
| `ListWheelViewport.createElement` | `M L1083C3` | — | — |
| `ListWheelViewport.createRenderObject` | `M L1086C3` | `P context BuildContext` | — |
| `ListWheelViewport.updateRenderObject` | `M L1105C3` | `P context BuildContext` · `P renderObject RenderListWheelViewport` | — |
| [`LiveTextInputStatusNotifier.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L3916) | `C L3916C3` | `n value LiveTextInputStatus =LiveTextInputStatus.unknown` | — |
| `LiveTextInputStatusNotifier.update` | `M L3922C3` | — | — |
| `LiveTextInputStatusNotifier.addListener` | `M L3959C3` | `P listener VoidCallback void Function() F003` | — |
| `LiveTextInputStatusNotifier.removeListener` | `M L3970C3` | `P listener VoidCallback void Function() F003` | — |
| `LiveTextInputStatusNotifier.didChangeAppLifecycleState` | `M L3978C3` | `P state AppLifecycleState` | — |
| `LiveTextInputStatusNotifier.dispose` | `M L3991C3` | — | — |
| [`LocalHistoryEntry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L709) | `C L709C3` | `n onRemove VoidCallback void Function()? F001` · `n impliesAppBarDismissal bool =true` | — |
| `LocalHistoryEntry.remove` | `M L725C3` | — | `a728C5` |
| [`LocalHistoryRoute.addLocalHistoryEntry`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L751) | `M L751C3` | `P entry LocalHistoryEntry` | `a883C5` |
| `LocalHistoryRoute.removeLocalHistoryEntry` | `M L898C3` | `P entry LocalHistoryEntry` | `a903C5 a904C5 a913C7` |
| `LocalHistoryRoute.willPop` | `Md L929C3` | — | — |
| `LocalHistoryRoute.didPop` | `M L949C3` | `P result T?` | `a953C7` |
| [`Localizations.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L479) | <a id="args-localizations"></a> `C L479C3` | `n key Key? ↑∅` · `N locale Locale` · `N delegates List<LocalizationsDelegate<dynamic>>` · `n child Widget?` · `n isApplicationLevel bool =false` | `a486C8` |
| `Localizations.override` | `F L493C3` | `n key Key?` · `N context BuildContext` · `n locale Locale?` · `n delegates List<LocalizationsDelegate<dynamic>>?` · `n child Widget?` | — |
| `Localizations.localeOf` | `Ms L557C3` | `P context BuildContext` | `a565C5 t!+567C9 t!+574C9` |
| `Localizations.maybeLocaleOf` | `Ms L583C3` | `P context BuildContext` | — |
| `Localizations.of` | `Ms L603C3` | `P context BuildContext` · `P type Type` | — |
| `Localizations.createState` | `M L624C3` | — | — |
| `Localizations.debugFillProperties` | `M L627C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`LocalizationsDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L114) | `C L114C3` | — | — |
| `LocalizationsDelegate.isSupported` | `Ma L118C3` | `P locale Locale` | — |
| `LocalizationsDelegate.load` | `Ma L124C3` | `P locale Locale` | — |
| `LocalizationsDelegate.shouldReload` | `Ma L132C3` | `P old LocalizationsDelegate<T>` | — |
| `LocalizationsDelegate.toString` | `M L154C3` | — | — |
| [`LocalizationsResolver.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L754) | `C L754C3` | `N supportedLocales Iterable<Locale>` · `n locale Locale?` · `n localeListResolutionCallback LocaleListResolutionCallback Locale? Function(List<Locale>?, Iterable<Locale>)? F029` · `n localeResolutionCallback LocaleResolutionCallback Locale? Function(Locale?, Iterable<Locale>)? F030` · `n localizationsDelegates Iterable<LocalizationsDelegate<Object?>>?` | — |
| `LocalizationsResolver.dispose` | `M L787C3` | — | — |
| `LocalizationsResolver.update` | `M L793C3` | `N locale Locale?` · `N localeListResolutionCallback LocaleListResolutionCallback Locale? Function(List<Locale>?, Iterable<Locale>)? F029` · `N localeResolutionCallback LocaleResolutionCallback Locale? Function(Locale?, Iterable<Locale>)? F030` · `N localizationsDelegates Iterable<LocalizationsDelegate<Object?>>?` · `N supportedLocales Iterable<Locale>` | — |
| `LocalizationsResolver.didChangeLocales` | `M L866C3` | `P locales List<Locale>?` | — |
| `LocalizationsResolver.toString` | `M L907C3` | — | — |
| [`LogicalKeySet.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L291) | `C L291C3` | `P key1 LogicalKeyboardKey` · `p key2 LogicalKeyboardKey? ↑∅` · `p key3 LogicalKeyboardKey? ↑∅` · `p key4 LogicalKeyboardKey? ↑∅` | — |
| `LogicalKeySet.fromSet` | `C L298C3` | `P keys Set<LogicalKeyboardKey>` | — |
| `LogicalKeySet.accepts` | `M L316C3` | `P event KeyEvent` · `P state HardwareKeyboard` | — |
| `LogicalKeySet.debugDescribeKeys` | `M L350C3` | — | — |
| `LogicalKeySet.debugFillProperties` | `M L368C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`LongPressDraggable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L411) | <a id="args-longpressdraggable"></a> `C L411C3` | `n key Key? ↑∅` · `N child Widget` · `N feedback Widget` · `n data T? ↑∅` · `n axis Axis? ↑∅` · `n childWhenDragging Widget? ↑∅` · `n feedbackOffset Offset ↑=Offset.zero` · `n dragAnchorStrategy DragAnchorStrategy Offset Function(Draggable<Object>, BuildContext, Offset) F128 ↑=fn childDragAnchorStrategy` · `n maxSimultaneousDrags int? ↑∅` · `n onDragStarted VoidCallback void Function()? F001 ↑∅` · `n onDragUpdate DragUpdateCallback void Function(DragUpdateDetails)? F020 ↑∅` · `n onDraggableCanceled DraggableCanceledCallback void Function(Velocity, Offset)? F183 ↑∅` · `n onDragEnd DragEndCallback void Function(DraggableDetails)? F158 ↑∅` · `n onDragCompleted VoidCallback void Function()? F001 ↑∅` · `n hapticFeedbackOnStart bool =true` · `n ignoringFeedbackSemantics bool ↑=true` · `n ignoringFeedbackPointer bool ↑=true` · `n delay Duration =kLongPressTimeout` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int)? F034 ↑∅` · `n hitTestBehavior HitTestBehavior ↑=HitTestBehavior.deferToChild` · `n rootOverlay bool ↑=false` | — |
| `LongPressDraggable.createRecognizer` | `M L446C3` | `P onStart GestureMultiDragStartCallback Drag? Function(Offset) F081` | — |
| [`LookupBoundary.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/lookup_boundary.dart#L71) | <a id="args-lookupboundary"></a> `C L71C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `LookupBoundary.dependOnInheritedWidgetOfExactType` | `Ms L76C3` | `P context BuildContext` · `n aspect Object?` | — |
| `LookupBoundary.getInheritedWidgetOfExactType` | `Ms L108C3` | `P context BuildContext` · `n aspect Object?` | — |
| `LookupBoundary.getElementForInheritedWidgetOfExactType` | `Ms L131C3` | `P context BuildContext` | — |
| `LookupBoundary.findAncestorWidgetOfExactType` | `Ms L159C3` | `P context BuildContext` | — |
| `LookupBoundary.findAncestorStateOfType` | `Ms L184C3` | `P context BuildContext` | — |
| `LookupBoundary.findRootAncestorStateOfType` | `Ms L208C3` | `P context BuildContext` | — |
| `LookupBoundary.findAncestorRenderObjectOfType` | `Ms L230C3` | `P context BuildContext` | — |
| `LookupBoundary.visitAncestorElements` | `Ms L254C3` | `P context BuildContext` · `P visitor ConditionalElementVisitor bool Function(Element) F099` | — |
| `LookupBoundary.visitChildElements` | `Ms L270C3` | `P context BuildContext` · `P visitor ElementVisitor void Function(Element) F015` | — |
| `LookupBoundary.debugIsHidingAncestorWidgetOfExactType` | `Ms L285C3` | `P context BuildContext` | `a291C5` |
| `LookupBoundary.debugIsHidingAncestorStateOfType` | `Ms L308C3` | `P context BuildContext` | `a314C5` |
| `LookupBoundary.debugIsHidingAncestorRenderObjectOfType` | `Ms L331C3` | `P context BuildContext` | `a340C5` |
| `LookupBoundary.updateShouldNotify` | `M L357C3` | `P oldWidget InheritedWidget` | — |

## widgets · M

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`MagnifierController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/magnifier.dart#L150) | `C L150C3` | `n animationController AnimationController?` | — |
| `MagnifierController.show` | `M L222C3` | `N context BuildContext` · `N builder WidgetBuilder Widget Function(BuildContext) F005` · `n debugRequiredFor Widget?` · `n below OverlayEntry?` | — |
| `MagnifierController.hide` | `M L264C3` | `n removeFromOverlay bool =true` | — |
| `MagnifierController.removeFromOverlay` | `Mt L293C3` | — | — |
| `MagnifierController.shiftWithinBounds` | `Ms L309C3` | `N rect Rect` · `N bounds Rect` | `a327C5 a331C5` |
| [`MagnifierDecoration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/magnifier.dart#L360) | `C L360C3` | `n opacity double =1.0` · `n shadows List<BoxShadow>?` · `n shape ShapeBorder =RoundedRectangleBorder()` | — |
| `MagnifierDecoration.==` | `M L413C3` | `P other Object` | — |
| [`MagnifierInfo.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/magnifier.dart#L44) | `C L44C3` | `N globalGesturePosition Offset` · `N caretRect Rect` · `N fieldBounds Rect` · `N currentLineBoundaries Rect` | — |
| `MagnifierInfo.==` | `M L74C3` | `P other Object` | — |
| `MagnifierInfo.toString` | `M L90C3` | — | — |
| [`Matrix4Tween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L177) | `C L177C3` | `n begin Matrix4? ↑∅` · `n end Matrix4? ↑∅` | — |
| `Matrix4Tween.lerp` | `M L184C3` | `P t double` | `a186C5 a187C5` |
| [`MatrixTransition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L272) | <a id="args-matrixtransition"></a> `C L272C3` | `n key Key? ↑∅` · `N animation Animation<double>` · `N onTransform TransformCallback Matrix4 Function(double) F213` · `n alignment Alignment =Alignment.center` · `n filterQuality FilterQuality?` · `n child Widget?` | — |
| `MatrixTransition.build` | `M L314C3` | `P context BuildContext` | — |
| [`MediaQuery.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L1310) | <a id="args-mediaquery"></a> `C L1310C3` | `n key Key? ↑∅` · `N data MediaQueryData` · `N child Widget` | — |
| `MediaQuery.removePadding` | `C L1313C3` | `n key Key? ↑∅` · `N context BuildContext` · `n removeLeft bool =false` · `n removeTop bool =false` · `n removeRight bool =false` · `n removeBottom bool =false` · `N child Widget` | — |
| `MediaQuery.removeViewInsets` | `C L1351C3` | `n key Key? ↑∅` · `N context BuildContext` · `n removeLeft bool =false` · `n removeTop bool =false` · `n removeRight bool =false` · `n removeBottom bool =false` · `N child Widget` | — |
| `MediaQuery.removeViewPadding` | `C L1387C3` | `n key Key? ↑∅` · `N context BuildContext` · `n removeLeft bool =false` · `n removeTop bool =false` · `n removeRight bool =false` · `n removeBottom bool =false` · `N child Widget` | — |
| `MediaQuery.applyTextStyleOverrides` | `Ms L1422C3` | `n key Key?` · `N lineHeightScaleFactorOverride double?` · `N letterSpacingOverride double?` · `N wordSpacingOverride double?` · `N paragraphSpacingOverride double?` · `N child Widget` | `a+1448C9` |
| `MediaQuery.fromWindow` | `Msd L1462C3` | `n key Key?` · `N child Widget` | — |
| `MediaQuery.fromView` | `Ms L1486C3` | `n key Key?` · `N view FlutterView` · `N child Widget` | — |
| `MediaQuery.withNoTextScaling` | `Ms L1504C3` | `n key Key?` · `N child Widget` | `a+1516C9` |
| `MediaQuery.withClampedTextScaling` | `Ms L1525C3` | `n key Key?` · `n minScaleFactor double =0.0` · `n maxScaleFactor double =double.infinity→Infinity` · `N child Widget` | `a1542C5 a1543C5 a1544C5 a1545C5 a+1549C9` |
| `MediaQuery.of` | `Ms L1570C3` | `P context BuildContext` | — |
| `MediaQuery.maybeOf` | `Ms L1607C3` | `P context BuildContext` | — |
| `MediaQuery.sizeOf` | `Ms L1644C3` | `P context BuildContext` | — |
| `MediaQuery.maybeSizeOf` | `Ms L1658C3` | `P context BuildContext` | — |
| `MediaQuery.widthOf` | `Ms L1672C3` | `P context BuildContext` | — |
| `MediaQuery.maybeWidthOf` | `Ms L1682C3` | `P context BuildContext` | — |
| `MediaQuery.heightOf` | `Ms L1693C3` | `P context BuildContext` | — |
| `MediaQuery.maybeHeightOf` | `Ms L1704C3` | `P context BuildContext` | — |
| `MediaQuery.orientationOf` | `Ms L1715C3` | `P context BuildContext` | — |
| `MediaQuery.maybeOrientationOf` | `Ms L1725C3` | `P context BuildContext` | — |
| `MediaQuery.devicePixelRatioOf` | `Ms L1735C3` | `P context BuildContext` | — |
| `MediaQuery.maybeDevicePixelRatioOf` | `Ms L1745C3` | `P context BuildContext` | — |
| `MediaQuery.textScaleFactorOf` | `Msd L1755C3` | `P context BuildContext` | — |
| `MediaQuery.maybeTextScaleFactorOf` | `Msd L1772C3` | `P context BuildContext` | — |
| `MediaQuery.textScalerOf` | `Ms L1791C3` | `P context BuildContext` | — |
| `MediaQuery.maybeTextScalerOf` | `Ms L1802C3` | `P context BuildContext` | — |
| `MediaQuery.platformBrightnessOf` | `Ms L1813C3` | `P context BuildContext` | — |
| `MediaQuery.maybePlatformBrightnessOf` | `Ms L1824C3` | `P context BuildContext` | — |
| `MediaQuery.paddingOf` | `Ms L1835C3` | `P context BuildContext` | — |
| `MediaQuery.maybePaddingOf` | `Ms L1846C3` | `P context BuildContext` | — |
| `MediaQuery.viewInsetsOf` | `Ms L1857C3` | `P context BuildContext` | — |
| `MediaQuery.maybeViewInsetsOf` | `Ms L1868C3` | `P context BuildContext` | — |
| `MediaQuery.systemGestureInsetsOf` | `Ms L1879C3` | `P context BuildContext` | — |
| `MediaQuery.maybeSystemGestureInsetsOf` | `Ms L1890C3` | `P context BuildContext` | — |
| `MediaQuery.viewPaddingOf` | `Ms L1901C3` | `P context BuildContext` | — |
| `MediaQuery.maybeViewPaddingOf` | `Ms L1912C3` | `P context BuildContext` | — |
| `MediaQuery.alwaysUse24HourFormatOf` | `Ms L1923C3` | `P context BuildContext` | — |
| `MediaQuery.maybeAlwaysUse24HourFormatOf` | `Ms L1934C3` | `P context BuildContext` | — |
| `MediaQuery.accessibleNavigationOf` | `Ms L1945C3` | `P context BuildContext` | — |
| `MediaQuery.maybeAccessibleNavigationOf` | `Ms L1956C3` | `P context BuildContext` | — |
| `MediaQuery.invertColorsOf` | `Ms L1967C3` | `P context BuildContext` | — |
| `MediaQuery.maybeInvertColorsOf` | `Ms L1978C3` | `P context BuildContext` | — |
| `MediaQuery.highContrastOf` | `Ms L1989C3` | `P context BuildContext` | — |
| `MediaQuery.maybeHighContrastOf` | `Ms L1999C3` | `P context BuildContext` | — |
| `MediaQuery.onOffSwitchLabelsOf` | `Ms L2010C3` | `P context BuildContext` | — |
| `MediaQuery.maybeOnOffSwitchLabelsOf` | `Ms L2021C3` | `P context BuildContext` | — |
| `MediaQuery.disableAnimationsOf` | `Ms L2032C3` | `P context BuildContext` | — |
| `MediaQuery.maybeDisableAnimationsOf` | `Ms L2043C3` | `P context BuildContext` | — |
| `MediaQuery.reduceMotionOf` | `Ms L2054C3` | `P context BuildContext` | — |
| `MediaQuery.maybeReduceMotionOf` | `Ms L2065C3` | `P context BuildContext` | — |
| `MediaQuery.boldTextOf` | `Ms L2076C3` | `P context BuildContext` | — |
| `MediaQuery.maybeBoldTextOf` | `Ms L2086C3` | `P context BuildContext` | — |
| `MediaQuery.supportsAnnounceOf` | `Ms L2097C3` | `P context BuildContext` | — |
| `MediaQuery.maybeSupportsAnnounceOf` | `Ms L2110C3` | `P context BuildContext` | — |
| `MediaQuery.navigationModeOf` | `Ms L2121C3` | `P context BuildContext` | — |
| `MediaQuery.maybeNavigationModeOf` | `Ms L2132C3` | `P context BuildContext` | — |
| `MediaQuery.gestureSettingsOf` | `Ms L2143C3` | `P context BuildContext` | — |
| `MediaQuery.maybeGestureSettingsOf` | `Ms L2154C3` | `P context BuildContext` | — |
| `MediaQuery.displayFeaturesOf` | `Ms L2165C3` | `P context BuildContext` | — |
| `MediaQuery.maybeDisplayFeaturesOf` | `Ms L2176C3` | `P context BuildContext` | — |
| `MediaQuery.supportsShowingSystemContextMenu` | `Ms L2187C3` | `P context BuildContext` | — |
| `MediaQuery.maybeSupportsShowingSystemContextMenu` | `Ms L2200C3` | `P context BuildContext` | — |
| `MediaQuery.maybeLineHeightScaleFactorOverrideOf` | `Ms L2213C3` | `P context BuildContext` | — |
| `MediaQuery.maybeLetterSpacingOverrideOf` | `Ms L2227C3` | `P context BuildContext` | — |
| `MediaQuery.maybeWordSpacingOverrideOf` | `Ms L2239C3` | `P context BuildContext` | — |
| `MediaQuery.maybeParagraphSpacingOverrideOf` | `Ms L2251C3` | `P context BuildContext` | — |
| `MediaQuery.displayCornerRadiiOf` | `Ms L2266C3` | `P context BuildContext` | — |
| `MediaQuery.maybeDisplayCornerRadiiOf` | `Ms L2277C3` | `P context BuildContext` | — |
| `MediaQuery.updateShouldNotify` | `M L2288C3` | `P oldWidget MediaQuery` | — |
| `MediaQuery.debugFillProperties` | `M L2291C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `MediaQuery.updateShouldNotifyDependent` | `M L2297C3` | `P oldWidget MediaQuery` · `P dependencies Set<Object>` | — |
| [`MediaQueryData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L206) | `C L206C3` | `n size Size =Size.zero` · `n devicePixelRatio double =1.0` · `nd textScaleFactor double =1.0` · `n textScaler TextScaler =_kUnspecifiedTextScaler` · `n platformBrightness Brightness =Brightness.light` · `n padding EdgeInsets =EdgeInsets.zero` · `n viewInsets EdgeInsets =EdgeInsets.zero` · `n systemGestureInsets EdgeInsets =EdgeInsets.zero` · `n viewPadding EdgeInsets =EdgeInsets.zero` · `n alwaysUse24HourFormat bool =false` · `n accessibleNavigation bool =false` · `n invertColors bool =false` · `n highContrast bool =false` · `n onOffSwitchLabels bool =false` · `n disableAnimations bool =false` · `n reduceMotion bool =false` · `n boldText bool =false` · `n supportsAnnounce bool =false` · `n navigationMode NavigationMode =NavigationMode.traditional` · `n gestureSettings DeviceGestureSettings =DeviceGestureSettings(touchSlop 18.0)` · `n displayFeatures List<DisplayFeature> =list[]` · `n supportsShowingSystemContextMenu bool =false` · `n lineHeightScaleFactorOverride double?` · `n letterSpacingOverride double?` · `n wordSpacingOverride double?` · `n paragraphSpacingOverride double?` · `n displayCornerRadii BorderRadius?` | `a247C8` |
| `MediaQueryData.fromWindow` | `Fd L252C3` | `P window FlutterView` | — |
| `MediaQueryData.fromView` | `C L264C3` | `P view FlutterView` · `n platformData MediaQueryData?` | — |
| `MediaQueryData.copyWith` | `M L858C3` | `n size Size?` · `n devicePixelRatio double?` · `nd textScaleFactor double?` · `n textScaler TextScaler?` · `n platformBrightness Brightness?` · `n padding EdgeInsets?` · `n viewPadding EdgeInsets?` · `n viewInsets EdgeInsets?` · `n systemGestureInsets EdgeInsets?` · `n alwaysUse24HourFormat bool?` · `n highContrast bool?` · `n onOffSwitchLabels bool?` · `n disableAnimations bool?` · `n reduceMotion bool?` · `n invertColors bool?` · `n accessibleNavigation bool?` · `n boldText bool?` · `n supportsAnnounce bool?` · `n navigationMode NavigationMode?` · `n gestureSettings DeviceGestureSettings?` · `n displayFeatures List<DisplayFeature>?` · `n supportsShowingSystemContextMenu bool?` | `a892C5` |
| `MediaQueryData.applyTextStyleOverrides` | `M L927C3` | `N lineHeightScaleFactorOverride double?` · `N letterSpacingOverride double?` · `N wordSpacingOverride double?` · `N paragraphSpacingOverride double?` | — |
| `MediaQueryData.applyDisplayCornerRadii` | `M L975C3` | `P displayCornerRadii BorderRadius?` | — |
| `MediaQueryData.removePadding` | `M L1011C3` | `n removeLeft bool =false` · `n removeTop bool =false` · `n removeRight bool =false` · `n removeBottom bool =false` | — |
| `MediaQueryData.removeViewInsets` | `M L1051C3` | `n removeLeft bool =false` · `n removeTop bool =false` · `n removeRight bool =false` · `n removeBottom bool =false` | — |
| `MediaQueryData.removeViewPadding` | `M L1089C3` | `n removeLeft bool =false` · `n removeTop bool =false` · `n removeRight bool =false` · `n removeBottom bool =false` | — |
| `MediaQueryData.removeDisplayFeatures` | `M L1127C3` | `P subScreen Rect` | `a1144C5` |
| `MediaQueryData.==` | `M L1181C3` | `P other Object` | — |
| `MediaQueryData.toString` | `M L1245C3` | — | — |
| [`MenuController.open`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/raw_menu_anchor.dart#L1038) | `M L1038C3` | `n position Offset?` | `a1050C5` |
| `MenuController.close` | `M L1054C3` | — | — |
| `MenuController.closeChildren` | `M L1065C3` | — | `a1068C5` |
| `MenuController.maybeOf` | `Ms L1083C3` | `P context BuildContext` | — |
| `MenuController.maybeIsOpenOf` | `Ms L1093C3` | `P context BuildContext` | — |
| `MenuController.toString` | `M L1103C3` | — | — |
| [`MenuSerializableShortcut.serializeForMenu`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_menu_bar.dart#L178) | `Ma L178C3` | — | — |
| [`MergeSemantics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7989) | <a id="args-mergesemantics"></a> `C L7989C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` | — |
| `MergeSemantics.createRenderObject` | `M L7992C3` | `P context BuildContext` | — |
| [`MetaData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7763) | <a id="args-metadata"></a> `C L7763C3` | `n key Key? ↑∅` · `n metaData dynamic` · `n behavior HitTestBehavior =HitTestBehavior.deferToChild` · `n child Widget? ↑∅` | — |
| `MetaData.createRenderObject` | `M L7779C3` | `P context BuildContext` | — |
| `MetaData.updateRenderObject` | `M L7784C3` | `P context BuildContext` · `P renderObject RenderMetaData` | — |
| `MetaData.debugFillProperties` | `M L7791C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`MinimumNonTextContrastEvaluation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart#L566) | `Cu L566C3` | — | — |
| `MinimumNonTextContrastEvaluation.evaluateNodeContent` | `Mu L595C3` | `P node SemanticsNode` · `P data SemanticsData` · `P image Image` · `P byteData ByteData` · `P renderView RenderView` | — |
| [`MinimumTapTargetEvaluation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart#L119) | `Cu L119C3` | `N size Size` | — |
| `MinimumTapTargetEvaluation.evaluate` | `Mu L135C3` | `P binding WidgetsBinding` | — |
| `MinimumTapTargetEvaluation.shouldSkipNode` | `Mu L207C3` | `P node SemanticsNode` | — |
| [`MinimumTextContrastEvaluation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart#L373) | `Cu L373C3` | `N minNormalTextContrastRatio double` · `N minLargeTextContrastRatio double` | — |
| `MinimumTextContrastEvaluation.evaluateNodeContent` | `Mu L421C3` | `P node SemanticsNode` · `P data SemanticsData` · `P image Image` · `P byteData ByteData` · `P renderView RenderView` | — |
| [`ModalBarrier.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/modal_barrier.dart#L125) | <a id="args-modalbarrier"></a> `C L125C3` | `n key Key? ↑∅` · `n color Color?` · `n dismissible bool =true` · `n onDismiss VoidCallback void Function()? F001` · `n semanticsLabel String?` · `n barrierSemanticsDismissible bool? =true` · `n clipDetailsNotifier ValueNotifier<EdgeInsets>?` · `n semanticsOnTapHint String?` | — |
| `ModalBarrier.build` | `M L203C3` | `P context BuildContext` | `a205C5` |
| [`ModalRoute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L1267) | `C L1267C3` | `n settings RouteSettings? ↑∅` · `n requestFocus bool? ↑∅` · `n filter ImageFilter?` · `n traversalEdgeBehavior TraversalEdgeBehavior?` · `n directionalTraversalEdgeBehavior TraversalEdgeBehavior?` | — |
| `ModalRoute.of` | `Ms L1296C3` | `P context BuildContext` | — |
| `ModalRoute.isCurrentOf` | `Ms L1321C3` | `P context BuildContext` | — |
| `ModalRoute.canPopOf` | `Ms L1331C3` | `P context BuildContext` | — |
| `ModalRoute.settingsOf` | `Ms L1340C3` | `P context BuildContext` | — |
| `ModalRoute.isActiveOf` | `Ms L1351C3` | `P context BuildContext` | — |
| `ModalRoute.isFirstOf` | `Ms L1362C3` | `P context BuildContext` | — |
| `ModalRoute.opaqueOf` | `Ms L1372C3` | `P context BuildContext` | — |
| `ModalRoute.popDispositionOf` | `Ms L1382C3` | `P context BuildContext` | — |
| `ModalRoute.setState` | `Mp L1393C3` | `P fn VoidCallback void Function() F003` | — |
| `ModalRoute.withName` | `Ms L1417C3` | `P name String` | — |
| `ModalRoute.buildPage` | `Ma L1430C3` | `P context BuildContext` · `P animation Animation<double>` · `P secondaryAnimation Animation<double>` | — |
| `ModalRoute.buildTransitions` | `M L1461C3` | `P context BuildContext` · `P animation Animation<double>` · `P secondaryAnimation Animation<double>` · `P child Widget` | — |
| `ModalRoute.install` | `M L1682C3` | — | — |
| `ModalRoute.didPush` | `M L1689C3` | — | — |
| `ModalRoute.didAdd` | `M L1697C3` | — | — |
| `ModalRoute.willPop` | `Md L1982C3` | — | `a2007C5` |
| `ModalRoute.onPopInvokedWithResult` | `M L2044C3` | `P didPop bool` · `P result T?` | — |
| `ModalRoute.addScopedWillPopCallback` | `Md L2052C3` | `P callback WillPopCallback Future<bool> Function() F040` | `a2075C5` |
| `ModalRoute.removeScopedWillPopCallback` | `Md L2085C3` | `P callback WillPopCallback Future<bool> Function() F040` | `a2097C5` |
| `ModalRoute.registerPopEntry` | `M L2107C3` | `P popEntry PopEntry<Object?>` | — |
| `ModalRoute.unregisterPopEntry` | `M L2123C3` | `P popEntry PopEntry<Object?>` | — |
| `ModalRoute.didChangePrevious` | `M L2187C3` | `P previousRoute Route<dynamic>?` | — |
| `ModalRoute.didChangeNext` | `M L2193C3` | `P nextRoute Route<dynamic>?` | — |
| `ModalRoute.didPopNext` | `M L2206C3` | `P nextRoute Route<dynamic>` | — |
| `ModalRoute.changedInternalState` | `M L2220C3` | — | — |
| `ModalRoute.changedExternalState` | `M L2233C3` | — | — |
| `ModalRoute.buildModalBarrier` | `M L2290C3` | — | `a2302C7` |
| `ModalRoute.createOverlayEntries` | `M L2349C3` | — | — |
| `ModalRoute.toString` | `M L2361C3` | — | — |
| [`MouseRegion.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7330) | <a id="args-mouseregion"></a> `C L7330C3` | `n key Key? ↑∅` · `n onEnter PointerEnterEventListener void Function(PointerEnterEvent)? F074` · `n onExit PointerExitEventListener void Function(PointerExitEvent)? F075` · `n onHover PointerHoverEventListener void Function(PointerHoverEvent)? F076` · `n cursor MouseCursor =MouseCursor.defer` · `n opaque bool =true` · `n hitTestBehavior HitTestBehavior?` · `n child Widget? ↑∅` | — |
| `MouseRegion.createRenderObject` | `M L7495C3` | `P context BuildContext` | — |
| `MouseRegion.updateRenderObject` | `M L7507C3` | `P context BuildContext` · `P renderObject RenderMouseRegion` | — |
| `MouseRegion.debugFillProperties` | `M L7518C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`MultiChildRenderObjectElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L7187) | `C L7187C3` | `P widget MultiChildRenderObjectWidget` | `a7189C7` |
| `MultiChildRenderObjectElement.insertRenderObjectChild` | `M L7212C3` | `P child RenderObject` · `P slot IndexedSlot<Element?>` | `a7216C5 a7218C5` |
| `MultiChildRenderObjectElement.moveRenderObjectChild` | `M L7221C3` | `P child RenderObject` · `P oldSlot IndexedSlot<Element?>` · `P newSlot IndexedSlot<Element?>` | `a7229C5 a7231C5` |
| `MultiChildRenderObjectElement.removeRenderObjectChild` | `M L7234C3` | `P child RenderObject` · `P slot Object?` | `a7238C5 a7240C5` |
| `MultiChildRenderObjectElement.visitChildren` | `M L7243C3` | `P visitor ElementVisitor void Function(Element) F015` | — |
| `MultiChildRenderObjectElement.forgetChild` | `M L7252C3` | `P child Element` | `a7254C5 a7255C5` |
| `MultiChildRenderObjectElement.inflateWidget` | `M L7286C3` | `P newWidget Widget` · `P newSlot Object?` | `a7289C5` |
| `MultiChildRenderObjectElement.mount` | `M L7293C3` | `P parent Element?` · `P newSlot Object?` | — |
| `MultiChildRenderObjectElement.update` | `M L7313C3` | `P newWidget MultiChildRenderObjectWidget` | `a7316C5 a7317C5` |
| [`MultiChildRenderObjectWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L2000) | `C L2000C3` | `n key Key? ↑∅` · `n children List<Widget> =list[]` | — |
| `MultiChildRenderObjectWidget.createElement` | `M L2057C3` | — | — |
| [`MultiSelectableSelectionContainerDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L2384) | `C L2384C3` | — | — |
| `MultiSelectableSelectionContainerDelegate.add` | `M L2427C3` | `P selectable Selectable` | `a2429C5` |
| `MultiSelectableSelectionContainerDelegate.remove` | `M L2434C3` | `P selectable Selectable` | — |
| `MultiSelectableSelectionContainerDelegate.layoutDidChange` | `M L2447C3` | — | — |
| `MultiSelectableSelectionContainerDelegate.didChangeSelectables` | `Mp L2550C3` | — | — |
| `MultiSelectableSelectionContainerDelegate.getSelectionGeometry` | `Mp L2647C3` | — | — |
| `MultiSelectableSelectionContainerDelegate.pushHandleLayers` | `M L2765C3` | `P startHandle LayerLink?` · `P endHandle LayerLink?` | — |
| `MultiSelectableSelectionContainerDelegate.getSelectedContent` | `M L2838C3` | — | — |
| `MultiSelectableSelectionContainerDelegate.getSelection` | `M L2923C3` | — | — |
| `MultiSelectableSelectionContainerDelegate.handleSelectAll` | `Mp L2965C3` | `P event SelectAllSelectionEvent` | — |
| `MultiSelectableSelectionContainerDelegate.handleSelectWord` | `Mp L3064C3` | `P event SelectWordSelectionEvent` | — |
| `MultiSelectableSelectionContainerDelegate.handleSelectParagraph` | `Mp L3071C3` | `P event SelectParagraphSelectionEvent` | — |
| `MultiSelectableSelectionContainerDelegate.handleClearSelection` | `Mp L3078C3` | `P event ClearSelectionEvent` | — |
| `MultiSelectableSelectionContainerDelegate.handleGranularlyExtendSelection` | `Mp L3089C3` | `P event GranularlyExtendSelectionEvent` | `a3092C5 a3103C7 a3107C9 a3110C7 a3114C9` |
| `MultiSelectableSelectionContainerDelegate.handleDirectionallyExtendSelection` | `Mp L3125C3` | `P event DirectionallyExtendSelectionEvent` | `a3128C5 a3140C9 a3148C13 a3152C9 a3160C13 a3165C9` |
| `MultiSelectableSelectionContainerDelegate.handleSelectionEdgeUpdate` | `Mp L3175C3` | `P event SelectionEdgeUpdateEvent` | — |
| `MultiSelectableSelectionContainerDelegate.dispatchSelectionEvent` | `M L3188C3` | `P event SelectionEvent` | — |
| `MultiSelectableSelectionContainerDelegate.dispose` | `M L3227C3` | — | — |
| `MultiSelectableSelectionContainerDelegate.ensureChildUpdated` | `Map L3237C3` | `P selectable Selectable` | — |
| `MultiSelectableSelectionContainerDelegate.dispatchSelectionEventToChild` | `Mp L3247C3` | `P selectable Selectable` · `P event SelectionEvent` | — |

## widgets · N

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`NavigationNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L6468) | `C L6468C3` | `N canHandlePop bool` | — |
| `NavigationNotification.toString` | `M L6475C3` | — | — |
| [`NavigationToolbar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigation_toolbar.dart#L27) | <a id="args-navigationtoolbar"></a> `C L27C3` | `n key Key? ↑∅` · `n leading Widget?` · `n middle Widget?` · `n trailing Widget?` · `n centerMiddle bool =true` · `n middleSpacing double =kMiddleSpacing→16.0` | — |
| `NavigationToolbar.build` | `M L60C3` | `P context BuildContext` | `a62C5` |
| [`Navigator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L1585) | <a id="args-navigator"></a> `C L1585C3` | `n key Key? ↑∅` · `n pages List<Page<dynamic>> =list[]` · `nd onPopPage PopPageCallback bool Function(Route<dynamic>, dynamic)? F283` · `n initialRoute String?` · `n onGenerateInitialRoutes RouteListFactory List<Route<dynamic>> Function(NavigatorState, String) F210 =fn Navigator.defaultGenerateInitialRoutes` · `n onGenerateRoute RouteFactory Route<dynamic>? Function(RouteSettings)? F025` · `n onUnknownRoute RouteFactory Route<dynamic>? Function(RouteSettings)? F025` · `n transitionDelegate TransitionDelegate<dynamic> =DefaultTransitionDelegate()` · `n reportsRouteUpdateToEngine bool =false` · `n clipBehavior Clip =Clip.hardEdge` · `n observers List<NavigatorObserver> =list[]` · `n requestFocus bool =true` · `n restorationScopeId String?` · `n routeTraversalEdgeBehavior TraversalEdgeBehavior =TraversalEdgeBehavior.parentScope` · `n routeDirectionalTraversalEdgeBehavior TraversalEdgeBehavior =TraversalEdgeBehavior.stop` · `n onDidRemovePage DidRemovePageCallback void Function(Page<Object?>)? F311` | — |
| `Navigator.pushNamed` | `Ms L1830C3` | `P context BuildContext` · `P routeName String` · `n arguments Object?` | — |
| `Navigator.restorablePushNamed` | `Ms L1935C3` | `P context BuildContext` · `P routeName String` · `n arguments Object?` | — |
| `Navigator.pushReplacementNamed` | `Ms L1990C3` | `P context BuildContext` · `P routeName String` · `n result TO?` · `n arguments Object?` | — |
| `Navigator.restorablePushReplacementNamed` | `Ms L2054C3` | `P context BuildContext` · `P routeName String` · `n result TO?` · `n arguments Object?` | — |
| `Navigator.popAndPushNamed` | `Ms L2091C3` | `P context BuildContext` · `P routeName String` · `n result TO?` · `n arguments Object?` | — |
| `Navigator.restorablePopAndPushNamed` | `Ms L2149C3` | `P context BuildContext` · `P routeName String` · `n result TO?` · `n arguments Object?` | — |
| `Navigator.pushNamedAndRemoveUntil` | `Ms L2185C3` | `P context BuildContext` · `P newRouteName String` · `P predicate RoutePredicate bool Function(Route<dynamic>) F017` · `n arguments Object?` | — |
| `Navigator.restorablePushNamedAndRemoveUntil` | `Ms L2255C3` | `P context BuildContext` · `P newRouteName String` · `P predicate RoutePredicate bool Function(Route<dynamic>) F017` · `n arguments Object?` | — |
| `Navigator.push` | `Ms L2292C3` | `P context BuildContext` · `P route Route<T>` | — |
| `Navigator.restorablePush` | `Ms L2335C3` | `P context BuildContext` · `P routeBuilder RestorableRouteBuilder Route<T> Function(BuildContext, Object?) F024` · `n arguments Object?` | — |
| `Navigator.pushReplacement` | `Ms L2374C3` | `P context BuildContext` · `P newRoute Route<T>` · `n result TO?` | — |
| `Navigator.restorablePushReplacement` | `Ms L2431C3` | `P context BuildContext` · `P routeBuilder RestorableRouteBuilder Route<T> Function(BuildContext, Object?) F024` · `n result TO?` · `n arguments Object?` | — |
| `Navigator.pushAndRemoveUntil` | `Ms L2463C3` | `P context BuildContext` · `P newRoute Route<T>` · `P predicate RoutePredicate bool Function(Route<dynamic>) F017` | — |
| `Navigator.restorablePushAndRemoveUntil` | `Ms L2526C3` | `P context BuildContext` · `P newRouteBuilder RestorableRouteBuilder Route<T> Function(BuildContext, Object?) F024` · `P predicate RoutePredicate bool Function(Route<dynamic>) F017` · `n arguments Object?` | — |
| `Navigator.replace` | `Ms L2558C3` | `P context BuildContext` · `N oldRoute Route<dynamic>` · `N newRoute Route<T>` | — |
| `Navigator.restorableReplace` | `Ms L2598C3` | `P context BuildContext` · `N oldRoute Route<dynamic>` · `N newRouteBuilder RestorableRouteBuilder Route<T> Function(BuildContext, Object?) F024` · `n arguments Object?` | — |
| `Navigator.replaceRouteBelow` | `Ms L2626C3` | `P context BuildContext` · `N anchorRoute Route<dynamic>` · `N newRoute Route<T>` | — |
| `Navigator.restorableReplaceRouteBelow` | `Ms L2664C3` | `P context BuildContext` · `N anchorRoute Route<dynamic>` · `N newRouteBuilder RestorableRouteBuilder Route<T> Function(BuildContext, Object?) F024` · `n arguments Object?` | — |
| `Navigator.canPop` | `Ms L2693C3` | `P context BuildContext` | — |
| `Navigator.maybePop` | `Ms L2716C3` | `P context BuildContext` · `p result T?` | — |
| `Navigator.pop` | `Ms L2753C3` | `P context BuildContext` · `p result T?` | — |
| `Navigator.popUntil` | `Ms L2803C3` | `P context BuildContext` · `P predicate RoutePredicate bool Function(Route<dynamic>) F017` | — |
| `Navigator.popUntilWithResult` | `Ms L2832C3` | `P context BuildContext` · `P predicate RoutePredicate bool Function(Route<dynamic>) F017` · `P result T?` | — |
| `Navigator.removeRoute` | `Ms L2848C3` | `P context BuildContext` · `P route Route<T>` · `p result T?` | — |
| `Navigator.removeRouteBelow` | `Ms L2883C3` | `P context BuildContext` · `P anchorRoute Route<T>` · `p result T?` | — |
| `Navigator.of` | `Ms L2920C3` | `P context BuildContext` · `n rootNavigator bool =false` | `a2950C5 t!+2952C9` |
| `Navigator.maybeOf` | `Ms L2963C3` | `P context BuildContext` · `n rootNavigator bool =false` | — |
| `Navigator.defaultGenerateInitialRoutes` | `Ms L2996C3` | `P navigator NavigatorState` · `P initialRouteName String` | `a3017C7 a3019C7 a3031C11 a3039C9` |
| `Navigator.createState` | `M L3074C3` | — | — |
| [`NavigatorObserver.didPush`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L793) | `M L793C3` | `P route Route<dynamic>` · `P previousRoute Route<dynamic>?` | — |
| `NavigatorObserver.didPop` | `M L799C3` | `P route Route<dynamic>` · `P previousRoute Route<dynamic>?` | — |
| `NavigatorObserver.didRemove` | `M L805C3` | `P route Route<dynamic>` · `P previousRoute Route<dynamic>?` | — |
| `NavigatorObserver.didReplace` | `M L816C3` | `n newRoute Route<dynamic>?` · `n oldRoute Route<dynamic>?` | — |
| `NavigatorObserver.didChangeTop` | `M L819C3` | `P topRoute Route<dynamic>` · `P previousTopRoute Route<dynamic>?` | — |
| `NavigatorObserver.didStartUserGesture` | `M L830C3` | `P route Route<dynamic>` · `P previousRoute Route<dynamic>?` | — |
| `NavigatorObserver.didStopUserGesture` | `M L836C3` | — | — |
| [`NavigatorPopHandler.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator_pop_handler.dart#L41) | <a id="args-navigatorpophandler"></a> `C L41C3` | `n key Key? ↑∅` · `nd onPop VoidCallback void Function()? F001` · `n onPopWithResult PopResultCallback void Function(T?)? F012` · `n enabled bool =true` · `N child Widget` | `a52C8` |
| `NavigatorPopHandler.createState` | `M L98C3` | — | — |
| [`NavigatorState.initState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L3816) | `Mp L3816C3` | — | `a3820C5 a3822C7` |
| `NavigatorState.restoreState` | `Mp L3853C3` | `P oldBucket RestorationBucket?` · `P initialRestore bool` | `a3861C5 a3872C7 a3909C5 a3916C5 a3917C5 a3922C5` |
| `NavigatorState.didToggleBucket` | `Mp L3928C3` | `P oldBucket RestorationBucket?` | — |
| `NavigatorState.didChangeDependencies` | `Mp L3942C3` | — | — |
| `NavigatorState.didUpdateWidget` | `Mp L4036C3` | `P oldWidget Navigator` | `a4040C5 a4046C9 a4052C7` |
| `NavigatorState.deactivate` | `Mp L4091C3` | — | — |
| `NavigatorState.activate` | `Mp L4101C3` | — | `a4107C7` |
| `NavigatorState.dispose` | `Mp L4112C3` | — | `a4115C5 a4116C5 a4120C5 a4132C5` |
| `NavigatorState.pushNamed` | `M L4736C3` | `P routeName String` · `n arguments Object?` | — |
| `NavigatorState.restorablePushNamed` | `M L4766C3` | `P routeName String` · `n arguments Object?` | `a4788C5` |
| `NavigatorState.pushReplacementNamed` | `M L4801C3` | `P routeName String` · `n result TO?` · `n arguments Object?` | — |
| `NavigatorState.restorablePushReplacementNamed` | `M L4839C3` | `P routeName String` · `n result TO?` · `n arguments Object?` | `a4867C5` |
| `NavigatorState.popAndPushNamed` | `M L4880C3` | `P routeName String` · `n result TO?` · `n arguments Object?` | — |
| `NavigatorState.restorablePopAndPushNamed` | `M L4915C3` | `P routeName String` · `n result TO?` · `n arguments Object?` | — |
| `NavigatorState.pushNamedAndRemoveUntil` | `M L4946C3` | `P newRouteName String` · `P predicate RoutePredicate bool Function(Route<dynamic>) F017` · `n arguments Object?` | — |
| `NavigatorState.restorablePushNamedAndRemoveUntil` | `M L4983C3` | `P newRouteName String` · `P predicate RoutePredicate bool Function(Route<dynamic>) F017` · `n arguments Object?` | `a5010C5` |
| `NavigatorState.push` | `M L5023C3` | `P route Route<T>` | — |
| `NavigatorState.restorablePush` | `M L5065C3` | `P routeBuilder RestorableRouteBuilder Route<T> Function(BuildContext, Object?) F024` · `n arguments Object?` | `a5085C5 a5089C5` |
| `NavigatorState.pushReplacement` | `M L5154C3` | `P newRoute Route<T>` · `n result TO?` | `a5187C5` |
| `NavigatorState.restorablePushReplacement` | `M L5195C3` | `P routeBuilder RestorableRouteBuilder Route<T> Function(BuildContext, Object?) F024` · `n result TO?` · `n arguments Object?` | `a5218C5 a5222C5` |
| `NavigatorState.pushAndRemoveUntil` | `M L5260C3` | `P newRoute Route<T>` · `P predicate RoutePredicate bool Function(Route<dynamic>) F017` | `a5289C5 a5290C5` |
| `NavigatorState.restorablePushAndRemoveUntil` | `M L5298C3` | `P newRouteBuilder RestorableRouteBuilder Route<T> Function(BuildContext, Object?) F024` · `P predicate RoutePredicate bool Function(Route<dynamic>) F017` · `n arguments Object?` | `a5320C5 a5324C5` |
| `NavigatorState.replace` | `M L5363C3` | `N oldRoute Route<dynamic>` · `N newRoute Route<T>` | `a5375C5 a5376C5` |
| `NavigatorState.restorableReplace` | `M L5383C3` | `N oldRoute Route<dynamic>` · `N newRouteBuilder RestorableRouteBuilder Route<T> Function(BuildContext, Object?) F024` · `n arguments Object?` | `a5398C5 a5399C5 a5403C5` |
| `NavigatorState.replaceRouteBelow` | `M L5446C3` | `N anchorRoute Route<dynamic>` · `N newRoute Route<T>` | `a5462C5 a5463C5` |
| `NavigatorState.restorableReplaceRouteBelow` | `M L5470C3` | `N anchorRoute Route<dynamic>` · `N newRouteBuilder RestorableRouteBuilder Route<T> Function(BuildContext, Object?) F024` · `n arguments Object?` | `a5486C5 a5487C5 a5491C5` |
| `NavigatorState.canPop` | `M L5533C3` | — | — |
| `NavigatorState.maybePop` | `M L5558C3` | `p result T?` | `a5577C5 a5578C5` |
| `NavigatorState.pop` | `M L5607C3` | `p result T?` | `a5633C5 a5634C5 a5638C5 a5647C11 a5654C7 a5659C5 a5660C5` |
| `NavigatorState.popUntil` | `M L5667C3` | `P predicate RoutePredicate bool Function(Route<dynamic>) F017` | — |
| `NavigatorState.popUntilWithResult` | `M L5692C3` | `P predicate RoutePredicate bool Function(Route<dynamic>) F017` · `P result T?` | — |
| `NavigatorState.removeRoute` | `M L5719C3` | `P route Route<T>` · `p result T?` | `a5724C5 a5725C5 a5729C5 a5734C5` |
| `NavigatorState.removeRouteBelow` | `M L5743C3` | `P anchorRoute Route<T>` · `p result T?` | `a5749C5 a5750C5 a5754C5 a5756C5 a5757C5 a5768C5 a5771C5` |
| `NavigatorState.finalizeRoute` | `M L5777C3` | `P route Route<dynamic>` | `a5793C5 a5798C5 a5811C7 a5820C5` |
| `NavigatorState.didStartUserGesture` | `M L5851C3` | — | — |
| `NavigatorState.didStopUserGesture` | `M L5874C3` | — | `a5879C5` |
| `NavigatorState.build` | `Mp L5936C3` | `P context BuildContext` | `a5939C5 a5940C5` |
| [`NestedScrollView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L188) | <a id="args-nestedscrollview"></a> `C L188C3` | `n key Key? ↑∅` · `n controller ScrollController?` · `n scrollDirection Axis =Axis.vertical` · `n reverse bool =false` · `n physics ScrollPhysics?` · `N headerSliverBuilder NestedScrollViewHeaderSliversBuilder List<Widget> Function(BuildContext, bool) F211` · `N body Widget` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n floatHeaderSlivers bool =false` · `n clipBehavior Clip =Clip.hardEdge` · `n hitTestBehavior HitTestBehavior =HitTestBehavior.opaque` · `n restorationId String?` · `n scrollBehavior ScrollBehavior?` | — |
| `NestedScrollView.sliverOverlapAbsorberHandleFor` | `Ms L330C3` | `P context BuildContext` | `a341C5` |
| `NestedScrollView.createState` | `M L376C3` | — | — |
| [`NestedScrollViewState.initState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L433) | `Mp L433C3` | — | — |
| `NestedScrollViewState.didChangeDependencies` | `Mp L445C3` | — | — |
| `NestedScrollViewState.didUpdateWidget` | `Mp L452C3` | `P oldWidget NestedScrollView` | — |
| `NestedScrollViewState.dispose` | `Mp L461C3` | — | — |
| `NestedScrollViewState.build` | `Mp L488C3` | `P context BuildContext` | — |
| [`NestedScrollViewViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L2023) | <a id="args-nestedscrollviewviewport"></a> `C L2023C3` | `n key Key? ↑∅` · `n axisDirection AxisDirection ↑=AxisDirection.down` · `n crossAxisDirection AxisDirection? ↑∅` · `n anchor double ↑=0.0` · `N offset ViewportOffset` · `n center Key? ↑∅` · `n slivers List<Widget> ↑=list[]` · `N handle SliverOverlapAbsorberHandle` · `n clipBehavior Clip ↑=Clip.hardEdge` | — |
| `NestedScrollViewViewport.createRenderObject` | `M L2039C3` | `P context BuildContext` | — |
| `NestedScrollViewViewport.updateRenderObject` | `M L2052C3` | `P context BuildContext` · `P renderObject RenderNestedScrollViewViewport` | — |
| `NestedScrollViewViewport.debugFillProperties` | `M L2064C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`NeverScrollableScrollPhysics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_physics.dart#L1100) | `C L1100C3` | `n parent ScrollPhysics? ↑∅` | — |
| `NeverScrollableScrollPhysics.applyTo` | `M L1104C3` | `P ancestor ScrollPhysics?` | — |
| [`NextFocusAction.invoke`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2419) | `M L2419C3` | `P intent NextFocusIntent` | — |
| `NextFocusAction.toKeyEventResult` | `M L2430C3` | `P intent NextFocusIntent` · `P invokeResult bool` | — |
| [`NextFocusIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2407) | `C L2407C3` | — | — |
| [`NotifiableElementMixin.onNotification`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L3493) | `Ma L3493C3` | `P notification Notification` | — |
| `NotifiableElementMixin.attachNotificationTree` | `M L3500C3` | — | — |
| [`Notification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/notification_listener.dart#L57) | `C L57C3` | — | — |
| `Notification.dispatch` | `M L61C3` | `P target BuildContext?` | — |
| `Notification.toString` | `M L71C3` | — | — |
| `Notification.debugFillDescription` | `Mp L78C3` | `P description List<String>` | — |
| [`NotificationListener.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/notification_listener.dart#L101) | <a id="args-notificationlistener"></a> `C L101C3` | `n key Key? ↑∅` · `N child Widget` · `n onNotification NotificationListenerCallback bool Function(T)? F286` | — |
| `NotificationListener.createElement` | `M L120C3` | — | — |
| [`NumericFocusOrder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1848) | `C L1848C3` | `P order double` | — |
| `NumericFocusOrder.doCompare` | `M L1860C3` | `P other NumericFocusOrder` | — |
| `NumericFocusOrder.debugFillProperties` | `M L1863C3` | `P properties DiagnosticPropertiesBuilder` | — |

## widgets · O

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ObjectKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L91) | `C L91C3` | `P value Object?` | — |
| `ObjectKey.==` | `M L97C3` | `P other Object` | — |
| `ObjectKey.toString` | `M L108C3` | — | — |
| [`Offstage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3638) | <a id="args-offstage"></a> `C L3638C3` | `n key Key? ↑∅` · `n offstage bool =true` · `n child Widget? ↑∅` | — |
| `Offstage.createRenderObject` | `M L3656C3` | `P context BuildContext` | — |
| `Offstage.updateRenderObject` | `M L3659C3` | `P context BuildContext` · `P renderObject RenderOffstage` | — |
| `Offstage.debugFillProperties` | `M L3664C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `Offstage.createElement` | `M L3670C3` | — | — |
| [`Opacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L343) | <a id="args-opacity"></a> `C L343C3` | `n key Key? ↑∅` · `N opacity double` · `n alwaysIncludeSemantics bool =false` · `n child Widget? ↑∅` | `a351C8` |
| `Opacity.createRenderObject` | `M L372C3` | `P context BuildContext` | — |
| `Opacity.updateRenderObject` | `M L377C3` | `P context BuildContext` · `P renderObject RenderOpacity` | — |
| `Opacity.debugFillProperties` | `M L384C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`OpenUpwardsPageTransitionsBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_transitions_builder.dart#L323) | `C L323C3` | — | — |
| `OpenUpwardsPageTransitionsBuilder.buildTransitions` | `M L327C3` | `P route PageRoute<T>?` · `P context BuildContext?` · `P animation Animation<double>` · `P secondaryAnimation Animation<double>` · `P child Widget` | — |
| [`OrderedTraversalPolicy.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1944) | `C L1944C3` | `n secondary FocusTraversalPolicy?` · `n requestFocusCallback TraversalRequestFocusCallback void Function(FocusNode, {double? alignment, ScrollPositionAlignmentPolicy? alignmentPolicy, Curve? curve, Duration? duration})? F061 ↑∅` | — |
| `OrderedTraversalPolicy.sortDescendants` | `M L1962C3` | `P descendants Iterable<FocusNode>` · `P currentNode FocusNode` | `a+1982C9` |
| [`OrientationBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/orientation_builder.dart#L33) | <a id="args-orientationbuilder"></a> `C L33C3` | `n key Key? ↑∅` · `N builder OrientationWidgetBuilder Widget Function(BuildContext, Orientation) F138` | — |
| `OrientationBuilder.build` | `M L54C3` | `P context BuildContext` | — |
| [`OverflowBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overflow_bar.dart#L59) | <a id="args-overflowbar"></a> `C L59C3` | `n key Key? ↑∅` · `n spacing double =0.0` · `n alignment MainAxisAlignment?` · `n overflowSpacing double =0.0` · `n overflowAlignment OverflowBarAlignment =OverflowBarAlignment.start` · `n overflowDirection VerticalDirection =VerticalDirection.down` · `n textDirection TextDirection?` · `n children List<Widget> ↑=list[]` | — |
| `OverflowBar.createRenderObject` | `M L197C3` | `P context BuildContext` | — |
| `OverflowBar.updateRenderObject` | `M L209C3` | `P context BuildContext` · `P renderObject RenderObject` | — |
| `OverflowBar.debugFillProperties` | `M L220C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`OverflowBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3441) | <a id="args-overflowbox"></a> `C L3441C3` | `n key Key? ↑∅` · `n alignment AlignmentGeometry =Alignment.center` · `n minWidth double?` · `n maxWidth double?` · `n minHeight double?` · `n maxHeight double?` · `n fit OverflowBoxFit =OverflowBoxFit.max` · `n child Widget? ↑∅` | — |
| `OverflowBox.createRenderObject` | `M L3499C3` | `P context BuildContext` | — |
| `OverflowBox.updateRenderObject` | `M L3512C3` | `P context BuildContext` · `P renderObject RenderConstrainedOverflowBox` | — |
| `OverflowBox.debugFillProperties` | `M L3524C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`Overlay.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L481) | <a id="args-overlay"></a> `C L481C3` | `n key Key? ↑∅` · `n initialEntries List<OverlayEntry> =list[]` · `n clipBehavior Clip =Clip.hardEdge` · `n alwaysSizeToContent bool =false` | — |
| `Overlay.wrap` | `Ms L496C3` | `n key Key?` · `n clipBehavior Clip =Clip.hardEdge` · `n alwaysSizeToContent bool =false` · `N child Widget` | — |
| `Overlay.of` | `Ms L548C3` | `P context BuildContext` · `n rootOverlay bool =false` · `n debugRequiredFor Widget?` | `a582C5 t!+613C9` |
| `Overlay.maybeOf` | `Ms L620C3` | `P context BuildContext` · `n rootOverlay bool =false` | — |
| `Overlay.createState` | `M L643C3` | — | — |
| [`OverlayEntry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L112) | `C L112C3` | `N builder WidgetBuilder Widget Function(BuildContext) F005` · `n opaque bool =false` · `n maintainState bool =false` · `n canSizeOverlay bool =false` | `a123C5` |
| `OverlayEntry.addListener` | `M L203C3` | `P listener VoidCallback void Function() F003` | `a205C5` |
| `OverlayEntry.removeListener` | `M L209C3` | `P listener VoidCallback void Function() F003` | — |
| `OverlayEntry.remove` | `M L217C3` | — | `a228C5 a229C5` |
| `OverlayEntry.markNeedsBuild` | `M L246C3` | — | `a250C5` |
| `OverlayEntry.dispose` | `M L264C3` | — | `a277C5 a278C5 a282C5` |
| `OverlayEntry.toString` | `M L293C3` | — | — |
| [`OverlayPortal.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L1880) | <a id="args-overlayportal"></a> `C L1880C3` | `n key Key? ↑∅` · `N controller OverlayPortalController` · `N overlayChildBuilder WidgetBuilder Widget Function(BuildContext) F005` · `n overlayLocation OverlayChildLocation =OverlayChildLocation.nearestOverlay` · `n child Widget?` | — |
| `OverlayPortal.targetsRootOverlay` | `Cd L1895C3` | `n key Key? ↑∅` · `N controller OverlayPortalController` · `N overlayChildBuilder WidgetBuilder Widget Function(BuildContext) F005` · `n child Widget?` | — |
| `OverlayPortal.overlayChildLayoutBuilder` | `C L1909C3` | `n key Key?` · `N controller OverlayPortalController` · `N overlayChildBuilder OverlayChildLayoutBuilder Widget Function(BuildContext, OverlayChildLayoutInfo) F248` · `n overlayLocation OverlayChildLocation =OverlayChildLocation.nearestOverlay` · `N child Widget?` | — |
| `OverlayPortal.createState` | `M L1983C3` | — | — |
| [`OverlayPortalController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L1694) | `C L1694C3` | `n debugLabel String?` | — |
| `OverlayPortalController.show` | `M L1722C3` | — | — |
| `OverlayPortalController.hide` | `M L1743C3` | — | `a1756C7` |
| `OverlayPortalController.toggle` | `M L1768C3` | — | — |
| `OverlayPortalController.toString` | `M L1774C3` | — | — |
| [`OverlayRoute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L56) | `C L56C3` | `n settings RouteSettings? ↑∅` · `n requestFocus bool? ↑∅` | — |
| `OverlayRoute.createOverlayEntries` | `Ma L59C3` | — | — |
| `OverlayRoute.install` | `M L67C3` | — | `a69C5` |
| `OverlayRoute.didPop` | `M L86C3` | `P result T?` | `a89C5` |
| `OverlayRoute.dispose` | `M L96C3` | — | — |
| [`OverlayState.initState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L654) | `Mp L654C3` | — | — |
| `OverlayState.insert` | `M L736C3` | `P entry OverlayEntry` · `n below OverlayEntry?` · `n above OverlayEntry?` | `a744C5 a745C5` |
| `OverlayState.insertAll` | `M L752C3` | `P entries Iterable<OverlayEntry>` · `n below OverlayEntry?` · `n above OverlayEntry?` | `a760C5 a761C5 a766C7` |
| `OverlayState.rearrange` | `M L797C3` | `P newEntries Iterable<OverlayEntry>` · `n below OverlayEntry?` · `n above OverlayEntry?` | `a818C5 a819C5 a825C5` |
| `OverlayState.debugIsVisible` | `M L855C3` | `P entry OverlayEntry` | `a863C5 a864C5` |
| `OverlayState.build` | `Mp L887C3` | `P context BuildContext` | — |
| `OverlayState.debugFillProperties` | `Mp L921C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`OverscrollIndicatorNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overscroll_indicator.dart#L1064) | `C L1064C3` | `N leading bool` | — |
| `OverscrollIndicatorNotification.disallowIndicator` | `M L1097C3` | — | — |
| `OverscrollIndicatorNotification.debugFillDescription` | `M L1102C3` | `P description List<String>` | — |
| [`OverscrollNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification.dart#L227) | `C L227C3` | `N metrics ScrollMetrics` · `N context BuildContext` · `n dragDetails DragUpdateDetails?` · `N overscroll double` · `n velocity double =0.0` | `a235C8 a236C8` |
| `OverscrollNotification.debugFillDescription` | `M L258C3` | `P description List<String>` | — |

## widgets · P

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Padding.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2332) | <a id="args-padding"></a> `C L2332C3` | `n key Key? ↑∅` · `N padding EdgeInsetsGeometry` · `n child Widget? ↑∅` | — |
| `Padding.createRenderObject` | `M L2338C3` | `P context BuildContext` | — |
| `Padding.updateRenderObject` | `M L2343C3` | `P context BuildContext` · `P renderObject RenderPadding` | — |
| `Padding.debugFillProperties` | `M L2350C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`Page.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L709) | `C L709C3` | `n key LocalKey?` · `n name String? ↑∅` · `n arguments Object? ↑∅` · `n restorationId String?` · `n canPop bool =true` · `n onPopInvoked PopInvokedWithResultCallback void Function(bool, T?) F114 =fn Page._defaultPopInvokedHandler` | — |
| `Page.canUpdate` | `M L759C3` | `P other Page<dynamic>` | — |
| `Page.createRoute` | `Ma L767C3` | `P context BuildContext` | — |
| `Page.toString` | `M L773C3` | — | — |
| [`PageController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L120) | `C L120C3` | `n initialPage int =0` · `n keepPage bool =true` · `n viewportFraction double =1.0` · `n onAttach ScrollControllerCallback void Function(ScrollPosition)? F038 ↑∅` · `n onDetach ScrollControllerCallback void Function(ScrollPosition)? F038 ↑∅` | `a127C8` |
| `PageController.animateToPage` | `M L198C3` | `P page int` · `N duration Duration` · `N curve Curve` | `a204C5` |
| `PageController.jumpToPage` | `M L223C3` | `P page int` | `a228C5` |
| `PageController.nextPage` | `M L243C3` | `N duration Duration` · `N curve Curve` | — |
| `PageController.previousPage` | `M L252C3` | `N duration Duration` · `N curve Curve` | — |
| `PageController.createScrollPosition` | `M L261C3` | `P physics ScrollPhysics` · `P context ScrollContext` · `P oldPosition ScrollPosition?` | — |
| `PageController.attach` | `M L277C3` | `P position ScrollPosition` | — |
| [`PageMetrics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L290) | `C L290C3` | `N minScrollExtent double?` · `N maxScrollExtent double?` · `N pixels double?` · `N viewportDimension double?` · `N axisDirection AxisDirection` · `N viewportFraction double` · `N devicePixelRatio double` | — |
| `PageMetrics.copyWith` | `M L301C3` | `n minScrollExtent double?` · `n maxScrollExtent double?` · `n pixels double?` · `n viewportDimension double?` · `n axisDirection AxisDirection?` · `n viewportFraction double?` · `n devicePixelRatio double?` | — |
| [`PageRoute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L24) | `C L24C3` | `n settings RouteSettings? ↑∅` · `n requestFocus bool? ↑∅` · `n traversalEdgeBehavior TraversalEdgeBehavior? ↑∅` · `n directionalTraversalEdgeBehavior TraversalEdgeBehavior? ↑∅` · `n fullscreenDialog bool =false` · `n allowSnapshotting bool =true` · `n barrierDismissible bool =false` | — |
| `PageRoute.canTransitionTo` | `M L56C3` | `P nextRoute TransitionRoute<dynamic>` | — |
| `PageRoute.canTransitionFrom` | `M L59C3` | `P previousRoute TransitionRoute<dynamic>` | — |
| [`PageRouteBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L90) | `C L90C3` | `n settings RouteSettings? ↑∅` · `n requestFocus bool? ↑∅` · `N pageBuilder RoutePageBuilder Widget Function(BuildContext, Animation<double>, Animation<double>) F090` · `n transitionsBuilder RouteTransitionsBuilder Widget Function(BuildContext, Animation<double>, Animation<double>, Widget) F240 =fn _defaultTransitionsBuilder` · `n transitionDuration Duration =Duration(milliseconds 300)` · `n reverseTransitionDuration Duration =Duration(milliseconds 300)` · `n opaque bool =true` · `n barrierDismissible bool =false` · `n barrierColor Color?` · `n barrierLabel String?` · `n maintainState bool =true` · `n fullscreenDialog bool ↑=false` · `n allowSnapshotting bool =true` | — |
| `PageRouteBuilder.buildPage` | `M L151C3` | `P context BuildContext` · `P animation Animation<double>` · `P secondaryAnimation Animation<double>` | — |
| `PageRouteBuilder.buildTransitions` | `M L160C3` | `P context BuildContext` · `P animation Animation<double>` · `P secondaryAnimation Animation<double>` · `P child Widget` | — |
| [`PageScrollPhysics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L576) | `C L576C3` | `n parent ScrollPhysics? ↑∅` | — |
| `PageScrollPhysics.applyTo` | `M L579C3` | `P ancestor ScrollPhysics?` | — |
| `PageScrollPhysics.createBallisticSimulation` | `M L613C3` | `P position ScrollMetrics` · `P velocity double` | — |
| [`PageStorage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_storage.dart#L171) | <a id="args-pagestorage"></a> `C L171C3` | `n key Key? ↑∅` · `N bucket PageStorageBucket` · `N child Widget` | — |
| `PageStorage.maybeOf` | `Ms L182C3` | `P context BuildContext` | — |
| `PageStorage.of` | `Ms L204C3` | `P context BuildContext` | `a224C5 t!+226C9` |
| `PageStorage.build` | `M L242C3` | `P context BuildContext` | — |
| [`PageStorageBucket.writeState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_storage.dart#L96) | `M L96C3` | `P context BuildContext` · `P data dynamic` · `n identifier Object?` | — |
| `PageStorageBucket.readState` | `M L116C3` | `P context BuildContext` · `n identifier Object?` | — |
| [`PageStorageKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_storage.dart#L36) | `C L36C3` | `P value T` | — |
| [`PageTransitionsBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_transitions_builder.dart#L54) | `C L54C3` | — | — |
| `PageTransitionsBuilder.buildTransitions` | `Ma L73C3` | `P route PageRoute<T>` · `P context BuildContext` · `P animation Animation<double>` · `P secondaryAnimation Animation<double>` · `P child Widget` | — |
| [`PageView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L681) | <a id="args-pageview"></a> `C L681C3` | `n key Key? ↑∅` · `n scrollDirection Axis =Axis.horizontal` · `n reverse bool =false` · `n controller PageController?` · `n physics ScrollPhysics?` · `n pageSnapping bool =true` · `n onPageChanged ValueChanged void Function(int)? F004` · `n children List<Widget> =list[]` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n allowImplicitScrolling bool =false` · `n scrollCacheExtent ScrollCacheExtent?` · `n restorationId String?` · `n clipBehavior Clip =Clip.hardEdge` · `n hitTestBehavior HitTestBehavior =HitTestBehavior.opaque` · `n scrollBehavior ScrollBehavior?` · `n padEnds bool =true` | `a716C8` |
| `PageView.builder` | `C L726C3` | `n key Key? ↑∅` · `n scrollDirection Axis =Axis.horizontal` · `n reverse bool =false` · `n controller PageController?` · `n physics ScrollPhysics?` · `n pageSnapping bool =true` · `n onPageChanged ValueChanged void Function(int)? F004` · `N itemBuilder NullableIndexedWidgetBuilder Widget? Function(BuildContext, int) F014` · `n findChildIndexCallback ChildIndexGetter int? Function(Key)? F009` · `n itemCount int?` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n allowImplicitScrolling bool =false` · `n scrollCacheExtent ScrollCacheExtent?` · `n restorationId String?` · `n clipBehavior Clip =Clip.hardEdge` · `n hitTestBehavior HitTestBehavior =HitTestBehavior.opaque` · `n scrollBehavior ScrollBehavior?` · `n padEnds bool =true` | `a770C8` |
| `PageView.custom` | `C L784C3` | `n key Key? ↑∅` · `n scrollDirection Axis =Axis.horizontal` · `n reverse bool =false` · `n controller PageController?` · `n physics ScrollPhysics?` · `n pageSnapping bool =true` · `n onPageChanged ValueChanged void Function(int)? F004` · `N childrenDelegate SliverChildDelegate` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n allowImplicitScrolling bool =false` · `n scrollCacheExtent ScrollCacheExtent?` · `n restorationId String?` · `n clipBehavior Clip =Clip.hardEdge` · `n hitTestBehavior HitTestBehavior =HitTestBehavior.opaque` · `n scrollBehavior ScrollBehavior?` · `n padEnds bool =true` | `a812C8` |
| `PageView.createState` | `M L956C3` | — | — |
| [`ParentDataElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6191) | `C L6191C3` | `P widget ParentDataWidget<T>` | — |
| `ParentDataElement.applyWidgetOutOfTurn` | `M L6225C3` | `P newWidget ParentDataWidget<T>` | `a6258C5 a6259C5` |
| `ParentDataElement.notifyClients` | `M L6263C3` | `P oldWidget ParentDataWidget<T>` | — |
| [`ParentDataWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1595) | `C L1595C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `ParentDataWidget.createElement` | `M L1599C3` | — | — |
| `ParentDataWidget.debugIsValidRenderObject` | `M L1602C3` | `P renderObject RenderObject` | `a1612C5 a1613C5` |
| `ParentDataWidget.applyParentData` | `Map L1683C3` | `P renderObject RenderObject` | — |
| `ParentDataWidget.debugCanApplyOutOfTurn` | `Mp L1704C3` | — | — |
| [`PasteTextIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L307) | `C L307C3` | `P cause SelectionChangedCause` | — |
| [`PerformanceOverlay.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/performance_overlay.dart#L30) | <a id="args-performanceoverlay"></a> `C L30C3` | `n key Key? ↑∅` · `n optionsMask int =0` | — |
| `PerformanceOverlay.allEnabled` | `C L35C3` | `n key Key? ↑∅` | — |
| `PerformanceOverlay.createRenderObject` | `M L47C3` | `P context BuildContext` | — |
| `PerformanceOverlay.updateRenderObject` | `M L51C3` | `P context BuildContext` · `P renderObject RenderPerformanceOverlay` | — |
| [`PhysicalModel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1388) | <a id="args-physicalmodel"></a> `C L1388C3` | `n key Key? ↑∅` · `n shape BoxShape =BoxShape.rectangle` · `n clipBehavior Clip =Clip.none` · `n borderRadius BorderRadius?` · `n elevation double =0.0` · `N color Color` · `n shadowColor Color =Color(4278190080)` · `n child Widget? ↑∅` | `a1403C8` |
| `PhysicalModel.createRenderObject` | `M L1433C3` | `P context BuildContext` | — |
| `PhysicalModel.updateRenderObject` | `M L1445C3` | `P context BuildContext` · `P renderObject RenderPhysicalModel` | — |
| `PhysicalModel.debugFillProperties` | `M L1456C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`PhysicalShape.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1488) | <a id="args-physicalshape"></a> `C L1488C3` | `n key Key? ↑∅` · `N clipper CustomClipper<Path>` · `n clipBehavior Clip =Clip.none` · `n elevation double =0.0` · `N color Color` · `n shadowColor Color =Color(4278190080)` · `n child Widget? ↑∅` | `a1501C8` |
| `PhysicalShape.createRenderObject` | `M L1527C3` | `P context BuildContext` | — |
| `PhysicalShape.updateRenderObject` | `M L1538C3` | `P context BuildContext` · `P renderObject RenderPhysicalShape` | — |
| `PhysicalShape.debugFillProperties` | `M L1548C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`PinnedHeaderSliver.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pinned_header_sliver.dart#L58) | <a id="args-pinnedheadersliver"></a> `C L58C3` | `n key Key? ↑∅` · `n child Widget?` | — |
| `PinnedHeaderSliver.build` | `M L67C3` | `P context BuildContext` | — |
| [`Placeholder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/placeholder.dart#L51) | <a id="args-placeholder"></a> `C L51C3` | `n key Key? ↑∅` · `n color Color =Color(4282735204)` · `n strokeWidth double =2.0` · `n fallbackWidth double =400.0` · `n fallbackHeight double =400.0` · `n child Widget?` | — |
| `Placeholder.build` | `M L87C3` | `P context BuildContext` | — |
| `Placeholder.debugFillProperties` | `M L100C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`PlatformMenu.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_menu_bar.dart#L550) | `C L550C3` | `N label String` · `n tooltip String? ↑∅` · `n onOpen VoidCallback void Function()? F001` · `n onClose VoidCallback void Function()? F001` · `N menus List<PlatformMenuItem>` | — |
| `PlatformMenu.getDescendants` | `Ms L576C3` | `P item PlatformMenu` | — |
| `PlatformMenu.toChannelRepresentation` | `M L589C3` | `P delegate PlatformMenuDelegate` · `N getId MenuItemSerializableIdGenerator int Function(PlatformMenuItem) F043` | — |
| `PlatformMenu.serialize` | `Ms L597C3` | `P item PlatformMenu` · `P delegate PlatformMenuDelegate` · `P getId MenuItemSerializableIdGenerator int Function(PlatformMenuItem) F043` | — |
| `PlatformMenu.debugDescribeChildren` | `M L642C3` | — | — |
| `PlatformMenu.debugFillProperties` | `M L649C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`PlatformMenuBar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_menu_bar.dart#L454) | <a id="args-platformmenubar"></a> `C L454C3` | `n key Key? ↑∅` · `N menus List<PlatformMenuItem>` · `n child Widget?` | — |
| `PlatformMenuBar.createState` | `M L478C3` | — | — |
| `PlatformMenuBar.debugDescribeChildren` | `M L481C3` | — | — |
| [`PlatformMenuDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_menu_bar.dart#L213) | `C L213C3` | — | — |
| `PlatformMenuDelegate.setMenus` | `Ma L216C3` | `P topLevelMenus List<PlatformMenuItem>` | — |
| `PlatformMenuDelegate.clearMenus` | `Ma L234C3` | — | — |
| `PlatformMenuDelegate.debugLockDelegate` | `Ma L240C3` | `P context BuildContext` | — |
| `PlatformMenuDelegate.debugUnlockDelegate` | `Ma L257C3` | `P context BuildContext` | — |
| [`PlatformMenuItem.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_menu_bar.dart#L719) | `C L719C3` | `N label String` · `n tooltip String?` · `n shortcut MenuSerializableShortcut?` · `n onSelected VoidCallback void Function()? F001` · `n onSelectedIntent Intent?` | `a728C8` |
| `PlatformMenuItem.toChannelRepresentation` | `M L790C3` | `P delegate PlatformMenuDelegate` · `N getId MenuItemSerializableIdGenerator int Function(PlatformMenuItem) F043` | — |
| `PlatformMenuItem.serialize` | `Ms L806C3` | `P item PlatformMenuItem` · `P delegate PlatformMenuDelegate` · `P getId MenuItemSerializableIdGenerator int Function(PlatformMenuItem) F043` | — |
| `PlatformMenuItem.toStringShort` | `M L826C3` | — | — |
| `PlatformMenuItem.debugFillProperties` | `M L829C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`PlatformMenuItemGroup.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_menu_bar.dart#L663) | `C L663C3` | `N members List<PlatformMenuItem>` | — |
| `PlatformMenuItemGroup.toChannelRepresentation` | `M L674C3` | `P delegate PlatformMenuDelegate` · `N getId MenuItemSerializableIdGenerator int Function(PlatformMenuItem) F043` | `a679C5` |
| `PlatformMenuItemGroup.serialize` | `Ms L683C3` | `P group PlatformMenuItem` · `P delegate PlatformMenuDelegate` · `N getId MenuItemSerializableIdGenerator int Function(PlatformMenuItem) F043` | — |
| `PlatformMenuItemGroup.debugFillProperties` | `M L701C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`PlatformProvidedMenuItem.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_menu_bar.dart#L863) | `C L863C3` | `N type PlatformProvidedMenuItemType` · `n enabled bool =true` | — |
| `PlatformProvidedMenuItem.hasMenu` | `Ms L883C3` | `P menu PlatformProvidedMenuItemType` | — |
| `PlatformProvidedMenuItem.toChannelRepresentation` | `M L911C3` | `P delegate PlatformMenuDelegate` · `N getId MenuItemSerializableIdGenerator int Function(PlatformMenuItem) F043` | `a916C5 t!+918C9` |
| `PlatformProvidedMenuItem.debugFillProperties` | `M L936C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`PlatformRouteInformationProvider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1508) | `C L1508C3` | `N initialRouteInformation RouteInformation` | — |
| `PlatformRouteInformationProvider.routerReportsNewRouteInformation` | `M L1525C3` | `P routeInformation RouteInformation` · `n type RouteInformationReportingType =RouteInformationReportingType.none` | — |
| `PlatformRouteInformationProvider.addListener` | `M L1561C3` | `P listener VoidCallback void Function() F003` | — |
| `PlatformRouteInformationProvider.removeListener` | `M L1569C3` | `P listener VoidCallback void Function() F003` | — |
| `PlatformRouteInformationProvider.dispose` | `M L1577C3` | — | — |
| `PlatformRouteInformationProvider.didPushRouteInformation` | `M L1589C3` | `P routeInformation RouteInformation` | `a1591C5` |
| [`PlatformSelectableRegionContextMenu.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L29) | <a id="args-platformselectableregioncontextmenu"></a> `C L29C3` | `N child Widget` · `n key Key? ↑∅` | — |
| `PlatformSelectableRegionContextMenu.attach` | `Ms L37C3` | `P client SelectionContainerDelegate` | `t38C60` |
| `PlatformSelectableRegionContextMenu.detach` | `Ms L40C3` | `P client SelectionContainerDelegate` | `t41C60` |
| `PlatformSelectableRegionContextMenu.debugResetRegistry` | `Mst L55C3` | — | `t58C5` |
| `PlatformSelectableRegionContextMenu.build` | `M L61C3` | `P context BuildContext` | `t62C41` |
| [`PlatformSelectableRegionContextMenu.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_web.dart#L41) | `Cu L41C3` | `N child Widget` · `n key Key? ↑∅` | — |
| `PlatformSelectableRegionContextMenu.attach` | `Msu L51C3` | `P client SelectionContainerDelegate` | — |
| `PlatformSelectableRegionContextMenu.detach` | `Msu L57C3` | `P client SelectionContainerDelegate` | — |
| `PlatformSelectableRegionContextMenu.debugResetRegistry` | `Mstu L86C3` | — | — |
| `PlatformSelectableRegionContextMenu.build` | `Mu L151C3` | `P context BuildContext` | — |
| [`PlatformViewLink.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1240) | <a id="args-platformviewlink"></a> `C L1240C3` | `n key Key? ↑∅` · `N surfaceFactory PlatformViewSurfaceFactory Widget Function(BuildContext, PlatformViewController) F249` · `N onCreatePlatformView CreatePlatformViewCallback PlatformViewController Function(PlatformViewCreationParams) F220` · `N viewType String` | — |
| `PlatformViewLink.createState` | `M L1261C3` | — | — |
| [`PlatformViewSurface.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1391) | <a id="args-platformviewsurface"></a> `C L1391C3` | `n key Key? ↑∅` · `N controller PlatformViewController` · `N hitTestBehavior PlatformViewHitTestBehavior` · `N gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` | — |
| `PlatformViewSurface.createRenderObject` | `M L1454C3` | `P context BuildContext` | — |
| `PlatformViewSurface.updateRenderObject` | `M L1463C3` | `P context BuildContext` · `P renderObject PlatformViewRenderBox` | — |
| [`pointerDragAnchorStrategy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L119) | `T L119C1` | `P draggable Draggable<Object>` · `P context BuildContext` · `P position Offset` | — |
| [`PopEntry.onPopInvoked`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2922) | `Md L2922C3` | `P didPop bool` | — |
| `PopEntry.onPopInvokedWithResult` | `M L2929C3` | `P didPop bool` · `P result T?` | — |
| `PopEntry.toString` | `M L2935C3` | — | — |
| [`PopNavigatorRouterDelegateMixin.popRoute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1612) | `M L1612C3` | — | — |
| [`PopScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pop_scope.dart#L84) | <a id="args-popscope"></a> `C L84C3` | `n key Key? ↑∅` · `N child Widget` · `n canPop bool =true` · `n onPopInvokedWithResult PopInvokedWithResultCallback void Function(bool, T?)? F329` · `nd onPopInvoked PopInvokedCallback void Function(bool)? F002` | `a96C8` |
| `PopScope.createState` | `M L167C3` | — | — |
| [`PopupRoute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2381) | `C L2381C3` | `n settings RouteSettings? ↑∅` · `n requestFocus bool? ↑∅` · `n filter ImageFilter? ↑∅` · `n traversalEdgeBehavior TraversalEdgeBehavior? ↑∅` · `n directionalTraversalEdgeBehavior TraversalEdgeBehavior? ↑∅` | — |
| [`PopupWindow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1769) | `Cu L1769C3` | `n key Key? ↑∅` · `N controller PopupWindowController` · `N child Widget` | `t1780C7` |
| `PopupWindow.build` | `Mu L1794C3` | `P context BuildContext` | — |
| [`PopupWindowController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L928) | `Fu L928C3` | `N parent BaseWindowController` · `N anchorRect Rect` · `N positioner WindowPositioner` · `n constraints BoxConstraints?` · `n delegate PopupWindowControllerDelegate?` | `t955C7` |
| `PopupWindowController.empty` | `Cpu L969C3` | — | — |
| `PopupWindowController.setConstraints` | `Mau L991C3` | `P constraints BoxConstraints` | — |
| `PopupWindowController.updatePosition` | `Mau L1001C3` | `n anchorRect Rect? ?` · `n positioner WindowPositioner? ?` | — |
| `PopupWindowController.activate` | `Mu L1017C3` | — | `t1037C9` |
| [`PopupWindowControllerDelegate.onWindowDestroyed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L888) | `Mu L888C3` | — | `t894C7` |
| [`PopupWindowControllerLinux.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_linux.dart#L892) | `Cu L892C3` | `N owner WindowingOwnerLinux` · `N delegate PopupWindowControllerDelegate` · `N constraints BoxConstraints` · `N anchorRect Rect` · `N positioner WindowPositioner` · `N parent BaseWindowController` | — |
| [`PopupWindowControllerMacOS.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_macos.dart#L412) | `Cu L412C3` | `N owner WindowingOwnerMacOS` · `N delegate PopupWindowControllerDelegate` · `N contentSizeConstraints BoxConstraints` · `N parent BaseWindowController` · `N anchorRect Rect` · `N positioner WindowPositioner` | — |
| `PopupWindowControllerMacOS.updatePosition` | `Mu L436C3` | `n anchorRect Rect?` · `n positioner WindowPositioner?` | — |
| `PopupWindowControllerMacOS.setConstraints` | `Mu L493C3` | `P constraints BoxConstraints` | — |
| [`PopupWindowControllerWin32.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_win32.dart#L1025) | `Cu L1025C3` | `N owner WindowingOwnerWin32` · `N delegate PopupWindowControllerDelegate` · `N contentSizeConstraints BoxConstraints` · `N parent BaseWindowController` · `N anchorRect Rect` · `N positioner WindowPositioner` | `t1056C7` |
| `PopupWindowControllerWin32.getWindowHandle` | `Mu L1079C3` | — | — |
| `PopupWindowControllerWin32.destroy` | `Mu L1102C3` | — | — |
| `PopupWindowControllerWin32.updatePosition` | `Mu L1114C3` | `n anchorRect Rect?` · `n positioner WindowPositioner?` | — |
| `PopupWindowControllerWin32.handleWindowsMessage` | `Mu L1147C3` | `P view FlutterView` · `P windowHandle Pointer<Void> (HWND)` · `P message int` · `P wParam int` · `P lParam int` | — |
| `PopupWindowControllerWin32.setConstraints` | `Mu L1196C3` | `P constraints BoxConstraints` | — |
| `PopupWindowControllerWin32.activate` | `Mu L1199C3` | — | — |
| [`Positioned.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4914) | <a id="args-positioned"></a> `C L4914C3` | `n key Key? ↑∅` · `n left double?` · `n top double?` · `n right double?` · `n bottom double?` · `n width double?` · `n height double?` · `N child Widget` | `a4936C8 a4937C8` |
| `Positioned.fromRect` | `C L4939C3` | `n key Key? ↑∅` · `N rect Rect` · `N child Widget` | — |
| `Positioned.fromRelativeRect` | `C L4952C3` | `n key Key? ↑∅` · `N rect RelativeRect` · `N child Widget` | — |
| `Positioned.fill` | `C L4964C3` | `n key Key? ↑∅` · `n left double? =0.0` · `n top double? =0.0` · `n right double? =0.0` · `n bottom double? =0.0` · `N child Widget` | — |
| `Positioned.directional` | `F L4976C3` | `n key Key?` · `N textDirection TextDirection` · `n start double?` · `n top double?` · `n end double?` · `n bottom double?` · `n width double?` · `n height double?` · `N child Widget` | — |
| `Positioned.applyParentData` | `M L5073C3` | `P renderObject RenderObject` | `a5075C5` |
| `Positioned.debugFillProperties` | `M L5117C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`PositionedDirectional.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5162) | <a id="args-positioneddirectional"></a> `C L5162C3` | `n key Key? ↑∅` · `n start double?` · `n top double?` · `n end double?` · `n bottom double?` · `n width double?` · `n height double?` · `N child Widget` | — |
| `PositionedDirectional.build` | `M L5227C3` | `P context BuildContext` | — |
| [`PositionedTransition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L787) | <a id="args-positionedtransition"></a> `C L787C3` | `n key Key? ↑∅` · `N rect Animation<RelativeRect>` · `N child Widget` | — |
| `PositionedTransition.build` | `M L802C3` | `P context BuildContext` | — |
| [`precacheImage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L78) | `T L78C1` | `P provider ImageProvider<Object>` · `P context BuildContext` · `n size Size?` · `n onError ImageErrorListener void Function(Object, StackTrace?)? F008` | — |
| [`PredictiveBackRoute.handleStartBackGesture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L661) | `Ma L661C3` | `n progress double =0.0` | — |
| `PredictiveBackRoute.handleUpdateBackGestureProgress` | `Ma L667C3` | `N progress double` | — |
| `PredictiveBackRoute.handleCommitBackGesture` | `Ma L674C3` | — | — |
| `PredictiveBackRoute.handleCancelBackGesture` | `Ma L677C3` | — | — |
| [`PreferredSize.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/preferred_size.dart#L67) | <a id="args-preferredsize"></a> `C L67C3` | `n key Key? ↑∅` · `N preferredSize Size` · `N child Widget` | — |
| `PreferredSize.build` | `M L78C3` | `P context BuildContext` | — |
| [`PreviousFocusAction.invoke`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2454) | `M L2454C3` | `P intent PreviousFocusIntent` | — |
| `PreviousFocusAction.toKeyEventResult` | `M L2465C3` | `P intent PreviousFocusIntent` · `P invokeResult bool` | — |
| [`PreviousFocusIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2441) | `C L2441C3` | — | — |
| [`PrimaryScrollController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/primary_scroll_controller.dart#L61) | <a id="args-primaryscrollcontroller"></a> `C L61C3` | `n key Key? ↑∅` · `N controller ScrollController` · `n automaticallyInheritForPlatforms Set<TargetPlatform> =_kMobilePlatforms` · `n scrollDirection Axis? =Axis.vertical` · `N child Widget` | — |
| `PrimaryScrollController.none` | `C L70C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `PrimaryScrollController.shouldInherit` | `Ms L113C3` | `P context BuildContext` · `P scrollDirection Axis` | — |
| `PrimaryScrollController.maybeOf` | `Ms L139C3` | `P context BuildContext` | — |
| `PrimaryScrollController.of` | `Ms L158C3` | `P context BuildContext` | `a173C5 t!+175C9` |
| `PrimaryScrollController.updateShouldNotify` | `M L191C3` | `P oldWidget PrimaryScrollController` | — |
| `PrimaryScrollController.debugFillProperties` | `M L194C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`PrioritizedAction.isEnabled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1625) | `M L1625C3` | `P intent PrioritizedIntents` · `p context BuildContext?` | — |
| `PrioritizedAction.invoke` | `M L1645C3` | `P intent PrioritizedIntents` · `p context BuildContext?` | — |
| [`PrioritizedIntents.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1604) | `C L1604C3` | `N orderedIntents List<Intent>` | — |
| [`ProxyElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6154) | `C L6154C3` | `P widget ProxyWidget` | — |
| `ProxyElement.build` | `M L6157C3` | — | — |
| `ProxyElement.update` | `M L6160C3` | `P newWidget ProxyWidget` | `a6163C5 a6165C5` |
| `ProxyElement.updated` | `Mp L6170C3` | `P oldWidget ProxyWidget` | — |
| `ProxyElement.notifyClients` | `Map L6180C3` | `P oldWidget ProxyWidget` | — |
| [`ProxyWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1530) | `C L1530C3` | `n key Key? ↑∅` · `N child Widget` | — |
