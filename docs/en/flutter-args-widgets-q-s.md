English | [简体中文](../zh-CN/flutter-args-widgets-q-s.md) | [한국어](../ko/flutter-args-widgets-q-s.md)

# Flutter arguments · `widgets Q–S`

[Lookup and notation](flutter-arguments.md) · [Callback IDs](flutter-signatures.md) · [Enums](flutter-enums.md) · [Checks](flutter-checks.md)

Flutter 3.50.4. Each group links its first declaration. Read lines and columns in that file. `N` and `P` are required named and positional inputs. `n` and `p` are optional. `↑` follows a super parameter, `→` a factory target, `∅` no expression there, `?` an implementation to inspect. `a` and `t` in the last column locate assertions and throws.

## widgets · R

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`RadioGroup.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/radio_group.dart#L58) | <a id="args-radiogroup"></a> `C L58C3` | `n key Key? ↑∅` · `n groupValue T?` · `N onChanged ValueChanged void Function(T?) F181` · `N child Widget` | — |
| `RadioGroup.maybeOf` | `Ms L82C3` | `P context BuildContext` | — |
| `RadioGroup.createState` | `M L91C3` | — | — |
| [`RadioGroupRegistry.registerClient`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/radio_group.dart#L279) | `Ma L279C3` | `P radio RadioClient<T>` | — |
| `RadioGroupRegistry.unregisterClient` | `Ma L285C3` | `P radio RadioClient<T>` | — |
| [`RangeMaintainingScrollPhysics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_physics.dart#L637) | `C L637C3` | `n parent ScrollPhysics? ↑∅` | — |
| `RangeMaintainingScrollPhysics.applyTo` | `M L641C3` | `P ancestor ScrollPhysics?` | — |
| `RangeMaintainingScrollPhysics.adjustPositionForNewDimensions` | `M L646C3` | `N oldPosition ScrollMetrics` · `N newPosition ScrollMetrics` · `N isScrolling bool` · `N velocity double` | — |
| [`RawAutocomplete.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/autocomplete.dart#L172) | <a id="args-rawautocomplete"></a> `C L172C3` | `n key Key? ↑∅` · `N optionsViewBuilder AutocompleteOptionsViewBuilder Widget Function(BuildContext, void Function(T), Iterable<T>) F266` · `N optionsBuilder AutocompleteOptionsBuilder FutureOr<Iterable<T>> Function(TextEditingValue) F122` · `n optionsViewOpenDirection OptionsViewOpenDirection =OptionsViewOpenDirection.down` · `n displayStringForOption AutocompleteOptionToString String Function(T) F130 =fn RawAutocomplete.defaultStringForOption` · `n fieldViewBuilder AutocompleteFieldViewBuilder Widget Function(BuildContext, TextEditingController, FocusNode, void Function())? F259` · `n focusNode FocusNode?` · `n onSelected AutocompleteOnSelected void Function(T)? F062` · `n textEditingController TextEditingController?` · `n initialValue TextEditingValue?` | `a187C8 a192C8 a193C8` |
| `RawAutocomplete.onFieldSubmitted` | `Ms L309C3` | `P key GlobalKey<State<StatefulWidget>>` | — |
| `RawAutocomplete.defaultStringForOption` | `Ms L327C3` | `P option Object?` | — |
| `RawAutocomplete.createState` | `M L335C3` | — | — |
| [`RawDialogRoute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2594) | `C L2594C3` | `N pageBuilder RoutePageBuilder Widget Function(BuildContext, Animation<double>, Animation<double>) F090` · `n barrierDismissible bool =true` · `n barrierColor Color? =Color(2147483648)` · `n barrierLabel String?` · `n transitionDuration Duration =Duration(milliseconds 200)` · `n transitionBuilder RouteTransitionsBuilder Widget Function(BuildContext, Animation<double>, Animation<double>, Widget)? F091` · `n barrierBuilder RouteBarrierBuilder Widget Function(BuildContext, RouteBarrierDetails, Widget)? F139` · `n settings RouteSettings? ↑∅` · `n requestFocus bool? ↑∅` · `n anchorPoint Offset?` · `n traversalEdgeBehavior TraversalEdgeBehavior? ↑∅` · `n directionalTraversalEdgeBehavior TraversalEdgeBehavior? ↑∅` · `n fullscreenDialog bool =false` | — |
| `RawDialogRoute.buildPage` | `M L2650C3` | `P context BuildContext` · `P animation Animation<double>` · `P secondaryAnimation Animation<double>` | — |
| `RawDialogRoute.buildTransitions` | `M L2666C3` | `P context BuildContext` · `P animation Animation<double>` · `P secondaryAnimation Animation<double>` · `P child Widget` | — |
| `RawDialogRoute.buildModalBarrier` | `M L2680C3` | — | — |
| [`RawGestureDetector.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1320) | <a id="args-rawgesturedetector"></a> `C L1320C3` | `n key Key? ↑∅` · `n child Widget?` · `n gestures Map<Type, GestureRecognizerFactory<GestureRecognizer>> =map[]` · `n behavior HitTestBehavior?` · `n excludeFromSemantics bool =false` · `n semantics SemanticsGestureDelegate?` | — |
| `RawGestureDetector.createState` | `M L1429C3` | — | — |
| [`RawGestureDetectorState.initState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1438) | `Mp L1438C3` | — | — |
| `RawGestureDetectorState.didUpdateWidget` | `Mp L1446C3` | `P oldWidget RawGestureDetector` | — |
| `RawGestureDetectorState.replaceGestureRecognizers` | `M L1456C3` | `P gestures Map<Type, GestureRecognizerFactory<GestureRecognizer>>` | `a1470C5 t!+1472C9` |
| `RawGestureDetectorState.replaceSemanticsActions` | `M L1495C3` | `P actions Set<SemanticsAction>` | `a1512C5 t!+1514C9` |
| `RawGestureDetectorState.dispose` | `Mp L1526C3` | — | — |
| `RawGestureDetectorState.build` | `Mp L1582C3` | `P context BuildContext` | — |
| `RawGestureDetectorState.debugFillProperties` | `Mp L1601C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RawImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6759) | <a id="args-rawimage"></a> `C L6759C3` | `n key Key? ↑∅` · `n image Image?` · `n debugImageLabel String?` · `n width double?` · `n height double?` · `n scale double =1.0` · `n color Color?` · `n opacity Animation<double>?` · `n colorBlendMode BlendMode?` · `n fit BoxFit?` · `n alignment AlignmentGeometry =Alignment.center` · `n repeat ImageRepeat =ImageRepeat.noRepeat` · `n centerSlice Rect?` · `n matchTextDirection bool =false` · `n invertColors bool =false` · `n filterQuality FilterQuality =FilterQuality.medium` · `n isAntiAlias bool =false` · `n blendMode BlendMode =BlendMode.srcOver` | — |
| `RawImage.createRenderObject` | `M L6926C3` | `P context BuildContext` | `a6928C5 a6929C5` |
| `RawImage.updateRenderObject` | `M L6958C3` | `P context BuildContext` · `P renderObject RenderImage` | `a6960C5` |
| `RawImage.didUnmountRenderObject` | `M L6988C3` | `P renderObject RenderImage` | — |
| `RawImage.debugFillProperties` | `M L6994C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RawKeyboardListener.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/raw_keyboard_listener.dart#L42) | <a id="args-rawkeyboardlistener"></a> `Cd L42C3` | `n key Key? ↑∅` · `N focusNode FocusNode` · `n autofocus bool =false` · `n includeSemantics bool =true` · `n onKey ValueChanged void Function(RawKeyEvent)? F314` · `N child Widget` | — |
| `RawKeyboardListener.createState` | `M L76C3` | — | — |
| `RawKeyboardListener.debugFillProperties` | `M L79C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RawMagnifier.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/magnifier.dart#L452) | <a id="args-rawmagnifier"></a> `C L452C3` | `n key Key? ↑∅` · `n child Widget?` · `n decoration MagnifierDecoration =MagnifierDecoration()` · `n clipBehavior Clip =Clip.none` · `n focalPointOffset Offset =Offset.zero` · `n magnificationScale double =1.0` · `N size Size` | `a467C8` |
| `RawMagnifier.build` | `M L519C3` | `P context BuildContext` | — |
| [`RawMenuAnchor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/raw_menu_anchor.dart#L229) | <a id="args-rawmenuanchor"></a> `C L229C3` | `n key Key? ↑∅` · `n childFocusNode FocusNode?` · `n consumeOutsideTaps bool =false` · `n onOpen VoidCallback void Function()? F001` · `n onClose VoidCallback void Function()? F001` · `n onOpenRequested RawMenuAnchorOpenRequestedCallback void Function(Offset?, void Function()) F310 =fn RawMenuAnchor._defaultOnOpenRequested` · `n onCloseRequested RawMenuAnchorCloseRequestedCallback void Function(void Function()) F332 =fn RawMenuAnchor._defaultOnCloseRequested` · `n useRootOverlay bool =false` · `n builder RawMenuAnchorChildBuilder Widget Function(BuildContext, MenuController, Widget?)? F092` · `N controller MenuController` · `N overlayBuilder RawMenuAnchorOverlayBuilder Widget Function(BuildContext, RawMenuOverlayInfo) F251` · `n child Widget?` | — |
| `RawMenuAnchor.createState` | `M L448C3` | — | — |
| `RawMenuAnchor.debugFillProperties` | `M L451C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RawMenuAnchorGroup.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/raw_menu_anchor.dart#L916) | <a id="args-rawmenuanchorgroup"></a> `C L916C3` | `n key Key? ↑∅` · `N child Widget` · `N controller MenuController` | — |
| `RawMenuAnchorGroup.debugFillProperties` | `M L929C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RawMenuAnchorGroup.createState` | `M L935C3` | — | — |
| [`RawMenuOverlayInfo.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/raw_menu_anchor.dart#L46) | `C L46C3` | `N anchorRect Rect` · `N overlaySize Size` · `N tapRegionGroupId Object` · `n position Offset?` | — |
| `RawMenuOverlayInfo.==` | `M L72C3` | `P other Object` | — |
| [`RawRadio.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/raw_radio.dart#L49) | <a id="args-rawradio"></a> `C L49C3` | `n key Key? ↑∅` · `N value T` · `N mouseCursor WidgetStateProperty<MouseCursor>` · `N toggleable bool` · `N focusNode FocusNode` · `N autofocus bool` · `N groupRegistry RadioGroupRegistry<T>?` · `N enabled bool` · `N builder RadioBuilder Widget Function(BuildContext, ToggleableStateMixin<StatefulWidget>) F260` | `a62C8` |
| `RawRadio.createState` | `M L130C3` | — | — |
| [`RawScrollbar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1002) | <a id="args-rawscrollbar"></a> `C L1002C3` | `n key Key? ↑∅` · `N child Widget` · `n controller ScrollController?` · `n thumbVisibility bool?` · `n shape OutlinedBorder?` · `n radius Radius?` · `n thickness double?` · `n thumbColor Color?` · `n minThumbLength double =_kMinThumbExtent→18.0` · `n minOverscrollLength double?` · `n trackVisibility bool?` · `n trackRadius Radius?` · `n trackColor Color?` · `n trackBorderColor Color?` · `n fadeDuration Duration =_kScrollbarFadeDuration` · `n timeToFade Duration =_kScrollbarTimeToFade` · `n pressDuration Duration =Duration.zero` · `n notificationPredicate ScrollNotificationPredicate bool Function(ScrollNotification) F042 =fn defaultScrollNotificationPredicate` · `n interactive bool?` · `n scrollbarOrientation ScrollbarOrientation?` · `n mainAxisMargin double =0.0` · `n crossAxisMargin double =0.0` · `n padding EdgeInsetsGeometry?` · `n mouseCursor WidgetStateProperty<MouseCursor?>?` | `a1031C8 a1035C8 a1036C8 a1037C8 a1038C8` |
| `RawScrollbar.createState` | `M L1403C3` | — | — |
| [`RawScrollbarState.initState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1473) | `Mp L1473C3` | — | — |
| `RawScrollbarState.didChangeDependencies` | `Mp L1498C3` | — | `a1502C5` |
| `RawScrollbarState.updateScrollbarPainter` | `Mp L1626C3` | — | — |
| `RawScrollbarState.didUpdateWidget` | `Mp L1656C3` | `P oldWidget T` | `a1662C9` |
| `RawScrollbarState.getScrollbarDirection` | `Mp L1685C3` | — | — |
| `RawScrollbarState.handleThumbPress` | `Mp L1771C3` | — | `a1777C5` |
| `RawScrollbarState.handleThumbPressStart` | `Mp L1786C3` | `P localPosition Offset` | `a1792C5 a1800C5 a1808C5 a1809C5` |
| `RawScrollbarState.handleThumbPressUpdate` | `Mp L1818C3` | `P localPosition Offset` | `a1824C5 a1837C5` |
| `RawScrollbarState.handleThumbPressEnd` | `Mp L1865C3` | `P localPosition Offset` · `P velocity Velocity` | `a1869C5 a1881C5 a1906C5` |
| `RawScrollbarState.handleTrackTapDown` | `Mp L1914C3` | `P details TapDownDetails` | `a1920C5 a1948C5` |
| `RawScrollbarState.isPointerOverTrack` | `Mp L2204C3` | `P position Offset` · `P kind PointerDeviceKind` | — |
| `RawScrollbarState.isPointerOverThumb` | `Mp L2218C3` | `P position Offset` · `P kind PointerDeviceKind` | — |
| `RawScrollbarState.isPointerOverScrollbar` | `Mp L2229C3` | `P position Offset` · `P kind PointerDeviceKind` · `n forHover bool =false` | — |
| `RawScrollbarState.handleHover` | `Mp L2245C3` | `P event PointerHoverEvent` | — |
| `RawScrollbarState.handleHoverExit` | `Mp L2275C3` | `P event PointerExitEvent` | — |
| `RawScrollbarState.updateMouseCursor` | `Mp L2301C3` | — | — |
| `RawScrollbarState.dispose` | `Mp L2386C3` | — | — |
| `RawScrollbarState.build` | `Mp L2396C3` | `P context BuildContext` | — |
| [`RawTooltip.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/raw_tooltip.dart#L241) | <a id="args-rawtooltip"></a> `C L241C3` | `n key Key? ↑∅` · `N semanticsTooltip String?` · `N tooltipBuilder TooltipComponentBuilder Widget Function(BuildContext, Animation<double>) F066` · `n hoverDelay Duration =Duration.zero` · `n touchDelay Duration =Duration(milliseconds 1500)` · `n dismissDelay Duration =Duration(milliseconds 100)` · `n enableTapToDismiss bool =true` · `n triggerMode TooltipTriggerMode =TooltipTriggerMode.longPress` · `n enableFeedback bool =true` · `n onTriggered TooltipTriggeredCallback void Function()? F001` · `n animationStyle AnimationStyle =_kDefaultAnimationStyle` · `n positionDelegate TooltipPositionDelegate Offset Function(TooltipPositionContext)? F129` · `n ignorePointer bool =false` · `N child Widget` | — |
| `RawTooltip.dismissAllToolTips` | `Ms L484C3` | — | `a498C7` |
| `RawTooltip.createState` | `M L504C3` | — | — |
| `RawTooltip.debugFillProperties` | `M L507C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RawTooltipState.ensureTooltipVisible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/raw_tooltip.dart#L811) | `M L811C3` | — | — |
| `RawTooltipState.initState` | `Mp L852C3` | — | — |
| `RawTooltipState.didUpdateWidget` | `Mp L862C3` | `P oldWidget RawTooltip` | — |
| `RawTooltipState.dispose` | `Mp L913C3` | — | — |
| `RawTooltipState.build` | `Mp L935C3` | `P context BuildContext` | `a944C5` |
| [`RawView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/view.dart#L337) | <a id="args-rawview"></a> `C L337C3` | `n key Key? ↑∅` · `N view FlutterView` · `nd deprecatedDoNotUseWillBeRemovedWithoutNoticePipelineOwner PipelineOwner?` · `nd deprecatedDoNotUseWillBeRemovedWithoutNoticeRenderView RenderView?` · `N child Widget` | `a356C8 a360C8` |
| `RawView.build` | `M L377C3` | `P context BuildContext` | — |
| [`RawWebImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_web_image_io.dart#L11) | `Cu L11C3` | `n key Key? ↑∅` · `N image WebImageInfo` · `n debugImageLabel String?` · `n width double?` · `n height double?` · `n fit BoxFit?` · `n alignment AlignmentGeometry =Alignment.center` · `n matchTextDirection bool =false` | `t22C5` |
| `RawWebImage.build` | `Mu L46C3` | `P context BuildContext` | `t48C5` |
| [`RawWebImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_web_image_web.dart#L70) | `Cu L70C3` | `n key Key? ↑∅` · `N image WebImageInfo` · `n debugImageLabel String?` · `n width double?` · `n height double?` · `n fit BoxFit?` · `n alignment AlignmentGeometry =Alignment.center` · `n matchTextDirection bool =false` | — |
| `RawWebImage.createRenderObject` | `Mu L103C3` | `P context BuildContext` | — |
| `RawWebImage.updateRenderObject` | `Mu L118C3` | `P context BuildContext` · `P renderObject RenderWebImage` | — |
| [`ReadingOrderTraversalPolicy.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1622) | `C L1622C3` | `n requestFocusCallback TraversalRequestFocusCallback void Function(FocusNode, {double? alignment, ScrollPositionAlignmentPolicy? alignmentPolicy, Curve? curve, Duration? duration})? F061 ↑∅` | — |
| `ReadingOrderTraversalPolicy.sort` | `Ms L1627C3` | `P nodes Iterable<FocusNode>` | — |
| `ReadingOrderTraversalPolicy.sortDescendants` | `M L1761C3` | `P descendants Iterable<FocusNode>` · `P currentNode FocusNode` | — |
| [`RedoTextIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L317) | `C L317C3` | `P cause SelectionChangedCause` | — |
| [`RelativePositionedTransition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L838) | <a id="args-relativepositionedtransition"></a> `C L838C3` | `n key Key? ↑∅` · `N rect Animation<Rect?>` · `N size Size` · `N child Widget` | — |
| `RelativePositionedTransition.build` | `M L869C3` | `P context BuildContext` | — |
| [`RelativeRectTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L744) | `C L744C3` | `n begin RelativeRect? ↑∅` · `n end RelativeRect? ↑∅` | — |
| `RelativeRectTween.lerp` | `M L750C3` | `P t double` | — |
| [`RenderAbstractLayoutBuilderMixin.layoutCallback`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/layout_builder.dart#L322) | `M L322C3` | — | — |
| [`RenderNestedScrollViewViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L2076) | `C L2076C3` | `n axisDirection AxisDirection ↑=AxisDirection.down` · `N crossAxisDirection AxisDirection` · `N offset ViewportOffset` · `n anchor double ↑=0.0` · `n children List<RenderSliver>? ↑∅` · `n center RenderSliver? ↑∅` · `N handle SliverOverlapAbsorberHandle` · `n clipBehavior Clip ↑=Clip.hardEdge` | — |
| `RenderNestedScrollViewViewport.markNeedsLayout` | `M L2102C3` | — | — |
| `RenderNestedScrollViewViewport.debugFillProperties` | `M L2108C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderObjectElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6636) | `C L6636C3` | `P widget RenderObjectWidget` | — |
| `RenderObjectElement.mount` | `M L6807C3` | `P parent Element?` · `P newSlot Object?` | `a6810C5 a6815C5 a6816C5 a6820C5 a6824C5` |
| `RenderObjectElement.update` | `M L6829C3` | `P newWidget RenderObjectWidget` | `a6832C5 a6833C5` |
| `RenderObjectElement.performRebuild` | `M L6847C3` | — | — |
| `RenderObjectElement.deactivate` | `M L6869C3` | — | `a6873C5` |
| `RenderObjectElement.unmount` | `M L6880C3` | — | `a6883C5 a6890C5` |
| `RenderObjectElement.updateSlot` | `M L6929C3` | `P newSlot Object?` | `a6932C5 a6934C5 a6935C5` |
| `RenderObjectElement.attachRenderObject` | `M L6939C3` | `P newSlot Object?` | `a6941C5 a6944C5` |
| `RenderObjectElement.detachRenderObject` | `M L6973C3` | — | — |
| `RenderObjectElement.insertRenderObjectChild` | `Map L6982C3` | `P child RenderObject` · `P slot Object?` | — |
| `RenderObjectElement.moveRenderObjectChild` | `Map L6993C3` | `P child RenderObject` · `P oldSlot Object?` · `P newSlot Object?` | — |
| `RenderObjectElement.removeRenderObjectChild` | `Map L7014C3` | `P child RenderObject` · `P slot Object?` | — |
| `RenderObjectElement.debugFillProperties` | `M L7021C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderObjectToWidgetAdapter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/adapter.dart#L24) | <a id="args-renderobjecttowidgetadapter"></a> `C L24C3` | `n child Widget?` · `N container RenderObjectWithChildMixin<T>` · `n debugShortDescription String?` | — |
| `RenderObjectToWidgetAdapter.createElement` | `M L39C3` | — | — |
| `RenderObjectToWidgetAdapter.createRenderObject` | `M L42C3` | `P context BuildContext` | — |
| `RenderObjectToWidgetAdapter.updateRenderObject` | `M L45C3` | `P context BuildContext` · `P renderObject RenderObject` | — |
| `RenderObjectToWidgetAdapter.attachToRenderTree` | `M L48C3` | `P owner BuildOwner` · `p element RenderObjectToWidgetElement<T>?` | `a+60C9` |
| `RenderObjectToWidgetAdapter.toStringShort` | `M L73C3` | — | — |
| [`RenderObjectToWidgetElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/adapter.dart#L87) | `C L87C3` | `P widget RenderObjectToWidgetAdapter<T>` | — |
| `RenderObjectToWidgetElement.visitChildren` | `M L98C3` | `P visitor ElementVisitor void Function(Element) F015` | — |
| `RenderObjectToWidgetElement.forgetChild` | `M L105C3` | `P child Element` | `a107C5` |
| `RenderObjectToWidgetElement.mount` | `M L112C3` | `P parent Element?` · `P newSlot Object?` | `a114C5 a117C5` |
| `RenderObjectToWidgetElement.update` | `M L120C3` | `P newWidget RenderObjectToWidgetAdapter<T>` | `a123C5` |
| `RenderObjectToWidgetElement.performRebuild` | `M L131C3` | — | `a141C5` |
| `RenderObjectToWidgetElement.insertRenderObjectChild` | `M L169C3` | `P child RenderObject` · `P slot Object?` | `a171C5 a172C5` |
| `RenderObjectToWidgetElement.moveRenderObjectChild` | `M L176C3` | `P child RenderObject` · `P oldSlot Object?` · `P newSlot Object?` | `a178C5` |
| `RenderObjectToWidgetElement.removeRenderObjectChild` | `M L181C3` | `P child RenderObject` · `P slot Object?` | `a183C5` |
| [`RenderObjectWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1899) | `C L1899C3` | `n key Key? ↑∅` | — |
| `RenderObjectWidget.createElement` | `Ma L1903C3` | — | — |
| `RenderObjectWidget.createRenderObject` | `Map L1908C3` | `P context BuildContext` | — |
| `RenderObjectWidget.updateRenderObject` | `Mp L1921C3` | `P context BuildContext` · `P renderObject RenderObject` | — |
| `RenderObjectWidget.didUnmountRenderObject` | `Mp L1933C3` | `P renderObject RenderObject` | — |
| [`RenderSliverOverlapAbsorber.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L1755) | `C L1755C3` | `N handle SliverOverlapAbsorberHandle` · `n sliver RenderSliver?` | — |
| `RenderSliverOverlapAbsorber.attach` | `M L1781C3` | `P owner PipelineOwner` | — |
| `RenderSliverOverlapAbsorber.detach` | `M L1787C3` | — | — |
| `RenderSliverOverlapAbsorber.performLayout` | `M L1793C3` | — | `a1795C5` |
| `RenderSliverOverlapAbsorber.applyPaintTransform` | `M L1819C3` | `P child RenderObject` · `P transform Matrix4` | — |
| `RenderSliverOverlapAbsorber.hitTestChildren` | `M L1824C3` | `P result SliverHitTestResult` · `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| `RenderSliverOverlapAbsorber.paint` | `M L1840C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderSliverOverlapAbsorber.debugFillProperties` | `M L1847C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderSliverOverlapInjector.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L1902) | `C L1902C3` | `N handle SliverOverlapAbsorberHandle` | — |
| `RenderSliverOverlapInjector.attach` | `M L1931C3` | `P owner PipelineOwner` | — |
| `RenderSliverOverlapInjector.detach` | `M L1940C3` | — | — |
| `RenderSliverOverlapInjector.performLayout` | `M L1946C3` | — | `a1950C5` |
| `RenderSliverOverlapInjector.debugPaint` | `M L1975C3` | `P context PaintingContext` · `P offset Offset` | `a1977C5` |
| `RenderSliverOverlapInjector.debugFillProperties` | `M L2011C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderTapRegion.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/tap_region.dart#L655) | `C L655C3` | `n registry TapRegionRegistry?` · `n enabled bool =true` · `n consumeOutsideTaps bool =false` · `n onTapOutside TapRegionCallback void Function(PointerDownEvent)? F011` · `n onTapInside TapRegionCallback void Function(PointerDownEvent)? F011` · `n onTapUpOutside TapRegionUpCallback void Function(PointerUpEvent)? F021` · `n onTapUpInside TapRegionUpCallback void Function(PointerUpEvent)? F021` · `n behavior HitTestBehavior =HitTestBehavior.deferToChild` · `n groupId Object?` · `n debugLabel String?` | — |
| `RenderTapRegion.layout` | `M L776C3` | `P constraints Constraints` · `n parentUsesSize bool =false` | — |
| `RenderTapRegion.dispose` | `M L792C3` | — | — |
| `RenderTapRegion.debugFillProperties` | `M L800C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderTapRegionSurface.attach`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/tap_region.dart#L210) | `M L210C3` | `P owner PipelineOwner` | — |
| `RenderTapRegionSurface.detach` | `M L216C3` | — | — |
| `RenderTapRegionSurface.registerTapRegion` | `M L277C3` | `P region RenderTapRegion` | `a279C5 a280C5` |
| `RenderTapRegionSurface.unregisterTapRegion` | `M L288C3` | `P region RenderTapRegion` | `a290C5 a291C5 a294C7` |
| `RenderTapRegionSurface.hitTest` | `M L302C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderTapRegionSurface.handleEvent` | `M L342C3` | `P event PointerEvent` · `P entry HitTestEntry<HitTestTarget>` | `a344C5 a345C5 a359C7 a366C7 a376C9 a379C9 a384C9 a392C9 a395C9` |
| [`RenderTreeRootElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L7336) | `C L7336C3` | `P widget RenderObjectWidget` | — |
| `RenderTreeRootElement.attachRenderObject` | `M L7339C3` | `P newSlot Object?` | `a7343C5` |
| `RenderTreeRootElement.detachRenderObject` | `M L7346C3` | — | — |
| `RenderTreeRootElement.updateSlot` | `M L7352C3` | `P newSlot Object?` | `a7355C5` |
| [`RenderTwoDimensionalViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L533) | `C L533C3` | `N horizontalOffset ViewportOffset` · `N horizontalAxisDirection AxisDirection` · `N verticalOffset ViewportOffset` · `N verticalAxisDirection AxisDirection` · `N delegate TwoDimensionalChildDelegate` · `N mainAxis Axis` · `N childManager TwoDimensionalChildManager` · `nd cacheExtent double?` · `nd cacheExtentStyle CacheExtentStyle?` · `n scrollCacheExtent ScrollCacheExtent?` · `n clipBehavior Clip =Clip.hardEdge` | `a557C8 a561C8 a576C5` |
| `RenderTwoDimensionalViewport.childBefore` | `M L837C3` | `P child RenderBox` | `a845C5` |
| `RenderTwoDimensionalViewport.childAfter` | `M L849C3` | `P child RenderBox` | `a857C5` |
| `RenderTwoDimensionalViewport.setupParentData` | `M L865C3` | `P child RenderBox` | — |
| `RenderTwoDimensionalViewport.parentDataOf` | `Mp L872C3` | `P child RenderBox` | `a880C5` |
| `RenderTwoDimensionalViewport.getChildFor` | `Mp L888C3` | `P vicinity ChildVicinity` | — |
| `RenderTwoDimensionalViewport.attach` | `M L899C3` | `P owner PipelineOwner` | — |
| `RenderTwoDimensionalViewport.detach` | `M L913C3` | — | — |
| `RenderTwoDimensionalViewport.redepthChildren` | `M L927C3` | — | — |
| `RenderTwoDimensionalViewport.visitChildren` | `M L935C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderTwoDimensionalViewport.visitChildrenForSemantics` | `M L945C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderTwoDimensionalViewport.debugDescribeChildren` | `M L958C3` | — | — |
| `RenderTwoDimensionalViewport.computeDryLayout` | `M L968C3` | `P constraints BoxConstraints` | `a970C5 a971C5` |
| `RenderTwoDimensionalViewport.hitTestChildren` | `M L975C3` | `P result BoxHitTestResult` · `N position Offset` | `a+987C11` |
| `RenderTwoDimensionalViewport.performResize` | `M L1006C3` | — | — |
| `RenderTwoDimensionalViewport.getOffsetToReveal` | `Mp L1020C3` | `P target RenderObject` · `P alignment double` · `n rect Rect?` · `n axis Axis?` | `a1044C5` |
| `RenderTwoDimensionalViewport.showOnScreen` | `M L1096C3` | `n descendant RenderObject?` · `n rect Rect?` · `n duration Duration =Duration.zero` · `n curve Curve =Curves.ease` | — |
| `RenderTwoDimensionalViewport.showInViewport` | `Ms L1140C3` | `n descendant RenderObject?` · `n rect Rect?` · `N viewport RenderTwoDimensionalViewport` · `n duration Duration =Duration.zero` · `n curve Curve =Curves.ease` · `n axisDirection AxisDirection?` | `a1219C11` |
| `RenderTwoDimensionalViewport.markNeedsLayout` | `M L1296C3` | `n withDelegateRebuild bool =false` | — |
| `RenderTwoDimensionalViewport.layoutChildSequence` | `Ma L1302C3` | — | — |
| `RenderTwoDimensionalViewport.performLayout` | `M L1324C3` | — | `a1334C5 a+1340C7 a+1341C7 a+1343C7` |
| `RenderTwoDimensionalViewport.buildOrObtainChildFor` | `M L1471C3` | `P vicinity ChildVicinity` | `a1482C5 a1484C5 a1500C5` |
| `RenderTwoDimensionalViewport.updateChildPaintData` | `M L1508C3` | `P child RenderBox` | `a1513C5 a1520C5` |
| `RenderTwoDimensionalViewport.computeChildPaintExtent` | `M L1540C3` | `P layoutOffset Offset` · `P childSize Size` | `a1572C7 a1576C9 a1599C7 a1603C9` |
| `RenderTwoDimensionalViewport.computeAbsolutePaintOffsetFor` | `Mp L1611C3` | `P child RenderBox` · `N layoutOffset Offset` | `a1624C5 a1625C5 t1629C49 t1634C52` |
| `RenderTwoDimensionalViewport.paint` | `M L1639C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderTwoDimensionalViewport.debugThrowIfNotCheckingIntrinsics` | `Mp L1752C3` | — | `a1761C5 t!+1763C9` |
| `RenderTwoDimensionalViewport.computeMinIntrinsicWidth` | `M L1776C3` | `P height double` | `a1778C5` |
| `RenderTwoDimensionalViewport.computeMaxIntrinsicWidth` | `M L1782C3` | `P height double` | `a1784C5` |
| `RenderTwoDimensionalViewport.computeMinIntrinsicHeight` | `M L1788C3` | `P width double` | `a1790C5` |
| `RenderTwoDimensionalViewport.computeMaxIntrinsicHeight` | `M L1794C3` | `P width double` | `a1796C5` |
| `RenderTwoDimensionalViewport.applyPaintTransform` | `M L1800C3` | `P child RenderBox` · `P transform Matrix4` | — |
| `RenderTwoDimensionalViewport.dispose` | `M L1806C3` | — | — |
| [`RenderWebImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_web_image_web.dart#L135) | `Cu L135C3` | `n child RenderBox?` · `N image HTMLImageElement` · `n width double?` · `n height double?` · `n fit BoxFit?` · `n alignment AlignmentGeometry =Alignment.center` · `n matchTextDirection bool =false` · `n textDirection TextDirection?` | — |
| `RenderWebImage.computeMinIntrinsicWidth` | `Mu L298C3` | `P height double` | `a300C5` |
| `RenderWebImage.computeMaxIntrinsicWidth` | `Mu L307C3` | `P height double` | `a309C5` |
| `RenderWebImage.computeMinIntrinsicHeight` | `Mu L313C3` | `P width double` | `a315C5` |
| `RenderWebImage.computeMaxIntrinsicHeight` | `Mu L322C3` | `P width double` | `a324C5` |
| `RenderWebImage.hitTestSelf` | `Mu L328C3` | `P position Offset` | — |
| `RenderWebImage.computeDryLayout` | `Mpu L331C3` | `P constraints BoxConstraints` | — |
| `RenderWebImage.performLayout` | `Mu L337C3` | — | `a340C5 a341C5 a402C7` |
| `RenderWebImage.paint` | `Mu L426C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderWebImage.debugFillProperties` | `Mu L439C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ReorderableDelayedDragStartListener.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/reorderable_list.dart#L1483) | <a id="args-reorderabledelayeddragstartlistener"></a> `C L1483C3` | `n key Key? ↑∅` · `N child Widget` · `N index int` · `n enabled bool ↑=true` | — |
| `ReorderableDelayedDragStartListener.createRecognizer` | `M L1495C3` | — | — |
| [`ReorderableDragStartListener.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/reorderable_list.dart#L1412) | <a id="args-reorderabledragstartlistener"></a> `C L1412C3` | `n key Key? ↑∅` · `N child Widget` · `N index int` · `n enabled bool =true` | — |
| `ReorderableDragStartListener.build` | `M L1439C3` | `P context BuildContext` | — |
| `ReorderableDragStartListener.createRecognizer` | `Mp L1447C3` | — | — |
| [`ReorderableList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/reorderable_list.dart#L141) | <a id="args-reorderablelist"></a> `C L141C3` | `n key Key? ↑∅` · `N itemBuilder IndexedWidgetBuilder Widget Function(BuildContext, int) F058` · `N itemCount int` · `nd onReorder ReorderCallback void Function(int, int)? F039` · `n onReorderItem ReorderCallback void Function(int, int)? F039` · `n onReorderStart void Function(int)? F004` · `n onReorderEnd void Function(int)? F004` · `n itemExtent double?` · `n itemExtentBuilder ItemExtentBuilder double? Function(int, SliverLayoutDimensions)? F035` · `n prototypeItem Widget?` · `n proxyDecorator ReorderItemProxyDecorator Widget Function(Widget, int, Animation<double>)? F068` · `n padding EdgeInsetsGeometry?` · `n scrollDirection Axis =Axis.vertical` · `n reverse bool =false` · `n controller ScrollController?` · `n primary bool?` · `n physics ScrollPhysics?` · `n shrinkWrap bool =false` · `n anchor double =0.0` · `nd cacheExtent double?` · `n scrollCacheExtent ScrollCacheExtent?` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior?` · `n restorationId String?` · `n clipBehavior Clip =Clip.hardEdge` · `n autoScrollerVelocityScalar double?` · `n dragBoundaryProvider ReorderDragBoundaryProvider DragBoundaryDelegate<Rect>? Function(BuildContext)? F063` | `a182C8 a183C8 a189C8` |
| `ReorderableList.of` | `Ms L377C3` | `P context BuildContext` | `a394C5 t!+396C9` |
| `ReorderableList.maybeOf` | `Ms L417C3` | `P context BuildContext` | — |
| `ReorderableList.createState` | `M L436C3` | — | — |
| [`ReorderableListState.startItemDragReorder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/reorderable_list.dart#L476) | `M L476C3` | `N index int` · `N event PointerDownEvent` · `N recognizer MultiDragGestureRecognizer` | — |
| `ReorderableListState.cancelReorder` | `M L500C3` | — | — |
| `ReorderableListState.build` | `Mp L511C3` | `P context BuildContext` | — |
| [`RepaintBoundary.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7586) | <a id="args-repaintboundary"></a> `C L7586C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` | — |
| `RepaintBoundary.wrap` | `C L7589C3` | `P child Widget` · `P childIndex int` | — |
| `RepaintBoundary.wrapAll` | `Ms L7596C3` | `P widgets List<Widget>` | — |
| `RepaintBoundary.createRenderObject` | `M L7605C3` | `P context BuildContext` | — |
| [`RepeatingAnimationBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/repeating_animation_builder.dart#L48) | <a id="args-repeatinganimationbuilder"></a> `C L48C3` | `n key Key? ↑∅` · `N animatable Animatable<T>` · `N duration Duration` · `n curve Curve =Curves.linear` · `n repeatMode RepeatMode =RepeatMode.restart` · `n paused bool =false` · `N builder ValueWidgetBuilder Widget Function(BuildContext, T, Widget?) F093` · `n child Widget?` | — |
| `RepeatingAnimationBuilder.createState` | `M L121C3` | — | — |
| [`ReplaceTextIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L327) | `C L327C3` | `P currentTextEditingValue TextEditingValue` · `P replacementText String` · `P replacementRange TextRange` · `P cause SelectionChangedCause` | — |
| [`RequestFocusAction.invoke`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2396) | `M L2396C3` | `P intent RequestFocusIntent` | — |
| [`RequestFocusIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2355) | `C L2355C3` | `P focusNode FocusNode` · `n requestFocusCallback TraversalRequestFocusCallback void Function(FocusNode, {double? alignment, ScrollPositionAlignmentPolicy? alignmentPolicy, Curve? curve, Duration? duration})? F061` | — |
| [`RestorableBool.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L242) | `C L242C3` | `P defaultValue bool` | — |
| [`RestorableBoolN.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L257) | `C L257C3` | `P defaultValue bool?` | — |
| [`RestorableChangeNotifier.initWithValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L442) | `M L442C3` | `P value T` | — |
| `RestorableChangeNotifier.dispose` | `M L448C3` | — | — |
| [`RestorableDateTime.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L331) | `C L331C3` | `P defaultValue DateTime` | — |
| `RestorableDateTime.createDefaultValue` | `M L338C3` | — | — |
| `RestorableDateTime.didUpdateValue` | `M L341C3` | `P oldValue DateTime?` | `a343C5` |
| `RestorableDateTime.fromPrimitives` | `M L347C3` | `P data Object?` | — |
| `RestorableDateTime.toPrimitives` | `M L350C3` | — | — |
| [`RestorableDateTimeN.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L359) | `C L359C3` | `P defaultValue DateTime?` | — |
| `RestorableDateTimeN.createDefaultValue` | `M L366C3` | — | — |
| `RestorableDateTimeN.didUpdateValue` | `M L369C3` | `P oldValue DateTime?` | `a371C5` |
| `RestorableDateTimeN.fromPrimitives` | `M L375C3` | `P data Object?` | — |
| `RestorableDateTimeN.toPrimitives` | `M L379C3` | — | — |
| [`RestorableDouble.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L200) | `C L200C3` | `P defaultValue double` | — |
| [`RestorableDoubleN.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L291) | `C L291C3` | `P defaultValue double?` | — |
| [`RestorableEnum.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L616) | `C L616C3` | `P defaultValue T` · `N values Iterable<T>` | `a620C7` |
| `RestorableEnum.createDefaultValue` | `M L627C3` | — | — |
| `RestorableEnum.didUpdateValue` | `M L663C3` | `P oldValue T?` | — |
| `RestorableEnum.fromPrimitives` | `M L668C3` | `P data Object?` | `a676C7` |
| `RestorableEnum.toPrimitives` | `M L686C3` | — | — |
| [`RestorableEnumN.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L522) | `C L522C3` | `P defaultValue T?` · `N values Iterable<T>` | `a526C7` |
| `RestorableEnumN.createDefaultValue` | `M L533C3` | — | — |
| `RestorableEnumN.didUpdateValue` | `M L571C3` | `P oldValue T?` | — |
| `RestorableEnumN.fromPrimitives` | `M L576C3` | `P data Object?` | `a587C7` |
| `RestorableEnumN.toPrimitives` | `M L597C3` | — | — |
| [`RestorableInt.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L214) | `C L214C3` | `P defaultValue int` | — |
| [`RestorableIntN.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L306) | `C L306C3` | `P defaultValue int?` | — |
| [`RestorableListenable.initWithValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L412) | `M L412C3` | `P value T` | — |
| `RestorableListenable.dispose` | `M L419C3` | — | — |
| [`RestorableNum.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L183) | `C L183C3` | `P defaultValue T` | — |
| [`RestorableNumN.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L276) | `C L276C3` | `P defaultValue T` | — |
| [`RestorableProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L439) | `C L439C3` | — | — |
| `RestorableProperty.createDefaultValue` | `Ma L446C3` | — | — |
| `RestorableProperty.fromPrimitives` | `Ma L460C3` | `P data Object?` | — |
| `RestorableProperty.initWithValue` | `Ma L474C3` | `P value T` | — |
| `RestorableProperty.toPrimitives` | `Ma L485C3` | — | — |
| `RestorableProperty.dispose` | `M L519C3` | — | `a521C5` |
| [`RestorableRouteFuture.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L6347) | `C L6347C3` | `n navigatorFinder NavigatorFinderCallback NavigatorState Function(BuildContext) F215 =fn RestorableRouteFuture._defaultNavigatorFinder` · `N onPresent RoutePresentationCallback String Function(NavigatorState, Object?) F229` · `n onComplete RouteCompletionCallback void Function(T)? F062` | — |
| `RestorableRouteFuture.present` | `M L6377C3` | `p arguments Object?` | `a6384C5 a6385C5` |
| `RestorableRouteFuture.createDefaultValue` | `M L6402C3` | — | — |
| `RestorableRouteFuture.initWithValue` | `M L6405C3` | `P value String?` | — |
| `RestorableRouteFuture.toPrimitives` | `M L6412C3` | — | `a6414C5 a6415C5` |
| `RestorableRouteFuture.fromPrimitives` | `M L6419C3` | `P data Object?` | `a6421C5` |
| `RestorableRouteFuture.dispose` | `M L6427C3` | — | — |
| [`RestorableString.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L228) | `C L228C3` | `P defaultValue String` | — |
| [`RestorableStringN.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L321) | `C L321C3` | `P defaultValue String?` | — |
| [`RestorableTextEditingController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L471) | `F L471C3` | `n text String?` | — |
| `RestorableTextEditingController.fromValue` | `C L480C3` | `P value TextEditingValue` | — |
| `RestorableTextEditingController.createDefaultValue` | `M L489C3` | — | — |
| `RestorableTextEditingController.fromPrimitives` | `M L494C3` | `P data Object?` | — |
| `RestorableTextEditingController.toPrimitives` | `M L499C3` | — | — |
| [`RestorableValue.initWithValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L99) | `M L99C3` | `P value T` | — |
| `RestorableValue.didUpdateValue` | `Map L105C3` | `P oldValue T?` | — |
| [`RestorationMixin.restoreState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L689) | `Map L689C3` | `P oldBucket RestorationBucket?` · `P initialRestore bool` | — |
| `RestorationMixin.didToggleBucket` | `Mp L723C3` | `P oldBucket RestorationBucket?` | `a743C5` |
| `RestorationMixin.registerForRestoration` | `Mp L750C3` | `P property RestorableProperty<Object?>` · `P restorationId String` | `a773C5 a778C5 a803C5 a814C5` |
| `RestorationMixin.unregisterFromRestoration` | `Mp L820C3` | `P property RestorableProperty<Object?>` | `a832C5` |
| `RestorationMixin.didUpdateRestorationId` | `Mp L837C3` | — | `a854C5 a860C7 a861C7` |
| `RestorationMixin.didUpdateWidget` | `M L866C3` | `P oldWidget S` | — |
| `RestorationMixin.didChangeDependencies` | `M L901C3` | — | `a918C7` |
| `RestorationMixin.dispose` | `M L1024C3` | — | — |
| [`RestorationScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L57) | <a id="args-restorationscope"></a> `C L57C3` | `n key Key? ↑∅` · `N restorationId String?` · `N child Widget` | — |
| `RestorationScope.maybeOf` | `Ms L63C3` | `P context BuildContext` | — |
| `RestorationScope.of` | `Ms L88C3` | `P context BuildContext` | `a105C5 t!+107C9` |
| `RestorationScope.createState` | `M L148C3` | — | — |
| [`RichText.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6515) | <a id="args-richtext"></a> `C L6515C3` | `n key Key? ↑∅` · `N text InlineSpan` · `n textAlign TextAlign =TextAlign.start` · `n textDirection TextDirection?` · `n softWrap bool =true` · `n overflow TextOverflow =TextOverflow.clip` · `nd textScaleFactor double =1.0` · `n textScaler TextScaler =TextScaler.noScaling` · `n maxLines int?` · `n locale Locale?` · `n strutStyle StrutStyle?` · `n textWidthBasis TextWidthBasis =TextWidthBasis.parent` · `n textHeightBehavior TextHeightBehavior?` · `n hyphens Hyphens =Hyphens.manual` · `n selectionRegistrar SelectionRegistrar?` · `n selectionColor Color?` | `a6544C8 a6545C8 a6546C8` |
| `RichText.createRenderObject` | `M L6659C3` | `P context BuildContext` | `a6661C5` |
| `RichText.updateRenderObject` | `M L6681C3` | `P context BuildContext` · `P renderObject RenderParagraph` | `a6683C5` |
| `RichText.debugFillProperties` | `M L6702C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RootBackButtonDispatcher.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1092) | `C L1092C3` | — | — |
| `RootBackButtonDispatcher.addCallback` | `M L1095C3` | `P callback ValueGetter Future<bool> Function() F040` | — |
| `RootBackButtonDispatcher.removeCallback` | `M L1103C3` | `P callback ValueGetter Future<bool> Function() F040` | — |
| `RootBackButtonDispatcher.didPopRoute` | `M L1111C3` | — | — |
| [`RootElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L2051) | `C L2051C3` | `P widget RootWidget` | — |
| `RootElement.visitChildren` | `M L2056C3` | `P visitor ElementVisitor void Function(Element) F015` | — |
| `RootElement.forgetChild` | `M L2063C3` | `P child Element` | `a2065C5` |
| `RootElement.mount` | `M L2070C3` | `P parent Element?` · `P newSlot Object?` | `a2072C5 a2075C5` |
| `RootElement.update` | `M L2079C3` | `P newWidget RootWidget` | `a2082C5` |
| `RootElement.performRebuild` | `M L2090C3` | — | `a2100C5` |
| `RootElement.debugExpectsRenderObjectForSlot` | `M L2122C3` | `P slot Object?` | — |
| [`RootElementMixin.assignOwner`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L7053) | `M L7053C3` | `P owner BuildOwner` | — |
| `RootElementMixin.mount` | `M L7068C3` | `P parent Element?` · `P newSlot Object?` | `a7071C5 a7072C5` |
| [`RootRenderObjectElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L7040) | `Cd L7040C3` | `P widget RenderObjectWidget` | — |
| [`RootRestorationScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L263) | <a id="args-rootrestorationscope"></a> `C L263C3` | `n key Key? ↑∅` · `N restorationId String?` · `N child Widget` | — |
| `RootRestorationScope.createState` | `M L281C3` | — | — |
| [`RootWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1998) | <a id="args-rootwidget"></a> `C L1998C3` | `n key Key? ↑∅` · `n child Widget?` · `n debugShortDescription String?` | — |
| `RootWidget.createElement` | `M L2009C3` | — | — |
| `RootWidget.attach` | `M L2012C3` | `P owner BuildOwner` · `p element RootElement?` | `a+2023C9` |
| `RootWidget.toStringShort` | `M L2036C3` | — | — |
| [`RotatedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2262) | <a id="args-rotatedbox"></a> `C L2262C3` | `n key Key? ↑∅` · `N quarterTurns int` · `n child Widget? ↑∅` | — |
| `RotatedBox.createRenderObject` | `M L2268C3` | `P context BuildContext` | — |
| `RotatedBox.updateRenderObject` | `M L2272C3` | `P context BuildContext` · `P renderObject RenderRotatedBox` | — |
| [`RotationTransition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L392) | <a id="args-rotationtransition"></a> `C L392C3` | `n key Key? ↑∅` · `N turns Animation<double>` · `n alignment Alignment =Alignment.center` · `n filterQuality FilterQuality? ↑∅` · `n child Widget? ↑∅` | — |
| [`Route.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L164) | `C L164C3` | `n settings RouteSettings?` · `n requestFocus bool?` | `a175C5` |
| `Route.install` | `Mp L250C3` | — | — |
| `Route.didPush` | `Mp L260C3` | — | — |
| `Route.didAdd` | `Mp L279C3` | — | — |
| `Route.didReplace` | `Mp L317C3` | `P oldRoute Route<dynamic>?` | — |
| `Route.willPop` | `Md L325C3` | — | — |
| `Route.onPopInvoked` | `Md L393C3` | `P didPop bool` | — |
| `Route.onPopInvokedWithResult` | `M L404C3` | `P didPop bool` · `P result T?` | — |
| `Route.didPop` | `M L439C3` | `P result T?` | — |
| `Route.didComplete` | `Mp L464C3` | `P result T?` | — |
| `Route.didPopNext` | `Mp L485C3` | `P nextRoute Route<dynamic>` | — |
| `Route.didChangeNext` | `Mp L494C3` | `P nextRoute Route<dynamic>?` | — |
| `Route.didChangePrevious` | `Mp L507C3` | `P previousRoute Route<dynamic>?` | — |
| `Route.changedInternalState` | `Mp L520C3` | — | — |
| `Route.changedExternalState` | `Mp L535C3` | — | — |
| `Route.dispose` | `Mp L562C3` | — | `a579C5` |
| [`RouteAware.didPopNext`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2518) | `M L2518C3` | — | — |
| `RouteAware.didPush` | `M L2522C3` | — | — |
| `RouteAware.didPop` | `M L2525C3` | — | — |
| `RouteAware.didPushNext` | `M L2528C3` | — | — |
| [`RouteBarrierDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2855) | `C L2855C3` | `N animation Animation<double>` · `n barrierColor Color?` · `n barrierLabel String?` · `N barrierDismissible bool` | — |
| [`RouteInformation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L50) | `C L50C3` | `nd location String?` · `n uri Uri?` · `n state Object?` | `a63C8` |
| [`RouteInformationParser.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1246) | `C L1246C3` | — | — |
| `RouteInformationParser.parseRouteInformation` | `M L1250C3` | `P routeInformation RouteInformation` | `t1266C5` |
| `RouteInformationParser.parseRouteInformationWithDependencies` | `M L1272C3` | `P routeInformation RouteInformation` · `P context BuildContext` | — |
| `RouteInformationParser.restoreRouteInformation` | `M L1289C3` | `P configuration T` | — |
| [`RouteInformationProvider.routerReportsNewRouteInformation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1470) | `M L1470C3` | `P routeInformation RouteInformation` · `n type RouteInformationReportingType =RouteInformationReportingType.none` | — |
| [`RouteObserver.debugObservingRoute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2436) | `Mt L2436C3` | `P route R` | `a2442C5` |
| `RouteObserver.subscribe` | `M L2449C3` | `P routeAware RouteAware` · `P route R` | — |
| `RouteObserver.unsubscribe` | `M L2461C3` | `P routeAware RouteAware` | — |
| `RouteObserver.didPop` | `M L2478C3` | `P route Route<dynamic>` · `P previousRoute Route<dynamic>?` | — |
| `RouteObserver.didPush` | `M L2499C3` | `P route Route<dynamic>` · `P previousRoute Route<dynamic>?` | — |
| [`Router.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L359) | <a id="args-router"></a> `C L359C3` | `n key Key? ↑∅` · `n routeInformationProvider RouteInformationProvider?` · `n routeInformationParser RouteInformationParser<T>?` · `N routerDelegate RouterDelegate<T>` · `n backButtonDispatcher BackButtonDispatcher?` · `n restorationScopeId String?` | `a374C8` |
| `Router.withConfig` | `F L379C3` | `n key Key?` · `N config RouterConfig<T>` · `n restorationScopeId String?` | — |
| `Router.of` | `Ms L466C3` | `P context BuildContext` | `a481C5 t!+483C9` |
| `Router.maybeOf` | `Ms L494C3` | `P context BuildContext` | — |
| `Router.navigate` | `Ms L512C3` | `P context BuildContext` · `P callback VoidCallback void Function() F003` | — |
| `Router.neglect` | `Ms L545C3` | `P context BuildContext` · `P callback VoidCallback void Function() F003` | — |
| `Router.createState` | `M L576C3` | — | — |
| [`RouterConfig.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L136) | `C L136C3` | `n routeInformationProvider RouteInformationProvider?` · `n routeInformationParser RouteInformationParser<T>?` · `N routerDelegate RouterDelegate<T>` · `n backButtonDispatcher BackButtonDispatcher?` | `a148C8` |
| [`RouterDelegate.setInitialRoutePath`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1341) | `M L1341C3` | `P configuration T` | — |
| `RouterDelegate.setRestoredRoutePath` | `M L1361C3` | `P configuration T` | — |
| `RouterDelegate.setNewRoutePath` | `Ma L1375C3` | `P configuration T` | — |
| `RouterDelegate.popRoute` | `Ma L1383C3` | — | — |
| `RouterDelegate.build` | `Ma L1429C3` | `P context BuildContext` | — |
| [`RouteSettings.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L672) | `C L672C3` | `n name String?` · `n arguments Object?` | — |
| `RouteSettings.toString` | `M L685C3` | — | — |
| [`RouteTransitionRecord.markForPush`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L942) | `Ma L942C3` | — | — |
| `RouteTransitionRecord.markForAdd` | `Ma L949C3` | — | — |
| `RouteTransitionRecord.markForPop` | `Ma L956C3` | `p result dynamic ?` | — |
| `RouteTransitionRecord.markForComplete` | `Ma L963C3` | `p result dynamic ?` | — |
| `RouteTransitionRecord.markForRemove` | `Md L970C3` | — | — |
| [`Row.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L5714) | <a id="args-row"></a> `C L5714C3` | `n key Key? ↑∅` · `n mainAxisAlignment MainAxisAlignment ↑=MainAxisAlignment.start` · `n mainAxisSize MainAxisSize ↑=MainAxisSize.max` · `n crossAxisAlignment CrossAxisAlignment ↑=CrossAxisAlignment.center` · `n textDirection TextDirection? ↑∅` · `n verticalDirection VerticalDirection ↑=VerticalDirection.down` · `n textBaseline TextBaseline? ↑∅` · `n spacing double ↑=0.0` · `n children List<Widget> ↑=list[]` | — |
| [`runApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1832) | `T L1832C1` | `P app Widget` | — |
| [`runWidget`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1902) | `T L1902C1` | `P app Widget` | — |

## widgets · S

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`SafeArea.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/safe_area.dart#L62) | <a id="args-safearea"></a> `C L62C3` | `n key Key? ↑∅` · `n left bool =true` · `n top bool =true` · `n right bool =true` · `n bottom bool =true` · `n minimum EdgeInsets =EdgeInsets.zero` · `n maintainBottomViewPadding bool =false` · `N child Widget` | — |
| `SafeArea.build` | `M L112C3` | `P context BuildContext` | `a114C5` |
| `SafeArea.debugFillProperties` | `M L139C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SatelliteWindow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1827) | `Cu L1827C3` | `n key Key? ↑∅` · `N controller SatelliteWindowController` · `N child Widget` | `t1839C7` |
| `SatelliteWindow.build` | `Mu L1855C3` | `P context BuildContext` | — |
| [`SatelliteWindowController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1155) | `Fu L1155C3` | `N parent BaseWindowController` · `N initialPositioner WindowPositioner` · `n initialAnchorRect Rect?` · `n size Size?` · `n constraints BoxConstraints?` · `n title String?` · `n delegate SatelliteWindowControllerDelegate?` | `t1196C7 a1200C7` |
| `SatelliteWindowController.shrinkWrap` | `Fu L1216C3` | `N parent BaseWindowController` · `N initialPositioner WindowPositioner` · `n initialAnchorRect Rect?` · `n resizable bool =false` · `n constraints BoxConstraints?` · `n title String?` · `n delegate SatelliteWindowControllerDelegate?` | `t1238C7` |
| `SatelliteWindowController.empty` | `Cpu L1254C3` | — | — |
| `SatelliteWindowController.setParent` | `Mau L1294C3` | `P parent BaseWindowController` | — |
| `SatelliteWindowController.setSize` | `Mau L1302C3` | `P size Size` | — |
| `SatelliteWindowController.setConstraints` | `Mau L1312C3` | `P constraints BoxConstraints` | — |
| `SatelliteWindowController.setTitle` | `Mau L1322C3` | `P title String` | — |
| `SatelliteWindowController.activate` | `Mau L1328C3` | — | — |
| [`SatelliteWindowControllerDelegate.onWindowCloseRequested`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1072) | `Mu L1072C3` | `P controller SatelliteWindowController` | `t1085C7` |
| `SatelliteWindowControllerDelegate.onWindowDestroyed` | `Mu L1091C3` | — | `t1101C7` |
| [`SatelliteWindowControllerWin32.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_win32.dart#L1240) | `Cu L1240C3` | `N owner WindowingOwnerWin32` · `N delegate SatelliteWindowControllerDelegate` · `N parent BaseWindowController` · `N initialPositioner WindowPositioner` · `N resizable bool` · `n initialAnchorRect Rect?` · `n size Size?` · `n constraints BoxConstraints?` · `n title String?` | `t1267C7 t1291C7` |
| `SatelliteWindowControllerWin32.setParent` | `Mu L1351C3` | `P parent BaseWindowController` | `a1355C5` |
| `SatelliteWindowControllerWin32.setSize` | `Mu L1371C3` | `P size Size` | — |
| `SatelliteWindowControllerWin32.setConstraints` | `Mu L1378C3` | `P constraints BoxConstraints` | — |
| `SatelliteWindowControllerWin32.setTitle` | `Mu L1386C3` | `P title String` | — |
| `SatelliteWindowControllerWin32.activate` | `Mu L1394C3` | — | — |
| `SatelliteWindowControllerWin32.destroy` | `Mu L1401C3` | — | — |
| [`ScaleTransition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L351) | <a id="args-scaletransition"></a> `C L351C3` | `n key Key? ↑∅` · `N scale Animation<double>` · `n alignment Alignment =Alignment.center` · `n filterQuality FilterQuality? ↑∅` · `n child Widget? ↑∅` | — |
| [`Scrollable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable.dart#L121) | <a id="args-scrollable"></a> `C L121C3` | `n key Key? ↑∅` · `n axisDirection AxisDirection =AxisDirection.down` · `n controller ScrollController?` · `n physics ScrollPhysics?` · `N viewportBuilder ViewportBuilder Widget Function(BuildContext, ViewportOffset) F262` · `n incrementCalculator ScrollIncrementCalculator double Function(ScrollIncrementDetails)? F154` · `n excludeFromSemantics bool =false` · `n semanticChildCount int?` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n restorationId String?` · `n scrollBehavior ScrollBehavior?` · `n clipBehavior Clip =Clip.hardEdge` · `n hitTestBehavior HitTestBehavior =HitTestBehavior.opaque` | `a136C8` |
| `Scrollable.createState` | `M L340C3` | — | — |
| `Scrollable.debugFillProperties` | `M L343C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `Scrollable.maybeOf` | `Ms L351C3` | `P context BuildContext` · `n axis Axis?` | — |
| `Scrollable.of` | `Ms L395C3` | `P context BuildContext` · `n axis Axis?` | `a426C5 t!+428C9` |
| `Scrollable.recommendDeferredLoadingForContext` | `Ms L454C3` | `P context BuildContext` · `n axis Axis?` | — |
| `Scrollable.ensureVisible` | `Ms L484C3` | `P context BuildContext` · `n alignment double =0.0` · `n duration Duration =Duration.zero` · `n curve Curve =Curves.ease` · `n alignmentPolicy ScrollPositionAlignmentPolicy =ScrollPositionAlignmentPolicy.explicit` | — |
| [`ScrollableDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable_helpers.dart#L37) | `C L37C3` | `N direction AxisDirection` · `n controller ScrollController?` · `n physics ScrollPhysics?` · `nd clipBehavior Clip?` · `n decorationClipBehavior Clip?` | — |
| `ScrollableDetails.vertical` | `C L52C3` | `n reverse bool =false` · `n controller ScrollController?` · `n physics ScrollPhysics?` · `n decorationClipBehavior Clip?` | — |
| `ScrollableDetails.horizontal` | `C L60C3` | `n reverse bool =false` · `n controller ScrollController?` · `n physics ScrollPhysics?` · `n decorationClipBehavior Clip?` | — |
| `ScrollableDetails.copyWith` | `M L98C3` | `n direction AxisDirection?` · `n controller ScrollController?` · `n physics ScrollPhysics?` · `n decorationClipBehavior Clip?` | — |
| `ScrollableDetails.toString` | `M L114C3` | — | — |
| `ScrollableDetails.==` | `M L134C3` | `P other Object` | — |
| [`ScrollableState.restoreState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable.dart#L638) | `Mp L638C3` | `P oldBucket RestorationBucket?` · `P initialRestore bool` | `a642C5` |
| `ScrollableState.saveOffset` | `Mp L648C3` | `P offset double` | `a651C5` |
| `ScrollableState.initState` | `Mp L658C3` | — | — |
| `ScrollableState.didChangeDependencies` | `Mp L667C3` | — | — |
| `ScrollableState.didUpdateWidget` | `Mp L702C3` | `P oldWidget Scrollable` | `a711C9 a712C9` |
| `ScrollableState.dispose` | `Mp L734C3` | — | — |
| `ScrollableState.setSemanticsActions` | `Mp L753C3` | `P actions Set<SemanticsAction>` | — |
| `ScrollableState.setCanDrag` | `Mp L775C3` | `P value bool` | — |
| `ScrollableState.setIgnorePointer` | `Mp L845C3` | `P value bool` | — |
| `ScrollableState.build` | `Mp L1013C3` | `P context BuildContext` | `a1016C5` |
| `ScrollableState.debugFillProperties` | `Mp L1099C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ScrollAction.isEnabled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable_helpers.dart#L411) | `M L411C3` | `P intent ScrollIntent` · `p context BuildContext?` | — |
| `ScrollAction.getDirectionalIncrement` | `Ms L450C3` | `P state ScrollableState` · `P intent ScrollIntent` | — |
| `ScrollAction.invoke` | `M L460C3` | `P intent ScrollIntent` · `p context BuildContext?` | `a462C5 a466C7 t!+468C11 a498C5` |
| [`ScrollActivity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L68) | `C L68C3` | `P _delegate ScrollActivityDelegate` | `a70C5` |
| `ScrollActivity.updateDelegate` | `M L79C3` | `P value ScrollActivityDelegate` | `a84C5` |
| `ScrollActivity.resetActivity` | `M L88C3` | — | — |
| `ScrollActivity.dispatchScrollStartNotification` | `M L98C3` | `P metrics ScrollMetrics` · `P context BuildContext?` | — |
| `ScrollActivity.dispatchScrollUpdateNotification` | `M L103C3` | `P metrics ScrollMetrics` · `P context BuildContext` · `P scrollDelta double` | — |
| `ScrollActivity.dispatchOverscrollNotification` | `M L116C3` | `P metrics ScrollMetrics` · `P context BuildContext` · `P overscroll double` | — |
| `ScrollActivity.dispatchScrollEndNotification` | `M L129C3` | `P metrics ScrollMetrics` · `P context BuildContext` | — |
| `ScrollActivity.applyNewDimensions` | `M L134C3` | — | — |
| `ScrollActivity.dispose` | `M L164C3` | — | `a167C5` |
| `ScrollActivity.toString` | `M L171C3` | — | — |
| [`ScrollActivityDelegate.setPixels`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L39) | `Ma L39C3` | `P pixels double` | — |
| `ScrollActivityDelegate.applyUserOffset` | `Ma L45C3` | `P delta double` | — |
| `ScrollActivityDelegate.goIdle` | `Ma L53C3` | — | — |
| `ScrollActivityDelegate.goBallistic` | `Ma L56C3` | `P velocity double` | — |
| [`ScrollAwareImageProvider.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_aware_image_provider.dart#L49) | `C L49C3` | `N context DisposableBuildContext<State<StatefulWidget>>` · `N imageProvider ImageProvider<T>` | — |
| `ScrollAwareImageProvider.resolveStreamForKey` | `M L69C3` | `P configuration ImageConfiguration` · `P stream ImageStream` · `P key T` · `P handleError ImageErrorListener void Function(Object, StackTrace?) F106` | — |
| `ScrollAwareImageProvider.loadBuffer` | `M L108C3` | `P key T` · `P decode DecoderBufferCallback Future<Codec> Function(ImmutableBuffer, {bool allowUpscaling, int? cacheHeight, int? cacheWidth}) F028` | — |
| `ScrollAwareImageProvider.loadImage` | `M L112C3` | `P key T` · `P decode ImageDecoderCallback Future<Codec> Function(ImmutableBuffer, {TargetImageSize Function(int, int)? getTargetSize}) F027` | — |
| `ScrollAwareImageProvider.obtainKey` | `M L116C3` | `P configuration ImageConfiguration` | — |
| `ScrollAwareImageProvider.==` | `M L119C3` | `P other Object` | — |
| [`ScrollbarPainter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L94) | `C L94C3` | `N color Color` · `N fadeoutOpacityAnimation Animation<double>` · `n trackColor Color =Color(0)` · `n trackBorderColor Color =Color(0)` · `n textDirection TextDirection?` · `n thickness double =_kScrollbarThickness→6.0` · `n padding EdgeInsetsGeometry =EdgeInsets.zero` · `n mainAxisMargin double =0.0` · `n crossAxisMargin double =0.0` · `n radius Radius?` · `n trackRadius Radius?` · `n shape OutlinedBorder?` · `n minLength double =_kMinThumbExtent→18.0` · `n minOverscrollLength double?` · `n scrollbarOrientation ScrollbarOrientation?` · `n ignorePointer bool =false` | `a112C8 a113C8 a114C8 a115C8 a116C8 a117C8` |
| `ScrollbarPainter.update` | `M L511C3` | `P metrics ScrollMetrics` · `P axisDirection AxisDirection` | — |
| `ScrollbarPainter.updateThickness` | `M L534C3` | `P nextThickness double` · `P nextRadius Radius` | — |
| `ScrollbarPainter.paint` | `M L644C3` | `P canvas Canvas` · `P size Size` | — |
| `ScrollbarPainter.getTrackToScroll` | `M L670C3` | `P thumbOffsetLocal double` | — |
| `ScrollbarPainter.getThumbScrollOffset` | `M L681C3` | — | `a683C5` |
| `ScrollbarPainter.hitTest` | `M L710C3` | `P position Offset?` | — |
| `ScrollbarPainter.hitTestInteractive` | `M L731C3` | `P position Offset` · `P kind PointerDeviceKind` · `n forHover bool =false` | — |
| `ScrollbarPainter.hitTestOnlyThumbInteractive` | `M L780C3` | `P position Offset` · `P kind PointerDeviceKind` | — |
| `ScrollbarPainter.shouldRepaint` | `M L813C3` | `P oldDelegate ScrollbarPainter` | — |
| `ScrollbarPainter.shouldRebuildSemantics` | `M L834C3` | `P oldDelegate CustomPainter` | — |
| `ScrollbarPainter.toString` | `M L840C3` | — | — |
| `ScrollbarPainter.dispose` | `M L843C3` | — | — |
| [`ScrollBehavior.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L74) | `C L74C3` | — | — |
| `ScrollBehavior.copyWith` | `M L77C3` | `n scrollbars bool?` · `n overscroll bool?` · `n dragDevices Set<PointerDeviceKind>?` · `n multitouchDragStrategy MultitouchDragStrategy?` · `n pointerAxisModifiers Set<LogicalKeyboardKey>?` · `n physics ScrollPhysics?` · `n platform TargetPlatform?` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior?` | — |
| `ScrollBehavior.getPlatform` | `M L108C3` | `P context BuildContext` | — |
| `ScrollBehavior.getMultitouchDragStrategy` | `M L122C3` | `P context BuildContext` | — |
| `ScrollBehavior.buildScrollbar` | `M L159C3` | `P context BuildContext` · `P child Widget` · `P details ScrollableDetails` | `a167C9` |
| `ScrollBehavior.buildOverscrollIndicator` | `M L176C3` | `P context BuildContext` · `P child Widget` · `P details ScrollableDetails` | — |
| `ScrollBehavior.velocityTrackerBuilder` | `M L197C3` | `P context BuildContext` | — |
| `ScrollBehavior.getScrollPhysics` | `M L238C3` | `P context BuildContext` | — |
| `ScrollBehavior.shouldNotify` | `M L259C3` | `P oldDelegate ScrollBehavior` | — |
| `ScrollBehavior.getKeyboardDismissBehavior` | `M L271C3` | `P context BuildContext` | — |
| `ScrollBehavior.toString` | `M L277C3` | — | — |
| [`ScrollConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_configuration.dart#L397) | <a id="args-scrollconfiguration"></a> `C L397C3` | `n key Key? ↑∅` · `N behavior ScrollBehavior` · `N child Widget` | — |
| `ScrollConfiguration.of` | `Ms L403C3` | `P context BuildContext` | — |
| `ScrollConfiguration.updateShouldNotify` | `M L413C3` | `P oldWidget ScrollConfiguration` | — |
| `ScrollConfiguration.debugFillProperties` | `M L419C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ScrollContext.setIgnorePointer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_context.dart#L59) | `Ma L59C3` | `P value bool` | — |
| `ScrollContext.setCanDrag` | `Ma L72C3` | `P value bool` | — |
| `ScrollContext.setSemanticsActions` | `Ma L75C3` | `P actions Set<SemanticsAction>` | — |
| `ScrollContext.saveOffset` | `Ma L78C3` | `P offset double` | — |
| [`ScrollController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L73) | `C L73C3` | `n initialScrollOffset double =0.0` · `n keepScrollOffset bool =true` · `n debugLabel String?` · `n onAttach ScrollControllerCallback void Function(ScrollPosition)? F038` · `n onDetach ScrollControllerCallback void Function(ScrollPosition)? F038` | — |
| `ScrollController.animateTo` | `M L181C3` | `P offset double` · `N duration Duration` · `N curve Curve` | `a220C5` |
| `ScrollController.jumpTo` | `M L227C3` | `P value double` | `a240C5` |
| `ScrollController.attach` | `M L246C3` | `P position ScrollPosition` | `a251C5` |
| `ScrollController.detach` | `M L257C3` | `P position ScrollPosition` | `a262C5` |
| `ScrollController.dispose` | `M L268C3` | — | — |
| `ScrollController.createScrollPosition` | `M L276C3` | `P physics ScrollPhysics` · `P context ScrollContext` · `P oldPosition ScrollPosition?` | — |
| `ScrollController.toString` | `M L317C3` | — | — |
| `ScrollController.debugFillDescription` | `M L324C3` | `P description List<String>` | — |
| [`ScrollDragController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L257) | `C L257C3` | `N delegate ScrollActivityDelegate` · `N details DragStartDetails` · `n onDragCanceled VoidCallback void Function()? F001` · `n carriedVelocity double?` · `n motionStartDistanceThreshold double?` | `a265C8 a274C5` |
| `ScrollDragController.updateDelegate` | `M L322C3` | `P value ScrollActivityDelegate` | `a327C5` |
| `ScrollDragController.update` | `M L395C3` | `P details DragUpdateDetails` | `a397C5` |
| `ScrollDragController.end` | `M L417C3` | `P details DragEndDetails` | `a419C5` |
| `ScrollDragController.cancel` | `M L443C3` | — | — |
| `ScrollDragController.dispose` | `M L448C3` | — | `a451C5` |
| `ScrollDragController.toString` | `M L464C3` | — | — |
| [`ScrollEndNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification.dart#L299) | `C L299C3` | `N metrics ScrollMetrics` · `N context BuildContext` · `n dragDetails DragEndDetails?` | — |
| `ScrollEndNotification.debugFillDescription` | `M L319C3` | `P description List<String>` | — |
| [`ScrollHoldController.cancel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_activity.dart#L206) | `Ma L206C3` | — | — |
| [`ScrollIncrementDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable_helpers.dart#L368) | `C L368C3` | `N type ScrollIncrementType` · `N metrics ScrollMetrics` | — |
| [`ScrollIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable_helpers.dart#L387) | `C L387C3` | `N direction AxisDirection` · `n type ScrollIncrementType =ScrollIncrementType.line` | — |
| [`ScrollMetrics.copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_metrics.dart#L51) | `M L51C3` | `n minScrollExtent double?` · `n maxScrollExtent double?` · `n pixels double?` · `n viewportDimension double?` · `n axisDirection AxisDirection?` · `n devicePixelRatio double?` | — |
| [`ScrollMetricsNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L1159) | `C L1159C3` | `N metrics ScrollMetrics` · `N context BuildContext` | — |
| `ScrollMetricsNotification.asScrollUpdate` | `M L1172C3` | — | — |
| `ScrollMetricsNotification.debugFillDescription` | `M L1179C3` | `P description List<String>` | — |
| [`ScrollNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification.dart#L130) | `C L130C3` | `N metrics ScrollMetrics` · `N context BuildContext?` | — |
| `ScrollNotification.debugFillDescription` | `M L143C3` | `P description List<String>` | — |
| [`ScrollNotificationObserver.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification_observer.dart#L88) | <a id="args-scrollnotificationobserver"></a> `C L88C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `ScrollNotificationObserver.maybeOf` | `Ms L94C3` | `P context BuildContext` | — |
| `ScrollNotificationObserver.of` | `Ms L112C3` | `P context BuildContext` | `a126C5 t!+128C9` |
| `ScrollNotificationObserver.createState` | `M L144C3` | — | — |
| [`ScrollNotificationObserverState.addListener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification_observer.dart#L171) | `M L171C3` | `P listener ScrollNotificationCallback void Function(ScrollNotification) F175` | `a174C5` |
| `ScrollNotificationObserverState.removeListener` | `M L178C3` | `P listener ScrollNotificationCallback void Function(ScrollNotification) F175` | `a180C5` |
| `ScrollNotificationObserverState.build` | `Mp L221C3` | `P context BuildContext` | — |
| `ScrollNotificationObserverState.dispose` | `Mp L245C3` | — | `a248C5` |
| [`ScrollPhysics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_physics.dart#L89) | `C L89C3` | `n parent ScrollPhysics?` | — |
| `ScrollPhysics.alwaysScrollable` | `F L92C3` | `n parent ScrollPhysics? →∅` | — |
| `ScrollPhysics.bouncing` | `F L96C3` | `n parent ScrollPhysics? →∅` · `n decelerationRate ScrollDecelerationRate →=ScrollDecelerationRate.normal` | — |
| `ScrollPhysics.clamping` | `F L104C3` | `n parent ScrollPhysics? →∅` | — |
| `ScrollPhysics.neverScrollable` | `F L107C3` | `n parent ScrollPhysics? →∅` | — |
| `ScrollPhysics.rangeMaintaining` | `F L111C3` | `n parent ScrollPhysics? →∅` | — |
| `ScrollPhysics.buildParent` | `Mp L132C3` | `P ancestor ScrollPhysics?` | — |
| `ScrollPhysics.applyTo` | `M L152C3` | `P ancestor ScrollPhysics?` | — |
| `ScrollPhysics.applyPhysicsToUserOffset` | `M L213C3` | `P position ScrollMetrics` · `P offset double` | — |
| `ScrollPhysics.shouldAcceptUserOffset` | `M L231C3` | `P position ScrollMetrics` | — |
| `ScrollPhysics.recommendDeferredLoading` | `M L252C3` | `P velocity double` · `P metrics ScrollMetrics` · `P context BuildContext` | — |
| `ScrollPhysics.applyBoundaryConditions` | `M L297C3` | `P position ScrollMetrics` · `P value double` | — |
| `ScrollPhysics.adjustPositionForNewDimensions` | `M L335C3` | `N oldPosition ScrollMetrics` · `N newPosition ScrollMetrics` · `N isScrolling bool` · `N velocity double` | — |
| `ScrollPhysics.createBallisticSimulation` | `M L396C3` | `P position ScrollMetrics` · `P velocity double` | — |
| `ScrollPhysics.toleranceFor` | `M L461C3` | `P metrics ScrollMetrics` | — |
| `ScrollPhysics.carriedMomentum` | `M L497C3` | `P existingVelocity double` | — |
| `ScrollPhysics.shouldUpdate` | `M L535C3` | `P old ScrollPhysics` | — |
| `ScrollPhysics.toString` | `M L571C3` | — | — |
| [`ScrollPosition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L190) | `C L190C3` | `N physics ScrollPhysics` · `N context ScrollContext` · `n keepScrollOffset bool =true` · `n oldPosition ScrollPosition?` · `n debugLabel String?` | — |
| `ScrollPosition.absorb` | `Mp L293C3` | `P other ScrollPosition` | `a323C5 a324C5 a336C5 a337C5` |
| `ScrollPosition.setPixels` | `M L350C3` | `P newPixels double` | `a367C5 a368C5 a374C7 t!+377C11` |
| `ScrollPosition.correctPixels` | `M L403C3` | `P value double` | — |
| `ScrollPosition.correctBy` | `M L442C3` | `P correction double` | `a459C5` |
| `ScrollPosition.forcePixels` | `Mp L467C3` | `P value double` | `a491C5` |
| `ScrollPosition.saveScrollOffset` | `Mp L500C3` | — | — |
| `ScrollPosition.restoreScrollOffset` | `Mp L518C3` | — | — |
| `ScrollPosition.restoreOffset` | `M L545C3` | `P offset double` · `n initialRestore bool =false` | — |
| `ScrollPosition.saveOffset` | `Mp L566C3` | — | `a575C5` |
| `ScrollPosition.applyBoundaryConditions` | `Mp L579C3` | `P value double` | `a591C5 t!+594C9` |
| `ScrollPosition.applyViewportDimension` | `M L612C3` | `P viewportDimension double` | — |
| `ScrollPosition.applyContentDimensions` | `M L641C3` | `P minScrollExtent double` · `P maxScrollExtent double` | `a643C5 a648C7 a660C5 a665C5` |
| `ScrollPosition.correctForNewDimensions` | `Mp L684C3` | `P oldPosition ScrollMetrics` · `P newPosition ScrollMetrics` | — |
| `ScrollPosition.applyNewDimensions` | `Mp L712C3` | — | `a734C5 a735C5` |
| `ScrollPosition.ensureVisible` | `M L799C3` | `P object RenderObject` · `n alignment double =0.0` · `n duration Duration =Duration.zero` · `n curve Curve =Curves.ease` · `n alignmentPolicy ScrollPositionAlignmentPolicy =ScrollPositionAlignmentPolicy.explicit` · `n targetRenderObject RenderObject?` | `a821C5` |
| `ScrollPosition.animateTo` | `Ma L898C3` | `P to double` · `N duration Duration` · `N curve Curve` | — |
| `ScrollPosition.jumpTo` | `Ma L928C3` | `P value double` | — |
| `ScrollPosition.pointerScroll` | `Ma L940C3` | `P delta double` | — |
| `ScrollPosition.moveTo` | `M L954C3` | `P to double` · `n duration Duration?` · `n curve Curve?` · `n clamp bool? =true` | `a963C5` |
| `ScrollPosition.jumpToWithoutSettling` | `Mad L975C3` | `P value double` | — |
| `ScrollPosition.hold` | `Ma L983C3` | `P holdCancelCallback VoidCallback void Function() F003` | — |
| `ScrollPosition.drag` | `Ma L986C3` | `P details DragStartDetails` · `P dragCancelCallback VoidCallback void Function() F003` | — |
| `ScrollPosition.beginActivity` | `M L1005C3` | `P newActivity ScrollActivity?` | — |
| `ScrollPosition.didStartScroll` | `M L1041C3` | — | — |
| `ScrollPosition.didUpdateScrollPositionBy` | `M L1046C3` | `P delta double` | — |
| `ScrollPosition.didEndScroll` | `M L1051C3` | — | — |
| `ScrollPosition.didOverscrollBy` | `M L1062C3` | `P value double` | `a1066C5` |
| `ScrollPosition.didUpdateScrollDirection` | `M L1070C3` | `P direction ScrollDirection` | — |
| `ScrollPosition.didUpdateScrollMetrics` | `M L1081C3` | — | `a1083C5 a1084C5` |
| `ScrollPosition.recommendDeferredLoading` | `M L1094C3` | `P context BuildContext` | `a1105C5` |
| `ScrollPosition.dispose` | `M L1113C3` | — | — |
| `ScrollPosition.notifyListeners` | `M L1121C3` | — | — |
| `ScrollPosition.debugFillDescription` | `M L1127C3` | `P description List<String>` | — |
| [`ScrollPositionWithSingleContext.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position_with_single_context.dart#L47) | `C L47C3` | `N physics ScrollPhysics` · `N context ScrollContext` · `n initialPixels double? =0.0` · `n keepScrollOffset bool ↑=true` · `n oldPosition ScrollPosition? ↑∅` · `n debugLabel String? ↑∅` | `a74C5` |
| `ScrollPositionWithSingleContext.setPixels` | `M L84C3` | `P newPixels double` | `a86C5` |
| `ScrollPositionWithSingleContext.absorb` | `M L90C3` | `P other ScrollPosition` | `a99C5` |
| `ScrollPositionWithSingleContext.applyNewDimensions` | `M L107C3` | — | — |
| `ScrollPositionWithSingleContext.beginActivity` | `M L113C3` | `P newActivity ScrollActivity?` | `a119C5` |
| `ScrollPositionWithSingleContext.applyUserOffset` | `M L128C3` | `P delta double` | — |
| `ScrollPositionWithSingleContext.goIdle` | `M L134C3` | — | — |
| `ScrollPositionWithSingleContext.goBallistic` | `M L139C3` | `P velocity double` | `a150C5` |
| `ScrollPositionWithSingleContext.updateUserScrollDirection` | `Mpt L163C3` | `P value ScrollDirection` | — |
| `ScrollPositionWithSingleContext.animateTo` | `M L176C3` | `P to double` · `N duration Duration` · `N curve Curve` | — |
| `ScrollPositionWithSingleContext.jumpTo` | `M L196C3` | `P value double` | — |
| `ScrollPositionWithSingleContext.pointerScroll` | `M L209C3` | `P delta double` | — |
| `ScrollPositionWithSingleContext.jumpToWithoutSettling` | `Md L239C3` | `P value double` | — |
| `ScrollPositionWithSingleContext.hold` | `M L252C3` | `P holdCancelCallback VoidCallback void Function() F003` | — |
| `ScrollPositionWithSingleContext.drag` | `M L263C3` | `P details DragStartDetails` · `P dragCancelCallback VoidCallback void Function() F003` | `a273C5` |
| `ScrollPositionWithSingleContext.dispose` | `M L278C3` | — | — |
| `ScrollPositionWithSingleContext.debugFillDescription` | `M L285C3` | `P description List<String>` | — |
| [`ScrollStartNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification.dart#L157) | `C L157C3` | `N metrics ScrollMetrics` · `N context BuildContext?` · `n dragDetails DragStartDetails?` | — |
| `ScrollStartNotification.debugFillDescription` | `M L166C3` | `P description List<String>` | — |
| [`ScrollToDocumentBoundaryIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L266) | `C L266C3` | `N forward bool` | — |
| [`ScrollUpdateNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification.dart#L184) | `C L184C3` | `N metrics ScrollMetrics` · `N context BuildContext` · `n dragDetails DragUpdateDetails?` · `n scrollDelta double?` · `n depth int?` | — |
| `ScrollUpdateNotification.debugFillDescription` | `M L207C3` | `P description List<String>` | — |
| [`ScrollView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L96) | `C L96C3` | `n key Key? ↑∅` · `n scrollDirection Axis =Axis.vertical` · `n reverse bool =false` · `n controller ScrollController?` · `n primary bool?` · `n physics ScrollPhysics?` · `n scrollBehavior ScrollBehavior?` · `n shrinkWrap bool =false` · `n center Key?` · `n anchor double =0.0` · `nd cacheExtent double?` · `n scrollCacheExtent ScrollCacheExtent?` · `n semanticChildCount int?` · `n paintOrder SliverPaintOrder =SliverPaintOrder.firstIsTop` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior?` · `n restorationId String?` · `n clipBehavior Clip =Clip.hardEdge` · `n hitTestBehavior HitTestBehavior =HitTestBehavior.opaque` | `a131C8 a137C8 a138C8 a139C8` |
| `ScrollView.getDirection` | `Mp L427C3` | `P context BuildContext` | — |
| `ScrollView.buildSlivers` | `Map L443C3` | `P context BuildContext` | — |
| `ScrollView.buildViewport` | `Mp L452C3` | `P context BuildContext` · `P offset ViewportOffset` · `P axisDirection AxisDirection` · `P slivers List<Widget>` | `a472C5` |
| `ScrollView.build` | `M L512C3` | `P context BuildContext` | — |
| `ScrollView.debugFillProperties` | `M L568C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SelectableRegion.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L241) | <a id="args-selectableregion"></a> `C L241C3` | `n key Key? ↑∅` · `n contextMenuBuilder SelectableRegionContextMenuBuilder Widget Function(BuildContext, SelectableRegionState)? F141` · `n focusNode FocusNode?` · `n magnifierConfiguration TextMagnifierConfiguration =TextMagnifierConfiguration.disabled` · `n onSelectionChanged ValueChanged void Function(SelectedContent?)? F176` · `N selectionControls TextSelectionControls` · `N child Widget` | — |
| `SelectableRegion.getSelectableButtonItems` | `Ms L285C3` | `N selectionGeometry SelectionGeometry` · `N onCopy VoidCallback void Function() F003` · `N onSelectAll VoidCallback void Function() F003` · `N onShare VoidCallback void Function()? F001` | — |
| `SelectableRegion.createState` | `M L344C3` | — | — |
| [`SelectableRegionSelectionStatusScope.maybeOf`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3538) | <a id="args-selectableregionselectionstatusscope"></a> `Ms L3538C3` | `P context BuildContext` | — |
| `SelectableRegionSelectionStatusScope.updateShouldNotify` | `M L3551C3` | `P oldWidget SelectableRegionSelectionStatusScope` | — |
| [`SelectableRegionState.initState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L455) | `Mp L455C3` | — | — |
| `SelectableRegionState.didChangeDependencies` | `Mp L480C3` | — | — |
| `SelectableRegionState.didUpdateWidget` | `Mp L507C3` | `P oldWidget SelectableRegion` | — |
| `SelectableRegionState.clearSelection` | `M L1578C3` | — | — |
| `SelectableRegionState.hideToolbar` | `M L1838C3` | `p hideHandles bool =true` | — |
| `SelectableRegionState.selectAll` | `M L1854C3` | `p cause SelectionChangedCause?` | — |
| `SelectableRegionState.copySelection` | `Md L1867C3` | `P cause SelectionChangedCause` | — |
| `SelectableRegionState.bringIntoView` | `Md L1886C3` | `P position TextPosition` | — |
| `SelectableRegionState.cutSelection` | `Md L1895C3` | `P cause SelectionChangedCause` | `a1901C5` |
| `SelectableRegionState.userUpdateTextEditingValue` | `Md L1904C3` | `P value TextEditingValue` · `P cause SelectionChangedCause` | — |
| `SelectableRegionState.pasteText` | `Md L1913C3` | `P cause SelectionChangedCause` | `a1919C5` |
| `SelectableRegionState.add` | `M L1924C3` | `P selectable Selectable` | `a1926C5` |
| `SelectableRegionState.remove` | `M L1932C3` | `P selectable Selectable` | `a1934C5` |
| `SelectableRegionState.dispose` | `Mp L1940C3` | — | — |
| `SelectableRegionState.build` | `Mp L1961C3` | `P context BuildContext` | `a1964C5` |
| [`SelectAllTextIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L272) | `C L272C3` | `P cause SelectionChangedCause` | — |
| [`SelectIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1571) | `C L1571C3` | — | — |
| [`SelectionContainer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selection_container.dart#L45) | <a id="args-selectioncontainer"></a> `C L45C3` | `n key Key? ↑∅` · `n registrar SelectionRegistrar?` · `N delegate SelectionContainerDelegate` · `N child Widget` | — |
| `SelectionContainer.disabled` | `C L56C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `SelectionContainer.maybeOf` | `Ms L87C3` | `P context BuildContext` | — |
| `SelectionContainer.createState` | `M L100C3` | — | — |
| [`SelectionContainerDelegate.getTransformFrom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selection_container.dart#L275) | `M L275C3` | `P child Selectable` | `a283C5` |
| `SelectionContainerDelegate.getTransformTo` | `M L290C3` | `P ancestor RenderObject?` | `a302C5` |
| [`SelectionListener.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3588) | <a id="args-selectionlistener"></a> `C L3588C3` | `n key Key? ↑∅` · `N selectionNotifier SelectionListenerNotifier` · `N child Widget` | — |
| `SelectionListener.createState` | `M L3599C3` | — | — |
| [`SelectionListenerNotifier.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3718) | `M L3718C3` | — | — |
| `SelectionListenerNotifier.addListener` | `M L3724C3` | `P listener VoidCallback void Function() F003` | — |
| [`SelectionOverlay.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L1091) | `C L1091C3` | `N context BuildContext` · `n debugRequiredFor Widget?` · `N startHandleType TextSelectionHandleType` · `N lineHeightAtStart double` · `n startHandlesVisible ValueListenable<bool>?` · `n onStartHandleDragStart ValueChanged void Function(DragStartDetails)? F050` · `n onStartHandleDragUpdate ValueChanged void Function(DragUpdateDetails)? F020` · `n onStartHandleDragEnd ValueChanged void Function(DragEndDetails)? F060` · `N endHandleType TextSelectionHandleType` · `N lineHeightAtEnd double` · `n endHandlesVisible ValueListenable<bool>?` · `n onEndHandleDragStart ValueChanged void Function(DragStartDetails)? F050` · `n onEndHandleDragUpdate ValueChanged void Function(DragUpdateDetails)? F020` · `n onEndHandleDragEnd ValueChanged void Function(DragEndDetails)? F060` · `n toolbarVisible ValueListenable<bool>?` · `N selectionEndpoints List<TextSelectionPoint>` · `N selectionControls TextSelectionControls?` · `Nd selectionDelegate TextSelectionDelegate?` · `N clipboardStatus ClipboardStatusNotifier?` · `N startHandleLayerLink LayerLink` · `N endHandleLayerLink LayerLink` · `N toolbarLayerLink LayerLink` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n onSelectionHandleTapped VoidCallback void Function()? F001` · `nd toolbarLocation Offset?` · `n magnifierConfiguration TextMagnifierConfiguration =TextMagnifierConfiguration.disabled` | `a1129C8 a1130C5` |
| `SelectionOverlay.showMagnifier` | `M L1178C3` | `P initialMagnifierInfo MagnifierInfo` | — |
| `SelectionOverlay.hideMagnifier` | `M L1220C3` | — | — |
| `SelectionOverlay.showHandles` | `M L1616C3` | — | — |
| `SelectionOverlay.hideHandles` | `M L1650C3` | — | — |
| `SelectionOverlay.showToolbar` | `M L1663C3` | `n context BuildContext?` · `n contextMenuBuilder WidgetBuilder Widget Function(BuildContext)? F013` | — |
| `SelectionOverlay.showSpellCheckSuggestionsToolbar` | `M L1698C3` | `n context BuildContext?` · `N builder WidgetBuilder Widget Function(BuildContext) F005` | — |
| `SelectionOverlay.markNeedsBuild` | `M L1720C3` | — | — |
| `SelectionOverlay.hide` | `M L1757C3` | — | — |
| `SelectionOverlay.hideToolbar` | `M L1770C3` | — | — |
| `SelectionOverlay.dispose` | `M L1786C3` | — | `a1790C5` |
| `SelectionOverlay.updateMagnifier` | `M L1907C3` | `P magnifierInfo MagnifierInfo` | — |
| [`SelectionRegistrarScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selection_container.dart#L248) | <a id="args-selectionregistrarscope"></a> `C L248C3` | `n key Key? ↑∅` · `N registrar SelectionRegistrar` · `N child Widget` | — |
| `SelectionRegistrarScope.updateShouldNotify` | `M L262C3` | `P oldWidget SelectionRegistrarScope` | — |
| [`Semantics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7810) | <a id="args-semantics"></a> `C L7810C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` · `n container bool =false` · `n explicitChildNodes bool =false` · `n excludeSemantics bool =false` · `n blockUserActions bool =false` · `n enabled bool? ↑∅` · `n checked bool? ↑∅` · `n mixed bool? ↑∅` · `n selected bool? ↑∅` · `n toggled bool? ↑∅` · `n button bool? ↑∅` · `n slider bool? ↑∅` · `n keyboardKey bool? ↑∅` · `n link bool? ↑∅` · `n linkUrl Uri? ↑∅` · `n header bool? ↑∅` · `n headingLevel int? ↑∅` · `n textField bool? ↑∅` · `n readOnly bool? ↑∅` · `n focusable bool? ↑∅` · `n focused bool? ↑∅` · `n accessibilityFocusBlockType AccessibilityFocusBlockType? ↑∅` · `n inMutuallyExclusiveGroup bool? ↑∅` · `n obscured bool? ↑∅` · `n multiline bool? ↑∅` · `n scopesRoute bool? ↑∅` · `n namesRoute bool? ↑∅` · `n hidden bool? ↑∅` · `n image bool? ↑∅` · `n liveRegion bool? ↑∅` · `n expanded bool? ↑∅` · `n isRequired bool? ↑∅` · `n maxValueLength int? ↑∅` · `n currentValueLength int? ↑∅` · `n identifier String? ↑∅` · `n traversalParentIdentifier Object? ↑∅` · `n traversalChildIdentifier Object? ↑∅` · `n label String? ↑∅` · `n attributedLabel AttributedString? ↑∅` · `n value String? ↑∅` · `n attributedValue AttributedString? ↑∅` · `n increasedValue String? ↑∅` · `n attributedIncreasedValue AttributedString? ↑∅` · `n decreasedValue String? ↑∅` · `n attributedDecreasedValue AttributedString? ↑∅` · `n hint String? ↑∅` · `n attributedHint AttributedString? ↑∅` · `n tooltip String? ↑∅` · `n onTapHint String? ↑∅` · `n onLongPressHint String? ↑∅` · `n textDirection TextDirection? ↑∅` · `n sortKey SemanticsSortKey? ↑∅` · `n tagForChildren SemanticsTag? ↑∅` · `n onTap VoidCallback void Function()? F001 ↑∅` · `n onLongPress VoidCallback void Function()? F001 ↑∅` · `n onScrollLeft VoidCallback void Function()? F001 ↑∅` · `n onScrollRight VoidCallback void Function()? F001 ↑∅` · `n onScrollUp VoidCallback void Function()? F001 ↑∅` · `n onScrollDown VoidCallback void Function()? F001 ↑∅` · `n onIncrease VoidCallback void Function()? F001 ↑∅` · `n onDecrease VoidCallback void Function()? F001 ↑∅` · `n onCopy VoidCallback void Function()? F001 ↑∅` · `n onCut VoidCallback void Function()? F001 ↑∅` · `n onPaste VoidCallback void Function()? F001 ↑∅` · `n onDismiss VoidCallback void Function()? F001 ↑∅` · `n onMoveCursorForwardByCharacter MoveCursorHandler void Function(bool)? F002 ↑∅` · `n onMoveCursorBackwardByCharacter MoveCursorHandler void Function(bool)? F002 ↑∅` · `n onSetSelection SetSelectionHandler void Function(TextSelection)? F078 ↑∅` · `n onSetText SetTextHandler void Function(String)? F006 ↑∅` · `n onDidGainAccessibilityFocus VoidCallback void Function()? F001 ↑∅` · `n onDidLoseAccessibilityFocus VoidCallback void Function()? F001 ↑∅` · `n onFocus VoidCallback void Function()? F001 ↑∅` · `n onExpand VoidCallback void Function()? F001 ↑∅` · `n onCollapse VoidCallback void Function()? F001 ↑∅` · `n customSemanticsActions Map<CustomSemanticsAction, void Function()>? ↑∅` · `n role SemanticsRole? ↑∅` · `n controlsNodes Set<String>? ↑∅` · `n validationResult SemanticsValidationResult =SemanticsValidationResult.none` · `n hitTestBehavior SemanticsHitTestBehavior? ↑∅` · `n inputType SemanticsInputType? ↑∅` · `n localeForSubtree Locale? ↑∅` · `n minValue String? ↑∅` · `n maxValue String? ↑∅` | — |
| `Semantics.fromProperties` | `C L7903C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` · `n container bool =false` · `n explicitChildNodes bool =false` · `n excludeSemantics bool =false` · `n blockUserActions bool =false` · `n localeForSubtree Locale? ↑∅` · `N properties SemanticsProperties` | — |
| `Semantics.createRenderObject` | `M L7915C3` | `P context BuildContext` | — |
| `Semantics.updateRenderObject` | `M L7928C3` | `P context BuildContext` · `P renderObject RenderSemanticsAnnotations` | — |
| `Semantics.debugFillProperties` | `M L7940C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SemanticsDebugger.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/semantics_debugger.dart#L23) | <a id="args-semanticsdebugger"></a> `C L23C3` | `n key Key? ↑∅` · `N child Widget` · `n labelStyle TextStyle =TextStyle(color Color(4278190080), fontSize 10.0, height 0.8)` | — |
| `SemanticsDebugger.createState` | `M L40C3` | — | — |
| [`SemanticsGestureDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1667) | `C L1667C3` | — | — |
| `SemanticsGestureDelegate.assignSemantics` | `Ma L1670C3` | `P renderObject RenderSemanticsGestureHandler` | — |
| `SemanticsGestureDelegate.toString` | `M L1677C3` | — | — |
| [`SensitiveContent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sensitive_content.dart#L338) | <a id="args-sensitivecontent"></a> `C L338C3` | `n key Key? ↑∅` · `N sensitivity ContentSensitivity` · `N child Widget` | — |
| `SensitiveContent.createState` | `M L354C3` | — | — |
| [`SensitiveContentHost.register`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sensitive_content.dart#L144) | `Ms L144C3` | `P desiredSensitivity ContentSensitivity` | — |
| `SensitiveContentHost.unregister` | `Ms L225C3` | `P widgetSensitivity ContentSensitivity` | — |
| [`ShaderMask.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L434) | <a id="args-shadermask"></a> `C L434C3` | `n key Key? ↑∅` · `N shaderCallback ShaderCallback Shader Function(Rect) F087` · `n blendMode BlendMode =BlendMode.modulate` · `n child Widget? ↑∅` | — |
| `ShaderMask.createRenderObject` | `M L458C3` | `P context BuildContext` | — |
| `ShaderMask.updateRenderObject` | `M L463C3` | `P context BuildContext` · `P renderObject RenderShaderMask` | — |
| [`SharedAppData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shared_app_data.dart#L73) | <a id="args-sharedappdata"></a> `C L73C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `SharedAppData.createState` | `M L86C3` | — | — |
| `SharedAppData.getValue` | `Ms L89C3` | `P context BuildContext` · `P key K` · `P init SharedAppDataInitCallback V Function() F238` | `a113C5` |
| `SharedAppData.setValue` | `Ms L117C3` | `P context BuildContext` · `P key K` · `P value V` | `a134C5` |
| [`ShortcutActivator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L189) | `C L189C3` | — | — |
| `ShortcutActivator.accepts` | `Ma L217C3` | `P event KeyEvent` · `P state HardwareKeyboard` | — |
| `ShortcutActivator.isActivatedBy` | `Msd L241C3` | `P activator ShortcutActivator` · `P event KeyEvent` | — |
| `ShortcutActivator.debugDescribeKeys` | `Ma L251C3` | — | — |
| [`ShortcutManager.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L825) | `C L825C3` | `n shortcuts Map<ShortcutActivator, Intent> =map[]` · `n modal bool =false` | — |
| `ShortcutManager.handleKeypress` | `Mp L902C3` | `P context BuildContext` · `P event KeyEvent` | — |
| `ShortcutManager.debugFillProperties` | `M L936C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ShortcutMapProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L381) | `C L381C3` | `P name String` · `P value Map<ShortcutActivator, Intent>` · `n showName bool ↑=true` · `n defaultValue Object ↑=kNoDefaultValue` · `n level DiagnosticLevel ↑=DiagnosticLevel.info` · `n description String? ↑∅` | — |
| `ShortcutMapProperty.valueToString` | `M L395C3` | `n parentConfiguration TextTreeConfiguration?` | — |
| [`ShortcutRegistrar.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L1500) | <a id="args-shortcutregistrar"></a> `C L1500C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `ShortcutRegistrar.createState` | `M L1510C3` | — | — |
| [`ShortcutRegistry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L1284) | `C L1284C3` | — | — |
| `ShortcutRegistry.dispose` | `M L1294C3` | — | — |
| `ShortcutRegistry.addAll` | `M L1318C3` | `P value Map<ShortcutActivator, Intent>` | `a1340C5 a1341C5 a1344C5` |
| `ShortcutRegistry.of` | `Ms L1366C3` | `P context BuildContext` | `a1383C5 t!+1385C9` |
| `ShortcutRegistry.maybeOf` | `Ms L1400C3` | `P context BuildContext` | — |
| [`ShortcutRegistryEntry.replaceAll`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L1246) | `M L1246C3` | `P value Map<ShortcutActivator, Intent>` | — |
| `ShortcutRegistryEntry.dispose` | `M L1263C3` | — | — |
| [`Shortcuts.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L1001) | <a id="args-shortcuts"></a> `C L1001C3` | `n key Key? ↑∅` · `N shortcuts Map<ShortcutActivator, Intent>` · `N child Widget` · `n debugLabel String?` · `n includeSemantics bool =true` | — |
| `Shortcuts.manager` | `C L1020C3` | `n key Key? ↑∅` · `N manager ShortcutManager` · `N child Widget` · `n debugLabel String?` · `n includeSemantics bool =true` | — |
| `Shortcuts.createState` | `M L1072C3` | — | — |
| `Shortcuts.debugFillProperties` | `M L1075C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ShortcutSerialization.character`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_menu_bar.dart#L46) | `C L46C3` | `P character String` · `n alt bool =false` · `n control bool =false` · `n meta bool =false` | `a54C8` |
| `ShortcutSerialization.modifier` | `C L69C3` | `P trigger LogicalKeyboardKey` · `n alt bool =false` · `n control bool =false` · `n meta bool =false` · `n shift bool =false` | `a79C8` |
| `ShortcutSerialization.toChannelRepresentation` | `M L157C3` | — | — |
| [`showGeneralDialog`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2701) | `T L2701C1` | `N context BuildContext` · `N pageBuilder RoutePageBuilder Widget Function(BuildContext, Animation<double>, Animation<double>) F090` · `n barrierDismissible bool =false` · `n barrierLabel String?` · `n barrierColor Color =Color(2147483648)` · `n transitionDuration Duration =Duration(milliseconds 200)` · `n transitionBuilder RouteTransitionsBuilder Widget Function(BuildContext, Animation<double>, Animation<double>, Widget)? F091` · `n barrierBuilder RouteBarrierBuilder Widget Function(BuildContext, RouteBarrierDetails, Widget)? F139` · `n useRootNavigator bool =true` · `n fullscreenDialog bool =false` · `n routeSettings RouteSettings?` · `n anchorPoint Offset?` · `n requestFocus bool?` | `a+2800C3` |
| [`showRawDialog`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dialog.dart#L18) | `T L18C1` | `N context BuildContext` · `N builder WidgetBuilder Widget Function(BuildContext) F005` · `n routeBuilder RawDialogRouteBuilder Route<T> Function(BuildContext, Widget Function(BuildContext))? F225` · `n useRootNavigator bool =true` · `n routeSettings RouteSettings?` · `n fullscreenDialog bool =false` | `a+66C3` |
| [`ShrinkWrappingViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/viewport.dart#L385) | <a id="args-shrinkwrappingviewport"></a> `C L385C3` | `n key Key? ↑∅` · `n axisDirection AxisDirection =AxisDirection.down` · `n crossAxisDirection AxisDirection?` · `N offset ViewportOffset` · `n paintOrder SliverPaintOrder =SliverPaintOrder.firstIsTop` · `n clipBehavior Clip =Clip.hardEdge` · `nd cacheExtent double?` · `nd cacheExtentStyle CacheExtentStyle =CacheExtentStyle.pixel` · `n scrollCacheExtent ScrollCacheExtent?` · `n slivers List<Widget> =list[]` | — |
| `ShrinkWrappingViewport.createRenderObject` | `M L485C3` | `P context BuildContext` | — |
| `ShrinkWrappingViewport.updateRenderObject` | `M L498C3` | `P context BuildContext` · `P renderObject RenderShrinkWrappingViewport` | — |
| `ShrinkWrappingViewport.debugFillProperties` | `M L510C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SingleActivator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L434) | `C L434C3` | `P trigger LogicalKeyboardKey` · `n control bool =false` · `n shift bool =false` · `n alt bool =false` · `n meta bool =false` · `n numLock LockState =LockState.ignored` · `n includeRepeats bool =true` | `a466C8` |
| `SingleActivator.accepts` | `M L575C3` | `P event KeyEvent` · `P state HardwareKeyboard` | — |
| `SingleActivator.serializeForMenu` | `M L583C3` | — | — |
| `SingleActivator.debugDescribeKeys` | `M L594C3` | — | `a601C5` |
| `SingleActivator.debugFillProperties` | `M L615C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SingleChildRenderObjectElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L7117) | `C L7117C3` | `P widget SingleChildRenderObjectWidget` | — |
| `SingleChildRenderObjectElement.visitChildren` | `M L7122C3` | `P visitor ElementVisitor void Function(Element) F015` | — |
| `SingleChildRenderObjectElement.forgetChild` | `M L7129C3` | `P child Element` | `a7131C5` |
| `SingleChildRenderObjectElement.mount` | `M L7136C3` | `P parent Element?` · `P newSlot Object?` | — |
| `SingleChildRenderObjectElement.update` | `M L7142C3` | `P newWidget SingleChildRenderObjectWidget` | `a7145C5` |
| `SingleChildRenderObjectElement.insertRenderObjectChild` | `M L7149C3` | `P child RenderObject` · `P slot Object?` | `a7152C5 a7153C5 a7155C5` |
| `SingleChildRenderObjectElement.moveRenderObjectChild` | `M L7158C3` | `P child RenderObject` · `P oldSlot Object?` · `P newSlot Object?` | `a7160C5` |
| `SingleChildRenderObjectElement.removeRenderObjectChild` | `M L7163C3` | `P child RenderObject` · `P slot Object?` | `a7166C5 a7167C5 a7169C5` |
| [`SingleChildRenderObjectWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1964) | `C L1964C3` | `n key Key? ↑∅` · `n child Widget?` | — |
| `SingleChildRenderObjectWidget.createElement` | `M L1973C3` | — | — |
| [`SingleChildScrollView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/single_child_scroll_view.dart#L148) | <a id="args-singlechildscrollview"></a> `C L148C3` | `n key Key? ↑∅` · `n scrollDirection Axis =Axis.vertical` · `n reverse bool =false` · `n padding EdgeInsetsGeometry?` · `n primary bool?` · `n physics ScrollPhysics?` · `n controller ScrollController?` · `n child Widget?` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n clipBehavior Clip =Clip.hardEdge` · `n hitTestBehavior HitTestBehavior =HitTestBehavior.opaque` · `n restorationId String?` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior?` | `a163C8` |
| `SingleChildScrollView.build` | `M L246C3` | `P context BuildContext` | — |
| [`SingleTickerProviderStateMixin.createTicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/ticker_provider.dart#L329) | `M L329C3` | `P onTick TickerCallback void Function(Duration) F037` | `a331C5 t!+335C7` |
| `SingleTickerProviderStateMixin.dispose` | `M L358C3` | — | `a360C5 t!+364C7` |
| `SingleTickerProviderStateMixin.activate` | `M L386C3` | — | — |
| `SingleTickerProviderStateMixin.debugFillProperties` | `M L412C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SizeChangedLayoutNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/size_changed_layout_notifier.dart#L35) | `C L35C3` | — | — |
| [`SizeChangedLayoutNotifier.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/size_changed_layout_notifier.dart#L59) | <a id="args-sizechangedlayoutnotifier"></a> `C L59C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` | — |
| `SizeChangedLayoutNotifier.createRenderObject` | `M L63C3` | `P context BuildContext` | — |
| [`SizedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2788) | <a id="args-sizedbox"></a> `C L2788C3` | `n key Key? ↑∅` · `n width double?` · `n height double?` · `n child Widget? ↑∅` | — |
| `SizedBox.expand` | `C L2793C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` | — |
| `SizedBox.shrink` | `C L2798C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` | — |
| `SizedBox.fromSize` | `C L2801C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` · `n size Size?` | — |
| `SizedBox.square` | `C L2806C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` · `n dimension double?` | — |
| `SizedBox.createRenderObject` | `M L2817C3` | `P context BuildContext` | — |
| `SizedBox.updateRenderObject` | `M L2826C3` | `P context BuildContext` · `P renderObject RenderConstrainedBox` | — |
| `SizedBox.toStringShort` | `M L2831C3` | — | — |
| `SizedBox.debugFillProperties` | `M L2841C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SizedOverflowBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3550) | <a id="args-sizedoverflowbox"></a> `C L3550C3` | `n key Key? ↑∅` · `N size Size` · `n alignment AlignmentGeometry =Alignment.center` · `n child Widget? ↑∅` | — |
| `SizedOverflowBox.createRenderObject` | `M L3581C3` | `P context BuildContext` | — |
| `SizedOverflowBox.updateRenderObject` | `M L3590C3` | `P context BuildContext` · `P renderObject RenderSizedOverflowBox` | — |
| `SizedOverflowBox.debugFillProperties` | `M L3598C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SizeTransition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L446) | <a id="args-sizetransition"></a> `C L446C3` | `n key Key? ↑∅` · `n axis Axis =Axis.vertical` · `N sizeFactor Animation<double>` · `nd axisAlignment double?` · `n alignment AlignmentGeometry?` · `n fixedCrossAxisSizeFactor double?` · `n child Widget?` | `a464C8 a465C8` |
| `SizeTransition.build` | `M L523C3` | `P context BuildContext` | — |
| [`SlideTransition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L191) | <a id="args-slidetransition"></a> `C L191C3` | `n key Key? ↑∅` · `N position Animation<Offset>` · `n transformHitTests bool =true` · `n textDirection TextDirection?` · `n child Widget?` | — |
| `SlideTransition.build` | `M L233C3` | `P context BuildContext` | — |
| [`SliverAnimatedGrid.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L1135) | <a id="args-sliveranimatedgrid"></a> `C L1135C3` | `n key Key? ↑∅` · `N itemBuilder AnimatedItemBuilder Widget Function(BuildContext, int, Animation<double>) F041` · `N gridDelegate SliverGridDelegate` · `n findChildIndexCallback ChildIndexGetter int? Function(Key)? F009 ↑∅` · `n initialItemCount int =0` | `a1143C8` |
| `SliverAnimatedGrid.createState` | `M L1145C3` | — | — |
| `SliverAnimatedGrid.of` | `Ms L1151C3` | `P context BuildContext` | `a1169C5 t!+1171C9` |
| `SliverAnimatedGrid.maybeOf` | `Ms L1188C3` | `P context BuildContext` | — |
| [`SliverAnimatedGridState.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L1250) | `Mp L1250C3` | `P context BuildContext` | — |
| [`SliverAnimatedList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L989) | <a id="args-sliveranimatedlist"></a> `C L989C3` | `n key Key? ↑∅` · `N itemBuilder AnimatedItemBuilder Widget Function(BuildContext, int, Animation<double>) F041` · `n findChildIndexCallback ChildIndexGetter int? Function(Key)? F009 ↑∅` · `n initialItemCount int =0` | `a996C8` |
| `SliverAnimatedList.createState` | `M L998C3` | — | — |
| `SliverAnimatedList.of` | `Ms L1001C3` | `P context BuildContext` | `a1021C5 t!+1023C9` |
| `SliverAnimatedList.maybeOf` | `Ms L1040C3` | `P context BuildContext` | — |
| [`SliverAnimatedListState.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L1104) | `Mp L1104C3` | `P context BuildContext` | — |
| [`SliverAnimatedOpacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1966) | <a id="args-sliveranimatedopacity"></a> `C L1966C3` | `n key Key? ↑∅` · `n sliver Widget?` · `N opacity double` · `n curve Curve ↑=Curves.linear` · `N duration Duration` · `n onEnd VoidCallback void Function()? F001 ↑∅` · `n alwaysIncludeSemantics bool =false` | `a1977C8` |
| `SliverAnimatedOpacity.createState` | `M L1998C3` | — | — |
| `SliverAnimatedOpacity.debugFillProperties` | `M L2002C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverChildBuilderDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L354) | `C L354C3` | `P builder NullableIndexedWidgetBuilder Widget? Function(BuildContext, int) F014` · `n findChildIndexCallback ChildIndexGetter int? Function(Key)? F009` · `n childCount int?` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `n semanticIndexCallback SemanticIndexCallback int? Function(Widget, int) F069 =fn _kDefaultSemanticIndexCallback` · `n semanticIndexOffset int =0` | — |
| `SliverChildBuilderDelegate.findIndexByKey` | `M L530C3` | `P key Key` | — |
| `SliverChildBuilderDelegate.build` | `M L545C3` | `P context BuildContext` · `P index int` | — |
| `SliverChildBuilderDelegate.shouldRebuild` | `M L579C3` | `P oldDelegate SliverChildBuilderDelegate` | — |
| [`SliverChildDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L137) | `C L137C3` | — | — |
| `SliverChildDelegate.build` | `Ma L141C3` | `P context BuildContext` · `P index int` | — |
| `SliverChildDelegate.estimateMaxScrollOffset` | `M L168C3` | `P firstIndex int` · `P lastIndex int` · `P leadingScrollOffset double` · `P trailingScrollOffset double` | — |
| `SliverChildDelegate.didFinishLayout` | `M L182C3` | `P firstIndex int` · `P lastIndex int` | — |
| `SliverChildDelegate.shouldRebuild` | `Ma L192C3` | `P oldDelegate SliverChildDelegate` | — |
| `SliverChildDelegate.findIndexByKey` | `M L203C3` | `P key Key` | — |
| `SliverChildDelegate.toString` | `M L214C3` | — | — |
| `SliverChildDelegate.debugFillDescription` | `Mp L221C3` | `P description List<String>` | — |
| [`SliverChildListDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L635) | `C L635C3` | `P children List<Widget>` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `n semanticIndexCallback SemanticIndexCallback int? Function(Widget, int) F069 =fn _kDefaultSemanticIndexCallback` · `n semanticIndexOffset int =0` | — |
| `SliverChildListDelegate.fixed` | `C L653C3` | `P children List<Widget>` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `n semanticIndexCallback SemanticIndexCallback int? Function(Widget, int) F069 =fn _kDefaultSemanticIndexCallback` · `n semanticIndexOffset int =0` | — |
| `SliverChildListDelegate.findIndexByKey` | `M L756C3` | `P key Key` | — |
| `SliverChildListDelegate.build` | `M L768C3` | `P context BuildContext` · `P index int` | — |
| `SliverChildListDelegate.shouldRebuild` | `M L794C3` | `P oldDelegate SliverChildListDelegate` | — |
| [`SliverClipRect.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_clip.dart#L81) | <a id="args-slivercliprect"></a> `C L81C3` | `n key Key? ↑∅` · `N sliver Widget` · `n clipper CustomClipper<Rect>?` · `n clipBehavior Clip =Clip.hardEdge` · `n clipOverlap ClipOverlapBehavior =ClipOverlapBehavior.followEdge` | — |
| `SliverClipRect.createRenderObject` | `M L122C3` | `P context BuildContext` | — |
| `SliverClipRect.updateRenderObject` | `M L131C3` | `P context BuildContext` · `P renderObject RenderSliverClipRect` | — |
| `SliverClipRect.debugFillProperties` | `M L139C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverClipRRect.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_clip.dart#L223) | <a id="args-slivercliprrect"></a> `C L223C3` | `n key Key? ↑∅` · `N sliver Widget` · `n borderRadius BorderRadiusGeometry =BorderRadiusGeometry.zero` · `n clipper CustomClipper<RRect>?` · `n clipBehavior Clip =Clip.antiAlias` · `n clipOverlap ClipOverlapBehavior =ClipOverlapBehavior.followEdge` | — |
| `SliverClipRRect.createRenderObject` | `M L277C3` | `P context BuildContext` | — |
| `SliverClipRRect.updateRenderObject` | `M L288C3` | `P context BuildContext` · `P renderObject RenderSliverClipRRect` | — |
| `SliverClipRRect.debugFillProperties` | `M L298C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverConstrainedCrossAxis.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1628) | <a id="args-sliverconstrainedcrossaxis"></a> `C L1628C3` | `n key Key? ↑∅` · `N maxExtent double` · `N sliver Widget` | — |
| `SliverConstrainedCrossAxis.build` | `M L1643C3` | `P context BuildContext` | — |
| [`SliverCrossAxisExpanded.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1702) | <a id="args-slivercrossaxisexpanded"></a> `C L1702C3` | `n key Key? ↑∅` · `N flex int` · `N sliver Widget` | `a1706C7` |
| `SliverCrossAxisExpanded.applyParentData` | `M L1715C3` | `P renderObject RenderObject` | `a1717C5 a1718C5` |
| [`SliverCrossAxisGroup.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1780) | <a id="args-slivercrossaxisgroup"></a> `C L1780C3` | `n key Key? ↑∅` · `N slivers List<Widget>` | — |
| `SliverCrossAxisGroup.createRenderObject` | `M L1784C3` | `P context BuildContext` | — |
| [`SliverEnsureSemantics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1894) | <a id="args-sliverensuresemantics"></a> `C L1894C3` | `n key Key? ↑∅` · `N sliver Widget` | — |
| `SliverEnsureSemantics.createRenderObject` | `M L1897C3` | `P context BuildContext` | — |
| [`SliverFadeTransition.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L682) | <a id="args-sliverfadetransition"></a> `C L682C3` | `n key Key? ↑∅` · `N opacity Animation<double>` · `n alwaysIncludeSemantics bool =false` · `n sliver Widget?` | — |
| `SliverFadeTransition.createRenderObject` | `M L708C3` | `P context BuildContext` | — |
| `SliverFadeTransition.updateRenderObject` | `M L716C3` | `P context BuildContext` · `P renderObject RenderSliverAnimatedOpacity` | — |
| `SliverFadeTransition.debugFillProperties` | `M L723C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverFillRemaining.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_fill.dart#L273) | <a id="args-sliverfillremaining"></a> `C L273C3` | `n key Key? ↑∅` · `n child Widget?` · `n hasScrollBody bool =true` · `n fillOverscroll bool =false` | — |
| `SliverFillRemaining.build` | `M L307C3` | `P context BuildContext` | — |
| `SliverFillRemaining.debugFillProperties` | `M L318C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverFillViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_fill.dart#L36) | <a id="args-sliverfillviewport"></a> `C L36C3` | `n key Key? ↑∅` · `N delegate SliverChildDelegate` · `n viewportFraction double =1.0` · `n padEnds bool =true` · `n allowImplicitScrolling bool =true` | `a43C8` |
| `SliverFillViewport.build` | `M L71C3` | `P context BuildContext` | — |
| [`SliverFixedExtentList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L442) | <a id="args-sliverfixedextentlist"></a> `C L442C3` | `n key Key? ↑∅` · `N delegate SliverChildDelegate` · `N itemExtent double` | — |
| `SliverFixedExtentList.builder` | `C L446C3` | `n key Key? ↑∅` · `N itemBuilder NullableIndexedWidgetBuilder Widget? Function(BuildContext, int) F014` · `N itemExtent double` · `n findChildIndexCallback ChildIndexGetter int? Function(Key)? F009` · `n itemCount int?` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `n semanticIndexOffset int =0` | — |
| `SliverFixedExtentList.list` | `C L515C3` | `n key Key? ↑∅` · `N children List<Widget>` · `N itemExtent double` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` | — |
| `SliverFixedExtentList.createRenderObject` | `M L565C3` | `P context BuildContext` | — |
| `SliverFixedExtentList.updateRenderObject` | `M L571C3` | `P context BuildContext` · `P renderObject RenderSliverFixedExtentList` | — |
| [`SliverFloatingHeader.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_floating_header.dart#L65) | <a id="args-sliverfloatingheader"></a> `C L65C3` | `n key Key? ↑∅` · `n animationStyle AnimationStyle?` · `n snapMode FloatingHeaderSnapMode?` · `N child Widget` | — |
| `SliverFloatingHeader.createState` | `M L86C3` | — | — |
| [`SliverGrid.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L740) | <a id="args-slivergrid"></a> `C L740C3` | `n key Key? ↑∅` · `N delegate SliverChildDelegate` · `N gridDelegate SliverGridDelegate` | — |
| `SliverGrid.builder` | `C L744C3` | `n key Key? ↑∅` · `N gridDelegate SliverGridDelegate` · `N itemBuilder NullableIndexedWidgetBuilder Widget? Function(BuildContext, int) F014` · `n findChildIndexCallback ChildIndexGetter int? Function(Key)? F009` · `n itemCount int?` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `n semanticIndexOffset int =0` | — |
| `SliverGrid.count` | `C L790C3` | `n key Key? ↑∅` · `N crossAxisCount int` · `n mainAxisSpacing double =0.0` · `n crossAxisSpacing double =0.0` · `n childAspectRatio double =1.0` · `n children List<Widget> =list[]` | — |
| `SliverGrid.extent` | `C L814C3` | `n key Key? ↑∅` · `N maxCrossAxisExtent double` · `n mainAxisSpacing double =0.0` · `n crossAxisSpacing double =0.0` · `n childAspectRatio double =1.0` · `n children List<Widget> =list[]` | — |
| `SliverGrid.list` | `C L838C3` | `n key Key? ↑∅` · `N gridDelegate SliverGridDelegate` · `N children List<Widget>` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `n semanticIndexOffset int =0` | — |
| `SliverGrid.createRenderObject` | `M L895C3` | `P context BuildContext` | — |
| `SliverGrid.updateRenderObject` | `M L901C3` | `P context BuildContext` · `P renderObject RenderSliverGrid` | — |
| `SliverGrid.estimateMaxScrollOffset` | `M L906C3` | `P constraints SliverConstraints?` · `P firstIndex int` · `P lastIndex int` · `P leadingScrollOffset double` · `P trailingScrollOffset double` | — |
| [`SliverIgnorePointer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1419) | <a id="args-sliverignorepointer"></a> `C L1419C3` | `n key Key? ↑∅` · `n ignoring bool =true` · `n sliver Widget?` | — |
| `SliverIgnorePointer.createRenderObject` | `M L1431C3` | `P context BuildContext` | — |
| `SliverIgnorePointer.updateRenderObject` | `M L1436C3` | `P context BuildContext` · `P renderObject RenderSliverIgnorePointer` | — |
| `SliverIgnorePointer.debugFillProperties` | `M L1441C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverLayoutBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_layout_builder.dart#L30) | <a id="args-sliverlayoutbuilder"></a> `C L30C3` | `n key Key? ↑∅` · `N builder Widget Function(BuildContext, SliverConstraints) F256` | — |
| `SliverLayoutBuilder.createRenderObject` | `M L33C3` | `P context BuildContext` | — |
| [`SliverList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L168) | <a id="args-sliverlist"></a> `C L168C3` | `n key Key? ↑∅` · `N delegate SliverChildDelegate` | — |
| `SliverList.builder` | `C L171C3` | `n key Key? ↑∅` · `N itemBuilder NullableIndexedWidgetBuilder Widget? Function(BuildContext, int) F014` · `n findChildIndexCallback ChildIndexGetter int? Function(Key)? F009` · `n itemCount int?` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `n semanticIndexOffset int =0` | — |
| `SliverList.separated` | `C L232C3` | `n key Key? ↑∅` · `N itemBuilder NullableIndexedWidgetBuilder Widget? Function(BuildContext, int) F014` · `nd findChildIndexCallback ChildIndexGetter int? Function(Key)? F009` · `n findItemIndexCallback ChildIndexGetter int? Function(Key)? F009` · `N separatorBuilder NullableIndexedWidgetBuilder Widget? Function(BuildContext, int) F014` · `n itemCount int?` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` | `a303C8 a+317C16 t!+319C20` |
| `SliverList.list` | `C L342C3` | `n key Key? ↑∅` · `N children List<Widget>` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` | — |
| `SliverList.createElement` | `M L382C3` | — | — |
| `SliverList.createRenderObject` | `M L386C3` | `P context BuildContext` | — |
| [`SliverMainAxisGroup.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1835) | <a id="args-slivermainaxisgroup"></a> `C L1835C3` | `n key Key? ↑∅` · `N slivers List<Widget>` | — |
| `SliverMainAxisGroup.createElement` | `M L1839C3` | — | — |
| `SliverMainAxisGroup.createRenderObject` | `M L1842C3` | `P context BuildContext` | — |
| [`SliverMultiBoxAdaptorElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L931) | `C L931C3` | `P widget SliverMultiBoxAdaptorWidget` · `n replaceMovedChildren bool =false` | — |
| `SliverMultiBoxAdaptorElement.update` | `M L952C3` | `P newWidget SliverMultiBoxAdaptorWidget` | — |
| `SliverMultiBoxAdaptorElement.performRebuild` | `M L968C3` | — | `a973C5` |
| `SliverMultiBoxAdaptorElement.createChild` | `M L1064C3` | `P index int` · `N after RenderBox?` | `a1066C5 a+1069C7` |
| `SliverMultiBoxAdaptorElement.updateChild` | `M L1089C3` | `P child Element?` · `P newWidget Widget?` · `P newSlot Object?` | — |
| `SliverMultiBoxAdaptorElement.forgetChild` | `M L1102C3` | `P child Element` | `a1104C5 a1105C5` |
| `SliverMultiBoxAdaptorElement.removeChild` | `M L1110C3` | `P child RenderBox` | `a1113C5 a1114C5 a+1116C7 a+1120C9 a+1125C7` |
| `SliverMultiBoxAdaptorElement.estimateMaxScrollOffset` | `M L1145C3` | `P constraints SliverConstraints?` · `n firstIndex int?` · `n lastIndex int?` · `n leadingScrollOffset double?` · `n trailingScrollOffset double?` | — |
| `SliverMultiBoxAdaptorElement.didStartLayout` | `M L1221C3` | — | `a1223C5` |
| `SliverMultiBoxAdaptorElement.didFinishLayout` | `M L1226C3` | — | `a1228C5` |
| `SliverMultiBoxAdaptorElement.debugAssertChildListLocked` | `M L1236C3` | — | `a1238C5` |
| `SliverMultiBoxAdaptorElement.didAdoptChild` | `M L1242C3` | `P child RenderBox` | `a1244C5` |
| `SliverMultiBoxAdaptorElement.setDidUnderflow` | `M L1251C3` | `P value bool` | — |
| `SliverMultiBoxAdaptorElement.insertRenderObjectChild` | `M L1256C3` | `P child RenderObject` · `P slot int` | `a1258C5 a1259C5 a1261C5 a!+1263C7` |
| `SliverMultiBoxAdaptorElement.moveRenderObjectChild` | `M L1268C3` | `P child RenderObject` · `P oldSlot int` · `P newSlot int` | `a1270C5` |
| `SliverMultiBoxAdaptorElement.removeRenderObjectChild` | `M L1274C3` | `P child RenderObject` · `P slot int` | `a1276C5` |
| `SliverMultiBoxAdaptorElement.visitChildren` | `M L1280C3` | `P visitor ElementVisitor void Function(Element) F015` | `a1284C5` |
| `SliverMultiBoxAdaptorElement.debugVisitOnstageChildren` | `M L1288C3` | `P visitor ElementVisitor void Function(Element) F015` | — |
| [`SliverMultiBoxAdaptorWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L57) | `C L57C3` | `n key Key? ↑∅` · `N delegate SliverChildDelegate` | — |
| `SliverMultiBoxAdaptorWidget.createElement` | `M L83C3` | — | — |
| `SliverMultiBoxAdaptorWidget.createRenderObject` | `Ma L86C3` | `P context BuildContext` | — |
| `SliverMultiBoxAdaptorWidget.estimateMaxScrollOffset` | `M L89C3` | `P constraints SliverConstraints?` · `P firstIndex int` · `P lastIndex int` · `P leadingScrollOffset double` · `P trailingScrollOffset double` | `a106C5` |
| `SliverMultiBoxAdaptorWidget.debugFillProperties` | `M L115C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverOffstage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1464) | <a id="args-sliveroffstage"></a> `C L1464C3` | `n key Key? ↑∅` · `n offstage bool =true` · `n sliver Widget?` | — |
| `SliverOffstage.createRenderObject` | `M L1476C3` | `P context BuildContext` | — |
| `SliverOffstage.updateRenderObject` | `M L1480C3` | `P context BuildContext` · `P renderObject RenderSliverOffstage` | — |
| `SliverOffstage.debugFillProperties` | `M L1485C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `SliverOffstage.createElement` | `M L1491C3` | — | — |
| [`SliverOpacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1344) | <a id="args-sliveropacity"></a> `C L1344C3` | `n key Key? ↑∅` · `N opacity double` · `n alwaysIncludeSemantics bool =false` · `n sliver Widget?` | `a1352C8` |
| `SliverOpacity.createRenderObject` | `M L1375C3` | `P context BuildContext` | — |
| `SliverOpacity.updateRenderObject` | `M L1380C3` | `P context BuildContext` · `P renderObject RenderSliverOpacity` | — |
| `SliverOpacity.debugFillProperties` | `M L1387C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverOverlapAbsorber.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L1718) | <a id="args-sliveroverlapabsorber"></a> `C L1718C3` | `n key Key? ↑∅` · `N handle SliverOverlapAbsorberHandle` · `n sliver Widget?` | — |
| `SliverOverlapAbsorber.createRenderObject` | `M L1729C3` | `P context BuildContext` | — |
| `SliverOverlapAbsorber.updateRenderObject` | `M L1734C3` | `P context BuildContext` · `P renderObject RenderSliverOverlapAbsorber` | — |
| `SliverOverlapAbsorber.debugFillProperties` | `M L1739C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverOverlapAbsorberHandle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L1641) | `C L1641C3` | — | — |
| `SliverOverlapAbsorberHandle.toString` | `M L1694C3` | — | — |
| [`SliverOverlapInjector.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/nested_scroll_view.dart#L1866) | <a id="args-sliveroverlapinjector"></a> `C L1866C3` | `n key Key? ↑∅` · `N handle SliverOverlapAbsorberHandle` · `n sliver Widget?` | — |
| `SliverOverlapInjector.createRenderObject` | `M L1877C3` | `P context BuildContext` | — |
| `SliverOverlapInjector.updateRenderObject` | `M L1882C3` | `P context BuildContext` · `P renderObject RenderSliverOverlapInjector` | — |
| `SliverOverlapInjector.debugFillProperties` | `M L1887C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverPadding.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4018) | <a id="args-sliverpadding"></a> `C L4018C3` | `n key Key? ↑∅` · `N padding EdgeInsetsGeometry` · `n sliver Widget?` | — |
| `SliverPadding.createRenderObject` | `M L4024C3` | `P context BuildContext` | — |
| `SliverPadding.updateRenderObject` | `M L4029C3` | `P context BuildContext` · `P renderObject RenderSliverPadding` | — |
| `SliverPadding.debugFillProperties` | `M L4036C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverPersistentHeader.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_persistent_header.dart#L126) | <a id="args-sliverpersistentheader"></a> `C L126C3` | `n key Key? ↑∅` · `N delegate SliverPersistentHeaderDelegate` · `n pinned bool =false` · `n floating bool =false` | — |
| `SliverPersistentHeader.build` | `M L163C3` | `P context BuildContext` | — |
| `SliverPersistentHeader.debugFillProperties` | `M L177C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverPersistentHeaderDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_persistent_header.dart#L21) | `C L21C3` | — | — |
| `SliverPersistentHeaderDelegate.build` | `Ma L25C3` | `P context BuildContext` · `P shrinkOffset double` · `P overlapsContent bool` | — |
| `SliverPersistentHeaderDelegate.shouldRebuild` | `Ma L103C3` | `P oldDelegate SliverPersistentHeaderDelegate` | — |
| [`SliverPrototypeExtentList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_prototype_extent_list.dart#L43) | <a id="args-sliverprototypeextentlist"></a> `C L43C3` | `n key Key? ↑∅` · `N delegate SliverChildDelegate` · `N prototypeItem Widget` | — |
| `SliverPrototypeExtentList.builder` | `C L52C3` | `n key Key? ↑∅` · `N itemBuilder NullableIndexedWidgetBuilder Widget? Function(BuildContext, int) F014` · `N prototypeItem Widget` · `n findChildIndexCallback ChildIndexGetter int? Function(Key)? F009` · `n itemCount int?` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` | — |
| `SliverPrototypeExtentList.list` | `C L117C3` | `n key Key? ↑∅` · `N children List<Widget>` · `N prototypeItem Widget` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` | — |
| `SliverPrototypeExtentList.createRenderObject` | `M L167C3` | `P context BuildContext` | — |
| `SliverPrototypeExtentList.createElement` | `M L173C3` | — | — |
| [`SliverReorderableList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/reorderable_list.dart#L574) | <a id="args-sliverreorderablelist"></a> `C L574C3` | `n key Key? ↑∅` · `N itemBuilder IndexedWidgetBuilder Widget Function(BuildContext, int) F058` · `n findChildIndexCallback ChildIndexGetter int? Function(Key)? F009` · `N itemCount int` · `nd onReorder ReorderCallback void Function(int, int)? F039` · `n onReorderItem ReorderCallback void Function(int, int)? F039` · `n onReorderStart void Function(int)? F004` · `n onReorderEnd void Function(int)? F004` · `n itemExtent double?` · `n itemExtentBuilder ItemExtentBuilder double? Function(int, SliverLayoutDimensions)? F035` · `n prototypeItem Widget?` · `n proxyDecorator ReorderItemProxyDecorator Widget Function(Widget, int, Animation<double>)? F068` · `n dragBoundaryProvider ReorderDragBoundaryProvider DragBoundaryDelegate<Rect>? Function(BuildContext)? F063` · `n autoScrollerVelocityScalar double?` | `a599C8 a600C8 a606C8` |
| `SliverReorderableList.createState` | `M L664C3` | — | — |
| `SliverReorderableList.of` | `Ms L667C3` | `P context BuildContext` | `a685C5 t!+687C9` |
| `SliverReorderableList.maybeOf` | `Ms L708C3` | `P context BuildContext` | — |
| [`SliverReorderableListState.didChangeDependencies`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/reorderable_list.dart#L782) | `Mp L782C3` | — | — |
| `SliverReorderableListState.didUpdateWidget` | `Mp L797C3` | `P oldWidget SliverReorderableList` | — |
| `SliverReorderableListState.dispose` | `Mp L815C3` | — | — |
| `SliverReorderableListState.startItemDragReorder` | `M L823C3` | `N index int` · `N event PointerDownEvent` · `N recognizer MultiDragGestureRecognizer` | `a839C5 t+857C9` |
| `SliverReorderableListState.cancelReorder` | `M L862C3` | — | — |
| `SliverReorderableListState.build` | `Mp L1208C3` | `P context BuildContext` | `a1211C5` |
| [`SliverResizingHeader.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_resizing_header.dart#L55) | <a id="args-sliverresizingheader"></a> `C L55C3` | `n key Key? ↑∅` · `n minExtentPrototype Widget?` · `n maxExtentPrototype Widget?` · `n child Widget?` | — |
| `SliverResizingHeader.build` | `M L88C3` | `P context BuildContext` | — |
| [`SliverSafeArea.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/safe_area.dart#L170) | <a id="args-sliversafearea"></a> `C L170C3` | `n key Key? ↑∅` · `n left bool =true` · `n top bool =true` · `n right bool =true` · `n bottom bool =true` · `n minimum EdgeInsets =EdgeInsets.zero` · `N sliver Widget` | — |
| `SliverSafeArea.build` | `M L205C3` | `P context BuildContext` | `a207C5` |
| `SliverSafeArea.debugFillProperties` | `M L227C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverSemantics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4421) | <a id="args-sliversemantics"></a> `C L4421C3` | `n key Key? ↑∅` · `N sliver Widget` · `n container bool =false` · `n explicitChildNodes bool =false` · `n excludeSemantics bool =false` · `n blockUserActions bool =false` · `n enabled bool? ↑∅` · `n checked bool? ↑∅` · `n mixed bool? ↑∅` · `n selected bool? ↑∅` · `n toggled bool? ↑∅` · `n button bool? ↑∅` · `n slider bool? ↑∅` · `n keyboardKey bool? ↑∅` · `n link bool? ↑∅` · `n linkUrl Uri? ↑∅` · `n header bool? ↑∅` · `n headingLevel int? ↑∅` · `n textField bool? ↑∅` · `n readOnly bool? ↑∅` · `n focusable bool? ↑∅` · `n focused bool? ↑∅` · `n accessibilityFocusBlockType AccessibilityFocusBlockType? ↑∅` · `n inMutuallyExclusiveGroup bool? ↑∅` · `n obscured bool? ↑∅` · `n multiline bool? ↑∅` · `n scopesRoute bool? ↑∅` · `n namesRoute bool? ↑∅` · `n hidden bool? ↑∅` · `n image bool? ↑∅` · `n liveRegion bool? ↑∅` · `n expanded bool? ↑∅` · `n isRequired bool? ↑∅` · `n maxValueLength int? ↑∅` · `n currentValueLength int? ↑∅` · `n identifier String? ↑∅` · `n traversalParentIdentifier Object? ↑∅` · `n traversalChildIdentifier Object? ↑∅` · `n label String? ↑∅` · `n attributedLabel AttributedString? ↑∅` · `n value String? ↑∅` · `n attributedValue AttributedString? ↑∅` · `n increasedValue String? ↑∅` · `n attributedIncreasedValue AttributedString? ↑∅` · `n decreasedValue String? ↑∅` · `n attributedDecreasedValue AttributedString? ↑∅` · `n hint String? ↑∅` · `n attributedHint AttributedString? ↑∅` · `n tooltip String? ↑∅` · `n onTapHint String? ↑∅` · `n onLongPressHint String? ↑∅` · `n textDirection TextDirection? ↑∅` · `n sortKey SemanticsSortKey? ↑∅` · `n tagForChildren SemanticsTag? ↑∅` · `n onTap VoidCallback void Function()? F001 ↑∅` · `n onLongPress VoidCallback void Function()? F001 ↑∅` · `n onScrollLeft VoidCallback void Function()? F001 ↑∅` · `n onScrollRight VoidCallback void Function()? F001 ↑∅` · `n onScrollUp VoidCallback void Function()? F001 ↑∅` · `n onScrollDown VoidCallback void Function()? F001 ↑∅` · `n onIncrease VoidCallback void Function()? F001 ↑∅` · `n onDecrease VoidCallback void Function()? F001 ↑∅` · `n onCopy VoidCallback void Function()? F001 ↑∅` · `n onCut VoidCallback void Function()? F001 ↑∅` · `n onPaste VoidCallback void Function()? F001 ↑∅` · `n onDismiss VoidCallback void Function()? F001 ↑∅` · `n onMoveCursorForwardByCharacter MoveCursorHandler void Function(bool)? F002 ↑∅` · `n onMoveCursorBackwardByCharacter MoveCursorHandler void Function(bool)? F002 ↑∅` · `n onSetSelection SetSelectionHandler void Function(TextSelection)? F078 ↑∅` · `n onSetText SetTextHandler void Function(String)? F006 ↑∅` · `n onDidGainAccessibilityFocus VoidCallback void Function()? F001 ↑∅` · `n onDidLoseAccessibilityFocus VoidCallback void Function()? F001 ↑∅` · `n onFocus VoidCallback void Function()? F001 ↑∅` · `n onExpand VoidCallback void Function()? F001 ↑∅` · `n onCollapse VoidCallback void Function()? F001 ↑∅` · `n customSemanticsActions Map<CustomSemanticsAction, void Function()>? ↑∅` · `n role SemanticsRole? ↑∅` · `n controlsNodes Set<String>? ↑∅` · `n validationResult SemanticsValidationResult =SemanticsValidationResult.none` · `n hitTestBehavior SemanticsHitTestBehavior? ↑∅` · `n inputType SemanticsInputType? ↑∅` · `n localeForSubtree Locale? ↑∅` · `n minValue String? ↑∅` · `n maxValue String? ↑∅` | — |
| `SliverSemantics.fromProperties` | `C L4514C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` · `n container bool =false` · `n explicitChildNodes bool =false` · `n excludeSemantics bool =false` · `n blockUserActions bool =false` · `n localeForSubtree Locale? ↑∅` · `N properties SemanticsProperties` | — |
| `SliverSemantics.createRenderObject` | `M L4526C3` | `P context BuildContext` | — |
| `SliverSemantics.updateRenderObject` | `M L4539C3` | `P context BuildContext` · `P renderObject RenderSliverSemanticsAnnotations` | — |
| [`SliverToBoxAdapter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3997) | <a id="args-slivertoboxadapter"></a> `C L3997C3` | `n key Key? ↑∅` · `n child Widget? ↑∅` | — |
| `SliverToBoxAdapter.createRenderObject` | `M L4000C3` | `P context BuildContext` | — |
| [`SliverVariedExtentList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L604) | <a id="args-slivervariedextentlist"></a> `C L604C3` | `n key Key? ↑∅` · `N delegate SliverChildDelegate` · `N itemExtentBuilder ItemExtentBuilder double? Function(int, SliverLayoutDimensions) F049` | — |
| `SliverVariedExtentList.builder` | `C L612C3` | `n key Key? ↑∅` · `N itemBuilder NullableIndexedWidgetBuilder Widget? Function(BuildContext, int) F014` · `N itemExtentBuilder ItemExtentBuilder double? Function(int, SliverLayoutDimensions) F049` · `n findChildIndexCallback ChildIndexGetter int? Function(Key)? F009` · `n itemCount int?` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` | — |
| `SliverVariedExtentList.list` | `C L645C3` | `n key Key? ↑∅` · `N children List<Widget>` · `N itemExtentBuilder ItemExtentBuilder double? Function(int, SliverLayoutDimensions) F049` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` | — |
| `SliverVariedExtentList.createRenderObject` | `M L676C3` | `P context BuildContext` | — |
| `SliverVariedExtentList.updateRenderObject` | `M L685C3` | `P context BuildContext` · `P renderObject RenderSliverVariedExtentList` | — |
| [`SliverVisibility.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L546) | <a id="args-slivervisibility"></a> `C L546C3` | `n key Key? ↑∅` · `N sliver Widget` · `n replacementSliver Widget =SliverToBoxAdapter()` · `n visible bool =true` · `n maintainState bool =false` · `n maintainAnimation bool =false` · `n maintainSize bool =false` · `n maintainSemantics bool =false` · `n maintainInteractivity bool =false` | `a565C8 a569C8 a573C8 a577C8` |
| `SliverVisibility.maintain` | `C L582C3` | `n key Key? ↑∅` · `N sliver Widget` · `n replacementSliver Widget =SliverToBoxAdapter()` · `n visible bool =true` | — |
| `SliverVisibility.build` | `M L707C3` | `P context BuildContext` | `a718C5 a719C5 a720C5 a728C5 a729C5` |
| `SliverVisibility.debugFillProperties` | `M L733C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverWithKeepAliveWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L42) | `C L42C3` | `n key Key? ↑∅` | — |
| `SliverWithKeepAliveWidget.createRenderObject` | `Ma L45C3` | `P context BuildContext` | — |
| [`SlottedContainerRenderObjectMixin.childForSlot`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/slotted_render_object_widget.dart#L130) | `Mp L130C3` | `P slot SlotType` | — |
| `SlottedContainerRenderObjectMixin.debugNameForSlot` | `Mp L148C3` | `P slot SlotType` | — |
| `SlottedContainerRenderObjectMixin.attach` | `M L164C3` | `P owner PipelineOwner` | — |
| `SlottedContainerRenderObjectMixin.detach` | `M L172C3` | — | — |
| `SlottedContainerRenderObjectMixin.redepthChildren` | `M L180C3` | — | — |
| `SlottedContainerRenderObjectMixin.visitChildren` | `M L185C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `SlottedContainerRenderObjectMixin.debugDescribeChildren` | `M L190C3` | — | — |
| [`SlottedMultiChildRenderObjectWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/slotted_render_object_widget.dart#L55) | `C L55C3` | `n key Key? ↑∅` | — |
| [`SlottedMultiChildRenderObjectWidgetMixin.childForSlot`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/slotted_render_object_widget.dart#L83) | `Map L83C3` | `P slot SlotType` | — |
| `SlottedMultiChildRenderObjectWidgetMixin.createRenderObject` | `Ma L91C3` | `P context BuildContext` | — |
| `SlottedMultiChildRenderObjectWidgetMixin.updateRenderObject` | `Ma L94C3` | `P context BuildContext` · `P renderObject SlottedContainerRenderObjectMixin<SlotType, ChildType>` | — |
| `SlottedMultiChildRenderObjectWidgetMixin.createElement` | `M L100C3` | — | — |
| [`SlottedRenderObjectElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/slotted_render_object_widget.dart#L234) | `C L234C3` | `P widget SlottedMultiChildRenderObjectWidgetMixin<SlotType, ChildType>` | — |
| `SlottedRenderObjectElement.visitChildren` | `M L246C3` | `P visitor ElementVisitor void Function(Element) F015` | — |
| `SlottedRenderObjectElement.forgetChild` | `M L251C3` | `P child Element` | `a253C5 a254C5 a255C5` |
| `SlottedRenderObjectElement.mount` | `M L260C3` | `P parent Element?` · `P newSlot Object?` | — |
| `SlottedRenderObjectElement.update` | `M L266C3` | `P newWidget SlottedMultiChildRenderObjectWidgetMixin<SlotType, ChildType>` | `a269C5` |
| `SlottedRenderObjectElement.insertRenderObjectChild` | `M L363C3` | `P child ChildType` · `P slot SlotType` | `a366C5` |
| `SlottedRenderObjectElement.removeRenderObjectChild` | `M L369C3` | `P child ChildType` · `P slot SlotType` | `a373C7` |
| `SlottedRenderObjectElement.moveRenderObjectChild` | `M L377C3` | `P child ChildType` · `P oldSlot SlotType` · `P newSlot SlotType` | — |
| [`SnapshotController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/snapshot_widget.dart#L51) | `C L51C3` | `n allowSnapshotting bool =false` | — |
| `SnapshotController.clear` | `M L56C3` | — | — |
| [`SnapshotPainter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/snapshot_widget.dart#L393) | `C L393C3` | — | — |
| `SnapshotPainter.paintSnapshot` | `Ma L400C3` | `P context PaintingContext` · `P offset Offset` · `P size Size` · `P image Image` · `P sourceSize Size` · `P pixelRatio double` | — |
| `SnapshotPainter.paint` | `Ma L434C3` | `P context PaintingContext` · `P offset Offset` · `P size Size` · `P painter PaintingContextCallback void Function(PaintingContext, Offset) F032` | — |
| `SnapshotPainter.shouldRepaint` | `Ma L443C3` | `P oldPainter SnapshotPainter` | — |
| [`SnapshotWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/snapshot_widget.dart#L105) | <a id="args-snapshotwidget"></a> `C L105C3` | `n key Key? ↑∅` · `n mode SnapshotMode =SnapshotMode.normal` · `n painter SnapshotPainter =_DefaultSnapshotPainter()` · `n autoresize bool =false` · `N controller SnapshotController` · `N child Widget?` | — |
| `SnapshotWidget.createRenderObject` | `M L137C3` | `P context BuildContext` | — |
| `SnapshotWidget.updateRenderObject` | `M L149C3` | `P context BuildContext` · `P renderObject RenderObject` | — |
| [`Spacer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/spacer.dart#L42) | <a id="args-spacer"></a> `C L42C3` | `n key Key? ↑∅` · `n flex int =1` | `a45C46` |
| `Spacer.build` | `M L56C3` | `P context BuildContext` | — |
| [`SpellCheckConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/spell_check.dart#L24) | `C L24C3` | `n spellCheckService SpellCheckService?` · `n misspelledSelectionColor Color?` · `n misspelledTextStyle TextStyle?` · `n spellCheckSuggestionsToolbarBuilder EditableTextContextMenuBuilder Widget Function(BuildContext, EditableTextState)? F018` | — |
| `SpellCheckConfiguration.disabled` | `C L33C3` | — | — |
| `SpellCheckConfiguration.copyWith` | `M L68C3` | `n spellCheckService SpellCheckService?` · `n misspelledSelectionColor Color?` · `n misspelledTextStyle TextStyle?` · `n spellCheckSuggestionsToolbarBuilder EditableTextContextMenuBuilder Widget Function(BuildContext, EditableTextState)? F018` | — |
| `SpellCheckConfiguration.toString` | `M L90C3` | — | — |
| `SpellCheckConfiguration.==` | `M L100C3` | `P other Object` | — |
| [`Stack.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4763) | <a id="args-stack"></a> `C L4763C3` | `n key Key? ↑∅` · `n alignment AlignmentGeometry =AlignmentDirectional.topStart` · `n textDirection TextDirection?` · `n fit StackFit =StackFit.loose` · `n clipBehavior Clip =Clip.hardEdge` · `n children List<Widget> ↑=list[]` | — |
| `Stack.createRenderObject` | `M L4848C3` | `P context BuildContext` | `a4850C5` |
| `Stack.updateRenderObject` | `M L4859C3` | `P context BuildContext` · `P renderObject RenderStack` | `a4861C5` |
| `Stack.debugFillProperties` | `M L4869C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`State.initState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L977) | `Mp L977C3` | — | `a1011C5 a1012C5` |
| `State.didUpdateWidget` | `Mp L1015C3` | `P oldWidget T` | — |
| `State.reassemble` | `Mp L1040C3` | — | — |
| `State.setState` | `Mp L1055C3` | `P fn VoidCallback void Function() F003` | `a1163C5 t!+1165C9 t!+1191C9 a1204C5 t!+1206C9` |
| `State.deactivate` | `Mp L1226C3` | — | — |
| `State.activate` | `Mp L1256C3` | — | — |
| `State.dispose` | `Mp L1290C3` | — | `a1339C5 a1340C5 a1344C5` |
| `State.build` | `Map L1347C3` | `P context BuildContext` | — |
| `State.didChangeDependencies` | `Mp L1467C3` | — | — |
| `State.debugFillProperties` | `M L1488C3` | `P properties DiagnosticPropertiesBuilder` | `a1491C5` |
| [`StatefulBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8318) | <a id="args-statefulbuilder"></a> `C L8318C3` | `n key Key? ↑∅` · `N builder StatefulWidgetBuilder Widget Function(BuildContext, void Function(void Function())) F268` | — |
| `StatefulBuilder.createState` | `M L8330C3` | — | — |
| [`StatefulElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5919) | `C L5919C3` | `P widget StatefulWidget` | `a5921C5 t!+5923C9 a5936C5 a5938C5 a5945C5` |
| `StatefulElement.build` | `M L5948C3` | — | — |
| `StatefulElement.reassemble` | `M L5959C3` | — | — |
| `StatefulElement.performRebuild` | `M L5994C3` | — | — |
| `StatefulElement.update` | `M L6003C3` | `P newWidget StatefulWidget` | `a6006C5 a6010C5 t!+6012C9` |
| `StatefulElement.activate` | `M L6028C3` | — | `a6035C5` |
| `StatefulElement.deactivate` | `M L6039C3` | — | — |
| `StatefulElement.unmount` | `M L6045C3` | — | `a6049C5 t!+6053C7` |
| `StatefulElement.dependOnInheritedElement` | `M L6067C3` | `P ancestor Element` · `n aspect Object?` | `a6069C5 t!+6072C9 t!+6091C9` |
| `StatefulElement.didChangeDependencies` | `M L6134C3` | — | — |
| `StatefulElement.toDiagnosticsNode` | `M L6140C3` | `n name String?` · `n style DiagnosticsTreeStyle?` | — |
| `StatefulElement.debugFillProperties` | `M L6145C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`StatefulWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L774) | `C L774C3` | `n key Key? ↑∅` | — |
| `StatefulWidget.createElement` | `M L777C3` | — | — |
| `StatefulWidget.createState` | `Map L783C3` | — | — |
| [`StatelessElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5903) | `C L5903C3` | `P widget StatelessWidget` | — |
| `StatelessElement.build` | `M L5906C3` | — | — |
| `StatelessElement.update` | `M L5909C3` | `P newWidget StatelessWidget` | `a5912C5` |
| [`StatelessWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L526) | `C L526C3` | `n key Key? ↑∅` | — |
| `StatelessWidget.createElement` | `M L529C3` | — | — |
| `StatelessWidget.build` | `Map L535C3` | `P context BuildContext` | — |
| [`StaticSelectionContainerDelegate.didReceiveSelectionEventFor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L2126) | `Mp L2126C3` | `N selectable Selectable` · `n forEnd bool?` | — |
| `StaticSelectionContainerDelegate.didReceiveSelectionBoundaryEvents` | `Mp L2153C3` | — | — |
| `StaticSelectionContainerDelegate.updateLastSelectionEdgeLocation` | `Mp L2177C3` | `N globalSelectionEdgeLocation Offset` · `N forEnd bool` | — |
| `StaticSelectionContainerDelegate.clearInternalSelectionState` | `Mp L2224C3` | — | — |
| `StaticSelectionContainerDelegate.clearInternalSelectionStateForSelectable` | `Mp L2236C3` | `P selectable Selectable` | — |
| `StaticSelectionContainerDelegate.remove` | `M L2249C3` | `P selectable Selectable` | — |
| `StaticSelectionContainerDelegate.handleSelectAll` | `M L2255C3` | `P event SelectAllSelectionEvent` | — |
| `StaticSelectionContainerDelegate.handleSelectWord` | `M L2262C3` | `P event SelectWordSelectionEvent` | — |
| `StaticSelectionContainerDelegate.handleSelectParagraph` | `M L2269C3` | `P event SelectParagraphSelectionEvent` | — |
| `StaticSelectionContainerDelegate.handleClearSelection` | `M L2276C3` | `P event ClearSelectionEvent` | — |
| `StaticSelectionContainerDelegate.handleSelectionEdgeUpdate` | `M L2283C3` | `P event SelectionEdgeUpdateEvent` | — |
| `StaticSelectionContainerDelegate.dispose` | `M L2292C3` | — | — |
| `StaticSelectionContainerDelegate.dispatchSelectionEventToChild` | `M L2298C3` | `P selectable Selectable` · `P event SelectionEvent` | — |
| `StaticSelectionContainerDelegate.ensureChildUpdated` | `M L2321C3` | `P selectable Selectable` | — |
| `StaticSelectionContainerDelegate.didChangeSelectables` | `M L2353C3` | — | — |
| [`StatusTransitionWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/status_transitions.dart#L10) | `C L10C3` | `n key Key? ↑∅` · `N animation Animation<double>` | — |
| `StatusTransitionWidget.build` | `Ma L16C3` | `P context BuildContext` | — |
| `StatusTransitionWidget.createState` | `M L20C3` | — | — |
| [`StreamBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L407) | <a id="args-streambuilder"></a> `C L407C3` | `n key Key? ↑∅` · `n initialData T?` · `N stream Stream<T>?` · `N builder AsyncWidgetBuilder Widget Function(BuildContext, AsyncSnapshot<T>) F137` | — |
| `StreamBuilder.initial` | `M L430C3` | — | — |
| `StreamBuilder.afterConnected` | `M L435C3` | `P current AsyncSnapshot<T>` | — |
| `StreamBuilder.afterData` | `M L439C3` | `P current AsyncSnapshot<T>` · `P data T` | — |
| `StreamBuilder.afterError` | `M L444C3` | `P current AsyncSnapshot<T>` · `P error Object` · `P stackTrace StackTrace` | — |
| `StreamBuilder.afterDone` | `M L449C3` | `P current AsyncSnapshot<T>` | — |
| `StreamBuilder.afterDisconnected` | `M L452C3` | `P current AsyncSnapshot<T>` | — |
| `StreamBuilder.build` | `M L456C3` | `P context BuildContext` · `P currentSummary AsyncSnapshot<T>` | — |
| [`StreamBuilderBase.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L45) | `C L45C3` | `n key Key? ↑∅` · `N stream Stream<T>?` | — |
| `StreamBuilderBase.initial` | `Ma L54C3` | — | — |
| `StreamBuilderBase.afterConnected` | `M L61C3` | `P current S` | — |
| `StreamBuilderBase.afterData` | `Ma L67C3` | `P current S` · `P data T` | — |
| `StreamBuilderBase.afterError` | `M L73C3` | `P current S` · `P error Object` · `P stackTrace StackTrace` | — |
| `StreamBuilderBase.afterDone` | `M L79C3` | `P current S` | — |
| `StreamBuilderBase.afterDisconnected` | `M L85C3` | `P current S` | — |
| `StreamBuilderBase.build` | `Ma L91C3` | `P context BuildContext` · `P currentSummary S` | — |
| `StreamBuilderBase.createState` | `M L94C3` | — | — |
| [`StretchEffect.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/stretch_effect.dart#L24) | <a id="args-stretcheffect"></a> `C L24C3` | `n key Key? ↑∅` · `n stretchStrength double =0.0` · `N axis Axis` · `N child Widget` | `a34C8` |
| `StretchEffect.build` | `M L91C3` | `P context BuildContext` | — |
| [`StretchingOverscrollIndicator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overscroll_indicator.dart#L661) | <a id="args-stretchingoverscrollindicator"></a> `C L661C3` | `n key Key? ↑∅` · `N axisDirection AxisDirection` · `n notificationPredicate ScrollNotificationPredicate bool Function(ScrollNotification) F042 =fn defaultScrollNotificationPredicate` · `n clipBehavior Clip =Clip.hardEdge` · `n child Widget?` | — |
| `StretchingOverscrollIndicator.createState` | `M L696C3` | — | — |
| `StretchingOverscrollIndicator.debugFillProperties` | `M L699C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SystemContextMenu.editableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L67) | <a id="args-systemcontextmenu"></a> `F L67C3` | `n key Key?` · `N editableTextState EditableTextState` · `n items List<IOSSystemContextMenuItem>?` | — |
| `SystemContextMenu.isSupported` | `Ms L122C3` | `P context BuildContext` | — |
| `SystemContextMenu.isSupportedByField` | `Ms L135C3` | `P editableTextState EditableTextState` | — |
| `SystemContextMenu.getDefaultItems` | `Ms L150C3` | `P editableTextState EditableTextState` | — |
| `SystemContextMenu.createState` | `M L196C3` | — | — |
| [`SystemTextScaler.scale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2526) | `M L2526C3` | `P fontSize double` | — |
| `SystemTextScaler.==` | `M L2543C3` | `P other Object` | — |
| `SystemTextScaler.toString` | `M L2562C3` | — | — |
