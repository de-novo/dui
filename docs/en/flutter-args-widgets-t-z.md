English | [简体中文](../zh-CN/flutter-args-widgets-t-z.md) | [한국어](../ko/flutter-args-widgets-t-z.md)

# Flutter arguments · `widgets T–Z`

[Lookup and notation](flutter-arguments.md) · [Callback IDs](flutter-signatures.md) · [Enums](flutter-enums.md) · [Checks](flutter-checks.md)

Flutter 3.50.4. Each group links its first declaration. Read lines and columns in that file. `N` and `P` are required named and positional inputs. `n` and `p` are optional. `↑` follows a super parameter, `→` a factory target, `∅` no expression there, `?` an implementation to inspect. `a` and `t` in the last column locate assertions and throws.

## widgets · T

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Table.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/table.dart#L119) | <a id="args-table"></a> `C L119C3` | `n key Key? ↑∅` · `n children List<TableRow> =list[]` · `n columnWidths Map<int, TableColumnWidth>?` · `n defaultColumnWidth TableColumnWidth =FlexColumnWidth()` · `n textDirection TextDirection?` · `n border TableBorder?` · `n defaultVerticalAlignment TableCellVerticalAlignment =TableCellVerticalAlignment.top` · `n textBaseline TextBaseline?` | `a129C8 a133C8 t!+139C12 a146C8 t!+150C14 t!+157C14 a168C5` |
| `Table.createElement` | `M L242C3` | — | — |
| `Table.createRenderObject` | `M L245C3` | `P context BuildContext` | `a247C5` |
| `Table.updateRenderObject` | `M L262C3` | `P context BuildContext` · `P renderObject RenderTable` | `a264C5 a265C5 a266C5` |
| [`TableCell.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/table.dart#L440) | <a id="args-tablecell"></a> `C L440C3` | `n key Key? ↑∅` · `n verticalAlignment TableCellVerticalAlignment?` · `N child Widget` | — |
| `TableCell.build` | `M L449C3` | `P context BuildContext` | — |
| [`TableRow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/table.dart#L39) | `C L39C3` | `n key LocalKey?` · `n decoration Decoration?` · `n children List<Widget> =list[]` | — |
| `TableRow.toString` | `M L59C3` | — | — |
| [`TapRegion.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/tap_region.dart#L467) | <a id="args-tapregion"></a> `C L467C3` | `n key Key? ↑∅` · `N child Widget?` · `n enabled bool =true` · `n behavior HitTestBehavior =HitTestBehavior.deferToChild` · `n onTapOutside TapRegionCallback void Function(PointerDownEvent)? F011` · `n onTapInside TapRegionCallback void Function(PointerDownEvent)? F011` · `n onTapUpOutside TapRegionUpCallback void Function(PointerUpEvent)? F021` · `n onTapUpInside TapRegionUpCallback void Function(PointerUpEvent)? F021` · `n groupId Object?` · `n consumeOutsideTaps bool =false` · `n debugLabel String?` | — |
| `TapRegion.createRenderObject` | `M L574C3` | `P context BuildContext` | — |
| `TapRegion.updateRenderObject` | `M L592C3` | `P context BuildContext` · `P renderObject RenderTapRegion` | — |
| `TapRegion.debugFillProperties` | `M L611C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TapRegionRegistry.registerTapRegion`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/tap_region.dart#L61) | `Ma L61C3` | `P region RenderTapRegion` | — |
| `TapRegionRegistry.unregisterTapRegion` | `Ma L64C3` | `P region RenderTapRegion` | — |
| `TapRegionRegistry.of` | `Ms L67C3` | `P context BuildContext` | `a73C5 t!+75C9` |
| `TapRegionRegistry.maybeOf` | `Ms L88C3` | `P context BuildContext` | — |
| [`TapRegionSurface.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/tap_region.dart#L139) | <a id="args-tapregionsurface"></a> `C L139C3` | `n key Key? ↑∅` · `N child Widget` | — |
| `TapRegionSurface.createRenderObject` | `M L144C3` | `P context BuildContext` | — |
| `TapRegionSurface.updateRenderObject` | `M L149C3` | `P context BuildContext` · `P renderObject RenderProxyBoxWithHitTestBehavior` | — |
| [`Text.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L498) | <a id="args-text"></a> `C L498C3` | `P data String` · `n key Key? ↑∅` · `n style TextStyle?` · `n strutStyle StrutStyle?` · `n textAlign TextAlign?` · `n textDirection TextDirection?` · `n locale Locale?` · `n softWrap bool?` · `n overflow TextOverflow?` · `nd textScaleFactor double?` · `n textScaler TextScaler?` · `n maxLines int?` · `n semanticsLabel String?` · `n semanticsIdentifier String?` · `n textWidthBasis TextWidthBasis?` · `n textHeightBehavior TextHeightBehavior?` · `n hyphens Hyphens?` · `n selectionColor Color?` | `a532C8` |
| `Text.rich` | `C L537C3` | `P textSpan InlineSpan` · `n key Key? ↑∅` · `n style TextStyle?` · `n strutStyle StrutStyle?` · `n textAlign TextAlign?` · `n textDirection TextDirection?` · `n locale Locale?` · `n softWrap bool?` · `n overflow TextOverflow?` · `nd textScaleFactor double?` · `n textScaler TextScaler?` · `n maxLines int?` · `n semanticsLabel String?` · `n semanticsIdentifier String?` · `n textWidthBasis TextWidthBasis?` · `n textHeightBehavior TextHeightBehavior?` · `n hyphens Hyphens?` · `n selectionColor Color?` | `a570C8` |
| `Text.build` | `M L722C3` | `P context BuildContext` | — |
| `Text.debugFillProperties` | `M L822C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TextEditingController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L232) | `C L232C3` | `n text String?` | — |
| `TextEditingController.fromValue` | `C L257C3` | `P value TextEditingValue?` | `a262C7` |
| `TextEditingController.buildTextSpan` | `M L310C3` | `N context BuildContext` · `n style TextStyle?` · `N withComposing bool` | `a319C5` |
| `TextEditingController.clear` | `M L373C3` | — | — |
| `TextEditingController.clearComposing` | `M L389C3` | — | — |
| [`TextFieldTapRegion.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/tap_region.dart#L838) | <a id="args-textfieldtapregion"></a> `C L838C3` | `n key Key? ↑∅` · `N child Widget?` · `n enabled bool ↑=true` · `n onTapOutside TapRegionCallback void Function(PointerDownEvent)? F011 ↑∅` · `n onTapInside TapRegionCallback void Function(PointerDownEvent)? F011 ↑∅` · `n onTapUpOutside TapRegionUpCallback void Function(PointerUpEvent)? F021 ↑∅` · `n onTapUpInside TapRegionUpCallback void Function(PointerUpEvent)? F021 ↑∅` · `n consumeOutsideTaps bool ↑=false` · `n debugLabel String? ↑∅` · `n groupId Object? =type EditableText` | — |
| [`TextMagnifierConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/magnifier.dart#L106) | `C L106C3` | `n magnifierBuilder MagnifierBuilder Widget? Function(BuildContext, MagnifierController, ValueNotifier<MagnifierInfo>)? F277` · `n shouldDisplayHandlesInMagnifier bool =true` | — |
| [`TextSelectionControls.buildHandle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L98) | `Ma L98C3` | `P context BuildContext` · `P type TextSelectionHandleType` · `P textLineHeight double` · `p onTap VoidCallback void Function()? F001 ?` | — |
| `TextSelectionControls.getHandleAnchor` | `Ma L114C3` | `P type TextSelectionHandleType` · `P textLineHeight double` | — |
| `TextSelectionControls.buildToolbar` | `Mad L119C3` | `P context BuildContext` · `P globalEditableRegion Rect` · `P textLineHeight double` · `P selectionMidpoint Offset` · `P endpoints List<TextSelectionPoint>` · `P delegate TextSelectionDelegate` · `P clipboardStatus ValueListenable<ClipboardStatus>?` · `P lastSecondaryTapDownPosition Offset?` | — |
| `TextSelectionControls.getHandleSize` | `Ma L147C3` | `P textLineHeight double` | — |
| `TextSelectionControls.canCut` | `Md L150C3` | `P delegate TextSelectionDelegate` | — |
| `TextSelectionControls.canCopy` | `Md L166C3` | `P delegate TextSelectionDelegate` | — |
| `TextSelectionControls.canPaste` | `Md L181C3` | `P delegate TextSelectionDelegate` | — |
| `TextSelectionControls.canSelectAll` | `Md L198C3` | `P delegate TextSelectionDelegate` | — |
| `TextSelectionControls.handleCut` | `Md L214C3` | `P delegate TextSelectionDelegate` | — |
| `TextSelectionControls.handleCopy` | `Md L226C3` | `P delegate TextSelectionDelegate` | — |
| `TextSelectionControls.handlePaste` | `Md L238C3` | `P delegate TextSelectionDelegate` | — |
| `TextSelectionControls.handleSelectAll` | `Md L255C3` | `P delegate TextSelectionDelegate` | — |
| [`TextSelectionGestureDetector.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L3457) | <a id="args-textselectiongesturedetector"></a> `C L3457C3` | `n key Key? ↑∅` · `n onTapTrackStart VoidCallback void Function()? F001` · `n onTapTrackReset VoidCallback void Function()? F001` · `n onTapDown GestureTapDragDownCallback void Function(TapDragDownDetails)? F112` · `n onForcePressStart GestureForcePressStartCallback void Function(ForcePressDetails)? F051` · `n onForcePressEnd GestureForcePressEndCallback void Function(ForcePressDetails)? F051` · `n onSecondaryTap GestureTapCallback void Function()? F001` · `n onSecondaryTapDown GestureTapDownCallback void Function(TapDownDetails)? F022` · `n onSingleTapUp GestureTapDragUpCallback void Function(TapDragUpDetails)? F323` · `n onSingleTapCancel GestureCancelCallback void Function()? F001` · `n onUserTap GestureTapCallback void Function()? F001` · `n onSingleLongTapStart GestureLongPressStartCallback void Function(LongPressStartDetails)? F073` · `n onSingleLongTapMoveUpdate GestureLongPressMoveUpdateCallback void Function(LongPressMoveUpdateDetails)? F072` · `n onSingleLongTapEnd GestureLongPressEndCallback void Function(LongPressEndDetails)? F071` · `n onSingleLongTapCancel GestureLongPressCancelCallback void Function()? F001` · `n onDoubleTapDown GestureTapDragDownCallback void Function(TapDragDownDetails)? F112` · `n onTripleTapDown GestureTapDragDownCallback void Function(TapDragDownDetails)? F112` · `n onDragSelectionStart GestureTapDragStartCallback void Function(TapDragStartDetails)? F322` · `n onDragSelectionUpdate GestureTapDragUpdateCallback void Function(TapDragUpdateDetails)? F324` · `n onDragSelectionEnd GestureTapDragEndCallback void Function(TapDragEndDetails)? F321` · `n onUserTapAlwaysCalled bool =false` · `n behavior HitTestBehavior?` · `N child Widget` | — |
| `TextSelectionGestureDetector.createState` | `M L3583C3` | — | — |
| [`TextSelectionGestureDetectorBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L2235) | `C L2235C3` | `N delegate TextSelectionGestureDetectorBuilderDelegate` | — |
| `TextSelectionGestureDetectorBuilder.onTapTrackStart` | `Mp L2443C3` | — | — |
| `TextSelectionGestureDetectorBuilder.onTapTrackReset` | `Mp L2456C3` | — | — |
| `TextSelectionGestureDetectorBuilder.onTapDown` | `Mp L2467C3` | `P details TapDragDownDetails` | — |
| `TextSelectionGestureDetectorBuilder.onForcePressStart` | `Mp L2552C3` | `P details ForcePressDetails` | `a2565C5` |
| `TextSelectionGestureDetectorBuilder.onForcePressEnd` | `Mp L2577C3` | `P details ForcePressDetails` | `a2590C5` |
| `TextSelectionGestureDetectorBuilder.onUserTap` | `Mp L2607C3` | — | — |
| `TextSelectionGestureDetectorBuilder.onSingleTapUp` | `Mp L2623C3` | `P details TapDragUpDetails` | — |
| `TextSelectionGestureDetectorBuilder.onSingleTapCancel` | `Mp L2740C3` | — | — |
| `TextSelectionGestureDetectorBuilder.onSingleLongTapStart` | `Mp L2753C3` | `P details LongPressStartDetails` | — |
| `TextSelectionGestureDetectorBuilder.onSingleLongTapMoveUpdate` | `Mp L2813C3` | `P details LongPressMoveUpdateDetails` | — |
| `TextSelectionGestureDetectorBuilder.onSingleLongTapEnd` | `Mp L2877C3` | `P details LongPressEndDetails` | — |
| `TextSelectionGestureDetectorBuilder.onSingleLongTapCancel` | `Mp L2893C3` | — | — |
| `TextSelectionGestureDetectorBuilder.onSecondaryTap` | `Mp L2906C3` | — | — |
| `TextSelectionGestureDetectorBuilder.onSecondaryTapDown` | `Mp L2935C3` | `P details TapDownDetails` | — |
| `TextSelectionGestureDetectorBuilder.onDoubleTapDown` | `Mp L2958C3` | `P details TapDragDownDetails` | — |
| `TextSelectionGestureDetectorBuilder.onTripleTapDown` | `Mp L3059C3` | `P details TapDragDownDetails` | — |
| `TextSelectionGestureDetectorBuilder.onDragSelectionStart` | `Mp L3093C3` | `P details TapDragStartDetails` | — |
| `TextSelectionGestureDetectorBuilder.onDragSelectionUpdate` | `Mp L3185C3` | `P details TapDragUpdateDetails` | — |
| `TextSelectionGestureDetectorBuilder.onDragSelectionEnd` | `Mp L3383C3` | `P details TapDragEndDetails` | — |
| `TextSelectionGestureDetectorBuilder.buildGestureDetector` | `M L3409C3` | `n key Key?` · `n behavior HitTestBehavior?` · `N child Widget` | — |
| [`TextSelectionHandleControls.buildToolbar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L4022) | `M L4022C3` | `P context BuildContext` · `P globalEditableRegion Rect` · `P textLineHeight double` · `P selectionMidpoint Offset` · `P endpoints List<TextSelectionPoint>` · `P delegate TextSelectionDelegate` · `P clipboardStatus ValueListenable<ClipboardStatus>?` · `P lastSecondaryTapDownPosition Offset?` | — |
| `TextSelectionHandleControls.canCut` | `M L4034C3` | `P delegate TextSelectionDelegate` | — |
| `TextSelectionHandleControls.canCopy` | `M L4037C3` | `P delegate TextSelectionDelegate` | — |
| `TextSelectionHandleControls.canPaste` | `M L4040C3` | `P delegate TextSelectionDelegate` | — |
| `TextSelectionHandleControls.canSelectAll` | `M L4043C3` | `P delegate TextSelectionDelegate` | — |
| `TextSelectionHandleControls.handleCut` | `M L4046C3` | `P delegate TextSelectionDelegate` · `p clipboardStatus ClipboardStatusNotifier?` | — |
| `TextSelectionHandleControls.handleCopy` | `M L4049C3` | `P delegate TextSelectionDelegate` · `p clipboardStatus ClipboardStatusNotifier?` | — |
| `TextSelectionHandleControls.handlePaste` | `M L4052C3` | `P delegate TextSelectionDelegate` | — |
| `TextSelectionHandleControls.handleSelectAll` | `M L4055C3` | `P delegate TextSelectionDelegate` | — |
| [`TextSelectionOverlay.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L331) | `C L331C3` | `N value TextEditingValue` · `N context BuildContext` · `n debugRequiredFor Widget?` · `N toolbarLayerLink LayerLink` · `N startHandleLayerLink LayerLink` · `N endHandleLayerLink LayerLink` · `N renderObject RenderEditable` · `n selectionControls TextSelectionControls?` · `n handlesVisible bool =false` · `N selectionDelegate TextSelectionDelegate` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n onSelectionHandleTapped VoidCallback void Function()? F001` · `n clipboardStatus ClipboardStatusNotifier?` · `n contextMenuBuilder WidgetBuilder Widget Function(BuildContext)? F013` · `N magnifierConfiguration TextMagnifierConfiguration` | `a351C5` |
| `TextSelectionOverlay.showHandles` | `M L449C3` | — | — |
| `TextSelectionOverlay.hideHandles` | `M L455C3` | — | — |
| `TextSelectionOverlay.showToolbar` | `M L458C3` | — | `a464C5 a479C5` |
| `TextSelectionOverlay.showSpellCheckSuggestionsToolbar` | `M L484C3` | `P spellCheckSuggestionsToolbarBuilder WidgetBuilder Widget Function(BuildContext) F005` | `a488C5` |
| `TextSelectionOverlay.showMagnifier` | `M L496C3` | `P positionToShow Offset` | — |
| `TextSelectionOverlay.updateMagnifier` | `M L509C3` | `P positionToShow Offset` | — |
| `TextSelectionOverlay.hideMagnifier` | `M L522C3` | — | — |
| `TextSelectionOverlay.update` | `M L527C3` | `P newValue TextEditingValue` | — |
| `TextSelectionOverlay.updateForScroll` | `M L605C3` | — | — |
| `TextSelectionOverlay.hide` | `M L641C3` | — | — |
| `TextSelectionOverlay.hideToolbar` | `M L644C3` | — | — |
| `TextSelectionOverlay.dispose` | `M L647C3` | — | `a649C5` |
| [`TextSelectionToolbarAnchors.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection_toolbar_anchors.dart#L22) | `C L22C3` | `N primaryAnchor Offset` · `n secondaryAnchor Offset?` | — |
| `TextSelectionToolbarAnchors.fromSelection` | `F L26C3` | `N renderBox RenderBox` · `N startGlyphHeight double` · `N endGlyphHeight double` · `N selectionEndpoints List<TextSelectionPoint>` | — |
| `TextSelectionToolbarAnchors.getSelectionRect` | `Ms L64C3` | `P renderBox RenderBox` · `P startGlyphHeight double` · `P endGlyphHeight double` · `P selectionEndpoints List<TextSelectionPoint>` | — |
| [`TextSelectionToolbarLayoutDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection_toolbar_layout_delegate.dart#L27) | `C L27C3` | `N anchorAbove Offset` · `N anchorBelow Offset` · `n fitsAbove bool?` | — |
| `TextSelectionToolbarLayoutDelegate.centerOn` | `Ms L55C3` | `P position double` · `P width double` · `P max double` | — |
| `TextSelectionToolbarLayoutDelegate.getConstraintsForChild` | `M L72C3` | `P constraints BoxConstraints` | — |
| `TextSelectionToolbarLayoutDelegate.getPositionForChild` | `M L77C3` | `P size Size` · `P childSize Size` | — |
| `TextSelectionToolbarLayoutDelegate.shouldRelayout` | `M L88C3` | `P oldDelegate TextSelectionToolbarLayoutDelegate` | — |
| [`TextStyleTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L214) | `C L214C3` | `n begin TextStyle? ↑∅` · `n end TextStyle? ↑∅` | — |
| `TextStyleTween.lerp` | `M L221C3` | `P t double` | — |
| [`Texture.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/texture.dart#L37) | <a id="args-texture"></a> `C L37C3` | `n key Key? ↑∅` · `N textureId int` · `n freeze bool =false` · `n filterQuality FilterQuality =FilterQuality.low` | — |
| `Texture.createRenderObject` | `M L62C3` | `P context BuildContext` | — |
| `Texture.updateRenderObject` | `M L66C3` | `P context BuildContext` · `P renderObject TextureBox` | — |
| [`TickerMode.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/ticker_provider.dart#L26) | <a id="args-tickermode"></a> `C L26C3` | `n key Key? ↑∅` · `N enabled bool` · `N child Widget` · `n forceFrames bool =false` | — |
| `TickerMode.of` | `Msd L60C3` | `P context BuildContext` | — |
| `TickerMode.getNotifier` | `Msd L84C3` | `P context BuildContext` | — |
| `TickerMode.valuesOf` | `Ms L124C3` | `P context BuildContext` | — |
| `TickerMode.getValuesNotifier` | `Ms L145C3` | `P context BuildContext` | — |
| `TickerMode.merge` | `Ms L190C3` | `n key Key?` · `n enabled bool?` · `n forceFrames bool?` · `N child Widget` | — |
| `TickerMode.createState` | `M L211C3` | — | — |
| [`TickerModeData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/ticker_provider.dart#L616) | `C L616C3` | `N enabled bool` · `N forceFrames bool` | — |
| `TickerModeData.==` | `M L637C3` | `P other Object` | — |
| [`TickerProviderStateMixin.createTicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/ticker_provider.dart#L453) | `M L453C3` | `P onTick TickerCallback void Function(Duration) F037` | `a459C5` |
| `TickerProviderStateMixin.activate` | `M L482C3` | — | — |
| `TickerProviderStateMixin.dispose` | `M L511C3` | — | `a513C5 t!+517C13` |
| `TickerProviderStateMixin.debugFillProperties` | `M L541C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`Title.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/title.dart#L13) | <a id="args-title"></a> `C L13C3` | `n key Key? ↑∅` · `n title String =""` · `N color Color` · `N child Widget` | `a19C7` |
| `Title.createState` | `M L34C3` | — | — |
| [`TitleEvaluation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart#L893) | `Cu L893C3` | — | — |
| `TitleEvaluation.evaluate` | `Mu L899C3` | `P binding WidgetsBinding` | — |
| [`ToggleablePainter.paintRadialReaction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/toggleable.dart#L620) | `M L620C3` | `N canvas Canvas` · `n offset Offset =Offset.zero` · `N origin Offset` | — |
| `ToggleablePainter.dispose` | `M L654C3` | — | — |
| `ToggleablePainter.shouldRepaint` | `M L663C3` | `P oldDelegate CustomPainter` | — |
| `ToggleablePainter.hitTest` | `M L666C3` | `P position Offset` | — |
| `ToggleablePainter.shouldRebuildSemantics` | `M L672C3` | `P oldDelegate CustomPainter` | — |
| `ToggleablePainter.toString` | `M L675C3` | — | — |
| [`ToggleableStateMixin.initState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/toggleable.dart#L151) | `M L151C3` | — | — |
| `ToggleableStateMixin.animateToValue` | `M L189C3` | — | — |
| `ToggleableStateMixin.dispose` | `M L213C3` | — | — |
| `ToggleableStateMixin.buildToggleable` | `M L309C3` | `n focusNode FocusNode?` · `n onFocusChange ValueChanged void Function(bool)? F002` · `n autofocus bool =false` · `n mouseCursor WidgetStateProperty<MouseCursor>?` · `N size Size` · `N painter CustomPainter` | — |
| `ToggleableStateMixin.buildToggleableWithChild` | `M L351C3` | `n focusNode FocusNode?` · `n onFocusChange ValueChanged void Function(bool)? F002` · `n autofocus bool =false` · `n mouseCursor WidgetStateProperty<MouseCursor>?` · `N child Widget` | — |
| [`ToolbarItemsParentData.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_selection.dart#L63) | `M L63C3` | — | — |
| [`ToolbarOptions.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L426) | `Cd L426C3` | `n copy bool =false` · `n cut bool =false` · `n paste bool =false` · `n selectAll bool =false` | — |
| [`TooltipPositionContext.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/raw_tooltip.dart#L69) | `C L69C3` | `N target Offset` · `N targetSize Size` · `N tooltipSize Size` · `N verticalOffset double` · `n preferBelow bool =true` · `n overlaySize Size =Size.infinite` | — |
| `TooltipPositionContext.==` | `M L97C3` | `P other Object` | — |
| [`TooltipWindow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1703) | `Cu L1703C3` | `n key Key? ↑∅` · `N controller TooltipWindowController` · `N child Widget` | `t1715C7` |
| `TooltipWindow.build` | `Mu L1731C3` | `P context BuildContext` | — |
| [`TooltipWindowController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L786) | `Fu L786C3` | `N parent BaseWindowController` · `N anchorRect Rect` · `N positioner WindowPositioner` · `n constraints BoxConstraints =BoxConstraints()` · `n delegate TooltipWindowControllerDelegate?` | `t816C7` |
| `TooltipWindowController.empty` | `Cpu L831C3` | — | — |
| `TooltipWindowController.setConstraints` | `Mau L853C3` | `P constraints BoxConstraints` | — |
| `TooltipWindowController.updatePosition` | `Mau L865C3` | `n anchorRect Rect? ?` · `n positioner WindowPositioner? ?` | — |
| [`TooltipWindowControllerDelegate.onWindowDestroyed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L743) | `Mu L743C3` | — | `t749C7` |
| [`TooltipWindowControllerLinux.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_linux.dart#L834) | `Cu L834C3` | `N owner WindowingOwnerLinux` · `N delegate TooltipWindowControllerDelegate` · `N constraints BoxConstraints` · `N anchorRect Rect` · `N positioner WindowPositioner` · `N parent BaseWindowController` | — |
| [`TooltipWindowControllerMacOS.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_macos.dart#L320) | `Cu L320C3` | `N owner WindowingOwnerMacOS` · `N delegate TooltipWindowControllerDelegate` · `N contentSizeConstraints BoxConstraints` · `N parent BaseWindowController` · `N anchorRect Rect` · `N positioner WindowPositioner` | — |
| `TooltipWindowControllerMacOS.updatePosition` | `Mu L344C3` | `n anchorRect Rect?` · `n positioner WindowPositioner?` | — |
| `TooltipWindowControllerMacOS.setConstraints` | `Mu L396C3` | `P constraints BoxConstraints` | — |
| [`TooltipWindowControllerWin32.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_win32.dart#L864) | `Cu L864C3` | `N owner WindowingOwnerWin32` · `N delegate TooltipWindowControllerDelegate` · `N contentSizeConstraints BoxConstraints` · `N parent BaseWindowController` · `N anchorRect Rect` · `N positioner WindowPositioner` | `t895C7` |
| `TooltipWindowControllerWin32.destroy` | `Mu L941C3` | — | — |
| `TooltipWindowControllerWin32.updatePosition` | `Mu L953C3` | `n anchorRect Rect?` · `n positioner WindowPositioner?` | — |
| `TooltipWindowControllerWin32.handleWindowsMessage` | `Mu L965C3` | `P view FlutterView` · `P windowHandle Pointer<Void> (HWND)` · `P message int` · `P wParam int` · `P lParam int` | — |
| `TooltipWindowControllerWin32.setConstraints` | `Mu L1011C3` | `P constraints BoxConstraints` | — |
| [`TrackingScrollController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L393) | `C L393C3` | `n initialScrollOffset double ↑=0.0` · `n keepScrollOffset bool ↑=true` · `n debugLabel String? ↑∅` · `n onAttach ScrollControllerCallback void Function(ScrollPosition)? F038 ↑∅` · `n onDetach ScrollControllerCallback void Function(ScrollPosition)? F038 ↑∅` | — |
| `TrackingScrollController.attach` | `M L421C3` | `P position ScrollPosition` | `a424C5` |
| `TrackingScrollController.detach` | `M L432C3` | `P position ScrollPosition` | `a435C5` |
| `TrackingScrollController.dispose` | `M L446C3` | — | `a449C7` |
| [`Transform.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1600) | <a id="args-transform"></a> `C L1600C3` | `n key Key? ↑∅` · `N transform Matrix4` · `n origin Offset?` · `n alignment AlignmentGeometry?` · `n transformHitTests bool =true` · `n filterQuality FilterQuality?` · `n child Widget? ↑∅` | — |
| `Transform.rotate` | `C L1611C3` | `n key Key? ↑∅` · `N angle double` · `n origin Offset?` · `n alignment AlignmentGeometry? =Alignment.center` · `n transformHitTests bool =true` · `n filterQuality FilterQuality?` · `n child Widget? ↑∅` | — |
| `Transform.translate` | `C L1647C3` | `n key Key? ↑∅` · `N offset Offset` · `n transformHitTests bool =true` · `n filterQuality FilterQuality?` · `n child Widget? ↑∅` | — |
| `Transform.scale` | `C L1676C3` | `n key Key? ↑∅` · `n scale double?` · `n scaleX double?` · `n scaleY double?` · `n origin Offset?` · `n alignment AlignmentGeometry? =Alignment.center` · `n transformHitTests bool =true` · `n filterQuality FilterQuality?` · `n child Widget? ↑∅` | `a1724C8 a1728C8` |
| `Transform.flip` | `C L1734C3` | `n key Key? ↑∅` · `n flipX bool =false` · `n flipY bool =false` · `n origin Offset?` · `n transformHitTests bool =true` · `n filterQuality FilterQuality?` · `n child Widget? ↑∅` | — |
| `Transform.createRenderObject` | `M L1913C3` | `P context BuildContext` | — |
| `Transform.updateRenderObject` | `M L1925C3` | `P context BuildContext` · `P renderObject RenderTransform` | — |
| [`TransformationController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L1156) | `C L1156C3` | `p value Matrix4?` | — |
| `TransformationController.toScene` | `M L1162C3` | `P viewportPoint Offset` | — |
| [`TransitionDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L1040) | `C L1040C3` | — | — |
| `TransitionDelegate.resolve` | `Ma L1117C3` | `N newPageRouteHistory List<RouteTransitionRecord>` · `N locationToExitingPageRoute Map<RouteTransitionRecord?, RouteTransitionRecord>` · `N pageRouteToPagelessRoutes Map<RouteTransitionRecord?, List<RouteTransitionRecord>>` | — |
| [`TransitionRoute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L112) | `C L112C3` | `n settings RouteSettings? ↑∅` · `n requestFocus bool? ↑∅` | — |
| `TransitionRoute.debugTransitionCompleted` | `Mp L209C3` | — | `a219C5` |
| `TransitionRoute.createAnimationController` | `M L226C3` | — | `a233C5` |
| `TransitionRoute.createAnimation` | `M L244C3` | — | `a248C5 a249C5` |
| `TransitionRoute.createSimulation` | `M L255C3` | `N forward bool` | `a273C5` |
| `TransitionRoute.install` | `M L323C3` | — | `a325C5 a327C5 a329C5` |
| `TransitionRoute.didPush` | `M L336C3` | — | `a338C5 a342C5` |
| `TransitionRoute.didAdd` | `M L352C3` | — | `a354C5 a358C5` |
| `TransitionRoute.didReplace` | `M L363C3` | `P oldRoute Route<dynamic>?` | `a365C5 a369C5` |
| `TransitionRoute.didPop` | `M L376C3` | `P result T?` | `a378C5 a382C5` |
| `TransitionRoute.didPopNext` | `M L393C3` | `P nextRoute Route<dynamic>` | `a395C5 a399C5` |
| `TransitionRoute.didChangeNext` | `M L404C3` | `P nextRoute Route<dynamic>?` | `a406C5 a410C5` |
| `TransitionRoute.canTransitionTo` | `M L512C3` | `P nextRoute TransitionRoute<dynamic>` | — |
| `TransitionRoute.canTransitionFrom` | `M L538C3` | `P previousRoute TransitionRoute<dynamic>` | — |
| `TransitionRoute.handleStartBackGesture` | `M L565C3` | `n progress double =0.0` | `a567C5` |
| `TransitionRoute.handleUpdateBackGestureProgress` | `M L572C3` | `N progress double` | — |
| `TransitionRoute.handleCancelBackGesture` | `M L582C3` | — | — |
| `TransitionRoute.handleCommitBackGesture` | `M L587C3` | — | — |
| `TransitionRoute.dispose` | `M L627C3` | — | `a629C5 a630C5` |
| `TransitionRoute.toString` | `M L644C3` | — | — |
| [`TransposeCharactersIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L377) | `C L377C3` | — | — |
| [`TreeSliver.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L400) | <a id="args-treesliver"></a> `C L400C3` | `n key Key? ↑∅` · `N tree List<TreeSliverNode<T>>` · `n treeNodeBuilder TreeSliverNodeBuilder Widget Function(BuildContext, TreeSliverNode<Object?>, AnimationStyle) F261 =fn TreeSliver.defaultTreeNodeBuilder` · `n treeRowExtentBuilder TreeSliverRowExtentBuilder double Function(TreeSliverNode<Object?>, SliverLayoutDimensions) F290 =fn TreeSliver.defaultTreeRowExtentBuilder` · `n controller TreeSliverController?` · `n onNodeToggle TreeSliverNodeCallback void Function(TreeSliverNode<Object?>)? F326` · `n toggleAnimationStyle AnimationStyle?` · `n indentation TreeSliverIndentationType =TreeSliverIndentationType.standard` · `n addAutomaticKeepAlives bool =true` · `n addRepaintBoundaries bool =true` · `n addSemanticIndexes bool =true` · `n semanticIndexCallback SemanticIndexCallback int? Function(Widget, int) F069 =fn _kDefaultSemanticIndexCallback` · `n semanticIndexOffset int =0` · `n findChildIndexCallback int? Function(Key)? F009` | — |
| `TreeSliver.wrapChildToToggleNode` | `Ms L507C3` | `N node TreeSliverNode<Object?>` · `N child Widget` | — |
| `TreeSliver.defaultTreeRowExtentBuilder` | `Ms L533C3` | `P node TreeSliverNode<Object?>` · `P dimensions SliverLayoutDimensions` | — |
| `TreeSliver.defaultTreeNodeBuilder` | `Ms L543C3` | `P context BuildContext` · `P node TreeSliverNode<Object?>` · `P toggleAnimationStyle AnimationStyle` | — |
| `TreeSliver.createState` | `M L590C3` | — | — |
| [`TreeSliverController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L173) | `C L173C3` | — | — |
| `TreeSliverController.isExpanded` | `M L178C3` | `P node TreeSliverNode<Object?>` | `a187C5` |
| `TreeSliverController.isActive` | `M L191C3` | `P node TreeSliverNode<Object?>` | `a198C5` |
| `TreeSliverController.getNodeFor` | `M L202C3` | `P content Object?` | `a208C5` |
| `TreeSliverController.toggleNode` | `M L212C3` | `P node TreeSliverNode<Object?>` | `a219C5` |
| `TreeSliverController.expandNode` | `M L223C3` | `P node TreeSliverNode<Object?>` | `a240C5` |
| `TreeSliverController.expandAll` | `M L246C3` | — | `a248C5` |
| `TreeSliverController.collapseAll` | `M L252C3` | — | `a254C5` |
| `TreeSliverController.collapseNode` | `M L258C3` | `P node TreeSliverNode<Object?>` | `a275C5` |
| `TreeSliverController.getActiveIndexFor` | `M L281C3` | `P node TreeSliverNode<Object?>` | `a286C5` |
| `TreeSliverController.of` | `Ms L290C3` | `P context BuildContext` | `t315C5` |
| `TreeSliverController.maybeOf` | `Ms L343C3` | `P context BuildContext` | — |
| [`TreeSliverNode.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L32) | `C L32C3` | `P content T` · `n children List<TreeSliverNode<T>>?` · `n expanded bool =false` | — |
| `TreeSliverNode.toString` | `M L65C3` | — | — |
| [`TreeSliverStateMixin.isExpanded`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_tree.dart#L120) | `Ma L120C3` | `P node TreeSliverNode<T>` | — |
| `TreeSliverStateMixin.isActive` | `Ma L123C3` | `P node TreeSliverNode<T>` | — |
| `TreeSliverStateMixin.toggleNode` | `Ma L132C3` | `P node TreeSliverNode<T>` | — |
| `TreeSliverStateMixin.collapseAll` | `Ma L140C3` | — | — |
| `TreeSliverStateMixin.expandAll` | `Ma L143C3` | — | — |
| `TreeSliverStateMixin.getNodeFor` | `Ma L146C3` | `P content T` | — |
| `TreeSliverStateMixin.getActiveIndexFor` | `Ma L153C3` | `P node TreeSliverNode<T>` | — |
| [`TweenAnimationBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/tween_animation_builder.dart#L106) | <a id="args-tweenanimationbuilder"></a> `C L106C3` | `n key Key? ↑∅` · `N tween Tween<T>` · `N duration Duration` · `n curve Curve ↑=Curves.linear` · `N builder ValueWidgetBuilder Widget Function(BuildContext, T, Widget?) F093` · `n onEnd VoidCallback void Function()? F001 ↑∅` · `n child Widget?` | — |
| `TweenAnimationBuilder.createState` | `M L174C3` | — | — |
| [`TwoDimensionalChildBuilderDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L995) | `C L995C3` | `N builder TwoDimensionalIndexedWidgetBuilder Widget? Function(BuildContext, ChildVicinity) F276` · `n maxXIndex int?` · `n maxYIndex int?` · `n addRepaintBoundaries bool =true` · `n addAutomaticKeepAlives bool =true` | `a1003C8 a1004C8` |
| `TwoDimensionalChildBuilderDelegate.build` | `M L1103C3` | `P context BuildContext` · `P vicinity ChildVicinity` | — |
| `TwoDimensionalChildBuilderDelegate.shouldRebuild` | `M L1131C3` | `P oldDelegate TwoDimensionalChildDelegate` | — |
| [`TwoDimensionalChildDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L948) | `C L948C3` | — | — |
| `TwoDimensionalChildDelegate.build` | `Ma L955C3` | `P context BuildContext` · `P vicinity ChildVicinity` | — |
| `TwoDimensionalChildDelegate.shouldRebuild` | `Ma L967C3` | `P oldDelegate TwoDimensionalChildDelegate` | — |
| [`TwoDimensionalChildListDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L1167) | `C L1167C3` | `n addRepaintBoundaries bool =true` · `n addAutomaticKeepAlives bool =true` · `N children List<List<Widget>>` | — |
| `TwoDimensionalChildListDelegate.build` | `M L1196C3` | `P context BuildContext` · `P vicinity ChildVicinity` | — |
| `TwoDimensionalChildListDelegate.shouldRebuild` | `M L1216C3` | `P oldDelegate TwoDimensionalChildListDelegate` | — |
| [`TwoDimensionalScrollable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable.dart#L1847) | <a id="args-twodimensionalscrollable"></a> `C L1847C3` | `n key Key? ↑∅` · `N horizontalDetails ScrollableDetails` · `N verticalDetails ScrollableDetails` · `N viewportBuilder TwoDimensionalViewportBuilder Widget Function(BuildContext, ViewportOffset, ViewportOffset) F263` · `n incrementCalculator ScrollIncrementCalculator double Function(ScrollIncrementDetails)? F154` · `n restorationId String?` · `n excludeFromSemantics bool =false` · `n diagonalDragBehavior DiagonalDragBehavior =DiagonalDragBehavior.none` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n hitTestBehavior HitTestBehavior =HitTestBehavior.opaque` | — |
| `TwoDimensionalScrollable.createState` | `M L1918C3` | — | — |
| `TwoDimensionalScrollable.maybeOf` | `Ms L1921C3` | `P context BuildContext` | — |
| `TwoDimensionalScrollable.of` | `Ms L1948C3` | `P context BuildContext` | `a1974C5 t!+1976C9` |
| [`TwoDimensionalScrollableState.initState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollable.dart#L2036) | `Mp L2036C3` | — | — |
| `TwoDimensionalScrollableState.didUpdateWidget` | `Mp L2048C3` | `P oldWidget TwoDimensionalScrollable` | `a2059C9 a2060C9 a2066C9 a2076C9 a2077C9 a2083C9` |
| `TwoDimensionalScrollableState.build` | `Mp L2089C3` | `P context BuildContext` | `a2092C5 a2096C5` |
| `TwoDimensionalScrollableState.dispose` | `Mp L2151C3` | — | — |
| [`TwoDimensionalScrollView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L51) | `C L51C3` | `n key Key? ↑∅` · `n primary bool?` · `n mainAxis Axis =Axis.vertical` · `n verticalDetails ScrollableDetails =ScrollableDetails.vertical()` · `n horizontalDetails ScrollableDetails =ScrollableDetails.horizontal()` · `N delegate TwoDimensionalChildDelegate` · `nd cacheExtent double?` · `nd cacheExtentStyle CacheExtentStyle?` · `n scrollCacheExtent ScrollCacheExtent?` · `n diagonalDragBehavior DiagonalDragBehavior =DiagonalDragBehavior.none` · `n dragStartBehavior DragStartBehavior =DragStartBehavior.start` · `n keyboardDismissBehavior ScrollViewKeyboardDismissBehavior?` · `n clipBehavior Clip =Clip.hardEdge` · `n hitTestBehavior HitTestBehavior =HitTestBehavior.opaque` | — |
| `TwoDimensionalScrollView.buildViewport` | `Ma L152C3` | `P context BuildContext` · `P verticalOffset ViewportOffset` · `P horizontalOffset ViewportOffset` | — |
| `TwoDimensionalScrollView.build` | `M L165C3` | `P context BuildContext` | `a167C5 a171C5 a188C7` |
| `TwoDimensionalScrollView.debugFillProperties` | `M L238C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TwoDimensionalViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L137) | `C L137C3` | `n key Key? ↑∅` · `N verticalOffset ViewportOffset` · `N verticalAxisDirection AxisDirection` · `N horizontalOffset ViewportOffset` · `N horizontalAxisDirection AxisDirection` · `N delegate TwoDimensionalChildDelegate` · `N mainAxis Axis` · `nd cacheExtent double?` · `nd cacheExtentStyle CacheExtentStyle?` · `n scrollCacheExtent ScrollCacheExtent?` · `n clipBehavior Clip =Clip.hardEdge` | `a162C8 a166C8` |
| `TwoDimensionalViewport.createElement` | `M L247C3` | — | — |
| `TwoDimensionalViewport.createRenderObject` | `Ma L250C3` | `P context BuildContext` | — |
| `TwoDimensionalViewport.updateRenderObject` | `Ma L253C3` | `P context BuildContext` · `P renderObject RenderTwoDimensionalViewport` | — |
| [`TwoDimensionalViewportParentData.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L512) | `M L512C3` | — | — |

## widgets · U

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`UiKitView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L314) | <a id="args-uikitview"></a> `C L314C3` | `n key Key? ↑∅` · `N viewType String` · `n gestureBlockingPolicy UiKitViewGestureBlockingPolicy =UiKitViewGestureBlockingPolicy.fallbackToPluginDefault` · `n onPlatformViewCreated PlatformViewCreatedCallback void Function(int)? F004 ↑∅` · `n hitTestBehavior PlatformViewHitTestBehavior =PlatformViewHitTestBehavior.opaque` · `n layoutDirection TextDirection? ↑∅` · `n creationParams dynamic ↑∅` · `n creationParamsCodec MessageCodec<dynamic>? ↑∅` · `n gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>? ↑∅` | `a327C8` |
| `UiKitView.createState` | `M L332C3` | — | — |
| [`UnconstrainedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L3173) | <a id="args-unconstrainedbox"></a> `C L3173C3` | `n key Key? ↑∅` · `n child Widget?` · `n textDirection TextDirection?` · `n alignment AlignmentGeometry =Alignment.center` · `n constrainedAxis Axis?` · `n clipBehavior Clip =Clip.none` | — |
| `UnconstrainedBox.build` | `M L3226C3` | `P context BuildContext` | — |
| `UnconstrainedBox.debugFillProperties` | `M L3237C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`UndoHistory.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/undo_history.dart#L34) | <a id="args-undohistory"></a> `C L34C3` | `n key Key? ↑∅` · `n shouldChangeUndoStack bool Function(T?, T)? F288` · `N value ValueNotifier<T>` · `N onTriggered void Function(T) F077` · `N focusNode FocusNode` · `n undoStackModifier T Function(T)? F132` · `n controller UndoHistoryController?` · `N child Widget` | — |
| `UndoHistory.createState` | `M L87C3` | — | — |
| [`UndoHistoryController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/undo_history.dart#L362) | `C L362C3` | `n value UndoHistoryValue?` | — |
| `UndoHistoryController.undo` | `M L371C3` | — | — |
| `UndoHistoryController.redo` | `M L380C3` | — | — |
| `UndoHistoryController.dispose` | `M L389C3` | — | — |
| [`UndoHistoryState.undo`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/undo_history.dart#L117) | `M L117C3` | — | — |
| `UndoHistoryState.redo` | `M L135C3` | — | — |
| `UndoHistoryState.handlePlatformUndo` | `M L219C3` | `P direction UndoDirection` | — |
| `UndoHistoryState.initState` | `Mp L229C3` | — | — |
| `UndoHistoryState.didUpdateWidget` | `Mp L248C3` | `P oldWidget UndoHistory<T>` | — |
| `UndoHistoryState.dispose` | `Mp L271C3` | — | — |
| `UndoHistoryState.build` | `Mp L287C3` | `P context BuildContext` | — |
| [`UndoHistoryValue.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/undo_history.dart#L309) | `C L309C3` | `n canUndo bool =false` · `n canRedo bool =false` | — |
| `UndoHistoryValue.toString` | `M L324C3` | — | — |
| `UndoHistoryValue.==` | `M L328C3` | `P other Object` | — |
| [`UndoTextIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L351) | `C L351C3` | `P cause SelectionChangedCause` | — |
| [`UniqueWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/unique_widget.dart#L21) | `C L21C3` | `N key GlobalKey<T>` | — |
| `UniqueWidget.createState` | `Ma L27C3` | — | — |
| [`UnlabeledLeafNodeEvaluation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart#L830) | `Cu L830C3` | — | — |
| `UnlabeledLeafNodeEvaluation.evaluate` | `Mu L835C3` | `P binding WidgetsBinding` | — |
| [`UnmanagedRestorationScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration.dart#L195) | <a id="args-unmanagedrestorationscope"></a> `C L195C3` | `n key Key? ↑∅` · `n bucket RestorationBucket?` · `N child Widget` | — |
| `UnmanagedRestorationScope.updateShouldNotify` | `M L206C3` | `P oldWidget UnmanagedRestorationScope` | — |
| [`UpdateSelectionIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L361) | `C L361C3` | `P currentTextEditingValue TextEditingValue` · `P newSelection TextSelection` · `P cause SelectionChangedCause` | — |
| [`UserScrollNotification.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification.dart#L340) | `C L340C3` | `N metrics ScrollMetrics` · `N context BuildContext` · `N direction ScrollDirection` | — |
| `UserScrollNotification.debugFillDescription` | `M L358C3` | `P description List<String>` | — |

## widgets · V

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ValueListenableBuilder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/value_listenable_builder.dart#L72) | <a id="args-valuelistenablebuilder"></a> `C L72C3` | `n key Key? ↑∅` · `N valueListenable ValueListenable<T>` · `N builder ValueWidgetBuilder Widget Function(BuildContext, T, Widget?) F093` · `n child Widget?` | — |
| `ValueListenableBuilder.createState` | `M L105C3` | — | — |
| [`View.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/view.dart#L76) | <a id="args-view"></a> `C L76C3` | `n key Key? ↑∅` · `N view FlutterView` · `nd deprecatedDoNotUseWillBeRemovedWithoutNoticePipelineOwner PipelineOwner?` · `nd deprecatedDoNotUseWillBeRemovedWithoutNoticeRenderView RenderView?` · `N child Widget` | `a99C8 a103C8` |
| `View.maybeOf` | `Ms L120C3` | `P context BuildContext` | — |
| `View.of` | `Ms L140C3` | `P context BuildContext` | `a159C5 t!+185C9` |
| `View.pipelineOwnerOf` | `Ms L192C3` | `P context BuildContext` | — |
| `View.createState` | `M L203C3` | — | — |
| [`ViewAnchor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/view.dart#L705) | <a id="args-viewanchor"></a> `C L705C3` | `n key Key? ↑∅` · `n view Widget?` · `N child Widget` | — |
| `ViewAnchor.build` | `M L724C3` | `P context BuildContext` | — |
| [`ViewCollection.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/view.dart#L668) | <a id="args-viewcollection"></a> `C L668C3` | `n key Key? ↑∅` · `N views List<Widget>` | — |
| [`Viewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/viewport.dart#L57) | <a id="args-viewport"></a> `C L57C3` | `n key Key? ↑∅` · `n axisDirection AxisDirection =AxisDirection.down` · `n crossAxisDirection AxisDirection?` · `n anchor double =0.0` · `N offset ViewportOffset` · `n center Key?` · `nd cacheExtent double?` · `nd cacheExtentStyle CacheExtentStyle =CacheExtentStyle.pixel` · `n scrollCacheExtent ScrollCacheExtent?` · `n paintOrder SliverPaintOrder =SliverPaintOrder.firstIsTop` · `n clipBehavior Clip =Clip.hardEdge` · `n slivers List<Widget> =list[]` | `a82C8 a83C8` |
| `Viewport.getDefaultCrossAxisDirection` | `Ms L182C3` | `P context BuildContext` · `P axisDirection AxisDirection` | `a193C9 a205C9` |
| `Viewport.createRenderObject` | `M L218C3` | `P context BuildContext` | — |
| `Viewport.updateRenderObject` | `M L232C3` | `P context BuildContext` · `P renderObject RenderViewport` | — |
| `Viewport.createElement` | `M L245C3` | — | — |
| `Viewport.debugFillProperties` | `M L248C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ViewportElementMixin.onNotification`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification.dart#L53) | `M L53C3` | `P notification Notification` | — |
| [`ViewportNotificationMixin.debugFillDescription`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_notification.dart#L39) | `M L39C3` | `P description List<String>` | — |
| [`Violation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart#L76) | `Cu L76C3` | `P node SemanticsNode` · `P reason String` | — |
| [`Visibility.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L237) | <a id="args-visibility"></a> `C L237C3` | `n key Key? ↑∅` · `N child Widget` · `n replacement Widget =SizedBox.shrink()` · `n visible bool =true` · `n maintainState bool =false` · `n maintainAnimation bool =false` · `n maintainSize bool =false` · `n maintainSemantics bool =false` · `n maintainInteractivity bool =false` · `n maintainFocusability bool =false` | `a257C8 a261C8 a265C8 a269C8 a273C8` |
| `Visibility.maintain` | `C L278C3` | `n key Key? ↑∅` · `N child Widget` · `n visible bool =true` | — |
| `Visibility.of` | `Ms L423C3` | `P context BuildContext` | — |
| `Visibility.build` | `M L451C3` | `P context BuildContext` | `a461C7 a462C7 a463C7 a470C9 a471C9` |
| `Visibility.debugFillProperties` | `M L478C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`VoidCallbackAction.invoke`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1438) | `M L1438C3` | `P intent VoidCallbackIntent` | — |
| [`VoidCallbackIntent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1421) | `C L1421C3` | `P callback VoidCallback void Function() F003` | — |

## widgets · W

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`WeakMap.[]`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L4618) | `M L4618C3` | `P key K` | — |
| `WeakMap.[]=` | `M L4630C3` | `P key K` · `P value V` | — |
| `WeakMap.remove` | `M L4639C3` | `P key K` | — |
| `WeakMap.clear` | `M L4650C3` | — | — |
| [`Widget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L315) | `C L315C3` | `n key Key?` | — |
| `Widget.createElement` | `Map L342C3` | — | — |
| `Widget.toStringShort` | `M L353C3` | — | — |
| `Widget.debugFillProperties` | `M L360C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `Widget.==` | `M L366C3` | `P other Object` | — |
| `Widget.canUpdate` | `Ms L374C3` | `P oldWidget Widget` · `P newWidget Widget` | — |
| [`WidgetInspector.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L2840) | <a id="args-widgetinspector"></a> `C L2840C3` | `n key Key? ↑∅` · `N child Widget` · `N tapBehaviorButtonBuilder TapBehaviorButtonBuilder Widget Function(BuildContext, {required void Function() onPressed, required bool selectionOnTapEnabled, required String semanticsLabel})? F096` · `N exitWidgetSelectionButtonBuilder ExitWidgetSelectionButtonBuilder Widget Function(BuildContext, {required GlobalKey<State<StatefulWidget>> key, required void Function() onPressed, required String semanticsLabel})? F094` · `N moveExitWidgetSelectionButtonBuilder MoveExitWidgetSelectionButtonBuilder Widget Function(BuildContext, {required void Function() onPressed, required String semanticsLabel, bool usesDefaultAlignment})? F095` | — |
| `WidgetInspector.createState` | `M L2876C3` | — | — |
| [`WidgetInspectorService.registerServiceExtension`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L833) | `Mp L833C3` | `N name String` · `N callback ServiceExtensionCallback Future<Map<String, dynamic>> Function(Map<String, String>) F118` · `N registerExtension RegisterServiceExtensionCallback void Function({required Future<Map<String, dynamic>> Function(Map<String, String>) callback, required String name}) F116` | — |
| `WidgetInspectorService.forceRebuild` | `Mp L983C3` | — | — |
| `WidgetInspectorService.isStructuredErrorsEnabled` | `M L1037C3` | — | `a1045C5` |
| `WidgetInspectorService.initServiceExtensions` | `M L1056C3` | `P registerExtension RegisterServiceExtensionCallback void Function({required Future<Map<String, dynamic>> Function(Map<String, String>) callback, required String name}) F116` | `a1069C5 a1070C5 a+1112C13 a+1144C13 a+1276C9 a+1307C9 a+1308C9 a+1309C9` |
| `WidgetInspectorService.disposeAllGroups` | `Mpt L1358C3` | — | — |
| `WidgetInspectorService.resetAllState` | `Mpt L1371C3` | — | — |
| `WidgetInspectorService.disposeGroup` | `Mp L1384C3` | `P name String` | — |
| `WidgetInspectorService.toId` | `Mp L1409C3` | `P object Object?` · `P groupName String` | — |
| `WidgetInspectorService.isWidgetTreeReady` | `Mp L1441C3` | `p groupName String?` | — |
| `WidgetInspectorService.toObject` | `Mp L1448C3` | `P id String?` · `p groupName String?` | `t1461C7` |
| `WidgetInspectorService.toObjectForSourceLocation` | `Mp L1466C3` | `P id String` · `p groupName String?` | — |
| `WidgetInspectorService.disposeId` | `Mp L1484C3` | `P id String?` · `P groupName String` | `t1497C7 t1500C7` |
| `WidgetInspectorService.setPubRootDirectories` | `Mpd L1505C3` | `P pubRootDirectories List<String>` | — |
| `WidgetInspectorService.resetPubRootDirectories` | `Mpt L1520C3` | — | — |
| `WidgetInspectorService.addPubRootDirectories` | `Mp L1533C3` | `P pubRootDirectories List<String>` | — |
| `WidgetInspectorService.removePubRootDirectories` | `Mp L1554C3` | `P pubRootDirectories List<String>` | — |
| `WidgetInspectorService.pubRootDirectories` | `Mpt L1576C3` | `P parameters Map<String, String>` | — |
| `WidgetInspectorService.setSelectionById` | `Mp L1586C3` | `P id String?` · `p groupName String?` | — |
| `WidgetInspectorService.setSelection` | `Mp L1598C3` | `P object Object?` · `p groupName String?` | — |
| `WidgetInspectorService.devToolsInspectorUri` | `Mt L1675C3` | `P inspectorRef String` | `a1679C5 a1680C5 a1698C5` |
| `WidgetInspectorService.getParentChain` | `Mp L1704C3` | `P id String` · `P groupName String` | — |
| `WidgetInspectorService.getProperties` | `Mp L1867C3` | `P diagnosticsNodeId String` · `P groupName String` | — |
| `WidgetInspectorService.getChildren` | `M L1886C3` | `P diagnosticsNodeId String` · `P groupName String` | — |
| `WidgetInspectorService.getChildrenSummaryTree` | `M L1902C3` | `P diagnosticsNodeId String` · `P groupName String` | — |
| `WidgetInspectorService.objectToDiagnosticsNode` | `Mst L1925C3` | `P object Object?` | — |
| `WidgetInspectorService.getChildrenDetailsSubtree` | `M L1948C3` | `P diagnosticableId String` · `P groupName String` | — |
| `WidgetInspectorService.getRootWidget` | `M L2051C3` | `P groupName String` | — |
| `WidgetInspectorService.getRootWidgetSummaryTree` | `M L2064C3` | `P groupName String` | — |
| `WidgetInspectorService.getDetailsSubtree` | `M L2159C3` | `P diagnosticableId String` · `P groupName String` · `n subtreeDepth int =2` | — |
| `WidgetInspectorService.getSelectedWidget` | `Mp L2195C3` | `P previousSelectionId String?` · `P groupName String` | — |
| `WidgetInspectorService.screenshot` | `Mp L2204C3` | `P object Object?` · `N width double` · `N height double` · `n margin double =0.0` · `n maxPixelRatio double =1.0` · `n debugPaint bool =false` | `a2237C7` |
| `WidgetInspectorService.getSelectedSummaryWidget` | `M L2468C3` | `P previousSelectionId String?` · `P groupName String` | — |
| `WidgetInspectorService.isWidgetCreationTracked` | `M L2519C3` | — | — |
| `WidgetInspectorService.postEvent` | `Mp L2554C3` | `P eventKind String` · `P eventData Map<Object, Object?>` · `n stream String ="Extension"` | — |
| `WidgetInspectorService.inspect` | `Mp L2564C3` | `P object Object?` | — |
| `WidgetInspectorService.performReassemble` | `M L2616C3` | — | — |
| [`WidgetOrderTraversalPolicy.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1434) | `C L1434C3` | `n requestFocusCallback TraversalRequestFocusCallback void Function(FocusNode, {double? alignment, ScrollPositionAlignmentPolicy? alignmentPolicy, Curve? curve, Duration? duration})? F061 ↑∅` | — |
| `WidgetOrderTraversalPolicy.sortDescendants` | `M L1439C3` | `P descendants Iterable<FocusNode>` · `P currentNode FocusNode` | — |
| [`WidgetsApp.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L291) | <a id="args-widgetsapp"></a> `C L291C3` | `n key Key? ↑∅` · `n navigatorKey GlobalKey<NavigatorState>?` · `n onGenerateRoute RouteFactory Route<dynamic>? Function(RouteSettings)? F025` · `n onGenerateInitialRoutes InitialRouteListFactory List<Route<dynamic>> Function(String)? F086` · `n onUnknownRoute RouteFactory Route<dynamic>? Function(RouteSettings)? F025` · `n onNavigationNotification NotificationListenerCallback bool Function(NavigationNotification)? F048` · `n navigatorObservers List<NavigatorObserver> =list[]` · `n initialRoute String?` · `n pageRouteBuilder PageRouteFactory PageRoute<T> Function<T>(RouteSettings, Widget Function(BuildContext))? F219` · `n home Widget?` · `n routes Map<String, Widget Function(BuildContext)> =map[]` · `n builder TransitionBuilder Widget Function(BuildContext, Widget?)? F031` · `n title String?` · `n onGenerateTitle GenerateAppTitle String Function(BuildContext)? F046` · `n textStyle TextStyle?` · `N color Color` · `n locale Locale?` · `n localizationsDelegates Iterable<LocalizationsDelegate<dynamic>>?` · `n localeListResolutionCallback LocaleListResolutionCallback Locale? Function(List<Locale>?, Iterable<Locale>)? F029` · `n localeResolutionCallback LocaleResolutionCallback Locale? Function(Locale?, Iterable<Locale>)? F030` · `n supportedLocales Iterable<Locale> =list[Locale("en", "US")]` · `n showPerformanceOverlay bool =false` · `n showSemanticsDebugger bool =false` · `n debugShowWidgetInspector bool =false` · `n debugShowCheckedModeBanner bool =true` · `n exitWidgetSelectionButtonBuilder ExitWidgetSelectionButtonBuilder Widget Function(BuildContext, {required GlobalKey<State<StatefulWidget>> key, required void Function() onPressed, required String semanticsLabel})? F094` · `n moveExitWidgetSelectionButtonBuilder MoveExitWidgetSelectionButtonBuilder Widget Function(BuildContext, {required void Function() onPressed, required String semanticsLabel, bool usesDefaultAlignment})? F095` · `n tapBehaviorButtonBuilder TapBehaviorButtonBuilder Widget Function(BuildContext, {required void Function() onPressed, required bool selectionOnTapEnabled, required String semanticsLabel})? F096` · `n shortcuts Map<ShortcutActivator, Intent>?` · `n actions Map<Type, Action<Intent>>?` · `n restorationScopeId String?` · `nd useInheritedMediaQuery bool =false` | `a375C8 a380C8 a385C8 a399C8 a413C8 a419C8` |
| `WidgetsApp.router` | `C L426C3` | `n key Key? ↑∅` · `n routeInformationProvider RouteInformationProvider?` · `n routeInformationParser RouteInformationParser<Object>?` · `n routerDelegate RouterDelegate<Object>?` · `n routerConfig RouterConfig<Object>?` · `n backButtonDispatcher BackButtonDispatcher?` · `n builder TransitionBuilder Widget Function(BuildContext, Widget?)? F031` · `n title String?` · `n onGenerateTitle GenerateAppTitle String Function(BuildContext)? F046` · `n onNavigationNotification NotificationListenerCallback bool Function(NavigationNotification)? F048` · `n textStyle TextStyle?` · `N color Color` · `n locale Locale?` · `n localizationsDelegates Iterable<LocalizationsDelegate<dynamic>>?` · `n localeListResolutionCallback LocaleListResolutionCallback Locale? Function(List<Locale>?, Iterable<Locale>)? F029` · `n localeResolutionCallback LocaleResolutionCallback Locale? Function(Locale?, Iterable<Locale>)? F030` · `n supportedLocales Iterable<Locale> =list[Locale("en", "US")]` · `n showPerformanceOverlay bool =false` · `n showSemanticsDebugger bool =false` · `n debugShowWidgetInspector bool =false` · `n debugShowCheckedModeBanner bool =true` · `n exitWidgetSelectionButtonBuilder ExitWidgetSelectionButtonBuilder Widget Function(BuildContext, {required GlobalKey<State<StatefulWidget>> key, required void Function() onPressed, required String semanticsLabel})? F094` · `n moveExitWidgetSelectionButtonBuilder MoveExitWidgetSelectionButtonBuilder Widget Function(BuildContext, {required void Function() onPressed, required String semanticsLabel, bool usesDefaultAlignment})? F095` · `n tapBehaviorButtonBuilder TapBehaviorButtonBuilder Widget Function(BuildContext, {required void Function() onPressed, required bool selectionOnTapEnabled, required String semanticsLabel})? F096` · `n shortcuts Map<ShortcutActivator, Intent>?` · `n actions Map<Type, Action<Intent>>?` · `n restorationScopeId String?` · `nd useInheritedMediaQuery bool =false` | `a467C8 a!+469C12 a!+479C10 a!+483C10 a489C8` |
| `WidgetsApp.createState` | `M L1423C3` | — | — |
| [`WidgetsBinding.initInstances`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L465) | `M L465C3` | — | `a470C5 a484C5` |
| `WidgetsBinding.resetInternalState` | `Mt L551C3` | — | — |
| `WidgetsBinding.initServiceExtensions` | `M L684C3` | — | `t+764C13 t+783C15 t+791C15 t+801C15 a807C5` |
| `WidgetsBinding.addObserver` | `M L870C3` | `P observer WidgetsBindingObserver` | — |
| `WidgetsBinding.removeObserver` | `M L889C3` | `P observer WidgetsBindingObserver` | — |
| `WidgetsBinding.handleRequestAppExit` | `M L903C3` | — | — |
| `WidgetsBinding.handleMetricsChanged` | `M L933C3` | — | — |
| `WidgetsBinding.handleTextScaleFactorChanged` | `M L954C3` | — | — |
| `WidgetsBinding.handlePlatformBrightnessChanged` | `M L975C3` | — | — |
| `WidgetsBinding.handleAccessibilityFeaturesChanged` | `M L996C3` | — | — |
| `WidgetsBinding.handleLocaleChanged` | `Mpt L1017C3` | — | — |
| `WidgetsBinding.dispatchLocalesChanged` | `Mp L1029C3` | `P locales List<Locale>?` | — |
| `WidgetsBinding.dispatchAccessibilityFeaturesChanged` | `Mp L1056C3` | — | — |
| `WidgetsBinding.handlePopRoute` | `Mpt L1088C3` | — | — |
| `WidgetsBinding.handlePushRoute` | `Mpt L1257C3` | `P route String` | — |
| `WidgetsBinding.handleAppLifecycleStateChanged` | `M L1343C3` | `P state AppLifecycleState` | — |
| `WidgetsBinding.handleViewFocusChanged` | `M L1364C3` | `P event ViewFocusEvent` | — |
| `WidgetsBinding.handleMemoryPressure` | `M L1385C3` | — | — |
| `WidgetsBinding.drawFrame` | `M L1485C3` | — | `a1551C5 a1552C5 a1560C7 a+1563C9 a1588C7 a1594C7` |
| `WidgetsBinding.wrapWithDefaultView` | `M L1633C3` | `P rootWidget Widget` | `t1644C7` |
| `WidgetsBinding.scheduleAttachRootWidget` | `Mp L1666C3` | `P rootWidget Widget` | — |
| `WidgetsBinding.attachRootWidget` | `M L1677C3` | `P rootWidget Widget` | — |
| `WidgetsBinding.attachToBuildOwner` | `M L1690C3` | `P widget RootWidget` | — |
| `WidgetsBinding.performReassemble` | `M L1714C3` | — | `a1716C5` |
| `WidgetsBinding.computePlatformResolvedLocale` | `M L1727C3` | `P supportedLocales List<Locale>` | — |
| [`WidgetsBindingObserver.didPopRoute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L89) | `M L89C3` | — | — |
| `WidgetsBindingObserver.handleStartBackGesture` | `M L107C3` | `P backEvent PredictiveBackEvent` | — |
| `WidgetsBindingObserver.handleUpdateBackGestureProgress` | `M L128C3` | `P backEvent PredictiveBackEvent` | — |
| `WidgetsBindingObserver.handleCommitBackGesture` | `M L137C3` | — | — |
| `WidgetsBindingObserver.handleCancelBackGesture` | `M L148C3` | — | — |
| `WidgetsBindingObserver.handleStatusBarTap` | `M L158C3` | — | — |
| `WidgetsBindingObserver.didPushRoute` | `Md L174C3` | `P route String` | — |
| `WidgetsBindingObserver.didPushRouteInformation` | `M L189C3` | `P routeInformation RouteInformation` | — |
| `WidgetsBindingObserver.didChangeMetrics` | `M L216C3` | — | — |
| `WidgetsBindingObserver.didChangeTextScaleFactor` | `M L282C3` | — | — |
| `WidgetsBindingObserver.didChangePlatformBrightness` | `M L340C3` | — | — |
| `WidgetsBindingObserver.didChangeLocales` | `M L351C3` | `P locales List<Locale>?` | — |
| `WidgetsBindingObserver.didChangeAppLifecycleState` | `M L359C3` | `P state AppLifecycleState` | — |
| `WidgetsBindingObserver.didChangeViewFocus` | `M L373C3` | `P event ViewFocusEvent` | — |
| `WidgetsBindingObserver.didRequestAppExit` | `M L385C3` | — | — |
| `WidgetsBindingObserver.didHaveMemoryPressure` | `M L400C3` | — | — |
| `WidgetsBindingObserver.didChangeAccessibilityFeatures` | `M L406C3` | — | — |
| [`WidgetsFlutterBinding.ensureInitialized`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L2151) | `Ms L2151C3` | — | — |
| [`WidgetsLocalizations.of`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart#L228) | `Ms L228C3` | `P context BuildContext` | `a241C5` |
| [`WidgetSpan.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L72) | `C L72C3` | `N child Widget` · `n alignment PlaceholderAlignment ↑=PlaceholderAlignment.bottom` · `n baseline TextBaseline? ↑∅` · `n style TextStyle? ↑∅` | `a82C7` |
| `WidgetSpan.extractFromInlineSpan` | `Ms L89C3` | `P span InlineSpan` · `P textScaler TextScaler` | `a+128C7 a+135C9 a+136C9` |
| `WidgetSpan.build` | `M L148C3` | `P builder ParagraphBuilder` · `n textScaler TextScaler =TextScaler.noScaling` · `n dimensions List<PlaceholderDimensions>?` | `a162C5 a163C5 a168C5` |
| `WidgetSpan.visitChildren` | `M L182C3` | `P visitor InlineSpanVisitor bool Function(InlineSpan) F047` | — |
| `WidgetSpan.visitDirectChildren` | `M L186C3` | `P visitor InlineSpanVisitor bool Function(InlineSpan) F047` | — |
| `WidgetSpan.getSpanForPositionVisitor` | `M L189C3` | `P position TextPosition` · `P offset Accumulator` | — |
| `WidgetSpan.codeUnitAtVisitor` | `M L198C3` | `P index int` · `P offset Accumulator` | `a201C5` |
| `WidgetSpan.compareTo` | `M L206C3` | `P other InlineSpan` | — |
| `WidgetSpan.==` | `M L234C3` | `P other Object` | — |
| `WidgetSpan.getSpanForPosition` | `M L254C3` | `P position TextPosition` | `a257C5` |
| `WidgetSpan.debugAssertIsValid` | `M L261C3` | — | — |
| `WidgetSpan.debugFillProperties` | `M L276C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`WidgetState.isSatisfiedBy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L227) | `M L227C3` | `P states Set<WidgetState>` | — |
| [`WidgetStateBorderSide.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L503) | `C L503C3` | — | — |
| `WidgetStateBorderSide.resolveWith` | `F L507C3` | `P callback WidgetPropertyResolver BorderSide? Function(Set<WidgetState>) F185` | — |
| `WidgetStateBorderSide.fromMap` | `F L547C3` | `P map Map<WidgetStatesConstraint, BorderSide?> (WidgetStateMap)` | — |
| `WidgetStateBorderSide.resolve` | `Ma L570C3` | `P states Set<WidgetState>` | — |
| `WidgetStateBorderSide.lerp` | `Ms L576C3` | `P a WidgetStateProperty<BorderSide?>?` · `P b WidgetStateProperty<BorderSide?>?` · `P t double` | — |
| [`WidgetStateColor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L275) | `C L275C3` | `P defaultValue int` | — |
| `WidgetStateColor.resolveWith` | `F L279C3` | `P callback WidgetPropertyResolver Color Function(Set<WidgetState>) F187` | — |
| `WidgetStateColor.fromMap` | `F L289C3` | `P map Map<WidgetStatesConstraint, Color> (WidgetStateMap)` | — |
| `WidgetStateColor.resolve` | `Ma L298C3` | `P states Set<WidgetState>` | — |
| [`WidgetStateMapper.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L1001) | `C L1001C3` | `P map Map<WidgetStatesConstraint, T> (WidgetStateMap)` | — |
| `WidgetStateMapper.resolve` | `M L1007C3` | `P states Set<WidgetState>` | `t1018C7` |
| `WidgetStateMapper.==` | `M L1028C3` | `P other Object` | — |
| `WidgetStateMapper.toString` | `M L1036C3` | `n minLevel DiagnosticLevel =DiagnosticLevel.info` | — |
| `WidgetStateMapper.noSuchMethod` | `M L1041C3` | `P invocation Invocation` | `t1043C5` |
| `WidgetStateMapper.debugFillProperties` | `M L1062C3` | `P properties DiagnosticPropertiesBuilder` · `n prefix String =""` | — |
| [`WidgetStateMouseCursor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L364) | `C L364C3` | — | — |
| `WidgetStateMouseCursor.resolveWith` | `F L368C3` | `P callback WidgetPropertyResolver MouseCursor Function(Set<WidgetState>) F214` · `n debugDescription String →="WidgetStateMouseCursor()"` | — |
| `WidgetStateMouseCursor.fromMap` | `F L380C3` | `P map Map<WidgetStatesConstraint, MouseCursor> (WidgetStateMap)` | — |
| `WidgetStateMouseCursor.createSession` | `Mp L389C3` | `P device int` | — |
| `WidgetStateMouseCursor.resolve` | `Ma L395C3` | `P states Set<WidgetState>` | — |
| [`WidgetStateOutlinedBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L664) | `C L664C3` | — | — |
| `WidgetStateOutlinedBorder.resolveWith` | `F L668C3` | `P callback WidgetPropertyResolver OutlinedBorder? Function(Set<WidgetState>) F218` | — |
| `WidgetStateOutlinedBorder.fromMap` | `F L679C3` | `P map Map<WidgetStatesConstraint, OutlinedBorder?> (WidgetStateMap)` | — |
| `WidgetStateOutlinedBorder.resolve` | `Ma L691C3` | `P states Set<WidgetState>` | — |
| [`WidgetStateProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L822) | `C L822C3` | — | — |
| `WidgetStateProperty.fromMap` | `F L828C3` | `P map Map<WidgetStatesConstraint, T> (WidgetStateMap)` | — |
| `WidgetStateProperty.resolveAs` | `Ms L842C3` | `P value T` · `P states Set<WidgetState>` | — |
| `WidgetStateProperty.resolveWith` | `Ms L856C3` | `P callback WidgetPropertyResolver T Function(Set<WidgetState>) F231` | — |
| `WidgetStateProperty.all` | `Ms L861C3` | `P value T` | — |
| `WidgetStateProperty.lerp` | `Ms L872C3` | `P a WidgetStateProperty<T>?` · `P b WidgetStateProperty<T>?` · `P t double` · `P lerpFunction T? Function(T?, T?, double) F234` | — |
| `WidgetStateProperty.resolve` | `Ma L886C3` | `P states Set<WidgetState>` | — |
| [`WidgetStatePropertyAll.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L1078) | `C L1078C3` | `P value T` | — |
| `WidgetStatePropertyAll.resolve` | `M L1085C3` | `P states Set<WidgetState>` | — |
| `WidgetStatePropertyAll.toString` | `M L1088C3` | — | — |
| `WidgetStatePropertyAll.==` | `M L1097C3` | `P other Object` | — |
| [`WidgetStatesConstraint.isSatisfiedBy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L28) | `Ma L28C3` | `P states Set<WidgetState>` | — |
| `WidgetStatesConstraint.&` | `M L48C3` | `P other WidgetStatesConstraint` | — |
| <code>WidgetStatesConstraint.&#124;</code> | `M L51C3` | `P other WidgetStatesConstraint` | — |
| `WidgetStatesConstraint.~` | `M L54C3` | — | — |
| [`WidgetStatesController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L1141) | `C L1141C3` | `p value Set<WidgetState>?` | — |
| `WidgetStatesController.update` | `M L1144C3` | `P state WidgetState` · `P add bool` | — |
| [`WidgetStateTextStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L731) | `C L731C3` | — | — |
| `WidgetStateTextStyle.resolveWith` | `F L735C3` | `P callback WidgetPropertyResolver TextStyle Function(Set<WidgetState>) F236` | — |
| `WidgetStateTextStyle.fromMap` | `F L746C3` | `P map Map<WidgetStatesConstraint, TextStyle> (WidgetStateMap)` | — |
| `WidgetStateTextStyle.resolve` | `Ma L757C3` | `P states Set<WidgetState>` | — |
| [`WidgetToRenderBoxAdapter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7110) | <a id="args-widgettorenderboxadapter"></a> `C L7110C3` | `N renderBox RenderBox` · `n onBuild VoidCallback void Function()? F001` · `n onUnmount VoidCallback void Function()? F001` | — |
| `WidgetToRenderBoxAdapter.createRenderObject` | `M L7145C3` | `P context BuildContext` | — |
| `WidgetToRenderBoxAdapter.updateRenderObject` | `M L7148C3` | `P context BuildContext` · `P renderObject RenderBox` | — |
| `WidgetToRenderBoxAdapter.didUnmountRenderObject` | `M L7153C3` | `P renderObject RenderObject` | `a7155C5` |
| [`WillPopScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/will_pop_scope.dart#L26) | <a id="args-willpopscope"></a> `Cd L26C3` | `n key Key? ↑∅` · `N child Widget` · `N onWillPop WillPopCallback Future<bool> Function()? F120` | — |
| `WillPopScope.createState` | `M L45C3` | — | — |
| [`Window.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1558) | `Cu L1558C3` | `n key Key? ↑∅` · `N controller WindowController` · `N child Widget` | `t1570C7` |
| `Window.build` | `Mu L1586C3` | `P context BuildContext` | — |
| [`WindowController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L198) | `Fu L198C3` | `N size Size` · `n constraints BoxConstraints?` · `n title String?` · `n delegate WindowControllerDelegate?` | `t240C7 a244C7` |
| `WindowController.shrinkWrap` | `Fu L257C3` | `n resizable bool =false` · `n constraints BoxConstraints?` · `n title String?` · `n delegate WindowControllerDelegate?` | `t295C7` |
| `WindowController.empty` | `Cpu L309C3` | — | — |
| `WindowController.setSize` | `Mau L359C3` | `P size Size` | — |
| `WindowController.setConstraints` | `Mau L371C3` | `P constraints BoxConstraints` | — |
| `WindowController.setTitle` | `Mau L383C3` | `P title String` | — |
| `WindowController.activate` | `Mau L389C3` | — | — |
| `WindowController.setMaximized` | `Mau L402C3` | `P maximized bool` | — |
| `WindowController.setMinimized` | `Mau L412C3` | `P minimized bool` | — |
| `WindowController.setFullscreen` | `Mau L418C3` | `P fullscreen bool` · `n display Display? ?` | — |
| [`WindowControllerDelegate.onWindowCloseRequested`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L118) | `Mu L118C3` | `P controller WindowController` | `t131C7` |
| `WindowControllerDelegate.onWindowDestroyed` | `Mu L137C3` | — | `t147C7` |
| [`WindowControllerLinux.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_linux.dart#L687) | `Cu L687C3` | `N owner WindowingOwnerLinux` · `N delegate WindowControllerDelegate` · `n size Size?` · `n constraints BoxConstraints?` · `n title String?` · `n decorated bool =true` | — |
| `WindowControllerLinux.setMaximized` | `Mu L736C3` | `P maximized bool` | — |
| `WindowControllerLinux.setFullscreen` | `Mu L746C3` | `P fullscreen bool` · `n display Display?` | — |
| [`WindowControllerMacOS.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_macos.dart#L513) | `Cu L513C3` | `N owner WindowingOwnerMacOS` · `N delegate WindowControllerDelegate` · `N size Size?` · `N resizable bool` · `n constraints BoxConstraints?` · `n title String?` | — |
| `WindowControllerMacOS.setSize` | `Mu L556C3` | `P size Size` | — |
| `WindowControllerMacOS.setConstraints` | `Mu L563C3` | `P constraints BoxConstraints` | — |
| `WindowControllerMacOS.setTitle` | `Mu L570C3` | `P title String` | — |
| `WindowControllerMacOS.activate` | `Mu L583C3` | — | — |
| `WindowControllerMacOS.setMaximized` | `Mu L589C3` | `P maximized bool` | — |
| `WindowControllerMacOS.setMinimized` | `Mu L601C3` | `P minimized bool` | — |
| `WindowControllerMacOS.setFullscreen` | `Mu L617C3` | `P fullscreen bool` · `n display Display?` | — |
| [`WindowControllerWin32.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_win32.dart#L348) | `Cu L348C3` | `N owner WindowingOwnerWin32` · `N delegate WindowControllerDelegate` · `n size Size?` · `n constraints BoxConstraints?` · `n title String?` · `N resizable bool` | `t369C7 t384C7` |
| `WindowControllerWin32.setSize` | `Mu L443C3` | `P size Size?` | — |
| `WindowControllerWin32.setConstraints` | `Mu L450C3` | `P constraints BoxConstraints` | — |
| `WindowControllerWin32.setTitle` | `Mu L458C3` | `P title String` | — |
| `WindowControllerWin32.activate` | `Mu L466C3` | — | — |
| `WindowControllerWin32.setMaximized` | `Mu L473C3` | `P maximized bool` | — |
| `WindowControllerWin32.setMinimized` | `Mu L484C3` | `P minimized bool` | — |
| `WindowControllerWin32.setFullscreen` | `Mu L495C3` | `P fullscreen bool` · `n display Display?` | — |
| `WindowControllerWin32.destroy` | `Mu L522C3` | — | — |
| [`WindowEntry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L2510) | `Cu L2510C3` | `N controller BaseWindowController` · `N builder WidgetBuilder Widget Function(BuildContext) F005` | `t2520C7` |
| [`WindowingOwner.createWindowController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1349) | `Mau L1349C3` | `N delegate WindowControllerDelegate` · `n size Size? ?` · `n constraints BoxConstraints? ?` · `N resizable bool` · `n title String? ?` | — |
| `WindowingOwner.createDialogWindowController` | `Mau L1365C3` | `N delegate DialogWindowControllerDelegate` · `n size Size? ?` · `n constraints BoxConstraints? ?` · `N resizable bool` · `n parent BaseWindowController? ?` · `n title String? ?` | — |
| `WindowingOwner.createTooltipWindowController` | `Mau L1382C3` | `N delegate TooltipWindowControllerDelegate` · `N constraints BoxConstraints` · `N anchorRect Rect` · `N positioner WindowPositioner` · `N parent BaseWindowController` | — |
| `WindowingOwner.createPopupWindowController` | `Mau L1398C3` | `N delegate PopupWindowControllerDelegate` · `N constraints BoxConstraints` · `N anchorRect Rect` · `N positioner WindowPositioner` · `N parent BaseWindowController` | — |
| `WindowingOwner.createSatelliteWindowController` | `Mau L1414C3` | `N delegate SatelliteWindowControllerDelegate` · `N parent BaseWindowController` · `N initialPositioner WindowPositioner` · `n initialAnchorRect Rect? ?` · `n size Size? ?` · `n constraints BoxConstraints? ?` · `N resizable bool` · `n title String? ?` | — |
| [`WindowingOwnerLinux.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_linux.dart#L67) | `Cu L67C3` | — | `t80C7 t84C7 a87C5` |
| `WindowingOwnerLinux.createWindowController` | `Mu L106C3` | `n size Size?` · `n constraints BoxConstraints?` · `N resizable bool` · `n title String?` · `N delegate WindowControllerDelegate` | — |
| `WindowingOwnerLinux.createDialogWindowController` | `Mu L130C3` | `N delegate DialogWindowControllerDelegate` · `n size Size?` · `n constraints BoxConstraints?` · `N resizable bool` · `n parent BaseWindowController?` · `n title String?` | — |
| `WindowingOwnerLinux.createTooltipWindowController` | `Mu L156C3` | `N delegate TooltipWindowControllerDelegate` · `N constraints BoxConstraints` · `N anchorRect Rect` · `N positioner WindowPositioner` · `N parent BaseWindowController` | — |
| `WindowingOwnerLinux.createPopupWindowController` | `Mu L181C3` | `N delegate PopupWindowControllerDelegate` · `N constraints BoxConstraints` · `N anchorRect Rect` · `N positioner WindowPositioner` · `N parent BaseWindowController` | — |
| `WindowingOwnerLinux.createSatelliteWindowController` | `Mu L206C3` | `N delegate SatelliteWindowControllerDelegate` · `N parent BaseWindowController` · `N initialPositioner WindowPositioner` · `n initialAnchorRect Rect?` · `n size Size?` · `n constraints BoxConstraints?` · `n resizable bool =false` · `n title String?` | `t218C5` |
| [`WindowingOwnerMacOS.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_macos.dart#L65) | `Cu L65C3` | — | `t75C7 t79C7 a82C5` |
| `WindowingOwnerMacOS.createWindowController` | `Mu L88C3` | `N delegate WindowControllerDelegate` · `n size Size?` · `n constraints BoxConstraints?` · `N resizable bool` · `n title String?` | — |
| `WindowingOwnerMacOS.createDialogWindowController` | `Mu L107C3` | `N delegate DialogWindowControllerDelegate` · `n size Size?` · `n constraints BoxConstraints?` · `N resizable bool` · `n parent BaseWindowController?` · `n title String?` | — |
| `WindowingOwnerMacOS.createTooltipWindowController` | `Mu L128C3` | `N delegate TooltipWindowControllerDelegate` · `N constraints BoxConstraints` · `N anchorRect Rect` · `N positioner WindowPositioner` · `N parent BaseWindowController` | — |
| `WindowingOwnerMacOS.createPopupWindowController` | `Mu L149C3` | `N delegate PopupWindowControllerDelegate` · `N constraints BoxConstraints` · `N anchorRect Rect` · `N positioner WindowPositioner` · `N parent BaseWindowController` | — |
| `WindowingOwnerMacOS.getWindowHandle` | `Msu L172C3` | `P view FlutterView` | — |
| `WindowingOwnerMacOS.createSatelliteWindowController` | `Mu L183C3` | `N delegate SatelliteWindowControllerDelegate` · `N parent BaseWindowController` · `N initialPositioner WindowPositioner` · `n initialAnchorRect Rect?` · `n size Size?` · `n constraints BoxConstraints?` · `n resizable bool =false` · `n title String?` | `t195C5` |
| [`WindowingOwnerWin32.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_win32.dart#L106) | `Cu L106C3` | — | `t120C7 t124C7 a127C5` |
| `WindowingOwnerWin32.createWindowController` | `Mu L147C3` | `n size Size?` · `n constraints BoxConstraints?` · `N resizable bool` · `n title String?` · `N delegate WindowControllerDelegate` | — |
| `WindowingOwnerWin32.createDialogWindowController` | `Mu L166C3` | `N delegate DialogWindowControllerDelegate` · `n size Size?` · `n constraints BoxConstraints?` · `N resizable bool` · `n parent BaseWindowController?` · `n title String?` | — |
| `WindowingOwnerWin32.createTooltipWindowController` | `Mu L187C3` | `N delegate TooltipWindowControllerDelegate` · `N constraints BoxConstraints` · `N anchorRect Rect` · `N positioner WindowPositioner` · `N parent BaseWindowController` | — |
| `WindowingOwnerWin32.createPopupWindowController` | `Mu L206C3` | `N delegate PopupWindowControllerDelegate` · `N constraints BoxConstraints` · `N anchorRect Rect` · `N positioner WindowPositioner` · `N parent BaseWindowController` | — |
| `WindowingOwnerWin32.createSatelliteWindowController` | `Mu L225C3` | `N delegate SatelliteWindowControllerDelegate` · `N parent BaseWindowController` · `N initialPositioner WindowPositioner` · `n initialAnchorRect Rect?` · `n size Size?` · `n constraints BoxConstraints?` · `N resizable bool` · `n title String?` | — |
| [`WindowManager.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L2560) | `Cu L2560C3` | `n key Key? ↑∅` · `N initialWindows List<WindowEntry>` | — |
| `WindowManager.createState` | `Mu L2572C3` | — | — |
| [`WindowPositioner.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_positioner.dart#L290) | `Cu L290C3` | `n parentAnchor WindowPositionerAnchor =WindowPositionerAnchor.center` · `n childAnchor WindowPositionerAnchor =WindowPositionerAnchor.center` · `n offset Offset =Offset.zero` · `n constraintAdjustment WindowPositionerConstraintAdjustment =WindowPositionerConstraintAdjustment()` | — |
| `WindowPositioner.copyWith` | `Mu L298C3` | `n parentAnchor WindowPositionerAnchor?` · `n childAnchor WindowPositionerAnchor?` · `n offset Offset?` · `n constraintAdjustment WindowPositionerConstraintAdjustment?` | — |
| `WindowPositioner.placeWindow` | `Mu L377C3` | `N childSize Size` · `N anchorRect Rect` · `N parentRect Rect` · `N displayRect Rect` | — |
| `WindowPositioner.toString` | `Mu L511C3` | — | — |
| [`WindowPositionerConstraintAdjustment.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_positioner.dart#L210) | `Cu L210C3` | `n flipX bool =false` · `n flipY bool =false` · `n slideX bool =false` · `n slideY bool =false` · `n resizeX bool =false` · `n resizeY bool =false` | — |
| `WindowPositionerConstraintAdjustment.toString` | `Mu L265C3` | — | — |
| [`WindowRegistry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L2380) | `Cu L2380C3` | — | `t2386C7` |
| `WindowRegistry.register` | `Mu L2398C3` | `P entry WindowEntry` | `t2406C7` |
| `WindowRegistry.unregister` | `Mu L2413C3` | `P entry WindowEntry` | `t2425C7` |
| `WindowRegistry.maybeOf` | `Msu L2432C3` | `P context BuildContext` | — |
| `WindowRegistry.of` | `Msu L2445C3` | `P context BuildContext` | `a2458C5 t!+2460C9` |
| [`WindowScope.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window.dart#L1894) | `Cu L1894C3` | `n key Key? ↑∅` · `N controller BaseWindowController` · `N child Widget` | `t1919C7` |
| `WindowScope.of` | `Msu L1947C3` | `P context BuildContext` | — |
| `WindowScope.maybeOf` | `Msu L1974C3` | `P context BuildContext` | — |
| `WindowScope.contentSizeOf` | `Msu L1991C3` | `P context BuildContext` | — |
| `WindowScope.maybeContentSizeOf` | `Msu L2005C3` | `P context BuildContext` | — |
| `WindowScope.titleOf` | `Msu L2018C3` | `P context BuildContext` | — |
| `WindowScope.maybeTitleOf` | `Msu L2036C3` | `P context BuildContext` | — |
| `WindowScope.isActivatedOf` | `Msu L2054C3` | `P context BuildContext` | — |
| `WindowScope.maybeIsActivatedOf` | `Msu L2072C3` | `P context BuildContext` | — |
| `WindowScope.isMinimizedOf` | `Msu L2091C3` | `P context BuildContext` | — |
| `WindowScope.maybeIsMinimizedOf` | `Msu L2109C3` | `P context BuildContext` | — |
| `WindowScope.isMaximizedOf` | `Msu L2128C3` | `P context BuildContext` | — |
| `WindowScope.maybeIsMaximizedOf` | `Msu L2146C3` | `P context BuildContext` | — |
| `WindowScope.isFullscreenOf` | `Msu L2165C3` | `P context BuildContext` | — |
| `WindowScope.maybeIsFullscreenOf` | `Msu L2183C3` | `P context BuildContext` | — |
| `WindowScope.isDestroyedOf` | `Msu L2202C3` | `P context BuildContext` | — |
| `WindowScope.maybeIsDestroyedOf` | `Msu L2218C3` | `P context BuildContext` | — |
| `WindowScope.updateShouldNotify` | `Mu L2327C3` | `P oldWidget WindowScope` | — |
| `WindowScope.updateShouldNotifyDependent` | `Mu L2341C3` | `P oldWidget WindowScope` · `P dependencies Set<Object>` | — |
| [`Wrap.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6099) | <a id="args-wrap"></a> `C L6099C3` | `n key Key? ↑∅` · `n direction Axis =Axis.horizontal` · `n alignment WrapAlignment =WrapAlignment.start` · `n spacing double =0.0` · `n runAlignment WrapAlignment =WrapAlignment.start` · `n runSpacing double =0.0` · `n crossAxisAlignment WrapCrossAlignment =WrapCrossAlignment.start` · `n textDirection TextDirection?` · `n verticalDirection VerticalDirection =VerticalDirection.down` · `n clipBehavior Clip =Clip.none` · `n children List<Widget> ↑=list[]` | — |
| `Wrap.createRenderObject` | `M L6260C3` | `P context BuildContext` | — |
| `Wrap.updateRenderObject` | `M L6275C3` | `P context BuildContext` · `P renderObject RenderWrap` | — |
| `Wrap.debugFillProperties` | `M L6289C3` | `P properties DiagnosticPropertiesBuilder` | — |
