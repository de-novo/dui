English | [简体中文](../zh-CN/flutter-args-widgets-a-d.md) | [한국어](../ko/flutter-args-widgets-a-d.md)

# Flutter arguments · `widgets A–D`

[Lookup and notation](flutter-arguments.md) · [Callback IDs](flutter-signatures.md) · [Enums](flutter-enums.md) · [Checks](flutter-checks.md)

Flutter 3.50.4. Each group links its first declaration. Read lines and columns in that file. `N` and `P` are required named and positional inputs. `n` and `p` are optional. `↑` follows a super parameter, `→` a factory target, `∅` no expression there, `?` an implementation to inspect. `a` and `t` in the last column locate assertions and throws.

## widgets · A

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`AbsorbPointer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7725) | <a id="args-absorbpointer"></a> `C L7725C3` | `n key Key? ↑∅` · `n absorbing bool =true` · `n child Widget? ↑∅` | — |
| `AbsorbPointer.createRenderObject` | `M L7739C3` | `P context BuildContext` | — |
| `AbsorbPointer.updateRenderObject` | `M L7744C3` | `P context BuildContext` · `P renderObject RenderAbsorbPointer` | — |
| `AbsorbPointer.debugFillProperties` | `M L7749C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AbstractLayoutBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/layout_builder.dart#L41) | `C L41C3` | `n key Key? ↑∅` | — |
| `AbstractLayoutBuilder.createElement` | `M L49C3` | — | — |
| `AbstractLayoutBuilder.updateShouldRebuild` | `Mp L52C3` | `P oldWidget AbstractLayoutBuilder<LayoutInfoType>` | — |
| `AbstractLayoutBuilder.createRenderObject` | `Ma L74C3` | `P context BuildContext` | — |
| [`AccessibilityEvaluation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart#L103) | `Cu L103C3` | — | — |
| `AccessibilityEvaluation.evaluate` | `Mau L109C3` | `P binding WidgetsBinding` | — |
| [`AccessibilityInspector.initServiceExtensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/accessibility_inspector.dart#L49) | `Mu L49C3` | `P registerServiceExtension void Function({required Future<Map<String, dynamic>> Function(Map<String, String>) callback, required String name}) F116` | — |
| `AccessibilityInspector.resetAllState` | `Mtu L72C3` | — | — |
| [`Action.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L136) | `C L136C3` | — | — |
| `Action.overridable` | `F L139C3` | `N defaultAction Action<T>` · `N context BuildContext` | — |
| `Action.isEnabled` | `M L260C3` | `P intent T` | — |
| `Action.consumesKey` | `M L286C3` | `P intent T` | — |
| `Action.toKeyEventResult` | `M L299C3` | `P intent T` · `P invokeResult Object?` | — |
| `Action.invoke` | `Map L316C3` | `P intent T` | — |
| `Action.addActionListener` | `M L361C3` | `P listener ActionListenerCallback void Function(Action<Intent>) F100` | — |
| `Action.removeActionListener` | `M L385C3` | `P listener ActionListenerCallback void Function(Action<Intent>) F100` | — |
| `Action.notifyActionListeners` | `Mpt L399C3` | — | `a425C7` |
| [`ActionDispatcher.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L637) | `C L637C3` | — | — |
| `ActionDispatcher.invokeAction` | `M L640C3` | `P action Action<Intent>` · `P intent Intent` · `p context BuildContext?` | `a662C5` |
| `ActionDispatcher.invokeActionIfEnabled` | `M L666C3` | `P action Action<Intent>` · `P intent Intent` · `p context BuildContext?` | — |
| [`ActionListener.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L479) | <a id="args-actionlistener"></a> `C L479C3` | `n key Key? ↑∅` · `N listener ActionListenerCallback void Function(Action<Intent>) F100` · `N action Action<Intent>` · `N child Widget` | — |
| `ActionListener.createState` | `M L496C3` | — | — |
| [`Actions.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L730) | <a id="args-actions"></a> `C L730C3` | `n key Key? ↑∅` · `n dispatcher ActionDispatcher?` · `N actions Map<Type, Action<Intent>>` · `N child Widget` | — |
| `Actions.handler` | `Ms L796C3` | `P context BuildContext` · `P intent T` | — |
| `Actions.find` | `Ms L825C3` | `P context BuildContext` · `n intent T?` | `a847C5 t!+850C9` |
| `Actions.maybeFind` | `Ms L866C3` | `P context BuildContext` · `n intent T?` | `a918C5 t!+919C7` |
| `Actions.of` | `Ms L964C3` | `P context BuildContext` | — |
| `Actions.invoke` | `Ms L974C3` | `P context BuildContext` · `P intent T` | `a1000C5 t!+1002C9` |
| `Actions.maybeInvoke` | `Ms L1020C3` | `P context BuildContext` · `P intent T` | — |
| `Actions.createState` | `M L1047C3` | — | — |
| `Actions.debugFillProperties` | `M L1050C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ActivateIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1539) | `C L1539C3` | — | — |
| [`Align.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2494) | <a id="args-align"></a> `C L2494C3` | `n key Key? ↑∅` · `n alignment AlignmentGeometry =Alignment.center` · `n widthFactor double?` · `n heightFactor double?` · `n child Widget? ↑∅` | `a2503C8 a2504C8` |
| `Align.createRenderObject` | `M L2534C3` | `P context BuildContext` | — |
| `Align.updateRenderObject` | `M L2544C3` | `P context BuildContext` · `P renderObject RenderPositionedBox` | — |
| `Align.debugFillProperties` | `M L2553C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AlignTransition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L963) | <a id="args-aligntransition"></a> `C L963C3` | `n key Key? ↑∅` · `N alignment Animation<AlignmentGeometry>` · `N child Widget` · `n widthFactor double?` · `n heightFactor double?` | — |
| `AlignTransition.build` | `M L991C3` | `P context BuildContext` | — |
| [`AlwaysScrollableScrollPhysics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_physics.dart#L1076) | `C L1076C3` | `n parent ScrollPhysics? ↑∅` | — |
| `AlwaysScrollableScrollPhysics.applyTo` | `M L1080C3` | `P ancestor ScrollPhysics?` | — |
| `AlwaysScrollableScrollPhysics.shouldAcceptUserOffset` | `M L1085C3` | `P position ScrollMetrics` | — |
| [`AndroidView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L71) | <a id="args-androidview"></a> `C L71C3` | `n key Key? ↑∅` · `N viewType String` · `n onPlatformViewCreated PlatformViewCreatedCallback void Function(int)? F004` · `n hitTestBehavior PlatformViewHitTestBehavior =PlatformViewHitTestBehavior.opaque` · `n layoutDirection TextDirection?` · `n gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>?` · `n creationParams dynamic` · `n creationParamsCodec MessageCodec<dynamic>?` · `n clipBehavior Clip =Clip.hardEdge` | `a86C8` |
| `AndroidView.createState` | `M L199C3` | — | — |
| [`AndroidViewSurface.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1488) | <a id="args-androidviewsurface"></a> `C L1488C3` | `n key Key? ↑∅` · `N controller AndroidViewController` · `N hitTestBehavior PlatformViewHitTestBehavior` · `N gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` | — |
| `AndroidViewSurface.createState` | `M L1509C3` | — | — |
| [`AnimatedAlign.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L980) | <a id="args-animatedalign"></a> `C L980C3` | `n key Key? ↑∅` · `N alignment AlignmentGeometry` · `n child Widget?` · `n heightFactor double?` · `n widthFactor double?` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` | `a991C8 a992C8` |
| `AnimatedAlign.createState` | `M L1027C3` | — | — |
| `AnimatedAlign.debugFillProperties` | `M L1030C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L1223) | <a id="args-animatedbuilder"></a> `C L1223C3` | `n key Key? ↑∅` · `N animation Listenable` · `N builder TransitionBuilder Widget Function(BuildContext, Widget?) F143` · `n child Widget? ↑∅` | — |
| [`AnimatedContainer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L608) | <a id="args-animatedcontainer"></a> `C L608C3` | `n key Key? ↑∅` · `n alignment AlignmentGeometry?` · `n padding EdgeInsetsGeometry?` · `n color Color?` · `n decoration Decoration?` · `n foregroundDecoration Decoration?` · `n width double?` · `n height double?` · `n constraints BoxConstraints?` · `n margin EdgeInsetsGeometry?` · `n transform Matrix4?` · `n transformAlignment AlignmentGeometry?` · `n child Widget?` · `n clipBehavior Clip =Clip.none` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` | `a627C8 a628C8 a629C8 a630C8 a631C8` |
| `AnimatedContainer.createState` | `M L718C3` | — | — |
| `AnimatedContainer.debugFillProperties` | `M L721C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedCrossFade.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_cross_fade.dart#L124) | <a id="args-animatedcrossfade"></a> `C L124C3` | `n key Key? ↑∅` · `N firstChild Widget` · `N secondChild Widget` · `n firstCurve Curve =Curves.linear` · `n secondCurve Curve =Curves.linear` · `n sizeCurve Curve =Curves.linear` · `n alignment AlignmentGeometry =Alignment.topCenter` · `N crossFadeState CrossFadeState` · `N duration Duration` · `n reverseDuration Duration?` · `n layoutBuilder AnimatedCrossFadeBuilder Widget Function(Widget, Key, Widget, Key) F273 =fn AnimatedCrossFade.defaultLayoutBuilder` · `n excludeBottomFocus bool =true` · `n clipBehavior Clip =Clip.hardEdge` · `n onEnd VoidCallback void Function()? F001` | — |
| `AnimatedCrossFade.defaultLayoutBuilder` | `Ms L239C3` | `P topChild Widget` · `P topChildKey Key` · `P bottomChild Widget` · `P bottomChildKey Key` | — |
| `AnimatedCrossFade.createState` | `M L263C3` | — | — |
| `AnimatedCrossFade.debugFillProperties` | `M L266C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedDefaultTextStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L2058) | <a id="args-animateddefaulttextstyle"></a> `C L2058C3` | `n key Key? ↑∅` · `N child Widget` · `N style TextStyle` · `n textAlign TextAlign?` · `n softWrap bool =true` · `n overflow TextOverflow =TextOverflow.clip` · `n maxLines int?` · `n textWidthBasis TextWidthBasis =TextWidthBasis.parent` · `n textHeightBehavior TextHeightBehavior?` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` | `a2072C8` |
| `AnimatedDefaultTextStyle.createState` | `M L2116C3` | — | — |
| `AnimatedDefaultTextStyle.debugFillProperties` | `M L2120C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedFractionallySizedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L2344) | <a id="args-animatedfractionallysizedbox"></a> `C L2344C3` | `n key Key? ↑∅` · `n alignment AlignmentGeometry =Alignment.center` · `n child Widget?` · `n heightFactor double?` · `n widthFactor double?` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` | `a2359C8 a2360C8` |
| `AnimatedFractionallySizedBox.createState` | `M L2376C3` | — | — |
| `AnimatedFractionallySizedBox.debugFillProperties` | `M L2380C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedGrid.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L386) | <a id="args-animatedgrid"></a> `C L386C3` | `n key Key? ↑∅` · `N itemBuilder AnimatedItemBuilder Widget Function(BuildContext, int, Animation<double>) F041` · `N gridDelegate SliverGridDelegate` · `n initialItemCount int =0` · `n scrollDirection Axis =Axis.vertical` · `n reverse bool =false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n padding EdgeInsetsGeometry? ↑∅` · `n clipBehavior Clip =Clip.hardEdge` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` | `a401C8` |
| `AnimatedGrid.of` | `Ms L416C3` | `P context BuildContext` | `a436C5 t!+438C9` |
| `AnimatedGrid.maybeOf` | `Ms L459C3` | `P context BuildContext` | — |
| `AnimatedGrid.createState` | `M L481C3` | — | — |
| [`AnimatedGridState.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L527) | `Mp L527C3` | `P context BuildContext` | — |
| [`AnimatedList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L77) | <a id="args-animatedlist"></a> `C L77C3` | `n key Key? ↑∅` · `N itemBuilder AnimatedItemBuilder Widget Function(BuildContext, int, Animation<double>) F041` · `n initialItemCount int =0` · `n scrollDirection Axis =Axis.vertical` · `n reverse bool =false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n shrinkWrap bool =false` · `n padding EdgeInsetsGeometry? ↑∅` · `n clipBehavior Clip =Clip.hardEdge` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` | `a92C8` |
| `AnimatedList.separated` | `C L94C3` | `n key Key? ↑∅` · `N itemBuilder AnimatedItemBuilder Widget Function(BuildContext, int, Animation<double>) F041` · `N separatorBuilder AnimatedItemBuilder Widget Function(BuildContext, int, Animation<double>) F041` · `N removedSeparatorBuilder AnimatedItemBuilder Widget Function(BuildContext, int, Animation<double>) F041` · `n initialItemCount int =0` · `n scrollDirection Axis =Axis.vertical` · `n reverse bool =false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n shrinkWrap bool =false` · `n padding EdgeInsetsGeometry? ↑∅` · `n clipBehavior Clip =Clip.hardEdge` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` | `a177C8` |
| `AnimatedList.of` | `Ms L189C3` | `P context BuildContext` | `a209C5 t!+211C9` |
| `AnimatedList.maybeOf` | `Ms L232C3` | `P context BuildContext` | — |
| `AnimatedList.createState` | `M L262C3` | — | — |
| [`AnimatedListState.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L315) | `Mp L315C3` | `P context BuildContext` | — |
| [`AnimatedModalBarrier.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/modal_barrier.dart#L286) | <a id="args-animatedmodalbarrier"></a> `C L286C3` | `n key Key? ↑∅` · `N color Animation<Color?>` · `n dismissible bool =true` · `n semanticsLabel String?` · `n barrierSemanticsDismissible bool?` · `n onDismiss VoidCallback void Function()? F001` · `n clipDetailsNotifier ValueNotifier<EdgeInsets>?` · `n semanticsOnTapHint String?` | — |
| `AnimatedModalBarrier.build` | `M L348C3` | `P context BuildContext` | — |
| [`AnimatedOpacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1851) | <a id="args-animatedopacity"></a> `C L1851C3` | `n key Key? ↑∅` · `n child Widget?` · `N opacity double` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` · `n alwaysIncludeSemantics bool =false` | `a1862C8` |
| `AnimatedOpacity.createState` | `M L1885C3` | — | — |
| `AnimatedOpacity.debugFillProperties` | `M L1888C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedPadding.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L890) | <a id="args-animatedpadding"></a> `C L890C3` | `n key Key? ↑∅` · `N padding EdgeInsetsGeometry` · `n child Widget?` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` | `a899C8` |
| `AnimatedPadding.createState` | `M L909C3` | — | — |
| `AnimatedPadding.debugFillProperties` | `M L912C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedPhysicalModel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L2195) | <a id="args-animatedphysicalmodel"></a> `C L2195C3` | `n key Key? ↑∅` · `N child Widget` · `n shape BoxShape =BoxShape.rectangle` · `n clipBehavior Clip =Clip.none` · `n borderRadius BorderRadius?` · `n elevation double =0.0` · `N color Color` · `n animateColor bool =true` · `N shadowColor Color` · `n animateShadowColor bool =true` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` | `a2216C8` |
| `AnimatedPhysicalModel.createState` | `M L2256C3` | — | — |
| `AnimatedPhysicalModel.debugFillProperties` | `M L2259C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedPositioned.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1130) | <a id="args-animatedpositioned"></a> `C L1130C3` | `n key Key? ↑∅` · `N child Widget` · `n left double?` · `n top double?` · `n right double?` · `n bottom double?` · `n width double?` · `n height double?` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` | `a1148C8 a1149C8` |
| `AnimatedPositioned.fromRect` | `C L1151C3` | `n key Key? ↑∅` · `N child Widget` · `N rect Rect` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` | — |
| `AnimatedPositioned.createState` | `M L1195C3` | — | — |
| `AnimatedPositioned.debugFillProperties` | `M L1198C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedPositionedDirectional.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1302) | <a id="args-animatedpositioneddirectional"></a> `C L1302C3` | `n key Key? ↑∅` · `N child Widget` · `n start double?` · `n top double?` · `n end double?` · `n bottom double?` · `n width double?` · `n height double?` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` | `a1319C8 a1320C8` |
| `AnimatedPositionedDirectional.createState` | `M L1351C3` | — | — |
| `AnimatedPositionedDirectional.debugFillProperties` | `M L1355C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedRotation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1621) | <a id="args-animatedrotation"></a> `C L1621C3` | `n key Key? ↑∅` · `n child Widget?` · `N turns double` · `n alignment Alignment =Alignment.center` · `n filterQuality FilterQuality?` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` | — |
| `AnimatedRotation.createState` | `M L1656C3` | — | — |
| `AnimatedRotation.debugFillProperties` | `M L1659C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedScale.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1493) | <a id="args-animatedscale"></a> `C L1493C3` | `n key Key? ↑∅` · `n child Widget?` · `N scale double` · `n alignment Alignment =Alignment.center` · `n filterQuality FilterQuality?` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` | — |
| `AnimatedScale.createState` | `M L1525C3` | — | — |
| `AnimatedScale.debugFillProperties` | `M L1528C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedSize.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_size.dart#L28) | <a id="args-animatedsize"></a> `C L28C3` | `n key Key? ↑∅` · `n child Widget?` · `n alignment AlignmentGeometry =Alignment.center` · `n curve Curve =Curves.linear` · `N duration Duration` · `n reverseDuration Duration?` · `n clipBehavior Clip =Clip.hardEdge` · `n onEnd VoidCallback void Function()? F001` | — |
| `AnimatedSize.createState` | `M L91C3` | — | — |
| [`AnimatedSlide.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1721) | <a id="args-animatedslide"></a> `C L1721C3` | `n key Key? ↑∅` · `n child Widget?` · `N offset Offset` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` | — |
| `AnimatedSlide.createState` | `M L1740C3` | — | — |
| `AnimatedSlide.debugFillProperties` | `M L1743C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedSwitcher.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_switcher.dart#L115) | <a id="args-animatedswitcher"></a> `C L115C3` | `n key Key? ↑∅` · `n child Widget?` · `N duration Duration` · `n reverseDuration Duration?` · `n switchInCurve Curve =Curves.linear` · `n switchOutCurve Curve =Curves.linear` · `n transitionBuilder AnimatedSwitcherTransitionBuilder Widget Function(Widget, Animation<double>) F272 =fn AnimatedSwitcher.defaultTransitionBuilder` · `n layoutBuilder AnimatedSwitcherLayoutBuilder Widget Function(Widget?, List<Widget>) F274 =fn AnimatedSwitcher.defaultLayoutBuilder` | — |
| `AnimatedSwitcher.createState` | `M L214C3` | — | — |
| `AnimatedSwitcher.defaultTransitionBuilder` | `Ms L217C3` | `P child Widget` · `P animation Animation<double>` | — |
| `AnimatedSwitcher.defaultLayoutBuilder` | `Ms L228C3` | `P currentChild Widget?` · `P previousChildren List<Widget>` | — |
| `AnimatedSwitcher.debugFillProperties` | `M L242C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L81) | `C L81C3` | `n key Key? ↑∅` · `N listenable Listenable` | — |
| `AnimatedWidget.build` | `Map L91C3` | `P context BuildContext` | — |
| `AnimatedWidget.createState` | `M L96C3` | — | — |
| `AnimatedWidget.debugFillProperties` | `M L100C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnimatedWidgetBaseState.initState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L558) | `Mp L558C3` | — | — |
| [`AnnotatedRegion.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/annotated_region.dart#L16) | <a id="args-annotatedregion"></a> `C L16C3` | `n key Key? ↑∅` · `N child Widget` · `N value T` · `n sized bool =true` | — |
| `AnnotatedRegion.createRenderObject` | `M L42C3` | `P context BuildContext` | — |
| `AnnotatedRegion.updateRenderObject` | `M L47C3` | `P context BuildContext` · `P renderObject RenderAnnotatedRegion<T>` | — |
| [`AppKitView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L354) | <a id="args-appkitview"></a> `C L354C3` | `n key Key? ↑∅` · `N viewType String` · `n onPlatformViewCreated PlatformViewCreatedCallback void Function(int)? F004 ↑∅` · `n hitTestBehavior PlatformViewHitTestBehavior =PlatformViewHitTestBehavior.opaque` · `n layoutDirection TextDirection? ↑∅` · `n creationParams dynamic ↑∅` · `n creationParamsCodec MessageCodec<dynamic>? ↑∅` · `n gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>? ↑∅` | — |
| `AppKitView.createState` | `M L366C3` | — | — |
| [`AppLifecycleListener.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L66) | `C L66C3` | `n binding WidgetsBinding?` · `n onResume VoidCallback void Function()? F001` · `n onInactive VoidCallback void Function()? F001` · `n onHide VoidCallback void Function()? F001` · `n onShow VoidCallback void Function()? F001` · `n onPause VoidCallback void Function()? F001` · `n onRestart VoidCallback void Function()? F001` · `n onDetach VoidCallback void Function()? F001` · `n onExitRequested AppExitRequestCallback Future<AppExitResponse> Function()? F188` · `n onStateChange ValueChanged void Function(AppLifecycleState)? F297` | `a80C5` |
| `AppLifecycleListener.dispose` | `M L174C3` | — | `a181C5 a182C5 a184C5` |
| `AppLifecycleListener.didRequestAppExit` | `M L204C3` | — | `a206C5` |
| `AppLifecycleListener.didChangeAppLifecycleState` | `M L213C3` | `P state AppLifecycleState` | `a215C5 a225C9 a233C9 a245C9 a257C9 a265C9` |
| `AppLifecycleListener.debugFillProperties` | `M L275C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AspectRatio.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3763) | <a id="args-aspectratio"></a> `C L3763C3` | `n key Key? ↑∅` · `N aspectRatio double` · `n child Widget? ↑∅` | `a3767C7` |
| `AspectRatio.createRenderObject` | `M L3775C3` | `P context BuildContext` | — |
| `AspectRatio.updateRenderObject` | `M L3779C3` | `P context BuildContext` · `P renderObject RenderAspectRatio` | — |
| `AspectRatio.debugFillProperties` | `M L3784C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AsyncSnapshot.nothing`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L213) | `C L213C3` | — | — |
| `AsyncSnapshot.waiting` | `C L216C3` | — | — |
| `AsyncSnapshot.withData` | `C L219C3` | `P state ConnectionState` · `P data T` | — |
| `AsyncSnapshot.withError` | `C L222C3` | `P state ConnectionState` · `P error Object` · `p stackTrace StackTrace =StackTrace.empty` | — |
| `AsyncSnapshot.inState` | `M L276C3` | `P state ConnectionState` | — |
| `AsyncSnapshot.toString` | `M L297C3` | — | — |
| `AsyncSnapshot.==` | `M L301C3` | `P other Object` | — |
| [`AutocompleteFirstOptionIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L772) | `C L772C3` | — | — |
| [`AutocompleteHighlightedOption.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L813) | <a id="args-autocompletehighlightedoption"></a> `C L813C3` | `n key Key? ↑∅` · `N highlightIndexNotifier ValueNotifier<int>` · `N child Widget` | — |
| `AutocompleteHighlightedOption.of` | `Ms L820C3` | `P context BuildContext` | — |
| [`AutocompleteLastOptionIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L778) | `C L778C3` | — | — |
| [`AutocompleteNextOptionIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L766) | `C L766C3` | — | — |
| [`AutocompleteNextPageOptionIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L785) | `C L785C3` | — | — |
| [`AutocompletePreviousOptionIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L760) | `C L760C3` | — | — |
| [`AutocompletePreviousPageOptionIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L792) | `C L792C3` | — | — |
| [`AutofillGroup.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autofill.dart#L72) | <a id="args-autofillgroup"></a> `C L72C3` | `n key Key? ↑∅` · `N child Widget` · `n onDisposeAction AutofillContextAction =AutofillContextAction.commit` | — |
| `AutofillGroup.maybeOf` | `Ms L79C3` | `P context BuildContext` | — |
| `AutofillGroup.of` | `Ms L98C3` | `P context BuildContext` | `a117C5 t!+119C9` |
| `AutofillGroup.createState` | `M L148C3` | — | — |
| [`AutofillGroupState.getAutofillClient`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autofill.dart#L176) | `M L176C3` | `P autofillId String` | — |
| `AutofillGroupState.register` | `M L186C3` | `P client AutofillClient` | — |
| `AutofillGroupState.unregister` | `M L200C3` | `P autofillId String` | `a214C5` |
| `AutofillGroupState.didChangeDependencies` | `Mp L218C3` | — | — |
| `AutofillGroupState.build` | `Mp L225C3` | `P context BuildContext` | — |
| `AutofillGroupState.dispose` | `Mp L231C3` | — | — |
| [`AutomaticKeepAlive.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/automatic_keep_alive.dart#L72) | <a id="args-automatickeepalive"></a> `C L72C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `AutomaticKeepAlive.createState` | `M L81C3` | — | — |
| [`AutomaticKeepAliveClientMixin.updateKeepAlive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/automatic_keep_alive.dart#L442) | `Mp L442C3` | — | — |
| `AutomaticKeepAliveClientMixin.initState` | `M L458C3` | — | — |
| `AutomaticKeepAliveClientMixin.deactivate` | `M L466C3` | — | — |
| `AutomaticKeepAliveClientMixin.build` | `M L474C3` | `P context BuildContext` | — |

## widgets · B

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`BackButtonDispatcher.invokeCallback`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L978) | `M L978C3` | `P defaultValue Future<bool>` | — |
| `BackButtonDispatcher.createChildBackButtonDispatcher` | `M L1020C3` | — | — |
| `BackButtonDispatcher.takePriority` | `M L1039C3` | — | — |
| `BackButtonDispatcher.deferTo` | `M L1050C3` | `P child ChildBackButtonDispatcher` | `a1066C5` |
| `BackButtonDispatcher.forget` | `M L1071C3` | `P child ChildBackButtonDispatcher` | — |
| [`BackButtonListener.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1179) | <a id="args-backbuttonlistener"></a> `C L1179C3` | `n key Key? ↑∅` · `N child Widget` · `N onBackButtonPressed ValueGetter Future<bool> Function() F040` | — |
| `BackButtonListener.createState` | `M L1191C3` | — | — |
| [`BackdropFilter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L651) | <a id="args-backdropfilter"></a> `C L651C3` | `n key Key? ↑∅` · `n filter ImageFilter?` · `n filterConfig ImageFilterConfig?` · `n child Widget? ↑∅` · `n blendMode BlendMode =BlendMode.srcOver` · `n enabled bool =true` · `n backdropGroupKey BackdropKey?` | `a666C8 a670C8` |
| `BackdropFilter.grouped` | `C L676C3` | `n key Key? ↑∅` · `n filter ImageFilter?` · `n filterConfig ImageFilterConfig?` · `n child Widget? ↑∅` · `n blendMode BlendMode =BlendMode.srcOver` · `n enabled bool =true` | `a695C8 a699C8` |
| `BackdropFilter.createRenderObject` | `M L760C3` | `P context BuildContext` | — |
| `BackdropFilter.updateRenderObject` | `M L770C3` | `P context BuildContext` · `P renderObject RenderBackdropFilter` | — |
| `BackdropFilter.debugFillProperties` | `M L779C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`BackdropGroup.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L478) | <a id="args-backdropgroup"></a> `C L478C3` | `n key Key? ↑∅` · `N child Widget` · `n backdropKey BackdropKey?` | — |
| `BackdropGroup.updateShouldNotify` | `M L485C3` | `P oldWidget BackdropGroup` | — |
| `BackdropGroup.of` | `Ms L490C3` | `P context BuildContext` | — |
| [`BallisticScrollActivity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L584) | `C L584C3` | `P delegate ScrollActivityDelegate` · `P simulation Simulation` · `P vsync TickerProvider` · `P shouldIgnorePointer bool` | — |
| `BallisticScrollActivity.resetActivity` | `M L607C3` | — | — |
| `BallisticScrollActivity.applyNewDimensions` | `M L612C3` | — | — |
| `BallisticScrollActivity.applyMoveTo` | `Mp L623C3` | `P value double` | — |
| `BallisticScrollActivity.dispatchOverscrollNotification` | `M L643C3` | `P metrics ScrollMetrics` · `P context BuildContext` · `P overscroll double` | — |
| `BallisticScrollActivity.dispose` | `M L666C3` | — | — |
| `BallisticScrollActivity.toString` | `M L672C3` | — | — |
| [`Banner.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/banner.dart#L219) | <a id="args-banner"></a> `C L219C3` | `n key Key? ↑∅` · `n child Widget?` · `N message String` · `n textDirection TextDirection?` · `N location BannerLocation` · `n layoutDirection TextDirection?` · `n color Color =_kColor` · `n textStyle TextStyle =_kTextStyle` · `n shadow BoxShadow =_kShadow` | — |
| `Banner.createState` | `M L283C3` | — | — |
| [`BannerPainter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/banner.dart#L62) | <a id="args-bannerpainter"></a> `C L62C3` | `N message String` · `N textDirection TextDirection` · `N location BannerLocation` · `N layoutDirection TextDirection` · `n color Color =_kColor` · `n textStyle TextStyle =_kTextStyle` · `n shadow BoxShadow =_kShadow` | `a72C5` |
| `BannerPainter.dispose` | `M L127C3` | — | `a131C5` |
| `BannerPainter.paint` | `M L148C3` | `P canvas Canvas` · `P size Size` | — |
| `BannerPainter.shouldRepaint` | `M L166C3` | `P oldDelegate BannerPainter` | — |
| `BannerPainter.hitTest` | `M L174C3` | `P position Offset` | — |
| [`Baseline.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3929) | <a id="args-baseline"></a> `C L3929C3` | `n key Key? ↑∅` · `N baseline double` · `N baselineType TextBaseline` · `n child Widget? ↑∅` | — |
| `Baseline.createRenderObject` | `M L3939C3` | `P context BuildContext` | — |
| `Baseline.updateRenderObject` | `M L3944C3` | `P context BuildContext` · `P renderObject RenderBaseline` | — |
| [`BaseWindowController.destroy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L78) | `Mau L78C3` | — | — |
| [`BaseWindowControllerLinux.notifyListeners`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_linux.dart#L294) | `Mau L294C3` | — | — |
| `BaseWindowControllerLinux.destroy` | `Mu L352C3` | — | — |
| `BaseWindowControllerLinux.setConstraints` | `Mu L381C3` | `P constraints BoxConstraints` | — |
| `BaseWindowControllerLinux.setDecorated` | `Mu L433C3` | `P decorated bool` | — |
| `BaseWindowControllerLinux.setAppPaintable` | `Mu L446C3` | `P appPaintable bool` | — |
| `BaseWindowControllerLinux.setBackgroundColor` | `Mu L461C3` | `P color Color` | — |
| `BaseWindowControllerLinux.beginMoveDrag` | `Mu L473C3` | `N button int` · `n rootX int =0` · `n rootY int =0` · `n timestamp int =0` | — |
| `BaseWindowControllerLinux.beginResizeDrag` | `Mu L487C3` | `N edge WindowDragEdge` · `N button int` · `n rootX int =0` · `n rootY int =0` · `n timestamp int =0` | — |
| [`basicLocaleListResolution`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L106) | `T L106C1` | `P preferredLocales List<Locale>?` · `P supportedLocales Iterable<Locale>` | — |
| [`BlockSemantics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8009) | <a id="args-blocksemantics"></a> `C L8009C3` | `n key Key? ↑∅` · `n blocking bool =true` · `n child Widget? ↑∅` | — |
| `BlockSemantics.createRenderObject` | `M L8017C3` | `P context BuildContext` | — |
| `BlockSemantics.updateRenderObject` | `M L8021C3` | `P context BuildContext` · `P renderObject RenderBlockSemantics` | — |
| `BlockSemantics.debugFillProperties` | `M L8026C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`BorderRadiusTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L139) | `C L139C3` | `n begin BorderRadius? ↑∅` · `n end BorderRadius? ↑∅` | — |
| `BorderRadiusTween.lerp` | `M L145C3` | `P t double` | — |
| [`BorderTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L157) | `C L157C3` | `n begin Border? ↑∅` · `n end Border? ↑∅` | — |
| `BorderTween.lerp` | `M L163C3` | `P t double` | — |
| [`BottomNavigationBarItem.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/bottom_navigation_bar_item.dart#L31) | `C L31C3` | `n key Key?` · `N icon Widget` · `n label String?` · `n activeIcon Widget?` · `n backgroundColor Color?` · `n tooltip String?` · `n semanticsLabel String?` | — |
| [`BouncingScrollPhysics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_physics.dart#L749) | `C L749C3` | `n decelerationRate ScrollDecelerationRate =ScrollDecelerationRate.normal` · `n parent ScrollPhysics? ↑∅` | — |
| `BouncingScrollPhysics.applyTo` | `M L802C3` | `P ancestor ScrollPhysics?` | — |
| `BouncingScrollPhysics.shouldUpdate` | `M L807C3` | `P old BouncingScrollPhysics` | — |
| `BouncingScrollPhysics.frictionFactor` | `M L815C3` | `P overscrollFraction double` | — |
| `BouncingScrollPhysics.applyPhysicsToUserOffset` | `M L834C3` | `P position ScrollMetrics` · `P offset double` | `a836C5 a837C5` |
| `BouncingScrollPhysics.applyBoundaryConditions` | `M L875C3` | `P position ScrollMetrics` · `P value double` | — |
| `BouncingScrollPhysics.createBallisticSimulation` | `M L878C3` | `P position ScrollMetrics` · `P velocity double` | — |
| `BouncingScrollPhysics.carriedMomentum` | `M L915C3` | `P existingVelocity double` | — |
| [`BouncingScrollSimulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_simulation.dart#L19) | `C L19C3` | `N position double` · `N velocity double` · `N leadingExtent double` · `N trailingExtent double` · `N spring SpringDescription` · `n constantDeceleration double =0.0` · `n tolerance Tolerance ↑=Tolerance.defaultTolerance` | `a42C8 a65C9 a72C9` |
| `BouncingScrollSimulation.x` | `M L119C3` | `P time double` | — |
| `BouncingScrollSimulation.dx` | `M L122C3` | `P time double` | — |
| `BouncingScrollSimulation.isDone` | `M L125C3` | `P time double` | — |
| `BouncingScrollSimulation.toString` | `M L128C3` | — | — |
| [`BoxConstraintsTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L45) | `C L45C3` | `n begin BoxConstraints? ↑∅` · `n end BoxConstraints? ↑∅` | — |
| `BoxConstraintsTween.lerp` | `M L51C3` | `P t double` | — |
| [`BoxScrollView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L881) | `C L881C3` | `n key Key? ↑∅` · `n scrollDirection Axis ↑=Axis.vertical` · `n reverse bool ↑=false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n shrinkWrap bool ↑=false` · `n padding EdgeInsetsGeometry?` · `nd cacheExtent double? ↑∅` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` · `n semanticChildCount int? ↑∅` · `n dragStartBehavior DragStartBehavior ↑=DragStartBehavior.start` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior? ↑∅` · `n restorationId String? ↑∅` · `n clipBehavior Clip ↑=Clip.hardEdge` · `n hitTestBehavior HitTestBehavior ↑=HitTestBehavior.opaque` | — |
| `BoxScrollView.buildSlivers` | `M L910C3` | `P context BuildContext` | — |
| `BoxScrollView.buildChildLayout` | `Map L948C3` | `P context BuildContext` | — |
| `BoxScrollView.debugFillProperties` | `M L952C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`BuildContext.findRenderObject`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L2349) | `Ma L2349C3` | — | — |
| `BuildContext.dependOnInheritedElement` | `Ma L2396C3` | `P ancestor InheritedElement` · `n aspect Object? ?` | — |
| `BuildContext.dependOnInheritedWidgetOfExactType` | `Ma L2409C3` | `n aspect Object? ?` | — |
| `BuildContext.getInheritedWidgetOfExactType` | `Ma L2467C3` | — | — |
| `BuildContext.getElementForInheritedWidgetOfExactType` | `Ma L2490C3` | — | — |
| `BuildContext.findAncestorWidgetOfExactType` | `Ma L2510C3` | — | — |
| `BuildContext.findAncestorStateOfType` | `Ma L2538C3` | — | — |
| `BuildContext.findRootAncestorStateOfType` | `Ma L2573C3` | — | — |
| `BuildContext.findAncestorRenderObjectOfType` | `Ma L2586C3` | — | — |
| `BuildContext.visitAncestorElements` | `Ma L2609C3` | `P visitor ConditionalElementVisitor bool Function(Element) F099` | — |
| `BuildContext.visitChildElements` | `Ma L2628C3` | `P visitor ElementVisitor void Function(Element) F015` | — |
| `BuildContext.dispatchNotification` | `Ma L2651C3` | `P notification Notification` | — |
| `BuildContext.describeElement` | `Ma L2658C3` | `P name String` · `n style DiagnosticsTreeStyle =DiagnosticsTreeStyle.errorProperty` | — |
| `BuildContext.describeWidget` | `Ma L2670C3` | `P name String` · `n style DiagnosticsTreeStyle =DiagnosticsTreeStyle.errorProperty` | — |
| `BuildContext.describeMissingAncestor` | `Ma L2678C3` | `N expectedAncestorType Type` | — |
| `BuildContext.describeOwnershipChain` | `Ma L2684C3` | `P name String` | — |
| [`Builder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8250) | <a id="args-builder"></a> `C L8250C3` | `n key Key? ↑∅` · `N builder WidgetBuilder Widget Function(BuildContext) F005` | — |
| `Builder.build` | `M L8262C3` | `P context BuildContext` | — |
| [`BuildOwner.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L2920) | `C L2920C3` | `n onBuildScheduled VoidCallback void Function()? F001` · `n focusManager FocusManager?` | — |
| `BuildOwner.scheduleBuildFor` | `M L2952C3` | `P element Element` | `a2955C5 a2956C5 a2957C5 t!+2965C9 a2982C5 t!+2992C9 a3008C5` |
| `BuildOwner.lockState` | `M L3026C3` | `P callback VoidCallback void Function() F003` | `a3032C5 a3033C5 a3040C7 a3045C5` |
| `BuildOwner.buildScope` | `M L3048C3` | `P context Element` · `p callback VoidCallback void Function()? F001` | `a3079C5 a3080C5 a3081C5 a3094C7 a3111C9 a3113C9 a3121C11 a!+3122C13 a3136C7 a3137C7 a3146C5` |
| `BuildOwner.finalizeTree` | `M L3349C3` | — | `a3363C7 a!+3414C15 t!+3427C15` |
| `BuildOwner.reassemble` | `M L3465C3` | `P root Element` | `a3476C7 a3477C7` |
| [`BuildScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L2703) | `C L2703C3` | `n scheduleRebuild VoidCallback void Function()? F001` | — |
| [`buildTextSpanWithSpellCheckSuggestions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/spell_check.dart#L196) | `T L196C1` | `P value TextEditingValue` · `P composingWithinCurrentTextRange bool` · `P style TextStyle?` · `P misspelledTextStyle TextStyle` · `P spellCheckResults SpellCheckResults` | — |
| [`ButtonActivateIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1556) | `C L1556C3` | — | — |

## widgets · C

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`CallbackAction.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L607) | `C L607C3` | `N onInvoke OnInvokeCallback Object? Function(T) F216` | — |
| `CallbackAction.invoke` | `M L618C3` | `P intent T` | — |
| [`CallbackShortcuts.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L1178) | <a id="args-callbackshortcuts"></a> `C L1178C3` | `n key Key? ↑∅` · `N bindings Map<ShortcutActivator, void Function()>` · `N child Widget` | — |
| `CallbackShortcuts.build` | `M L1215C3` | `P context BuildContext` | — |
| [`CapturedThemes.wrap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/inherited_theme.dart#L138) | `M L138C3` | `P child Widget` | — |
| [`Center.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2582) | <a id="args-center"></a> `C L2582C3` | `n key Key? ↑∅` · `n widthFactor double? ↑∅` · `n heightFactor double? ↑∅` · `n child Widget? ↑∅` | — |
| [`CharacterActivator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L685) | `C L685C3` | `P character String` · `n alt bool =false` · `n control bool =false` · `n meta bool =false` · `n includeRepeats bool =true` | — |
| `CharacterActivator.accepts` | `M L763C3` | `P event KeyEvent` · `P state HardwareKeyboard` | — |
| `CharacterActivator.debugDescribeKeys` | `M L771C3` | — | `a774C5` |
| `CharacterActivator.serializeForMenu` | `M L787C3` | — | — |
| `CharacterActivator.debugFillProperties` | `M L792C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`CheckedModeBanner.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/banner.dart#L338) | <a id="args-checkedmodebanner"></a> `C L338C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `CheckedModeBanner.build` | `M L346C3` | `P context BuildContext` | `a349C5` |
| `CheckedModeBanner.debugFillProperties` | `M L361C3` | `P properties DiagnosticPropertiesBuilder` | `a365C5` |
| [`ChildBackButtonDispatcher.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1125) | `C L1125C3` | `P parent BackButtonDispatcher` | — |
| `ChildBackButtonDispatcher.notifiedByParent` | `Mp L1135C3` | `P defaultValue Future<bool>` | — |
| `ChildBackButtonDispatcher.takePriority` | `M L1146C3` | — | — |
| `ChildBackButtonDispatcher.deferTo` | `M L1152C3` | `P child ChildBackButtonDispatcher` | `a1154C5` |
| `ChildBackButtonDispatcher.removeCallback` | `M L1159C3` | `P callback ValueGetter Future<bool> Function() F040` | — |
| [`childDragAnchorStrategy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L103) | `T L103C1` | `P draggable Draggable<Object>` · `P context BuildContext` · `P position Offset` | — |
| [`ChildVicinity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L1836) | `C L1836C3` | `N xIndex int` · `N yIndex int` | `a1839C7 a1840C7` |
| `ChildVicinity.==` | `M L1864C3` | `P other Object` | — |
| `ChildVicinity.compareTo` | `M L1872C3` | `P other ChildVicinity` | — |
| `ChildVicinity.toString` | `M L1880C3` | — | — |
| [`ClampingScrollPhysics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_physics.dart#L965) | `C L965C3` | `n parent ScrollPhysics? ↑∅` | — |
| `ClampingScrollPhysics.applyTo` | `M L970C3` | `P ancestor ScrollPhysics?` | — |
| `ClampingScrollPhysics.applyBoundaryConditions` | `M L975C3` | `P position ScrollMetrics` · `P value double` | `a977C5 t!+979C9` |
| `ClampingScrollPhysics.createBallisticSimulation` | `M L1020C3` | `P position ScrollMetrics` · `P velocity double` | `a1031C7` |
| [`ClampingScrollSimulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_simulation.dart#L165) | `C L165C3` | `N position double` · `N velocity double` · `n friction double =0.015` · `n tolerance Tolerance ↑=Tolerance.defaultTolerance` | — |
| `ClampingScrollSimulation.x` | `M L250C3` | `P time double` | — |
| `ClampingScrollSimulation.dx` | `M L256C3` | `P time double` | — |
| `ClampingScrollSimulation.isDone` | `M L262C3` | `P time double` | — |
| [`ClipboardStatusNotifier.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L3809) | `C L3809C3` | `n value ClipboardStatus =ClipboardStatus.unknown` | — |
| `ClipboardStatusNotifier.update` | `M L3814C3` | — | — |
| `ClipboardStatusNotifier.addListener` | `M L3850C3` | `P listener VoidCallback void Function() F003` | — |
| `ClipboardStatusNotifier.removeListener` | `M L3861C3` | `P listener VoidCallback void Function() F003` | — |
| `ClipboardStatusNotifier.didChangeAppLifecycleState` | `M L3869C3` | `P state AppLifecycleState` | — |
| `ClipboardStatusNotifier.dispose` | `M L3883C3` | — | — |
| [`ClipOval.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1232) | <a id="args-clipoval"></a> `C L1232C3` | `n key Key? ↑∅` · `n clipper CustomClipper<Rect>?` · `n clipBehavior Clip =Clip.antiAlias` · `n child Widget? ↑∅` | — |
| `ClipOval.createRenderObject` | `M L1256C3` | `P context BuildContext` | — |
| `ClipOval.updateRenderObject` | `M L1261C3` | `P context BuildContext` · `P renderObject RenderClipOval` | — |
| `ClipOval.didUnmountRenderObject` | `M L1268C3` | `P renderObject RenderClipOval` | — |
| `ClipOval.debugFillProperties` | `M L1273C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ClipPath.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1301) | <a id="args-clippath"></a> `C L1301C3` | `n key Key? ↑∅` · `n clipper CustomClipper<Path>?` · `n clipBehavior Clip =Clip.antiAlias` · `n child Widget? ↑∅` | — |
| `ClipPath.shape` | `Ms L1311C3` | `n key Key?` · `N shape ShapeBorder` · `n clipBehavior Clip =Clip.antiAlias` · `n child Widget?` | — |
| `ClipPath.createRenderObject` | `M L1345C3` | `P context BuildContext` | — |
| `ClipPath.updateRenderObject` | `M L1350C3` | `P context BuildContext` · `P renderObject RenderClipPath` | — |
| `ClipPath.didUnmountRenderObject` | `M L1357C3` | `P renderObject RenderClipPath` | — |
| `ClipPath.debugFillProperties` | `M L1362C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ClipRect.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L967) | <a id="args-cliprect"></a> `C L967C3` | `n key Key? ↑∅` · `n clipper CustomClipper<Rect>?` · `n clipBehavior Clip =Clip.hardEdge` · `n child Widget? ↑∅` | — |
| `ClipRect.createRenderObject` | `M L983C3` | `P context BuildContext` | — |
| `ClipRect.updateRenderObject` | `M L988C3` | `P context BuildContext` · `P renderObject RenderClipRect` | — |
| `ClipRect.didUnmountRenderObject` | `M L995C3` | `P renderObject RenderClipRect` | — |
| `ClipRect.debugFillProperties` | `M L1000C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ClipRRect.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1050) | <a id="args-cliprrect"></a> `C L1050C3` | `n key Key? ↑∅` · `n borderRadius BorderRadiusGeometry =BorderRadius.zero` · `n clipper CustomClipper<RRect>?` · `n clipBehavior Clip =Clip.antiAlias` · `n child Widget? ↑∅` | — |
| `ClipRRect.createRenderObject` | `M L1082C3` | `P context BuildContext` | — |
| `ClipRRect.updateRenderObject` | `M L1092C3` | `P context BuildContext` · `P renderObject RenderClipRRect` | — |
| `ClipRRect.debugFillProperties` | `M L1101C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ClipRSuperellipse.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1140) | <a id="args-cliprsuperellipse"></a> `C L1140C3` | `n key Key? ↑∅` · `n borderRadius BorderRadiusGeometry =BorderRadius.zero` · `n clipper CustomClipper<RSuperellipse>?` · `n clipBehavior Clip =Clip.antiAlias` · `n child Widget? ↑∅` | — |
| `ClipRSuperellipse.createRenderObject` | `M L1170C3` | `P context BuildContext` | — |
| `ClipRSuperellipse.updateRenderObject` | `M L1180C3` | `P context BuildContext` · `P renderObject RenderClipRSuperellipse` | — |
| `ClipRSuperellipse.debugFillProperties` | `M L1189C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ColoredBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8342) | <a id="args-coloredbox"></a> `C L8342C3` | `N color Color` · `n isAntiAlias bool =true` · `n child Widget? ↑∅` · `n key Key? ↑∅` | — |
| `ColoredBox.createRenderObject` | `M L8372C3` | `P context BuildContext` | — |
| `ColoredBox.updateRenderObject` | `M L8377C3` | `P context BuildContext` · `P renderObject RenderObject` | — |
| `ColoredBox.debugFillProperties` | `M L8384C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ColorFiltered.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/color_filter.dart#L37) | <a id="args-colorfiltered"></a> `C L37C3` | `N colorFilter ColorFilter` · `n child Widget? ↑∅` · `n key Key? ↑∅` | — |
| `ColorFiltered.createRenderObject` | `M L43C3` | `P context BuildContext` | — |
| `ColorFiltered.updateRenderObject` | `M L46C3` | `P context BuildContext` · `P renderObject RenderObject` | — |
| `ColorFiltered.debugFillProperties` | `M L51C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`Column.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5906) | <a id="args-column"></a> `C L5906C3` | `n key Key? ↑∅` · `n mainAxisAlignment MainAxisAlignment ↑=MainAxisAlignment.start` · `n mainAxisSize MainAxisSize ↑=MainAxisSize.max` · `n crossAxisAlignment CrossAxisAlignment ↑=CrossAxisAlignment.center` · `n textDirection TextDirection? ↑∅` · `n verticalDirection VerticalDirection ↑=VerticalDirection.down` · `n textBaseline TextBaseline? ↑∅` · `n spacing double ↑=0.0` · `n children List<Widget> ↑=list[]` | — |
| [`combineKeyEventResults`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L90) | `T L90C1` | `P results Iterable<KeyEventResult>` | — |
| [`ComponentElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5794) | `C L5794C3` | `P widget Widget` | — |
| `ComponentElement.mount` | `M L5806C3` | `P parent Element?` · `P newSlot Object?` | `a5809C5 a5810C5 a5812C5` |
| `ComponentElement.performRebuild` | `M L5820C3` | — | `a5831C7 a5836C7 a5860C7` |
| `ComponentElement.build` | `Map L5880C3` | — | — |
| `ComponentElement.visitChildren` | `M L5886C3` | `P visitor ElementVisitor void Function(Element) F015` | — |
| `ComponentElement.forgetChild` | `M L5893C3` | `P child Element` | `a5895C5` |
| [`CompositedTransformFollower.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2023) | <a id="args-compositedtransformfollower"></a> `C L2023C3` | `n key Key? ↑∅` · `N link LayerLink` · `n showWhenUnlinked bool =true` · `n offset Offset =Offset.zero` · `n targetAnchor Alignment =Alignment.topLeft` · `n followerAnchor Alignment =Alignment.topLeft` · `n child Widget? ↑∅` | — |
| `CompositedTransformFollower.createRenderObject` | `M L2083C3` | `P context BuildContext` | — |
| `CompositedTransformFollower.updateRenderObject` | `M L2094C3` | `P context BuildContext` · `P renderObject RenderFollowerLayer` | — |
| [`CompositedTransformTarget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1961) | <a id="args-compositedtransformtarget"></a> `C L1961C3` | `n key Key? ↑∅` · `N link LayerLink` · `n child Widget? ↑∅` | — |
| `CompositedTransformTarget.createRenderObject` | `M L1974C3` | `P context BuildContext` | — |
| `CompositedTransformTarget.updateRenderObject` | `M L1979C3` | `P context BuildContext` · `P renderObject RenderLeaderLayer` | — |
| [`ConstrainedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2892) | <a id="args-constrainedbox"></a> `C L2892C3` | `n key Key? ↑∅` · `N constraints BoxConstraints` · `n child Widget? ↑∅` | `a2894C7` |
| `ConstrainedBox.createRenderObject` | `M L2899C3` | `P context BuildContext` | — |
| `ConstrainedBox.updateRenderObject` | `M L2904C3` | `P context BuildContext` · `P renderObject RenderConstrainedBox` | — |
| `ConstrainedBox.debugFillProperties` | `M L2909C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ConstrainedLayoutBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/layout_builder.dart#L102) | `C L102C3` | `n key Key? ↑∅` · `N builder Widget Function(BuildContext, ConstraintType) F243` | — |
| [`ConstraintsTransformBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2973) | <a id="args-constraintstransformbox"></a> `C L2973C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` · `n textDirection TextDirection?` · `n alignment AlignmentGeometry =Alignment.center` · `N constraintsTransform BoxConstraintsTransform BoxConstraints Function(BoxConstraints) F080` · `n clipBehavior Clip =Clip.none` · `n debugTransformType String =""` | — |
| `ConstraintsTransformBox.unmodified` | `Ms L2991C3` | `P constraints BoxConstraints` | — |
| `ConstraintsTransformBox.unconstrained` | `Ms L2998C3` | `P constraints BoxConstraints` | — |
| `ConstraintsTransformBox.widthUnconstrained` | `Ms L3006C3` | `P constraints BoxConstraints` | — |
| `ConstraintsTransformBox.heightUnconstrained` | `Ms L3015C3` | `P constraints BoxConstraints` | — |
| `ConstraintsTransformBox.maxHeightUnconstrained` | `Ms L3024C3` | `P constraints BoxConstraints` | — |
| `ConstraintsTransformBox.maxWidthUnconstrained` | `Ms L3033C3` | `P constraints BoxConstraints` | — |
| `ConstraintsTransformBox.maxUnconstrained` | `Ms L3042C3` | `P constraints BoxConstraints` | — |
| `ConstraintsTransformBox.createRenderObject` | `M L3107C3` | `P context BuildContext` | — |
| `ConstraintsTransformBox.updateRenderObject` | `M L3117C3` | `P context BuildContext` · `P renderObject RenderConstraintsTransformBox` | — |
| `ConstraintsTransformBox.debugFillProperties` | `M L3129C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`Container.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/container.dart#L247) | <a id="args-container"></a> `C L247C3` | `n key Key? ↑∅` · `n alignment AlignmentGeometry?` · `n padding EdgeInsetsGeometry?` · `n color Color?` · `n isAntiAlias bool =true` · `n decoration Decoration?` · `n foregroundDecoration Decoration?` · `n width double?` · `n height double?` · `n constraints BoxConstraints?` · `n margin EdgeInsetsGeometry?` · `n transform Matrix4?` · `n transformAlignment AlignmentGeometry?` · `n child Widget?` · `n clipBehavior Clip =Clip.none` | `a271C8 a272C8 a273C8 a274C8 a275C8 a276C8` |
| `Container.build` | `M L386C3` | `P context BuildContext` | `a410C7` |
| `Container.debugFillProperties` | `M L448C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ContentInsertionConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L478) | `C L478C3` | `N onContentInserted ValueChanged void Function(KeyboardInsertedContent) F307` · `n allowedMimeTypes List<String> =kDefaultContentInsertionMimeTypes` | `a488C8` |
| [`ContextAction.isEnabled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L533) | `M L533C3` | `P intent T` · `p context BuildContext?` | — |
| `ContextAction.invoke` | `Map L544C3` | `P intent T` · `p context BuildContext? ?` | — |
| [`ContextMenuButtonItem.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/context_menu_button_item.dart#L197) | `C L197C3` | `N onPressed VoidCallback void Function()? F001` · `n type ContextMenuButtonType?` · `n kind ContextMenuButtonKind?` · `n label String?` | `a206C8` |
| `ContextMenuButtonItem.copyWith` | `M L250C3` | `n onPressed VoidCallback void Function()? F001` · `n type ContextMenuButtonType?` · `n kind ContextMenuButtonKind?` · `n label String?` | `a258C5` |
| `ContextMenuButtonItem.==` | `M L266C3` | `P other Object` | — |
| `ContextMenuButtonItem.toString` | `M L280C3` | — | — |
| [`ContextMenuButtonKind.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/context_menu_button_item.dart#L182) | `M L182C3` | — | — |
| [`ContextMenuController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/context_menu_controller.dart#L31) | `C L31C3` | `n onRemove VoidCallback void Function()? F001` | — |
| `ContextMenuController.show` | `M L49C3` | `N context BuildContext` · `N contextMenuBuilder WidgetBuilder Widget Function(BuildContext) F005` · `n debugRequiredFor Widget?` | — |
| `ContextMenuController.removeAny` | `Ms L87C3` | — | — |
| `ContextMenuController.markNeedsBuild` | `M L111C3` | — | `a123C5` |
| `ContextMenuController.remove` | `M L127C3` | — | — |
| [`CopySelectionTextIntent.cut`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L286) | `C L286C3` | `P cause SelectionChangedCause` | — |
| [`createDefaultOwner`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_io.dart#L26) | `Tu L26C1` | — | — |
| [`createDefaultOwner`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_web.dart#L21) | `Tu L21C1` | — | — |
| [`createDefaultWindowingOwner`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1434) | `Tu L1434C1` | — | — |
| [`createLocalImageConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L53) | `T L53C1` | `P context BuildContext` · `n size Size?` | — |
| [`CustomMultiChildLayout.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2693) | <a id="args-custommultichildlayout"></a> `C L2693C3` | `n key Key? ↑∅` · `N delegate MultiChildLayoutDelegate` · `n children List<Widget> ↑=list[]` | — |
| `CustomMultiChildLayout.createRenderObject` | `M L2699C3` | `P context BuildContext` | — |
| `CustomMultiChildLayout.updateRenderObject` | `M L2704C3` | `P context BuildContext` · `P renderObject RenderCustomMultiChildLayoutBox` | — |
| [`CustomPaint.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L848) | <a id="args-custompaint"></a> `C L848C3` | `n key Key? ↑∅` · `n painter CustomPainter?` · `n foregroundPainter CustomPainter?` · `n size Size =Size.zero` · `n isComplex bool =false` · `n willChange bool =false` · `n child Widget? ↑∅` | `a857C8` |
| `CustomPaint.createRenderObject` | `M L898C3` | `P context BuildContext` | — |
| `CustomPaint.updateRenderObject` | `M L909C3` | `P context BuildContext` · `P renderObject RenderCustomPaint` | — |
| `CustomPaint.didUnmountRenderObject` | `M L919C3` | `P renderObject RenderCustomPaint` | — |
| [`CustomScrollView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L731) | <a id="args-customscrollview"></a> `C L731C3` | `n key Key? ↑∅` · `n scrollDirection Axis ↑=Axis.vertical` · `n reverse bool ↑=false` · `n controller ScrollController? ↑∅` · `n primary bool? ↑∅` · `n physics ScrollPhysics? ↑∅` · `n scrollBehavior ScrollBehavior? ↑∅` · `n shrinkWrap bool ↑=false` · `n center Key? ↑∅` · `n anchor double ↑=0.0` · `nd cacheExtent double? ↑∅` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` · `n paintOrder SliverPaintOrder ↑=SliverPaintOrder.firstIsTop` · `n slivers List<Widget> =list[]` · `n semanticChildCount int? ↑∅` · `n dragStartBehavior DragStartBehavior ↑=DragStartBehavior.start` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior? ↑∅` · `n restorationId String? ↑∅` · `n clipBehavior Clip ↑=Clip.hardEdge` · `n hitTestBehavior HitTestBehavior ↑=HitTestBehavior.opaque` | — |
| `CustomScrollView.buildSlivers` | `M L860C3` | `P context BuildContext` | — |
| [`CustomSingleChildLayout.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2604) | <a id="args-customsinglechildlayout"></a> `C L2604C3` | `n key Key? ↑∅` · `N delegate SingleChildLayoutDelegate` · `n child Widget? ↑∅` | — |
| `CustomSingleChildLayout.createRenderObject` | `M L2610C3` | `P context BuildContext` | — |
| `CustomSingleChildLayout.updateRenderObject` | `M L2615C3` | `P context BuildContext` · `P renderObject RenderCustomSingleChildLayoutBox` | — |

## widgets · D

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`debugAssertAllWidgetVarsUnset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/debug.dart#L557) | `T L557C1` | `P reason String` | `a+564C3 t!+573C7` |
| [`debugCheckHasDirectionality`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/debug.dart#L351) | `T L351C1` | `P context BuildContext` · `n why String?` · `n hint String?` · `n alternative String?` | `a+396C3 t!+400C7` |
| [`debugCheckHasMediaQuery`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/debug.dart#L310) | `T L310C1` | `P context BuildContext` | `a+328C3 t!+331C7` |
| [`debugCheckHasOverlay`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/debug.dart#L509) | `T L509C1` | `P context BuildContext` | `a+526C3 t!+531C7` |
| [`debugCheckHasTable`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/debug.dart#L277) | `T L277C1` | `P context BuildContext` | `a+296C3 t!+298C7` |
| [`debugCheckHasWidgetsLocalizations`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/debug.dart#L467) | `T L467C1` | `P context BuildContext` | `a+483C3 t!+485C7` |
| [`debugChildrenHaveDuplicateKeys`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/debug.dart#L216) | `T L216C1` | `P parent Widget` · `P children Iterable<Widget>` · `n message String?` | `a+240C3 t!+243C7` |
| [`DebugCreator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L7398) | `C L7398C3` | `P element Element` | — |
| `DebugCreator.toString` | `M L7404C3` | — | — |
| [`debugDescribeFocusTree`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2397) | `T L2397C1` | — | `a+2403C3` |
| [`debugDumpApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1985) | `T L1985C1` | — | — |
| [`debugDumpFocusTree`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2410) | `T L2410C1` | — | `a+2415C3` |
| [`debugIsLocalCreationLocation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L4311) | `T L4311C1` | `P object Object` | `a+4321C3` |
| [`debugIsWidgetLocalCreation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L4331) | `T L4331C1` | `P widget Widget` | — |
| [`debugItemsHaveDuplicateKeys`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/debug.dart#L254) | `T L254C1` | `P items Iterable<Widget>` | `a+267C3 t!+270C7` |
| [`debugTransformDebugCreator`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L4165) | `T L4165C1` | `P properties Iterable<DiagnosticsNode>` | — |
| [`debugWidgetBuilderValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/debug.dart#L426) | `T L426C1` | `P widget Widget` · `P built Widget?` | `a+433C3 t!+435C7 t!+450C7` |
| [`DecoratedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/container.dart#L64) | <a id="args-decoratedbox"></a> `C L64C3` | `n key Key? ↑∅` · `N decoration Decoration` · `n position DecorationPosition =DecorationPosition.background` · `n child Widget? ↑∅` | — |
| `DecoratedBox.createRenderObject` | `M L82C3` | `P context BuildContext` | — |
| `DecoratedBox.updateRenderObject` | `M L91C3` | `P context BuildContext` · `P renderObject RenderDecoratedBox` | — |
| `DecoratedBox.debugFillProperties` | `M L99C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`DecoratedBoxTransition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L902) | <a id="args-decoratedboxtransition"></a> `C L902C3` | `n key Key? ↑∅` · `N decoration Animation<Decoration>` · `n position DecorationPosition =DecorationPosition.background` · `N child Widget` | — |
| `DecoratedBoxTransition.build` | `M L929C3` | `P context BuildContext` | — |
| [`DecoratedSliver.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/decorated_sliver.dart#L59) | <a id="args-decoratedsliver"></a> `C L59C3` | `n key Key? ↑∅` · `N decoration Decoration` · `n position DecorationPosition =DecorationPosition.background` · `n sliver Widget?` | — |
| `DecoratedSliver.createRenderObject` | `M L77C3` | `P context BuildContext` | — |
| `DecoratedSliver.updateRenderObject` | `M L86C3` | `P context BuildContext` · `P renderObject RenderDecoratedSliver` | — |
| `DecoratedSliver.debugFillProperties` | `M L94C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`DecorationTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L74) | `C L74C3` | `n begin Decoration? ↑∅` · `n end Decoration? ↑∅` | — |
| `DecorationTween.lerp` | `M L82C3` | `P t double` | — |
| [`DefaultAssetBundle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7072) | <a id="args-defaultassetbundle"></a> `C L7072C3` | `n key Key? ↑∅` · `N bundle AssetBundle` · `N child Widget` | — |
| `DefaultAssetBundle.of` | `Ms L7078C3` | `P context BuildContext` | — |
| `DefaultAssetBundle.updateShouldNotify` | `M L7095C3` | `P oldWidget DefaultAssetBundle` | — |
| [`DefaultPlatformMenuDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_menu_bar.dart#L288) | `C L288C3` | `n channel MethodChannel?` | — |
| `DefaultPlatformMenuDelegate.clearMenus` | `M L306C3` | — | — |
| `DefaultPlatformMenuDelegate.setMenus` | `M L309C3` | `P topLevelMenus List<PlatformMenuItem>` | — |
| `DefaultPlatformMenuDelegate.debugLockDelegate` | `M L354C3` | `P context BuildContext` | `a356C5` |
| `DefaultPlatformMenuDelegate.debugUnlockDelegate` | `M L368C3` | `P context BuildContext` | `a370C5` |
| [`defaultScrollNotificationPredicate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification.dart#L369) | `T L369C1` | `P notification ScrollNotification` | — |
| [`DefaultSelectionStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/default_selection_style.dart#L29) | <a id="args-defaultselectionstyle"></a> `C L29C3` | `n key Key? ↑∅` · `n cursorColor Color?` · `n selectionColor Color?` · `n mouseCursor MouseCursor?` · `N child Widget` | — |
| `DefaultSelectionStyle.fallback` | `C L39C3` | `n key Key? ↑∅` | — |
| `DefaultSelectionStyle.merge` | `Ms L53C3` | `n key Key?` · `n cursorColor Color?` · `n selectionColor Color?` · `n mouseCursor MouseCursor?` · `N child Widget` | — |
| `DefaultSelectionStyle.of` | `Ms L99C3` | `P context BuildContext` | — |
| `DefaultSelectionStyle.wrap` | `M L114C3` | `P context BuildContext` · `P child Widget` | — |
| `DefaultSelectionStyle.updateShouldNotify` | `M L124C3` | `P oldWidget DefaultSelectionStyle` | — |
| [`DefaultTextEditingShortcuts.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/default_text_editing_shortcuts.dart#L163) | <a id="args-defaulttexteditingshortcuts"></a> `C L163C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `DefaultTextEditingShortcuts.build` | `M L1002C3` | `P context BuildContext` | — |
| [`DefaultTextHeightBehavior.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L277) | <a id="args-defaulttextheightbehavior"></a> `C L277C3` | `n key Key? ↑∅` · `N textHeightBehavior TextHeightBehavior` · `N child Widget` | — |
| `DefaultTextHeightBehavior.maybeOf` | `Ms L287C3` | `P context BuildContext` | — |
| `DefaultTextHeightBehavior.of` | `Ms L311C3` | `P context BuildContext` | `a332C5 t!+334C9` |
| `DefaultTextHeightBehavior.updateShouldNotify` | `M L350C3` | `P oldWidget DefaultTextHeightBehavior` | — |
| `DefaultTextHeightBehavior.wrap` | `M L355C3` | `P context BuildContext` · `P child Widget` | — |
| `DefaultTextHeightBehavior.debugFillProperties` | `M L360C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`DefaultTextStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L56) | <a id="args-defaulttextstyle"></a> `C L56C3` | `n key Key? ↑∅` · `N style TextStyle` · `n textAlign TextAlign?` · `n softWrap bool =true` · `n overflow TextOverflow =TextOverflow.clip` · `n maxLines int?` · `n textWidthBasis TextWidthBasis =TextWidthBasis.parent` · `n textHeightBehavior TextHeightBehavior?` · `N child Widget` | `a73C8` |
| `DefaultTextStyle.fallback` | `C L75C3` | `n key Key? ↑∅` | — |
| `DefaultTextStyle.merge` | `Ms L91C3` | `n key Key?` · `n style TextStyle?` · `n textAlign TextAlign?` · `n softWrap bool?` · `n overflow TextOverflow?` · `n maxLines int?` · `n textWidthBasis TextWidthBasis?` · `n textHeightBehavior TextHeightBehavior?` · `N child Widget` | — |
| `DefaultTextStyle.of` | `Ms L179C3` | `P context BuildContext` | — |
| `DefaultTextStyle.updateShouldNotify` | `M L194C3` | `P oldWidget DefaultTextStyle` | — |
| `DefaultTextStyle.wrap` | `M L205C3` | `P context BuildContext` · `P child Widget` | — |
| `DefaultTextStyle.debugFillProperties` | `M L219C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`DefaultTextStyleTransition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L1019) | <a id="args-defaulttextstyletransition"></a> `C L1019C3` | `n key Key? ↑∅` · `N style Animation<TextStyle>` · `N child Widget` · `n textAlign TextAlign?` · `n softWrap bool =true` · `n overflow TextOverflow =TextOverflow.clip` · `n maxLines int?` | — |
| `DefaultTextStyleTransition.build` | `M L1056C3` | `P context BuildContext` | — |
| [`DefaultTransitionDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L1206) | `C L1206C3` | — | — |
| `DefaultTransitionDelegate.resolve` | `M L1209C3` | `N newPageRouteHistory List<RouteTransitionRecord>` · `N locationToExitingPageRoute Map<RouteTransitionRecord?, RouteTransitionRecord>` · `N pageRouteToPagelessRoutes Map<RouteTransitionRecord?, List<RouteTransitionRecord>>` | — |
| [`DefaultWidgetsLocalizations.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L273) | `C L273C3` | — | — |
| `DefaultWidgetsLocalizations.load` | `Ms L329C3` | `P locale Locale` | — |
| [`DeleteCharacterIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L49) | `C L49C3` | `N forward bool` | — |
| [`DeleteToLineBreakIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L63) | `C L63C3` | `N forward bool` | — |
| [`DeleteToNextWordBoundaryIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L56) | `C L56C3` | `N forward bool` | — |
| [`DesktopTextSelectionToolbarLayoutDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/desktop_text_selection_toolbar_layout_delegate.dart#L25) | `C L25C3` | `N anchor Offset` | — |
| `DesktopTextSelectionToolbarLayoutDelegate.getConstraintsForChild` | `M L33C3` | `P constraints BoxConstraints` | — |
| `DesktopTextSelectionToolbarLayoutDelegate.getPositionForChild` | `M L38C3` | `P size Size` · `P childSize Size` | — |
| `DesktopTextSelectionToolbarLayoutDelegate.shouldRelayout` | `M L50C3` | `P oldDelegate DesktopTextSelectionToolbarLayoutDelegate` | — |
| [`DeviceOrientationBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/orientation_builder.dart#L98) | <a id="args-deviceorientationbuilder"></a> `C L98C3` | `n key Key? ↑∅` · `N builder OrientationWidgetBuilder Widget Function(BuildContext, Orientation) F138` | — |
| `DeviceOrientationBuilder.build` | `M L107C3` | `P context BuildContext` | — |
| [`DevToolsDeepLinkProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L4302) | `C L4302C3` | `P description String` · `P url String` | — |
| [`DialogWindow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1659) | `Cu L1659C3` | `n key Key? ↑∅` · `N controller DialogWindowController` · `N child Widget` | `t1671C7` |
| `DialogWindow.build` | `Mu L1687C3` | `P context BuildContext` | — |
| [`DialogWindowController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L550) | `Fu L550C3` | `N size Size` · `n constraints BoxConstraints?` · `n parent BaseWindowController?` · `n title String?` · `n delegate DialogWindowControllerDelegate?` | `t582C7 a588C7` |
| `DialogWindowController.shrinkWrap` | `Fu L602C3` | `n resizable bool =false` · `n constraints BoxConstraints?` · `n parent BaseWindowController?` · `n title String?` · `n delegate DialogWindowControllerDelegate?` | `t622C7` |
| `DialogWindowController.empty` | `Cpu L636C3` | — | — |
| `DialogWindowController.setSize` | `Mau L683C3` | `P size Size` | — |
| `DialogWindowController.setConstraints` | `Mau L695C3` | `P constraints BoxConstraints` | — |
| `DialogWindowController.setTitle` | `Mau L707C3` | `P title String` | — |
| `DialogWindowController.activate` | `Mau L713C3` | — | — |
| `DialogWindowController.setMinimized` | `Mau L726C3` | `P minimized bool` | — |
| [`DialogWindowControllerDelegate.onWindowCloseRequested`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L451) | `Mu L451C3` | `P controller DialogWindowController` | `t464C7` |
| `DialogWindowControllerDelegate.onWindowDestroyed` | `Mu L470C3` | — | `t480C7` |
| [`DialogWindowControllerLinux.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_linux.dart#L767) | `Cu L767C3` | `N owner WindowingOwnerLinux` · `N delegate DialogWindowControllerDelegate` · `n size Size?` · `n constraints BoxConstraints?` · `n parent BaseWindowController?` · `n title String?` · `n decorated bool =true` | `t794C9` |
| [`DialogWindowControllerMacOS.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_macos.dart#L646) | `Cu L646C3` | `N owner WindowingOwnerMacOS` · `N delegate DialogWindowControllerDelegate` · `N size Size?` · `N resizable bool` · `n parent BaseWindowController?` · `n constraints BoxConstraints?` · `n title String?` | — |
| `DialogWindowControllerMacOS.setSize` | `Mu L691C3` | `P size Size` | — |
| `DialogWindowControllerMacOS.setConstraints` | `Mu L698C3` | `P constraints BoxConstraints` | — |
| `DialogWindowControllerMacOS.setTitle` | `Mu L705C3` | `P title String` | — |
| `DialogWindowControllerMacOS.activate` | `Mu L720C3` | — | — |
| `DialogWindowControllerMacOS.setMinimized` | `Mu L726C3` | `P minimized bool` | — |
| [`DialogWindowControllerWin32.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_win32.dart#L590) | `Cu L590C3` | `N owner WindowingOwnerWin32` · `N delegate DialogWindowControllerDelegate` · `n size Size?` · `n constraints BoxConstraints?` · `n title String?` · `n parent BaseWindowController?` · `N resizable bool` | `t613C7 t634C7` |
| `DialogWindowControllerWin32.setSize` | `Mu L680C3` | `P size Size?` | — |
| `DialogWindowControllerWin32.setConstraints` | `Mu L690C3` | `P constraints BoxConstraints` | — |
| `DialogWindowControllerWin32.setTitle` | `Mu L698C3` | `P title String` | — |
| `DialogWindowControllerWin32.activate` | `Mu L706C3` | — | — |
| `DialogWindowControllerWin32.setMinimized` | `Mu L713C3` | `P minimized bool` | — |
| `DialogWindowControllerWin32.destroy` | `Mu L748C3` | — | — |
| [`DirectionalCaretMovementIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L70) | `C L70C3` | `P forward bool` · `P collapseSelection bool` · `p collapseAtReversal bool =false` · `p continuesAtWrap bool =false` | `a76C8` |
| [`DirectionalFocusAction.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2510) | `C L2510C3` | — | — |
| `DirectionalFocusAction.forTextField` | `C L2513C3` | — | — |
| `DirectionalFocusAction.invoke` | `M L2519C3` | `P intent DirectionalFocusIntent` | — |
| [`DirectionalFocusIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2481) | `C L2481C3` | `P direction TraversalDirection` · `n ignoreTextFields bool =true` | — |
| `DirectionalFocusIntent.debugFillProperties` | `M L2495C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`DirectionalFocusTraversalPolicyMixin.invalidateScopeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L763) | `M L763C3` | `P node FocusScopeNode` | — |
| `DirectionalFocusTraversalPolicyMixin.changedScope` | `M L769C3` | `n node FocusNode?` · `n oldScope FocusScopeNode?` | — |
| `DirectionalFocusTraversalPolicyMixin.findFirstFocusInDirection` | `M L779C3` | `P currentNode FocusNode` · `P direction TraversalDirection` | — |
| `DirectionalFocusTraversalPolicyMixin.inDirection` | `M L1350C3` | `P currentNode FocusNode` · `P direction TraversalDirection` | — |
| [`Directionality.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L178) | <a id="args-directionality"></a> `C L178C3` | `n key Key? ↑∅` · `N textDirection TextDirection` · `N child Widget` | — |
| `Directionality.of` | `Ms L185C3` | `P context BuildContext` | `a203C5` |
| `Directionality.maybeOf` | `Ms L208C3` | `P context BuildContext` | — |
| `Directionality.updateShouldNotify` | `M L229C3` | `P oldWidget Directionality` | — |
| `Directionality.debugFillProperties` | `M L232C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`DirectionalTextEditingIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L28) | `C L28C3` | `P forward bool` | — |
| [`DisableWidgetInspectorScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L3130) | <a id="args-disablewidgetinspectorscope"></a> `C L3130C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `DisableWidgetInspectorScope.createElement` | `M L3133C3` | — | — |
| [`Dismissible.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L94) | <a id="args-dismissible"></a> `C L94C3` | `N key Key` · `N child Widget` · `n background Widget?` · `n secondaryBackground Widget?` · `n confirmDismiss ConfirmDismissCallback Future<bool?> Function(DismissDirection)? F192` · `n onResize VoidCallback void Function()? F001` · `n onUpdate DismissUpdateCallback void Function(DismissUpdateDetails)? F301` · `n onDismissed DismissDirectionCallback void Function(DismissDirection)? F300` · `n direction DismissDirection =DismissDirection.horizontal` · `n resizeDuration Duration? =Duration(milliseconds 300)` · `n dismissThresholds Map<DismissDirection, double> =map[]` · `n movementDuration Duration =Duration(milliseconds 200)` · `n crossAxisEndOffset double =0.0` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n behavior HitTestBehavior =HitTestBehavior.opaque` | `a118C8` |
| `Dismissible.createState` | `M L222C3` | — | — |
| [`DismissIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1590) | `C L1590C3` | — | — |
| [`DismissMenuAction.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/raw_menu_anchor.dart#L1118) | `C L1118C3` | `N controller MenuController` | — |
| `DismissMenuAction.invoke` | `M L1125C3` | `P intent DismissIntent` | — |
| `DismissMenuAction.isEnabled` | `M L1130C3` | `P intent DismissIntent` | — |
| [`DismissUpdateDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L232) | `C L232C3` | `n direction DismissDirection =DismissDirection.horizontal` · `n reached bool =false` · `n previousReached bool =false` · `n progress double =0.0` | — |
| [`DisplayFeatureSubScreen.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/display_feature_sub_screen.dart#L55) | <a id="args-displayfeaturesubscreen"></a> `C L55C3` | `n key Key? ↑∅` · `n anchorPoint Offset?` · `N child Widget` | — |
| `DisplayFeatureSubScreen.build` | `M L90C3` | `P context BuildContext` | `a92C5` |
| `DisplayFeatureSubScreen.avoidBounds` | `Ms L128C3` | `P mediaQuery MediaQueryData` | — |
| `DisplayFeatureSubScreen.subScreensInBounds` | `Ms L196C3` | `P wantedBounds Rect` · `P avoidBounds Iterable<Rect>` | — |
| [`DisposableBuildContext.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/disposable_build_context.dart#L26) | `C L26C3` | `P _state T` | `a33C7 a37C5` |
| `DisposableBuildContext.dispose` | `M L67C3` | — | `a72C5` |
| [`DoNothingAction.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1512) | `C L1512C3` | `n consumesKey bool =true` | — |
| `DoNothingAction.consumesKey` | `M L1517C3` | `P intent Intent` | — |
| `DoNothingAction.invoke` | `M L1521C3` | `P intent Intent` | — |
| [`DoNothingAndStopPropagationIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1484) | `F L1484C3` | — | — |
| [`DoNothingAndStopPropagationTextIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L21) | `C L21C3` | — | — |
| [`DoNothingIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1459) | `F L1459C3` | — | — |
| [`DragBoundary.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_boundary.dart#L76) | <a id="args-dragboundary"></a> `C L76C3` | `N child Widget` · `n key Key? ↑∅` | — |
| `DragBoundary.forRectOf` | `Ms L79C3` | `P context BuildContext` · `n useGlobalPosition bool =true` | — |
| `DragBoundary.forRectMaybeOf` | `Ms L96C3` | `P context BuildContext` · `n useGlobalPosition bool =true` | `a109C5` |
| `DragBoundary.updateShouldNotify` | `M L119C3` | `P oldWidget InheritedWidget` | — |
| [`DragBoundaryDelegate.isWithinBoundary`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_boundary.dart#L17) | `Ma L17C3` | `P draggedObject T` | — |
| `DragBoundaryDelegate.nearestPositionWithinBoundary` | `Ma L20C3` | `P draggedObject T` | — |
| [`Draggable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L181) | <a id="args-draggable"></a> `C L181C3` | `n key Key? ↑∅` · `N child Widget` · `N feedback Widget` · `n data T?` · `n axis Axis?` · `n childWhenDragging Widget?` · `n feedbackOffset Offset =Offset.zero` · `n dragAnchorStrategy DragAnchorStrategy Offset Function(Draggable<Object>, BuildContext, Offset) F128 =fn childDragAnchorStrategy` · `n affinity Axis?` · `n maxSimultaneousDrags int?` · `n onDragStarted VoidCallback void Function()? F001` · `n onDragUpdate DragUpdateCallback void Function(DragUpdateDetails)? F020` · `n onDraggableCanceled DraggableCanceledCallback void Function(Velocity, Offset)? F183` · `n onDragEnd DragEndCallback void Function(DraggableDetails)? F158` · `n onDragCompleted VoidCallback void Function()? F001` · `n ignoringFeedbackSemantics bool =true` · `n ignoringFeedbackPointer bool =true` · `n rootOverlay bool =false` · `n hitTestBehavior HitTestBehavior =HitTestBehavior.deferToChild` · `n allowedButtonsFilter AllowedButtonsFilter bool Function(int)? F034` | `a205C8` |
| `Draggable.createRecognizer` | `Mp L383C3` | `P onStart GestureMultiDragStartCallback Drag? Function(Offset) F081` | — |
| `Draggable.createState` | `M L400C3` | — | — |
| [`DraggableDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L581) | `C L581C3` | `n wasAccepted bool =false` · `N velocity Velocity` · `N offset Offset` | — |
| [`DraggableScrollableActuator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart#L1038) | <a id="args-draggablescrollableactuator"></a> `C L1038C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `DraggableScrollableActuator.reset` | `Ms L1048C3` | `P context BuildContext` | — |
| `DraggableScrollableActuator.createState` | `M L1060C3` | — | — |
| [`DraggableScrollableController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart#L71) | `C L71C3` | — | — |
| `DraggableScrollableController.sizeToPixels` | `M L93C3` | `P size double` | — |
| `DraggableScrollableController.pixelsToSize` | `M L107C3` | `P pixels double` | — |
| `DraggableScrollableController.animateTo` | `M L113C3` | `P size double` · `N duration Duration` · `N curve Curve` | `a137C5 a138C5` |
| `DraggableScrollableController.jumpTo` | `M L169C3` | `P size double` | `a183C5` |
| `DraggableScrollableController.reset` | `M L195C3` | — | — |
| [`DraggableScrollableNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart#L437) | `C L437C3` | `N extent double` · `N minExtent double` · `N maxExtent double` · `N initialExtent double` · `N context BuildContext` · `n shouldCloseOnMinExtent bool =true` | `a449C8 a450C8 a451C8 a452C8 a453C8 a454C8` |
| `DraggableScrollableNotification.debugFillDescription` | `M L481C3` | `P description List<String>` | — |
| [`DraggableScrollableSheet.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart#L305) | <a id="args-draggablescrollablesheet"></a> `C L305C3` | `n key Key? ↑∅` · `n initialChildSize double =0.5` · `n minChildSize double =0.25` · `n maxChildSize double =1.0` · `n expand bool =true` · `n snap bool =false` · `n snapSizes List<double>?` · `n snapAnimationDuration Duration?` · `n controller DraggableScrollableController?` · `n shouldCloseOnMinExtent bool =true` · `N builder ScrollableWidgetBuilder Widget Function(BuildContext, ScrollController) F253` | `a318C8 a319C8 a320C8 a321C8 a322C8` |
| `DraggableScrollableSheet.createState` | `M L412C3` | — | — |
| [`DragScrollActivity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L476) | `C L476C3` | `P delegate ScrollActivityDelegate` · `P controller ScrollDragController` | — |
| `DragScrollActivity.dispatchScrollStartNotification` | `M L482C3` | `P metrics ScrollMetrics` · `P context BuildContext?` | `a485C5` |
| `DragScrollActivity.dispatchScrollUpdateNotification` | `M L493C3` | `P metrics ScrollMetrics` · `P context BuildContext` · `P scrollDelta double` | `a500C5` |
| `DragScrollActivity.dispatchOverscrollNotification` | `M L509C3` | `P metrics ScrollMetrics` · `P context BuildContext` · `P overscroll double` | `a516C5` |
| `DragScrollActivity.dispatchScrollEndNotification` | `M L525C3` | `P metrics ScrollMetrics` · `P context BuildContext` | — |
| `DragScrollActivity.dispose` | `M L547C3` | — | — |
| `DragScrollActivity.toString` | `M L553C3` | — | — |
| [`DragTarget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L626) | <a id="args-dragtarget"></a> `C L626C3` | `n key Key? ↑∅` · `N builder DragTargetBuilder Widget Function(BuildContext, List<T?>, List<dynamic>) F246` · `nd onWillAccept DragTargetWillAccept bool Function(T?)? F287` · `n onWillAcceptWithDetails DragTargetWillAcceptWithDetails bool Function(DragTargetDetails<T>)? F280` · `nd onAccept DragTargetAccept void Function(T)? F062` · `n onAcceptWithDetails DragTargetAcceptWithDetails void Function(DragTargetDetails<T>)? F157` · `n onLeave DragTargetLeave void Function(T?)? F012` · `n onMove DragTargetMove void Function(DragTargetDetails<T>)? F157` · `n hitTestBehavior HitTestBehavior =HitTestBehavior.translucent` | `a647C8` |
| `DragTarget.createState` | `M L735C3` | — | — |
| [`DragTargetDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L602) | `C L602C3` | `N data T` · `N offset Offset` | — |
| [`DrivenScrollActivity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L694) | `C L694C3` | `P delegate ScrollActivityDelegate` · `N from double` · `N to double` · `N duration Duration` · `N curve Curve` · `N vsync TickerProvider` | `a703C8` |
| `DrivenScrollActivity.simulation` | `C L719C3` | `P delegate ScrollActivityDelegate` · `P simulation Simulation` · `N vsync TickerProvider` | — |
| `DrivenScrollActivity.applyMoveTo` | `Mp L753C3` | `P value double` | — |
| `DrivenScrollActivity.dispatchOverscrollNotification` | `M L773C3` | `P metrics ScrollMetrics` · `P context BuildContext` · `P overscroll double` | — |
| `DrivenScrollActivity.dispose` | `M L796C3` | — | — |
| `DrivenScrollActivity.toString` | `M L803C3` | — | — |
| [`DualTransitionBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dual_transition_builder.dart#L41) | <a id="args-dualtransitionbuilder"></a> `C L41C3` | `n key Key? ↑∅` · `N animation Animation<double>` · `N forwardBuilder AnimatedTransitionBuilder Widget Function(BuildContext, Animation<double>, Widget?) F136` · `N reverseBuilder AnimatedTransitionBuilder Widget Function(BuildContext, Animation<double>, Widget?) F136` · `n child Widget?` | — |
| `DualTransitionBuilder.createState` | `M L101C3` | — | — |
