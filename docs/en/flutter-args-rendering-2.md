English | [简体中文](../zh-CN/flutter-args-rendering-2.md) | [한국어](../ko/flutter-args-rendering-2.md)

# Flutter arguments · `rendering 2`

[Lookup and notation](flutter-arguments.md) · [Callback IDs](flutter-signatures.md) · [Enums](flutter-enums.md) · [Checks](flutter-checks.md)

Flutter 3.50.4. Each group links its first declaration. Read lines and columns in that file. `N` and `P` are required named and positional inputs. `n` and `p` are optional. `↑` follows a super parameter, `→` a factory target, `∅` no expression there, `?` an implementation to inspect. `a` and `t` in the last column locate assertions and throws.

## rendering · R

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`RenderEditable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L273) | `C L273C3` | `n text InlineSpan?` · `N textDirection TextDirection` · `n textAlign TextAlign =TextAlign.start` · `n cursorColor Color?` · `n backgroundCursorColor Color?` · `n showCursor ValueNotifier<bool>?` · `n hasFocus bool?` · `N startHandleLayerLink LayerLink` · `N endHandleLayerLink LayerLink` · `n maxLines int? =1` · `n minLines int?` · `n expands bool =false` · `n strutStyle StrutStyle?` · `n selectionColor Color?` · `nd textScaleFactor double =1.0` · `n textScaler TextScaler =TextScaler.noScaling` · `n selection TextSelection?` · `N offset ViewportOffset` · `n ignorePointer bool =false` · `n readOnly bool =false` · `n forceLine bool =true` · `n textHeightBehavior TextHeightBehavior?` · `n textWidthBasis TextWidthBasis =TextWidthBasis.parent` · `n obscuringCharacter String ="•"` · `n obscureText bool =false` · `n locale Locale?` · `n cursorWidth double =1.0` · `n cursorHeight double?` · `n cursorRadius Radius?` · `n paintCursorAboveText bool =false` · `n cursorOffset Offset =Offset.zero` · `n devicePixelRatio double =1.0` · `n selectionHeightStyle BoxHeightStyle =BoxHeightStyle.max` · `n selectionWidthStyle BoxWidthStyle =BoxWidthStyle.tight` · `n enableInteractiveSelection bool?` · `n floatingCursorAddedMargin EdgeInsets =EdgeInsets.fromLTRB(4.0, 4.0, 4.0, 5.0)` · `n promptRectRange TextRange?` · `n promptRectColor Color?` · `n clipBehavior Clip =Clip.hardEdge` · `N textSelectionDelegate TextSelectionDelegate` · `n painter RenderEditablePainter?` · `n foregroundPainter RenderEditablePainter?` · `n children List<RenderBox>?` | `a334C8 a335C8 a336C8 a340C8 a344C8 a348C8 a349C8 a350C8 a375C5` |
| `RenderEditable.dispose` | `M L399C3` | — | — |
| `RenderEditable.getLineAtOffset` | `M L649C3` | `P position TextPosition` | — |
| `RenderEditable.getWordBoundary` | `M L660C3` | `P position TextPosition` | — |
| `RenderEditable.getTextPositionAbove` | `M L666C3` | `P position TextPosition` | — |
| `RenderEditable.getTextPositionBelow` | `M L677C3` | `P position TextPosition` | — |
| `RenderEditable.markNeedsPaint` | `M L749C3` | — | — |
| `RenderEditable.systemFontsDidChange` | `M L757C3` | — | — |
| `RenderEditable.setPromptRectRange` | `M L1253C3` | `P newRange TextRange?` | — |
| `RenderEditable.getBoxesForSelection` | `M L1297C3` | `P selection TextSelection` | — |
| `RenderEditable.describeSemanticsConfiguration` | `M L1322C3` | `P config SemanticsConfiguration` | `a1332C7` |
| `RenderEditable.assembleSemanticsNode` | `M L1412C3` | `P node SemanticsNode` · `P config SemanticsConfiguration` · `P children Iterable<SemanticsNode>` | `a1418C5 a1442C11 a1497C13` |
| `RenderEditable.attach` | `M L1633C3` | `P owner PipelineOwner` | — |
| `RenderEditable.detach` | `M L1648C3` | — | — |
| `RenderEditable.redepthChildren` | `M L1659C3` | — | — |
| `RenderEditable.visitChildren` | `M L1672C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderEditable.getEndpointsForSelection` | `M L1714C3` | `P selection TextSelection` | — |
| `RenderEditable.getRectForComposingRange` | `M L1757C3` | `P range TextRange` | — |
| `RenderEditable.getPositionForPoint` | `M L1786C3` | `P globalPosition Offset` | — |
| `RenderEditable.getLocalRectForCaret` | `M L1799C3` | `P caretPosition TextPosition` | — |
| `RenderEditable.computeMinIntrinsicWidth` | `M L1858C3` | `P height double` | — |
| `RenderEditable.computeMaxIntrinsicWidth` | `M L1873C3` | `P height double` | — |
| `RenderEditable.computeMinIntrinsicHeight` | `M L1955C3` | `P width double` | — |
| `RenderEditable.computeMaxIntrinsicHeight` | `M L1958C3` | `P width double` | — |
| `RenderEditable.computeDistanceToActualBaseline` | `M L1970C3` | `P baseline TextBaseline` | — |
| `RenderEditable.hitTestSelf` | `M L1976C3` | `P position Offset` | — |
| `RenderEditable.hitTestChildren` | `Mp L1979C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderEditable.handleEvent` | `M L2007C3` | `P event PointerEvent` · `P entry BoxHitTestEntry` | `a2009C5 a2011C7` |
| `RenderEditable.handleSecondaryTapDown` | `M L2030C3` | `P details TapDownDetails` | — |
| `RenderEditable.handleTapDown` | `M L2039C3` | `P details TapDownDetails` | — |
| `RenderEditable.handleTap` | `M L2054C3` | — | — |
| `RenderEditable.handleDoubleTap` | `M L2069C3` | — | — |
| `RenderEditable.handleLongPress` | `M L2079C3` | — | — |
| `RenderEditable.selectPosition` | `M L2094C3` | `N cause SelectionChangedCause` | — |
| `RenderEditable.selectPositionAt` | `M L2108C3` | `N from Offset` · `n to Offset?` · `N cause SelectionChangedCause` | — |
| `RenderEditable.selectWord` | `M L2136C3` | `N cause SelectionChangedCause` | — |
| `RenderEditable.selectWordsInRange` | `M L2143C3` | `N from Offset` · `n to Offset?` · `N cause SelectionChangedCause` | — |
| `RenderEditable.selectWordEdge` | `M L2179C3` | `N cause SelectionChangedCause` | `a2184C5` |
| `RenderEditable.getWordAtOffset` | `Mt L2198C3` | `P position TextPosition` | `a2221C5` |
| `RenderEditable.computeDryLayout` | `Mp L2347C3` | `P constraints BoxConstraints` | — |
| `RenderEditable.computeDryBaseline` | `M L2369C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderEditable.performLayout` | `M L2387C3` | — | `a2408C5` |
| `RenderEditable.calculateBoundedFloatingCursorOffset` | `M L2450C3` | `P rawCursorOffset Offset` · `n shouldResetOrigin bool?` | — |
| `RenderEditable.setFloatingCursor` | `M L2520C3` | `P state FloatingCursorDragState` · `P boundedOffset Offset` · `P lastTextPosition TextPosition` · `n resetLerpValue double?` | — |
| `RenderEditable.startVerticalCaretMovement` | `M L2578C3` | `P startPosition TextPosition` | — |
| `RenderEditable.applyPaintTransform` | `M L2665C3` | `P child RenderBox` · `P transform Matrix4` | — |
| `RenderEditable.paint` | `M L2673C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderEditable.describeApproximatePaintClip` | `M L2697C3` | `P child RenderObject` | — |
| `RenderEditable.debugFillProperties` | `M L2709C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RenderEditable.debugDescribeChildren` | `M L2726C3` | — | — |
| [`RenderEditablePainter.shouldRepaint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L2819) | `Ma L2819C3` | `P oldDelegate RenderEditablePainter?` | — |
| `RenderEditablePainter.paint` | `Ma L2833C3` | `P canvas Canvas` · `P size Size` · `P renderEditable RenderEditable` | — |
| [`RendererBinding.initInstances`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/binding.dart#L52) | `M L52C3` | — | — |
| `RendererBinding.initServiceExtensions` | `M L77C3` | — | `a81C5` |
| `RendererBinding.createRootPipelineOwner` | `M L303C3` | — | — |
| `RendererBinding.addRenderView` | `M L333C3` | `P view RenderView` | `a345C5 a346C5` |
| `RendererBinding.removeRenderView` | `M L351C3` | `P view RenderView` | `a355C5` |
| `RendererBinding.createViewConfigurationFor` | `Mp L359C3` | `P renderView RenderView` | — |
| `RendererBinding.createSceneBuilder` | `M L374C3` | — | — |
| `RendererBinding.createPictureRecorder` | `M L382C3` | — | — |
| `RendererBinding.createCanvas` | `M L391C3` | `P recorder PictureRecorder` | — |
| `RendererBinding.handleMetricsChanged` | `Mpt L399C3` | — | — |
| `RendererBinding.handleTextScaleFactorChanged` | `Mp L415C3` | — | — |
| `RendererBinding.handlePlatformBrightnessChanged` | `Mp L421C3` | — | — |
| `RendererBinding.initMouseTracker` | `Mt L448C3` | `p tracker MouseTracker?` | — |
| `RendererBinding.dispatchEvent` | `M L464C3` | `P event PointerEvent` · `P hitTestResult HitTestResult?` | — |
| `RendererBinding.performSemanticsAction` | `M L476C3` | `P action SemanticsActionEvent` | — |
| `RendererBinding.getRectOfSemanticsNodeInViewCoordinates` | `M L488C3` | `P viewId int` · `P nodeId int` | `a491C5 a500C5 a510C5` |
| `RendererBinding.deferFirstFrame` | `M L593C3` | — | `a604C5` |
| `RendererBinding.allowFirstFrame` | `M L608C3` | — | `a617C5` |
| `RendererBinding.resetFirstFrameSent` | `M L627C3` | — | — |
| `RendererBinding.drawFrame` | `Mp L636C3` | — | — |
| `RendererBinding.performReassemble` | `M L704C3` | — | — |
| `RendererBinding.hitTestInView` | `M L723C3` | `P result HitTestResult` · `P position Offset` · `P viewId int` | — |
| [`RenderErrorBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/error.dart#L33) | `C L33C3` | `p message String =""` | — |
| `RenderErrorBox.computeMaxIntrinsicWidth` | `M L67C3` | `P height double` | — |
| `RenderErrorBox.computeMaxIntrinsicHeight` | `M L72C3` | `P width double` | — |
| `RenderErrorBox.hitTestSelf` | `M L80C3` | `P position Offset` | — |
| `RenderErrorBox.computeDryLayout` | `Mp L83C3` | `P constraints BoxConstraints` | — |
| `RenderErrorBox.paint` | `M L153C3` | `P context PaintingContext` · `P offset Offset` | — |
| [`RenderExcludeSemantics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L4281) | `C L4281C3` | `n child RenderBox?` · `n excluding bool =true` | — |
| `RenderExcludeSemantics.visitChildrenForSemantics` | `M L4295C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderExcludeSemantics.debugFillProperties` | `M L4303C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderFittedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2795) | `C L2795C3` | `n fit BoxFit =BoxFit.contain` · `n alignment AlignmentGeometry =Alignment.center` · `n textDirection TextDirection?` · `n child RenderBox?` · `n clipBehavior Clip =Clip.none` | — |
| `RenderFittedBox.computeDryLayout` | `Mp L2879C3` | `P constraints BoxConstraints` | — |
| `RenderFittedBox.computeDryBaseline` | `M L2904C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderFittedBox.performLayout` | `M L2911C3` | — | — |
| `RenderFittedBox.paint` | `M L3001C3` | `P context PaintingContext` · `P offset Offset` | `a3007C5` |
| `RenderFittedBox.hitTestChildren` | `M L3022C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderFittedBox.paintsChild` | `M L3037C3` | `P child RenderBox` | `a3039C5` |
| `RenderFittedBox.applyPaintTransform` | `M L3043C3` | `P child RenderBox` · `P transform Matrix4` | — |
| `RenderFittedBox.debugFillProperties` | `M L3053C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderFlex.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L417) | `C L417C3` | `n children List<RenderBox>?` · `n direction Axis =Axis.horizontal` · `n mainAxisSize MainAxisSize =MainAxisSize.max` · `n mainAxisAlignment MainAxisAlignment =MainAxisAlignment.start` · `n crossAxisAlignment CrossAxisAlignment =CrossAxisAlignment.center` · `n textDirection TextDirection?` · `n verticalDirection VerticalDirection =VerticalDirection.down` · `n textBaseline TextBaseline?` · `n clipBehavior Clip =Clip.none` · `n spacing double =0.0` | `a433C8` |
| `RenderFlex.setupParentData` | `M L696C3` | `P child RenderBox` | — |
| `RenderFlex.computeMinIntrinsicWidth` | `M L762C3` | `P height double` | — |
| `RenderFlex.computeMaxIntrinsicWidth` | `M L771C3` | `P height double` | — |
| `RenderFlex.computeMinIntrinsicHeight` | `M L780C3` | `P width double` | — |
| `RenderFlex.computeMaxIntrinsicHeight` | `M L789C3` | `P width double` | — |
| `RenderFlex.computeDistanceToActualBaseline` | `M L798C3` | `P baseline TextBaseline` | — |
| `RenderFlex.computeDryBaseline` | `M L927C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderFlex.computeDryLayout` | `Mp L1071C3` | `P constraints BoxConstraints` | `a1075C5 a1083C7` |
| `RenderFlex.performLayout` | `M L1307C3` | — | `a1310C5 t!+1316C9 a1344C5` |
| `RenderFlex.hitTestChildren` | `M L1386C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderFlex.paint` | `M L1391C3` | `P context PaintingContext` · `P offset Offset` | `a1412C5` |
| `RenderFlex.dispose` | `M L1454C3` | — | — |
| `RenderFlex.describeApproximatePaintClip` | `M L1460C3` | `P child RenderObject` | — |
| `RenderFlex.toStringShort` | `M L1472C3` | — | — |
| `RenderFlex.debugFillProperties` | `M L1483C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderFlow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flow.dart#L184) | `C L184C3` | `n children List<RenderBox>?` · `N delegate FlowDelegate` · `n clipBehavior Clip =Clip.hardEdge` | — |
| `RenderFlow.setupParentData` | `M L196C3` | `P child RenderBox` | — |
| `RenderFlow.attach` | `M L248C3` | `P owner PipelineOwner` | — |
| `RenderFlow.detach` | `M L254C3` | — | — |
| `RenderFlow.computeMinIntrinsicWidth` | `M L272C3` | `P height double` | — |
| `RenderFlow.computeMaxIntrinsicWidth` | `M L281C3` | `P height double` | — |
| `RenderFlow.computeMinIntrinsicHeight` | `M L290C3` | `P width double` | — |
| `RenderFlow.computeMaxIntrinsicHeight` | `M L299C3` | `P width double` | — |
| `RenderFlow.computeDryLayout` | `Mp L308C3` | `P constraints BoxConstraints` | — |
| `RenderFlow.performLayout` | `M L314C3` | — | — |
| `RenderFlow.getChildSize` | `M L342C3` | `P i int` | — |
| `RenderFlow.paintChild` | `M L350C3` | `P i int` · `n transform Matrix4?` · `n opacity double =1.0` | `a355C5 t!+357C9` |
| `RenderFlow.paint` | `M L406C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderFlow.dispose` | `M L420C3` | — | — |
| `RenderFlow.hitTestChildren` | `M L426C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderFlow.applyPaintTransform` | `M L454C3` | `P child RenderBox` · `P transform Matrix4` | — |
| [`RenderFollowerLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L4430) | `C L4430C3` | `N link LayerLink` · `n showWhenUnlinked bool =true` · `n offset Offset =Offset.zero` · `n leaderAnchor Alignment =Alignment.topLeft` · `n followerAnchor Alignment =Alignment.topLeft` · `n child RenderBox?` | — |
| `RenderFollowerLayer.detach` | `M L4523C3` | — | — |
| `RenderFollowerLayer.getCurrentTransform` | `M L4536C3` | — | — |
| `RenderFollowerLayer.hitTest` | `M L4546C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderFollowerLayer.hitTestChildren` | `M L4559C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderFollowerLayer.paint` | `M L4570C3` | `P context PaintingContext` · `P offset Offset` | `a4573C5 a4608C5` |
| `RenderFollowerLayer.applyPaintTransform` | `M L4614C3` | `P child RenderBox` · `P transform Matrix4` | — |
| `RenderFollowerLayer.debugFillProperties` | `M L4619C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderFractionallySizedOverflowBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L1132) | `C L1132C3` | `n child RenderBox? ↑∅` · `n widthFactor double?` · `n heightFactor double?` · `n alignment AlignmentGeometry ↑=Alignment.center` · `n textDirection TextDirection? ↑∅` | `a1145C8 a1146C8` |
| `RenderFractionallySizedOverflowBox.computeMinIntrinsicWidth` | `M L1203C3` | `P height double` | `a1212C5` |
| `RenderFractionallySizedOverflowBox.computeMaxIntrinsicWidth` | `M L1216C3` | `P height double` | `a1225C5` |
| `RenderFractionallySizedOverflowBox.computeMinIntrinsicHeight` | `M L1229C3` | `P width double` | `a1238C5` |
| `RenderFractionallySizedOverflowBox.computeMaxIntrinsicHeight` | `M L1242C3` | `P width double` | `a1251C5` |
| `RenderFractionallySizedOverflowBox.computeDryLayout` | `Mp L1255C3` | `P constraints BoxConstraints` | — |
| `RenderFractionallySizedOverflowBox.computeDryBaseline` | `M L1265C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderFractionallySizedOverflowBox.performLayout` | `M L1281C3` | — | — |
| `RenderFractionallySizedOverflowBox.debugFillProperties` | `M L1292C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderFractionalTranslation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3072) | `C L3072C3` | `N translation Offset` · `n transformHitTests bool =true` · `n child RenderBox?` | — |
| `RenderFractionalTranslation.hitTest` | `M L3094C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderFractionalTranslation.hitTestChildren` | `M L3111C3` | `P result BoxHitTestResult` · `N position Offset` | `a3113C5` |
| `RenderFractionalTranslation.paint` | `M L3125C3` | `P context PaintingContext` · `P offset Offset` | `a3127C5` |
| `RenderFractionalTranslation.applyPaintTransform` | `M L3136C3` | `P child RenderBox` · `P transform Matrix4` | — |
| `RenderFractionalTranslation.debugFillProperties` | `M L3141C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderIgnoreBaseline.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L863) | `C L863C3` | `n child RenderBox?` | — |
| `RenderIgnoreBaseline.computeDistanceToActualBaseline` | `M L866C3` | `P baseline TextBaseline` | — |
| `RenderIgnoreBaseline.computeDryBaseline` | `M L871C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| [`RenderIgnorePointer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3731) | `C L3731C3` | `n child RenderBox?` · `n ignoring bool =true` | — |
| `RenderIgnorePointer.hitTest` | `M L3750C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderIgnorePointer.describeSemanticsConfiguration` | `M L3755C3` | `P config SemanticsConfiguration` | — |
| `RenderIgnorePointer.debugFillProperties` | `M L3761C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/image.dart#L23) | `C L23C3` | `n image Image?` · `n debugImageLabel String?` · `n width double?` · `n height double?` · `n scale double =1.0` · `n color Color?` · `n opacity Animation<double>?` · `n colorBlendMode BlendMode?` · `n fit BoxFit?` · `n alignment AlignmentGeometry =Alignment.center` · `n repeat ImageRepeat =ImageRepeat.noRepeat` · `n centerSlice Rect?` · `n matchTextDirection bool =false` · `n textDirection TextDirection?` · `n invertColors bool =false` · `n isAntiAlias bool =false` · `n filterQuality FilterQuality =FilterQuality.medium` · `n blendMode BlendMode =BlendMode.srcOver` | — |
| `RenderImage.computeMinIntrinsicWidth` | `M L367C3` | `P height double` | `a369C5` |
| `RenderImage.computeMaxIntrinsicWidth` | `M L376C3` | `P height double` | `a378C5` |
| `RenderImage.computeMinIntrinsicHeight` | `M L382C3` | `P width double` | `a384C5` |
| `RenderImage.computeMaxIntrinsicHeight` | `M L391C3` | `P width double` | `a393C5` |
| `RenderImage.hitTestSelf` | `M L397C3` | `P position Offset` | — |
| `RenderImage.computeDryLayout` | `Mp L400C3` | `P constraints BoxConstraints` | — |
| `RenderImage.performLayout` | `M L406C3` | — | — |
| `RenderImage.attach` | `M L411C3` | `P owner PipelineOwner` | — |
| `RenderImage.detach` | `M L417C3` | — | — |
| `RenderImage.paint` | `M L423C3` | `P context PaintingContext` · `P offset Offset` | `a429C5 a430C5` |
| `RenderImage.dispose` | `M L451C3` | — | — |
| `RenderImage.debugFillProperties` | `M L458C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderIndexedSemantics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L4321) | `C L4321C3` | `n child RenderBox?` · `N index int` | — |
| `RenderIndexedSemantics.describeSemanticsConfiguration` | `M L4335C3` | `P config SemanticsConfiguration` | — |
| `RenderIndexedSemantics.debugFillProperties` | `M L4341C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderIndexedStack.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/stack.dart#L766) | `C L766C3` | `n children List<RenderBox>? ↑∅` · `n alignment AlignmentGeometry ↑=AlignmentDirectional.topStart` · `n textDirection TextDirection? ↑∅` · `n fit StackFit ↑=StackFit.loose` · `n clipBehavior Clip ↑=Clip.hardEdge` · `n index int? =0` | — |
| `RenderIndexedStack.visitChildrenForSemantics` | `M L778C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderIndexedStack.computeDistanceToActualBaseline` | `M L809C3` | `P baseline TextBaseline` | — |
| `RenderIndexedStack.computeDryBaseline` | `M L822C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderIndexedStack.hitTestChildren` | `M L846C3` | `P result BoxHitTestResult` · `N position Offset` | `a+857C9` |
| `RenderIndexedStack.paintStack` | `M L863C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderIndexedStack.debugFillProperties` | `M L873C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RenderIndexedStack.debugDescribeChildren` | `M L879C3` | — | — |
| [`RenderingFlutterBinding.ensureInitialized`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/binding.dart#L863) | `Ms L863C3` | — | — |
| [`RenderInlineChildrenContainerDefaults.setupParentData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L140) | `M L140C3` | `P child RenderBox` | — |
| `RenderInlineChildrenContainerDefaults.layoutInlineChildren` | `Mp L177C3` | `P maxWidth double` · `P layoutChild ChildLayouter Size Function(RenderBox, BoxConstraints) F226` · `P getChildBaseline ChildBaselineGetter double? Function(RenderBox, BoxConstraints, TextBaseline) F293` | — |
| `RenderInlineChildrenContainerDefaults.positionInlineChildren` | `Mp L207C3` | `P boxes List<TextBox>` | `a224C9 t!+225C11` |
| `RenderInlineChildrenContainerDefaults.defaultApplyPaintTransform` | `Mp L256C3` | `P child RenderBox` · `P transform Matrix4` | — |
| `RenderInlineChildrenContainerDefaults.paintInlineChildren` | `Mp L272C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderInlineChildrenContainerDefaults.hitTestInlineChildren` | `Mp L290C3` | `P result BoxHitTestResult` · `P position Offset` | — |
| [`RenderIntrinsicHeight.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L798) | `C L798C3` | `n child RenderBox?` | — |
| `RenderIntrinsicHeight.computeMinIntrinsicWidth` | `M L801C3` | `P height double` | `a809C5` |
| `RenderIntrinsicHeight.computeMaxIntrinsicWidth` | `M L813C3` | `P height double` | `a821C5` |
| `RenderIntrinsicHeight.computeMinIntrinsicHeight` | `M L825C3` | `P width double` | — |
| `RenderIntrinsicHeight.computeDryLayout` | `Mp L843C3` | `P constraints BoxConstraints` | — |
| `RenderIntrinsicHeight.computeDryBaseline` | `M L849C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderIntrinsicHeight.performLayout` | `M L855C3` | — | — |
| [`RenderIntrinsicWidth.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L639) | `C L639C3` | `n stepWidth double?` · `n stepHeight double?` · `n child RenderBox?` | `a644C7 a645C7` |
| `RenderIntrinsicWidth.computeMinIntrinsicWidth` | `M L686C3` | `P height double` | — |
| `RenderIntrinsicWidth.computeMaxIntrinsicWidth` | `M L691C3` | `P height double` | — |
| `RenderIntrinsicWidth.computeMinIntrinsicHeight` | `M L700C3` | `P width double` | `a708C5` |
| `RenderIntrinsicWidth.computeMaxIntrinsicHeight` | `M L713C3` | `P width double` | `a721C5` |
| `RenderIntrinsicWidth.computeDryLayout` | `Mp L744C3` | `P constraints BoxConstraints` | — |
| `RenderIntrinsicWidth.computeDryBaseline` | `M L750C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderIntrinsicWidth.performLayout` | `M L756C3` | — | — |
| `RenderIntrinsicWidth.debugFillProperties` | `M L761C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderLeaderLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L4355) | `C L4355C3` | `N link LayerLink` · `n child RenderBox?` | — |
| `RenderLeaderLayer.performLayout` | `M L4385C3` | — | — |
| `RenderLeaderLayer.paint` | `M L4392C3` | `P context PaintingContext` · `P offset Offset` | `a4403C5` |
| `RenderLeaderLayer.debugFillProperties` | `M L4409C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderLimitedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L359) | `C L359C3` | `n child RenderBox?` · `n maxWidth double =double.infinity→Infinity` · `n maxHeight double =double.infinity→Infinity` | `a368C8 a369C8` |
| `RenderLimitedBox.computeDryLayout` | `Mp L419C3` | `P constraints BoxConstraints` | — |
| `RenderLimitedBox.performLayout` | `M L425C3` | — | — |
| `RenderLimitedBox.debugFillProperties` | `M L430C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderListBody.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/list_body.dart#L31) | `C L31C3` | `n children List<RenderBox>?` · `n axisDirection AxisDirection =AxisDirection.down` | — |
| `RenderListBody.setupParentData` | `M L39C3` | `P child RenderBox` | — |
| `RenderListBody.computeDryBaseline` | `M L64C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | `a66C5` |
| `RenderListBody.computeDryLayout` | `Mp L99C3` | `P constraints BoxConstraints` | `a102C5` |
| `RenderListBody.performLayout` | `M L187C3` | — | `a190C5 a201C11 a211C11 a220C11 a231C11 a241C11 a250C11 a255C5` |
| `RenderListBody.debugFillProperties` | `M L258C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RenderListBody.computeMinIntrinsicWidth` | `M L286C3` | `P height double` | — |
| `RenderListBody.computeMaxIntrinsicWidth` | `M L298C3` | `P height double` | — |
| `RenderListBody.computeMinIntrinsicHeight` | `M L310C3` | `P width double` | — |
| `RenderListBody.computeMaxIntrinsicHeight` | `M L322C3` | `P width double` | — |
| `RenderListBody.computeDistanceToActualBaseline` | `M L334C3` | `P baseline TextBaseline` | — |
| `RenderListBody.paint` | `M L339C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderListBody.hitTestChildren` | `M L344C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| [`RenderListWheelViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/list_wheel_viewport.dart#L150) | `C L150C3` | `N childManager ListWheelChildManager` · `N offset ViewportOffset` · `n diameterRatio double =defaultDiameterRatio→2.0` · `n perspective double =defaultPerspective→0.003` · `n offAxisFraction double =0.0` · `n useMagnifier bool =false` · `n magnification double =1.0` · `n overAndUnderCenterOpacity double =1.0` · `N itemExtent double` · `n squeeze double =1.0` · `n renderChildrenOutsideViewport bool =false` · `n clipBehavior Clip =Clip.none` · `n children List<RenderBox>?` | `a167C8 a168C8 a169C8 a170C8 a171C8 a172C8 a173C8 a174C8` |
| `RenderListWheelViewport.setupParentData` | `M L488C3` | `P child RenderObject` | — |
| `RenderListWheelViewport.attach` | `M L495C3` | `P owner PipelineOwner` | — |
| `RenderListWheelViewport.detach` | `M L501C3` | — | — |
| `RenderListWheelViewport.computeMinIntrinsicWidth` | `M L580C3` | `P height double` | — |
| `RenderListWheelViewport.computeMaxIntrinsicWidth` | `M L585C3` | `P height double` | — |
| `RenderListWheelViewport.computeMinIntrinsicHeight` | `M L590C3` | `P width double` | — |
| `RenderListWheelViewport.computeMaxIntrinsicHeight` | `M L598C3` | `P width double` | — |
| `RenderListWheelViewport.computeDryLayout` | `Mp L609C3` | `P constraints BoxConstraints` | — |
| `RenderListWheelViewport.indexOf` | `M L615C3` | `P child RenderBox` | `a620C5` |
| `RenderListWheelViewport.scrollOffsetToIndex` | `M L624C3` | `P scrollOffset double` | — |
| `RenderListWheelViewport.indexToScrollOffset` | `M L627C3` | `P index int` | — |
| `RenderListWheelViewport.performLayout` | `M L652C3` | — | — |
| `RenderListWheelViewport.paint` | `M L792C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderListWheelViewport.dispose` | `M L813C3` | — | — |
| `RenderListWheelViewport.applyPaintTransform` | `M L1056C3` | `P child RenderBox` · `P transform Matrix4` | — |
| `RenderListWheelViewport.describeApproximatePaintClip` | `M L1065C3` | `P child RenderObject` | — |
| `RenderListWheelViewport.hitTestChildren` | `M L1073C3` | `P result BoxHitTestResult` · `N position Offset` | `a+1085C13` |
| `RenderListWheelViewport.getOffsetToReveal` | `M L1114C3` | `P target RenderObject` · `P alignment double` · `n rect Rect?` · `n axis Axis?` | — |
| `RenderListWheelViewport.showOnScreen` | `M L1142C3` | `n descendant RenderObject?` · `n rect Rect?` · `n duration Duration =Duration.zero` · `n curve Curve =Curves.ease` | — |
| [`RenderMergeSemantics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L4261) | `C L4261C3` | `n child RenderBox?` | — |
| `RenderMergeSemantics.describeSemanticsConfiguration` | `M L4264C3` | `P config SemanticsConfiguration` | — |
| [`RenderMetaData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3976) | `C L3976C3` | `n metaData dynamic` · `n behavior HitTestBehavior ↑=HitTestBehavior.deferToChild` · `n child RenderBox? ↑∅` | — |
| `RenderMetaData.debugFillProperties` | `M L3984C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderMouseRegion.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3311) | `C L3311C3` | `n onEnter PointerEnterEventListener void Function(PointerEnterEvent)? F074` · `n onHover PointerHoverEventListener void Function(PointerHoverEvent)? F076` · `n onExit PointerExitEventListener void Function(PointerExitEvent)? F075` · `n cursor MouseCursor =MouseCursor.defer` · `n validForMouseTracker bool =true` · `n opaque bool =true` · `n child RenderBox? ↑∅` · `n hitTestBehavior HitTestBehavior? =HitTestBehavior.opaque` | — |
| `RenderMouseRegion.hitTest` | `M L3326C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderMouseRegion.handleEvent` | `M L3331C3` | `P event PointerEvent` · `P entry HitTestEntry<HitTestTarget>` | `a3333C5` |
| `RenderMouseRegion.attach` | `M L3404C3` | `P owner PipelineOwner` | — |
| `RenderMouseRegion.detach` | `M L3410C3` | — | — |
| `RenderMouseRegion.computeSizeForNoChild` | `M L3419C3` | `P constraints BoxConstraints` | — |
| `RenderMouseRegion.debugFillProperties` | `M L3424C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderObject.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2011) | `C L2011C3` | — | `a2013C5` |
| `RenderObject.reassemble` | `M L2018C3` | — | — |
| `RenderObject.dispose` | `M L2057C3` | — | `a2073C5 a2074C5 a2076C5` |
| `RenderObject.setupParentData` | `M L2109C3` | `P child RenderObject` | `a2114C5` |
| `RenderObject.redepthChild` | `Mp L2139C3` | `P child RenderObject` | `a2145C5` |
| `RenderObject.redepthChildren` | `Mp L2152C3` | — | — |
| `RenderObject.adoptChild` | `Mp L2165C3` | `P child RenderObject` | `a2172C5 a2173C5 a!+2178C7` |
| `RenderObject.dropChild` | `Mp L2193C3` | `P child RenderObject` | `a2200C5 a2201C5 a2202C5` |
| `RenderObject.visitChildren` | `M L2217C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderObject.attach` | `M L2482C3` | `P owner PipelineOwner` | `a2492C5 a2493C5` |
| `RenderObject.detach` | `M L2519C3` | — | `a2529C5 a2531C5` |
| `RenderObject.debugAssertDoesMeetConstraints` | `Map L2609C3` | — | — |
| `RenderObject.markNeedsLayout` | `M L2644C3` | — | `a2683C5 a2685C7 a2690C7` |
| `RenderObject.markParentNeedsLayout` | `Mp L2703C3` | — | `a2714C5 a2716C5 a2721C7 a2723C5` |
| `RenderObject.markNeedsLayoutForSizedByParentChange` | `M L2726C3` | — | — |
| `RenderObject.scheduleInitialLayout` | `M L2738C3` | — | `a2745C5 a2746C5 a2747C5 a2748C5 a2749C5 a2751C5` |
| `RenderObject.layout` | `M L2792C3` | `P constraints Constraints` · `n parentUsesSize bool =false` | `a2817C5 a2820C7 a2828C5 a2862C5 a2863C5 a2864C5 a2871C7 a2891C5 a2892C5 a2893C5 a2903C7 a2909C9 a2916C7 a2922C5 a2931C7 a2938C5` |
| `RenderObject.debugResetSize` | `Mp L2952C3` | — | — |
| `RenderObject.performResize` | `Map L2979C3` | — | — |
| `RenderObject.performLayout` | `Map L2996C3` | — | — |
| `RenderObject.invokeLayoutCallback` | `Mp L3025C3` | `P callback LayoutCallback void Function(T) F077` | `a3042C5 a3043C5 a3044C5` |
| `RenderObject.debugRegisterRepaintBoundaryPaint` | `M L3090C3` | `n includedParent bool =true` · `n includedChild bool =false` | — |
| `RenderObject.updateCompositedLayer` | `M L3113C3` | `N oldLayer OffsetLayer?` | `a3135C5` |
| `RenderObject.markNeedsCompositingBitsUpdate` | `M L3200C3` | — | `a3217C5` |
| `RenderObject.markNeedsPaint` | `M L3324C3` | — | `a3345C5 a3346C5 a3354C7 a3362C7 a3370C7` |
| `RenderObject.markNeedsCompositedLayerUpdate` | `M L3387C3` | — | `a3405C5 a3406C5 a3416C7` |
| `RenderObject.scheduleInitialPaint` | `M L3454C3` | `P rootLayer ContainerLayer` | `a3461C5 a3462C5 a3463C5 a3464C5 a3465C5 a3466C5 a3468C5` |
| `RenderObject.replaceRootLayer` | `M L3472C3` | `P rootLayer OffsetLayer` | `a3478C5 a3479C5 a3480C5 a3481C5 a3482C5 a3483C5 a3484C5` |
| `RenderObject.debugPaint` | `M L3610C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderObject.paint` | `M L3613C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderObject.applyPaintTransform` | `M L3632C3` | `P child RenderObject` · `P transform Matrix4` | `a3646C5` |
| `RenderObject.paintsChild` | `M L3649C3` | `P child RenderObject` | `a3663C5` |
| `RenderObject.getTransformTo` | `M L3667C3` | `P target RenderObject?` | `a3693C5 t3714C14 t3720C27 a3721C9 a3732C7 a3743C5` |
| `RenderObject.describeApproximatePaintClip` | `M L3755C3` | `P child RenderObject` | — |
| `RenderObject.describeSemanticsClip` | `M L3770C3` | `P child RenderObject?` | — |
| `RenderObject.scheduleInitialSemantics` | `M L3799C3` | — | `a3807C5 a3808C5 a3809C5 a3810C5 a3811C5 a3812C5` |
| `RenderObject.describeSemanticsConfiguration` | `Mp L3818C3` | `P config SemanticsConfiguration` | — |
| `RenderObject.sendSemanticsEvent` | `M L3857C3` | `P semanticsEvent SemanticsEvent` | — |
| `RenderObject.clearSemantics` | `M L3908C3` | — | — |
| `RenderObject.markNeedsSemanticsUpdate` | `M L3922C3` | — | `a3928C5 a3929C5` |
| `RenderObject.visitChildrenForSemantics` | `M L3938C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderObject.assembleSemanticsNode` | `M L3950C3` | `P node SemanticsNode` · `P config SemanticsConfiguration` · `P children Iterable<SemanticsNode>` | — |
| `RenderObject.handleEvent` | `M L3975C3` | `P event PointerEvent` · `P entry HitTestEntry<HitTestTarget>` | — |
| `RenderObject.toStringShort` | `M L3998C3` | — | — |
| `RenderObject.toString` | `M L4039C3` | `n minLevel DiagnosticLevel =DiagnosticLevel.info` | — |
| `RenderObject.toStringDeep` | `M L4042C3` | `n prefixLineOne String =""` · `n prefixOtherLines String? =""` · `n minLevel DiagnosticLevel =DiagnosticLevel.debug` · `n wrapWidth int =65` | — |
| `RenderObject.toStringShallow` | `M L4062C3` | `n joiner String =", "` · `n minLevel DiagnosticLevel =DiagnosticLevel.debug` | — |
| `RenderObject.debugFillProperties` | `Mp L4074C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RenderObject.debugDescribeChildren` | `M L4123C3` | — | — |
| `RenderObject.showOnScreen` | `M L4126C3` | `n descendant RenderObject?` · `n rect Rect?` · `n duration Duration =Duration.zero` · `n curve Curve =Curves.ease` | — |
| `RenderObject.describeForError` | `M L4160C3` | `P name String` · `n style DiagnosticsTreeStyle =DiagnosticsTreeStyle.shallow` | — |
| [`RenderObjectWithChildMixin.debugValidateChild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L4185) | `M L4185C3` | `P child RenderObject` | `a4192C5 t!+4194C9` |
| `RenderObjectWithChildMixin.attach` | `M L4239C3` | `P owner PipelineOwner` | — |
| `RenderObjectWithChildMixin.detach` | `M L4245C3` | — | — |
| `RenderObjectWithChildMixin.redepthChildren` | `M L4251C3` | — | — |
| `RenderObjectWithChildMixin.visitChildren` | `M L4258C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderObjectWithChildMixin.debugDescribeChildren` | `M L4265C3` | — | — |
| [`RenderObjectWithLayoutCallbackMixin.layoutCallback`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L4303) | `Ma L4303C3` | — | — |
| `RenderObjectWithLayoutCallbackMixin.runLayoutCallback` | `M L4311C3` | — | `a4318C5` |
| `RenderObjectWithLayoutCallbackMixin.scheduleLayoutCallback` | `M L4323C3` | — | `a4329C7` |
| [`RenderOffstage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3772) | `C L3772C3` | `n offstage bool =true` · `n child RenderBox?` | — |
| `RenderOffstage.computeMinIntrinsicWidth` | `M L3792C3` | `P height double` | — |
| `RenderOffstage.computeMaxIntrinsicWidth` | `M L3800C3` | `P height double` | — |
| `RenderOffstage.computeMinIntrinsicHeight` | `M L3808C3` | `P width double` | — |
| `RenderOffstage.computeMaxIntrinsicHeight` | `M L3816C3` | `P width double` | — |
| `RenderOffstage.computeDistanceToActualBaseline` | `M L3824C3` | `P baseline TextBaseline` | — |
| `RenderOffstage.computeDryBaseline` | `M L3835C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderOffstage.computeDryLayout` | `Mp L3840C3` | `P constraints BoxConstraints` | — |
| `RenderOffstage.performResize` | `M L3849C3` | — | `a3851C5` |
| `RenderOffstage.performLayout` | `M L3855C3` | — | — |
| `RenderOffstage.hitTest` | `M L3864C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderOffstage.paintsChild` | `M L3869C3` | `P child RenderBox` | `a3871C5` |
| `RenderOffstage.paint` | `M L3875C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderOffstage.visitChildrenForSemantics` | `M L3883C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderOffstage.debugFillProperties` | `M L3891C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RenderOffstage.debugDescribeChildren` | `M L3897C3` | — | — |
| [`RenderOpacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L887) | `C L887C3` | `n opacity double =1.0` · `n alwaysIncludeSemantics bool =false` · `n child RenderBox?` | `a891C7` |
| `RenderOpacity.paintsChild` | `M L947C3` | `P child RenderBox` | `a949C5` |
| `RenderOpacity.updateCompositedLayer` | `M L953C3` | `N oldLayer OpacityLayer?` | — |
| `RenderOpacity.paint` | `M L960C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderOpacity.visitChildrenForSemantics` | `M L968C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderOpacity.debugFillProperties` | `M L975C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderPadding.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L127) | `C L127C3` | `N padding EdgeInsetsGeometry` · `n textDirection TextDirection?` · `n child RenderBox?` | `a131C7` |
| `RenderPadding.computeMinIntrinsicWidth` | `M L176C3` | `P height double` | — |
| `RenderPadding.computeMaxIntrinsicWidth` | `M L187C3` | `P height double` | — |
| `RenderPadding.computeMinIntrinsicHeight` | `M L198C3` | `P width double` | — |
| `RenderPadding.computeMaxIntrinsicHeight` | `M L209C3` | `P width double` | — |
| `RenderPadding.computeDryLayout` | `Mp L220C3` | `P constraints BoxConstraints` | — |
| `RenderPadding.computeDryBaseline` | `M L234C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderPadding.performLayout` | `M L249C3` | — | — |
| `RenderPadding.debugPaintSize` | `M L266C3` | `P context PaintingContext` · `P offset Offset` | `a269C5` |
| `RenderPadding.debugFillProperties` | `M L280C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderParagraph.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L334) | `C L334C3` | `P text InlineSpan` · `n textAlign TextAlign =TextAlign.start` · `N textDirection TextDirection` · `n softWrap bool =true` · `n overflow TextOverflow =TextOverflow.clip` · `nd textScaleFactor double =1.0` · `n textScaler TextScaler =_UnspecifiedTextScaler()` · `n maxLines int?` · `n locale Locale?` · `n strutStyle StrutStyle?` · `n textWidthBasis TextWidthBasis =TextWidthBasis.parent` · `n textHeightBehavior TextHeightBehavior?` · `n hyphens Hyphens =Hyphens.manual` · `n children List<RenderBox>?` · `n selectionColor Color?` · `n registrar SelectionRegistrar?` · `n devicePixelRatio double =1.0` | `a361C8 a362C8 a363C8` |
| `RenderParagraph.selectableBelongsToParagraph` | `M L533C3` | `P selectable Selectable` | — |
| `RenderParagraph.markNeedsLayout` | `M L558C3` | — | — |
| `RenderParagraph.dispose` | `M L566C3` | — | — |
| `RenderParagraph.computeMinIntrinsicWidth` | `M L803C3` | `P height double` | — |
| `RenderParagraph.computeMaxIntrinsicWidth` | `M L817C3` | `P height double` | — |
| `RenderParagraph.computeMinIntrinsicHeight` | `M L852C3` | `P width double` | — |
| `RenderParagraph.computeMaxIntrinsicHeight` | `M L857C3` | `P width double` | — |
| `RenderParagraph.hitTestSelf` | `M L862C3` | `P position Offset` | — |
| `RenderParagraph.hitTestChildren` | `Mp L865C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderParagraph.systemFontsDidChange` | `M L899C3` | — | — |
| `RenderParagraph.computeDryLayout` | `Mp L922C3` | `P constraints BoxConstraints` | — |
| `RenderParagraph.computeDistanceToActualBaseline` | `M L942C3` | `P baseline TextBaseline` | `a944C5 a945C5` |
| `RenderParagraph.computeDryBaseline` | `M L956C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | `a958C5` |
| `RenderParagraph.performLayout` | `M L971C3` | — | — |
| `RenderParagraph.applyPaintTransform` | `M L1040C3` | `P child RenderBox` · `P transform Matrix4` | — |
| `RenderParagraph.paint` | `M L1045C3` | `P context PaintingContext` · `P offset Offset` | `a1051C5 a1084C5` |
| `RenderParagraph.getOffsetForCaret` | `M L1111C3` | `P position TextPosition` · `P caretPrototype Rect` | `a1115C5` |
| `RenderParagraph.getFullHeightForCaret` | `M L1120C3` | `P position TextPosition` | `a1124C5` |
| `RenderParagraph.getBoxesForSelection` | `M L1129C3` | `P selection TextSelection` · `n boxHeightStyle BoxHeightStyle =BoxHeightStyle.tight` · `n boxWidthStyle BoxWidthStyle =BoxWidthStyle.tight` | `a1150C5` |
| `RenderParagraph.getPositionForOffset` | `M L1159C3` | `P offset Offset` | `a1163C5` |
| `RenderParagraph.getWordBoundary` | `M L1168C3` | `P position TextPosition` | `a1178C5` |
| `RenderParagraph.describeSemanticsConfiguration` | `M L1233C3` | `P config SemanticsConfiguration` | — |
| `RenderParagraph.assembleSemanticsNode` | `M L1361C3` | `P node SemanticsNode` · `P config SemanticsConfiguration` · `P children Iterable<SemanticsNode>` | `a1367C5 a1449C13 a1470C5 a1471C5` |
| `RenderParagraph.clearSemantics` | `M L1484C3` | — | — |
| `RenderParagraph.debugDescribeChildren` | `M L1490C3` | — | — |
| `RenderParagraph.debugFillProperties` | `M L1497C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderPerformanceOverlay.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/performance_overlay.dart#L66) | `C L66C3` | `n optionsMask int =0` | — |
| `RenderPerformanceOverlay.computeMinIntrinsicWidth` | `M L94C3` | `P height double` | — |
| `RenderPerformanceOverlay.computeMaxIntrinsicWidth` | `M L99C3` | `P height double` | — |
| `RenderPerformanceOverlay.computeMinIntrinsicHeight` | `M L116C3` | `P width double` | — |
| `RenderPerformanceOverlay.computeMaxIntrinsicHeight` | `M L121C3` | `P width double` | — |
| `RenderPerformanceOverlay.computeDryLayout` | `Mp L126C3` | `P constraints BoxConstraints` | — |
| `RenderPerformanceOverlay.paint` | `M L132C3` | `P context PaintingContext` · `P offset Offset` | `a134C5` |
| [`RenderPhysicalModel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2134) | `C L2134C3` | `n child RenderBox? ↑∅` · `n shape BoxShape =BoxShape.rectangle` · `n clipBehavior Clip ↑=Clip.none` · `n borderRadius BorderRadius?` · `n elevation double =0.0` · `N color Color` · `n shadowColor Color =Color(4278190080)` | `a2147C8` |
| `RenderPhysicalModel.hitTest` | `M L2191C3` | `P result BoxHitTestResult` · `N position Offset` | `a2195C7` |
| `RenderPhysicalModel.paint` | `M L2203C3` | `P context PaintingContext` · `P offset Offset` | `a2213C5 a2257C5` |
| `RenderPhysicalModel.debugFillProperties` | `M L2263C3` | `P description DiagnosticPropertiesBuilder` | — |
| [`RenderPhysicalShape.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2280) | `C L2280C3` | `n child RenderBox? ↑∅` · `N clipper CustomClipper<Path>` · `n clipBehavior Clip ↑=Clip.none` · `n elevation double =0.0` · `N color Color` · `n shadowColor Color =Color(4278190080)` | `a2292C8` |
| `RenderPhysicalShape.hitTest` | `M L2297C3` | `P result BoxHitTestResult` · `N position Offset` | `a2301C7` |
| `RenderPhysicalShape.paint` | `M L2309C3` | `P context PaintingContext` · `P offset Offset` | `a2319C5 a2362C5` |
| `RenderPhysicalShape.debugFillProperties` | `M L2368C3` | `P description DiagnosticPropertiesBuilder` | — |
| [`RenderPointerListener.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3202) | `C L3202C3` | `n onPointerDown PointerDownEventListener void Function(PointerDownEvent)? F011` · `n onPointerMove PointerMoveEventListener void Function(PointerMoveEvent)? F169` · `n onPointerUp PointerUpEventListener void Function(PointerUpEvent)? F021` · `n onPointerHover PointerHoverEventListener void Function(PointerHoverEvent)? F076` · `n onPointerCancel PointerCancelEventListener void Function(PointerCancelEvent)? F167` · `n onPointerPanZoomStart PointerPanZoomStartEventListener void Function(PointerPanZoomStartEvent)? F171` · `n onPointerPanZoomUpdate PointerPanZoomUpdateEventListener void Function(PointerPanZoomUpdateEvent)? F172` · `n onPointerPanZoomEnd PointerPanZoomEndEventListener void Function(PointerPanZoomEndEvent)? F170` · `n onPointerSignal PointerSignalEventListener void Function(PointerSignalEvent)? F173` · `n behavior HitTestBehavior ↑=HitTestBehavior.deferToChild` · `n child RenderBox? ↑∅` | — |
| `RenderPointerListener.computeSizeForNoChild` | `M L3250C3` | `P constraints BoxConstraints` | — |
| `RenderPointerListener.handleEvent` | `M L3255C3` | `P event PointerEvent` · `P entry HitTestEntry<HitTestTarget>` | `a3257C5` |
| `RenderPointerListener.debugFillProperties` | `M L3272C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderPositionedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L392) | `C L392C3` | `n child RenderBox? ↑∅` · `n widthFactor double?` · `n heightFactor double?` · `n alignment AlignmentGeometry ↑=Alignment.center` · `n textDirection TextDirection? ↑∅` | `a399C8 a400C8` |
| `RenderPositionedBox.computeMinIntrinsicWidth` | `M L432C3` | `P height double` | — |
| `RenderPositionedBox.computeMaxIntrinsicWidth` | `M L437C3` | `P height double` | — |
| `RenderPositionedBox.computeMinIntrinsicHeight` | `M L442C3` | `P width double` | — |
| `RenderPositionedBox.computeMaxIntrinsicHeight` | `M L447C3` | `P width double` | — |
| `RenderPositionedBox.computeDryLayout` | `Mp L452C3` | `P constraints BoxConstraints` | — |
| `RenderPositionedBox.performLayout` | `M L471C3` | — | — |
| `RenderPositionedBox.debugPaintSize` | `M L493C3` | `P context PaintingContext` · `P offset Offset` | `a496C5` |
| `RenderPositionedBox.debugFillProperties` | `M L550C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RenderPositionedBox.computeDryBaseline` | `M L557C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| [`RenderProxyBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L47) | `C L47C3` | `p child RenderBox?` | — |
| [`RenderProxyBoxMixin.setupParentData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L67) | `M L67C3` | `P child RenderObject` | — |
| `RenderProxyBoxMixin.computeMinIntrinsicWidth` | `M L76C3` | `P height double` | — |
| `RenderProxyBoxMixin.computeMaxIntrinsicWidth` | `M L81C3` | `P height double` | — |
| `RenderProxyBoxMixin.computeMinIntrinsicHeight` | `M L86C3` | `P width double` | — |
| `RenderProxyBoxMixin.computeMaxIntrinsicHeight` | `M L91C3` | `P width double` | — |
| `RenderProxyBoxMixin.computeDistanceToActualBaseline` | `M L96C3` | `P baseline TextBaseline` | — |
| `RenderProxyBoxMixin.computeDryBaseline` | `Mp L101C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderProxyBoxMixin.computeDryLayout` | `Mp L107C3` | `P constraints BoxConstraints` | — |
| `RenderProxyBoxMixin.performLayout` | `M L113C3` | — | — |
| `RenderProxyBoxMixin.computeSizeForNoChild` | `M L121C3` | `P constraints BoxConstraints` | — |
| `RenderProxyBoxMixin.hitTestChildren` | `M L127C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderProxyBoxMixin.applyPaintTransform` | `M L132C3` | `P child RenderObject` · `P transform Matrix4` | — |
| `RenderProxyBoxMixin.paint` | `M L135C3` | `P context PaintingContext` · `P offset Offset` | — |
| [`RenderProxyBoxWithHitTestBehavior.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L180) | `C L180C3` | `n behavior HitTestBehavior =HitTestBehavior.deferToChild` · `n child RenderBox?` | — |
| `RenderProxyBoxWithHitTestBehavior.hitTest` | `M L196C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderProxyBoxWithHitTestBehavior.hitTestSelf` | `M L208C3` | `P position Offset` | — |
| `RenderProxyBoxWithHitTestBehavior.debugFillProperties` | `M L211C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderProxySliver.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_sliver.dart#L36) | `C L36C3` | `p child RenderSliver?` | — |
| `RenderProxySliver.setupParentData` | `M L53C3` | `P child RenderObject` | — |
| `RenderProxySliver.performLayout` | `M L60C3` | — | `a62C5` |
| `RenderProxySliver.paint` | `M L67C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderProxySliver.hitTestChildren` | `M L74C3` | `P result SliverHitTestResult` · `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| `RenderProxySliver.childMainAxisPosition` | `M L89C3` | `P child RenderSliver` | `a91C5` |
| `RenderProxySliver.applyPaintTransform` | `M L95C3` | `P child RenderObject` · `P transform Matrix4` | — |
| [`RenderRepaintBoundary.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3475) | `C L3475C3` | `n child RenderBox?` | — |
| `RenderRepaintBoundary.toImage` | `M L3481C3` | `n pixelRatio double =1.0` | `a3541C5` |
| `RenderRepaintBoundary.toImageSync` | `M L3546C3` | `n pixelRatio double =1.0` | `a3607C5` |
| `RenderRepaintBoundary.debugResetMetrics` | `M L3642C3` | — | `a3647C5` |
| `RenderRepaintBoundary.debugRegisterRepaintBoundaryPaint` | `M L3654C3` | `n includedParent bool =true` · `n includedChild bool =false` | `a3656C5` |
| `RenderRepaintBoundary.debugFillProperties` | `M L3666C3` | `P properties DiagnosticPropertiesBuilder` | `a3670C5` |
| [`RenderRotatedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/rotated_box.dart#L25) | `C L25C3` | `N quarterTurns int` · `n child RenderBox?` | — |
| `RenderRotatedBox.computeMinIntrinsicWidth` | `M L43C3` | `P height double` | — |
| `RenderRotatedBox.computeMaxIntrinsicWidth` | `M L51C3` | `P height double` | — |
| `RenderRotatedBox.computeMinIntrinsicHeight` | `M L59C3` | `P width double` | — |
| `RenderRotatedBox.computeMaxIntrinsicHeight` | `M L67C3` | `P width double` | — |
| `RenderRotatedBox.computeDryLayout` | `Mp L77C3` | `P constraints BoxConstraints` | — |
| `RenderRotatedBox.performLayout` | `M L87C3` | — | — |
| `RenderRotatedBox.hitTestChildren` | `M L102C3` | `P result BoxHitTestResult` · `N position Offset` | `a104C5` |
| `RenderRotatedBox.paint` | `M L121C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderRotatedBox.dispose` | `M L138C3` | — | — |
| `RenderRotatedBox.applyPaintTransform` | `M L144C3` | `P child RenderBox` · `P transform Matrix4` | — |
| [`RenderSemanticsAnnotations.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L4193) | `C L4193C3` | `n child RenderBox?` · `N properties SemanticsProperties` · `n container bool =false` · `n explicitChildNodes bool =false` · `n excludeSemantics bool =false` · `n blockUserActions bool =false` · `n localeForSubtree Locale?` · `n textDirection TextDirection?` | — |
| [`RenderSemanticsGestureHandler.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3994) | `C L3994C3` | `n child RenderBox? ↑∅` · `n onTap GestureTapCallback void Function()? F001` · `n onLongPress GestureLongPressCallback void Function()? F001` · `n onHorizontalDragUpdate GestureDragUpdateCallback void Function(DragUpdateDetails)? F020` · `n onVerticalDragUpdate GestureDragUpdateCallback void Function(DragUpdateDetails)? F020` · `n scrollFactor double =0.8` · `n behavior HitTestBehavior ↑=HitTestBehavior.deferToChild` | — |
| `RenderSemanticsGestureHandler.describeSemanticsConfiguration` | `M L4091C3` | `P config SemanticsConfiguration` | — |
| `RenderSemanticsGestureHandler.debugFillProperties` | `M L4175C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderShaderMask.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1142) | `C L1142C3` | `n child RenderBox?` · `N shaderCallback ShaderCallback Shader Function(Rect) F087` · `n blendMode BlendMode =BlendMode.modulate` | — |
| `RenderShaderMask.paint` | `M L1188C3` | `P context PaintingContext` · `P offset Offset` | `a1191C7 a1198C7` |
| [`RenderShiftedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L33) | `C L33C3` | `P child RenderBox?` | — |
| `RenderShiftedBox.computeMinIntrinsicWidth` | `M L38C3` | `P height double` | — |
| `RenderShiftedBox.computeMaxIntrinsicWidth` | `M L43C3` | `P height double` | — |
| `RenderShiftedBox.computeMinIntrinsicHeight` | `M L48C3` | `P width double` | — |
| `RenderShiftedBox.computeMaxIntrinsicHeight` | `M L53C3` | `P width double` | — |
| `RenderShiftedBox.computeDistanceToActualBaseline` | `M L58C3` | `P baseline TextBaseline` | `a62C5 a64C7` |
| `RenderShiftedBox.computeDryBaseline` | `M L76C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderShiftedBox.paint` | `M L93C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderShiftedBox.hitTestChildren` | `M L102C3` | `P result BoxHitTestResult` · `N position Offset` | `a+111C11` |
| [`RenderShrinkWrappingViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L2002) | `C L2002C3` | `n axisDirection AxisDirection ↑=AxisDirection.down` · `N crossAxisDirection AxisDirection` · `N offset ViewportOffset` · `n paintOrder SliverPaintOrder ↑=SliverPaintOrder.firstIsTop` · `n clipBehavior Clip ↑=Clip.hardEdge` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` · `n children List<RenderSliver>?` | — |
| `RenderShrinkWrappingViewport.setupParentData` | `M L2019C3` | `P child RenderObject` | — |
| `RenderShrinkWrappingViewport.debugThrowIfNotCheckingIntrinsics` | `M L2026C3` | — | `a2028C5 t!+2030C9` |
| `RenderShrinkWrappingViewport.performLayout` | `M L2082C3` | — | `a2087C7 a2101C5` |
| `RenderShrinkWrappingViewport.updateOutOfBandData` | `M L2176C3` | `P growthDirection GrowthDirection` · `P childLayoutGeometry SliverGeometry` | `a2178C5` |
| `RenderShrinkWrappingViewport.updateChildLayoutOffset` | `M L2186C3` | `P child RenderSliver` · `P layoutOffset double` · `P growthDirection GrowthDirection` | `a2192C5` |
| `RenderShrinkWrappingViewport.paintOffsetOf` | `M L2197C3` | `P child RenderSliver` | — |
| `RenderShrinkWrappingViewport.scrollOffsetOf` | `M L2207C3` | `P child RenderSliver` · `P scrollOffsetWithinChild double` | `a2209C5 a2210C5` |
| `RenderShrinkWrappingViewport.maxScrollObstructionExtentBefore` | `M L2220C3` | `P child RenderSliver` | `a2222C5 a2223C5` |
| `RenderShrinkWrappingViewport.applyPaintTransform` | `M L2233C3` | `P child RenderObject` · `P transform Matrix4` | — |
| `RenderShrinkWrappingViewport.computeChildMainAxisPosition` | `M L2240C3` | `P child RenderSliver` · `P parentMainAxisPosition double` | `a2242C5` |
| `RenderShrinkWrappingViewport.labelForChild` | `M L2257C3` | `P index int` | — |
| [`RenderSizedOverflowBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L1033) | `C L1033C3` | `n child RenderBox? ↑∅` · `N requestedSize Size` · `n alignment AlignmentGeometry ↑=Alignment.center` · `n textDirection TextDirection? ↑∅` | — |
| `RenderSizedOverflowBox.computeMinIntrinsicWidth` | `M L1055C3` | `P height double` | — |
| `RenderSizedOverflowBox.computeMaxIntrinsicWidth` | `M L1060C3` | `P height double` | — |
| `RenderSizedOverflowBox.computeMinIntrinsicHeight` | `M L1065C3` | `P width double` | — |
| `RenderSizedOverflowBox.computeMaxIntrinsicHeight` | `M L1070C3` | `P width double` | — |
| `RenderSizedOverflowBox.computeDistanceToActualBaseline` | `M L1075C3` | `P baseline TextBaseline` | — |
| `RenderSizedOverflowBox.computeDryBaseline` | `M L1089C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderSizedOverflowBox.computeDryLayout` | `Mp L1104C3` | `P constraints BoxConstraints` | — |
| `RenderSizedOverflowBox.performLayout` | `M L1110C3` | — | — |
| [`RenderSliver.debugResetSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1407) | `M L1407C3` | — | — |
| `RenderSliver.debugAssertDoesMeetConstraints` | `M L1410C3` | — | `a1412C5 a1419C5 t!+1421C9` |
| `RenderSliver.performResize` | `M L1444C3` | — | `a1446C5` |
| `RenderSliver.hitTest` | `M L1461C3` | `P result SliverHitTestResult` · `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| `RenderSliver.hitTestSelf` | `Mp L1527C3` | `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| `RenderSliver.hitTestChildren` | `Mp L1537C3` | `P result SliverHitTestResult` · `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| `RenderSliver.calculatePaintOffset` | `M L1555C3` | `P constraints SliverConstraints` · `N from double` · `N to double` | `a1577C5` |
| `RenderSliver.calculateCacheOffset` | `M L1588C3` | `P constraints SliverConstraints` · `N from double` · `N to double` | `a1601C5` |
| `RenderSliver.childMainAxisPosition` | `Mp L1612C3` | `P child RenderObject` | `a1640C5 t!+1641C7` |
| `RenderSliver.childCrossAxisPosition` | `Mp L1648C3` | `P child RenderObject` | — |
| `RenderSliver.childScrollOffset` | `M L1664C3` | `P child RenderObject` | `a1677C5` |
| `RenderSliver.applyPaintTransform` | `M L1681C3` | `P child RenderObject` · `P transform Matrix4` | `a1683C5 t!+1684C7` |
| `RenderSliver.getAbsoluteSizeRelativeToOrigin` | `Mp L1690C3` | — | `a1701C5 a1702C5` |
| `RenderSliver.getAbsoluteSize` | `Mp L1714C3` | — | `a1725C5 a1726C5` |
| `RenderSliver.getMaxPaintRect` | `Mp L1737C3` | — | — |
| `RenderSliver.debugPaint` | `M L1832C3` | `P context PaintingContext` · `P offset Offset` | `a1834C5` |
| `RenderSliver.handleEvent` | `M L1886C3` | `P event PointerEvent` · `P entry SliverHitTestEntry` | — |
| `RenderSliver.debugFillProperties` | `M L1889C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderSliverAnimatedOpacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_sliver.dart#L383) | `C L383C3` | `N opacity Animation<double>` · `n alwaysIncludeSemantics bool =false` · `n sliver RenderSliver?` | — |
| [`RenderSliverBoxChildManager.createChild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_multi_box_adaptor.dart#L26) | `Ma L26C3` | `P index int` · `N after RenderBox?` | — |
| `RenderSliverBoxChildManager.removeChild` | `Ma L53C3` | `P child RenderBox` | — |
| `RenderSliverBoxChildManager.estimateMaxScrollOffset` | `Ma L64C3` | `P constraints SliverConstraints` · `n firstIndex int? ?` · `n lastIndex int? ?` · `n leadingScrollOffset double? ?` · `n trailingScrollOffset double? ?` | — |
| `RenderSliverBoxChildManager.didAdoptChild` | `Ma L100C3` | `P child RenderBox` | — |
| `RenderSliverBoxChildManager.setDidUnderflow` | `Ma L108C3` | `P value bool` | — |
| `RenderSliverBoxChildManager.didStartLayout` | `M L121C3` | — | — |
| `RenderSliverBoxChildManager.didFinishLayout` | `M L125C3` | — | — |
| `RenderSliverBoxChildManager.debugAssertChildListLocked` | `M L128C3` | — | — |
| [`RenderSliverClipRect.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_clip.dart#L60) | `C L60C3` | `n clipper CustomClipper<Rect>? ↑∅` · `n clipBehavior Clip =Clip.hardEdge` · `n clipOverlap ClipOverlapBehavior =ClipOverlapBehavior.followEdge` | — |
| `RenderSliverClipRect.buildClip` | `M L73C3` | — | — |
| `RenderSliverClipRect.clipContains` | `M L110C3` | `P offset Offset` · `P clip Rect` | — |
| `RenderSliverClipRect.paint` | `M L113C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderSliverClipRect.debugFillProperties` | `M L140C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderSliverClipRRect.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_clip.dart#L153) | `C L153C3` | `n borderRadius BorderRadiusGeometry =BorderRadiusGeometry.zero` · `n clipper CustomClipper<RRect>? ↑∅` · `n clipBehavior Clip =Clip.antiAlias` · `n clipOverlap ClipOverlapBehavior =ClipOverlapBehavior.followEdge` · `n textDirection TextDirection?` | — |
| `RenderSliverClipRRect.buildClip` | `M L197C3` | — | — |
| `RenderSliverClipRRect.clipContains` | `M L244C3` | `P offset Offset` · `P clip RRect` | — |
| `RenderSliverClipRRect.paint` | `M L247C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderSliverClipRRect.debugFillProperties` | `M L275C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderSliverConstrainedCrossAxis.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_sliver.dart#L401) | `C L401C3` | `N maxExtent double` | `a406C7` |
| `RenderSliverConstrainedCrossAxis.performLayout` | `M L421C3` | — | `a423C5 a424C5` |
| [`RenderSliverCrossAxisGroup.setupParentData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_group.dart#L34) | `M L34C3` | `P child RenderObject` | — |
| `RenderSliverCrossAxisGroup.childMainAxisPosition` | `M L42C3` | `P child RenderSliver` | — |
| `RenderSliverCrossAxisGroup.childCrossAxisPosition` | `M L45C3` | `P child RenderSliver` | — |
| `RenderSliverCrossAxisGroup.performLayout` | `M L54C3` | — | `a59C5 a70C9 a73C9 a93C9` |
| `RenderSliverCrossAxisGroup.paint` | `M L132C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderSliverCrossAxisGroup.applyPaintTransform` | `M L145C3` | `P child RenderSliver` · `P transform Matrix4` | — |
| `RenderSliverCrossAxisGroup.hitTestChildren` | `M L151C3` | `P result SliverHitTestResult` · `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| [`RenderSliverEdgeInsetsPadding.setupParentData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_padding.dart#L96) | `M L96C3` | `P child RenderObject` | — |
| `RenderSliverEdgeInsetsPadding.performLayout` | `M L103C3` | — | `a111C5 a211C5 a212C5 a213C5 a214C5` |
| `RenderSliverEdgeInsetsPadding.hitTestChildren` | `M L217C3` | `P result SliverHitTestResult` · `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| `RenderSliverEdgeInsetsPadding.childMainAxisPosition` | `M L237C3` | `P child RenderSliver` | `a239C5` |
| `RenderSliverEdgeInsetsPadding.childCrossAxisPosition` | `M L243C3` | `P child RenderSliver` | `a245C5 a246C5` |
| `RenderSliverEdgeInsetsPadding.childScrollOffset` | `M L253C3` | `P child RenderObject` | `a255C5` |
| `RenderSliverEdgeInsetsPadding.applyPaintTransform` | `M L259C3` | `P child RenderObject` · `P transform Matrix4` | `a261C5` |
| `RenderSliverEdgeInsetsPadding.paint` | `M L266C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderSliverEdgeInsetsPadding.debugPaint` | `M L274C3` | `P context PaintingContext` · `P offset Offset` | `a277C5 a!+286C11 a!+287C11 a!+288C11 a!+289C11` |
| [`RenderSliverFillRemaining.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L186) | `C L186C3` | `n child RenderBox? ↑∅` | — |
| `RenderSliverFillRemaining.performLayout` | `M L190C3` | — | `a210C5 a218C5 a219C5` |
| [`RenderSliverFillRemainingAndOverscroll.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L257) | `C L257C3` | `n child RenderBox? ↑∅` | — |
| `RenderSliverFillRemainingAndOverscroll.performLayout` | `M L261C3` | — | `a300C5 a308C5 a309C5` |
| `RenderSliverFillRemainingAndOverscroll.setChildParentData` | `M L325C3` | `P child RenderObject` · `P constraints SliverConstraints` · `P geometry SliverGeometry` | — |
| [`RenderSliverFillRemainingWithScrollable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L121) | `C L121C3` | `n child RenderBox? ↑∅` | — |
| `RenderSliverFillRemainingWithScrollable.performLayout` | `M L125C3` | — | `a148C5 a149C5` |
| [`RenderSliverFillViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L34) | `C L34C3` | `N childManager RenderSliverBoxChildManager` · `n viewportFraction double =1.0` · `n allowImplicitScrolling bool =true` | `a40C8` |
| `RenderSliverFillViewport.visitChildrenForSemantics` | `M L74C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| [`RenderSliverFixedExtentBoxAdaptor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fixed_extent_list.dart#L43) | `C L43C3` | `N childManager RenderSliverBoxChildManager` | — |
| `RenderSliverFixedExtentBoxAdaptor.indexToLayoutOffset` | `Mpt L59C3` | `Pd itemExtent double` · `P index int` | — |
| `RenderSliverFixedExtentBoxAdaptor.getMinChildIndexForScrollOffset` | `Mpt L97C3` | `P scrollOffset double` · `Pd itemExtent double` | — |
| `RenderSliverFixedExtentBoxAdaptor.getMaxChildIndexForScrollOffset` | `Mpt L130C3` | `P scrollOffset double` · `Pd itemExtent double` | — |
| `RenderSliverFixedExtentBoxAdaptor.estimateMaxScrollOffset` | `Mp L163C3` | `P constraints SliverConstraints` · `n firstIndex int?` · `n lastIndex int?` · `n leadingScrollOffset double?` · `n trailingScrollOffset double?` | — |
| `RenderSliverFixedExtentBoxAdaptor.computeMaxScrollOffset` | `Mpt L192C3` | `P constraints SliverConstraints` · `Pd itemExtent double` | — |
| `RenderSliverFixedExtentBoxAdaptor.paintExtentOf` | `M L287C3` | `P child RenderBox` | — |
| `RenderSliverFixedExtentBoxAdaptor.debugAssertDoesMeetConstraints` | `M L297C3` | — | `a300C5 t!+307C11` |
| `RenderSliverFixedExtentBoxAdaptor.performLayout` | `M L325C3` | — | `a327C5 a331C5 a338C5 a340C5 a398C7 a428C7 a442C5 a445C5 a446C5 a447C5` |
| [`RenderSliverFixedExtentList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fixed_extent_list.dart#L519) | `C L519C3` | `N childManager RenderSliverBoxChildManager` · `N itemExtent double` | — |
| [`RenderSliverFloatingPersistentHeader.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L509) | `C L509C3` | `n child RenderBox? ↑∅` · `n vsync TickerProvider?` · `n snapConfiguration FloatingHeaderSnapConfiguration?` · `n stretchConfiguration OverScrollHeaderStretchConfiguration? ↑∅` · `N showOnScreenConfiguration PersistentHeaderShowOnScreenConfiguration?` | — |
| `RenderSliverFloatingPersistentHeader.detach` | `M L533C3` | — | — |
| `RenderSliverFloatingPersistentHeader.updateGeometry` | `Mp L576C3` | — | — |
| `RenderSliverFloatingPersistentHeader.updateScrollStartDirection` | `M L616C3` | `P direction ScrollDirection` | — |
| `RenderSliverFloatingPersistentHeader.maybeStartSnapAnimation` | `M L622C3` | `P direction ScrollDirection` | — |
| `RenderSliverFloatingPersistentHeader.maybeStopSnapAnimation` | `M L643C3` | `P direction ScrollDirection` | — |
| `RenderSliverFloatingPersistentHeader.performLayout` | `M L649C3` | — | — |
| `RenderSliverFloatingPersistentHeader.showOnScreen` | `M L691C3` | `n descendant RenderObject?` · `n rect Rect?` · `n duration Duration =Duration.zero` · `n curve Curve =Curves.ease` | `a708C5 a760C7` |
| `RenderSliverFloatingPersistentHeader.childMainAxisPosition` | `M L776C3` | `P child RenderBox` | `a778C5` |
| `RenderSliverFloatingPersistentHeader.debugFillProperties` | `M L782C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderSliverFloatingPinnedPersistentHeader.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L799) | `C L799C3` | `n child RenderBox? ↑∅` · `n vsync TickerProvider? ↑∅` · `n snapConfiguration FloatingHeaderSnapConfiguration? ↑∅` · `n stretchConfiguration OverScrollHeaderStretchConfiguration? ↑∅` · `n showOnScreenConfiguration PersistentHeaderShowOnScreenConfiguration? ↑∅` | — |
| `RenderSliverFloatingPinnedPersistentHeader.updateGeometry` | `M L810C3` | — | — |
| [`RenderSliverGrid.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L562) | `C L562C3` | `N childManager RenderSliverBoxChildManager` · `N gridDelegate SliverGridDelegate` | — |
| `RenderSliverGrid.setupParentData` | `M L566C3` | `P child RenderObject` | — |
| `RenderSliverGrid.childCrossAxisPosition` | `M L586C3` | `P child RenderBox` | — |
| `RenderSliverGrid.performLayout` | `M L592C3` | — | `a599C5 a601C5 a645C7 a680C7 a686C5 a687C5 a688C5` |
| [`RenderSliverHelpers.hitTestBoxChild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1906) | `Mp L1906C3` | `P result BoxHitTestResult` · `P child RenderBox` · `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| `RenderSliverHelpers.applyPaintTransformForBoxChild` | `Mp L1953C3` | `P child RenderBox` · `P transform Matrix4` | — |
| [`RenderSliverIgnorePointer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_sliver.dart#L225) | `C L225C3` | `n sliver RenderSliver?` · `n ignoring bool =true` | — |
| `RenderSliverIgnorePointer.hitTest` | `M L246C3` | `P result SliverHitTestResult` · `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| `RenderSliverIgnorePointer.describeSemanticsConfiguration` | `M L260C3` | `P config SemanticsConfiguration` | — |
| `RenderSliverIgnorePointer.debugFillProperties` | `M L266C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderSliverList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_list.dart#L41) | `C L41C3` | `N childManager RenderSliverBoxChildManager` | — |
| `RenderSliverList.performLayout` | `M L45C3` | — | `a52C5 a54C5 a166C7 a171C5 a184C9 a204C5 a205C5 a+226C7 a+253C7 a+256C7 a265C9 a266C9 a269C9 a298C5 a310C7` |
| [`RenderSliverMainAxisGroup.setupParentData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_group.dart#L213) | `M L213C3` | `P child RenderObject` | — |
| `RenderSliverMainAxisGroup.childScrollOffset` | `M L220C3` | `P child RenderObject` | `a222C5 a223C5` |
| `RenderSliverMainAxisGroup.childMainAxisPosition` | `M L268C3` | `P child RenderSliver` | — |
| `RenderSliverMainAxisGroup.childCrossAxisPosition` | `M L284C3` | `P child RenderSliver` | — |
| `RenderSliverMainAxisGroup.performLayout` | `M L287C3` | — | `a342C7 a362C7 t!+364C11` |
| `RenderSliverMainAxisGroup.paint` | `M L441C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderSliverMainAxisGroup.applyPaintTransform` | `M L453C3` | `P child RenderSliver` · `P transform Matrix4` | — |
| `RenderSliverMainAxisGroup.hitTestChildren` | `M L459C3` | `P result SliverHitTestResult` · `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| `RenderSliverMainAxisGroup.visitChildrenForSemantics` | `M L484C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| [`RenderSliverMultiBoxAdaptor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_multi_box_adaptor.dart#L206) | `C L206C3` | `N childManager RenderSliverBoxChildManager` | `a208C5` |
| `RenderSliverMultiBoxAdaptor.setupParentData` | `M L214C3` | `P child RenderObject` | — |
| `RenderSliverMultiBoxAdaptor.adoptChild` | `M L254C3` | `P child RenderObject` | — |
| `RenderSliverMultiBoxAdaptor.insert` | `M L281C3` | `P child RenderBox` · `n after RenderBox?` | `a283C5 a285C5 a286C5` |
| `RenderSliverMultiBoxAdaptor.move` | `M L289C3` | `P child RenderBox` · `n after RenderBox?` | `a313C7 a322C7` |
| `RenderSliverMultiBoxAdaptor.remove` | `M L332C3` | `P child RenderBox` | `a339C5 a340C5` |
| `RenderSliverMultiBoxAdaptor.removeAll` | `M L348C3` | — | — |
| `RenderSliverMultiBoxAdaptor.attach` | `M L388C3` | `P owner PipelineOwner` | — |
| `RenderSliverMultiBoxAdaptor.detach` | `M L396C3` | — | — |
| `RenderSliverMultiBoxAdaptor.redepthChildren` | `M L404C3` | — | — |
| `RenderSliverMultiBoxAdaptor.visitChildren` | `M L410C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderSliverMultiBoxAdaptor.visitChildrenForSemantics` | `M L416C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderSliverMultiBoxAdaptor.addInitialChild` | `Mp L434C3` | `n index int =0` · `n layoutOffset double =0.0` | `a452C5 a453C5 a456C7 a457C7` |
| `RenderSliverMultiBoxAdaptor.insertAndLayoutLeadingChild` | `Mp L466C3` | `P childConstraints BoxConstraints` · `n parentUsesSize bool =false` | `a484C5` |
| `RenderSliverMultiBoxAdaptor.insertAndLayoutChild` | `Mp L495C3` | `P childConstraints BoxConstraints` · `N after RenderBox?` · `n parentUsesSize bool =false` | `a513C5 a514C5` |
| `RenderSliverMultiBoxAdaptor.calculateLeadingGarbage` | `Mpt L526C3` | `N firstIndex int` | — |
| `RenderSliverMultiBoxAdaptor.calculateTrailingGarbage` | `Mpt L547C3` | `N lastIndex int` | — |
| `RenderSliverMultiBoxAdaptor.collectGarbage` | `Mp L568C3` | `P leadingGarbage int` · `P trailingGarbage int` | `a586C5 a587C5 a+607C7` |
| `RenderSliverMultiBoxAdaptor.indexOf` | `M L616C3` | `P child RenderBox` | `a620C5` |
| `RenderSliverMultiBoxAdaptor.paintExtentOf` | `Mp L624C3` | `P child RenderBox` | `a628C5` |
| `RenderSliverMultiBoxAdaptor.hitTestChildren` | `M L635C3` | `P result SliverHitTestResult` · `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| `RenderSliverMultiBoxAdaptor.childMainAxisPosition` | `M L657C3` | `P child RenderBox` | — |
| `RenderSliverMultiBoxAdaptor.childScrollOffset` | `M L662C3` | `P child RenderObject` | `a664C5` |
| `RenderSliverMultiBoxAdaptor.paintsChild` | `M L669C3` | `P child RenderBox` | — |
| `RenderSliverMultiBoxAdaptor.applyPaintTransform` | `M L675C3` | `P child RenderBox` · `P transform Matrix4` | — |
| `RenderSliverMultiBoxAdaptor.paint` | `M L691C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderSliverMultiBoxAdaptor.debugFillProperties` | `M L748C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RenderSliverMultiBoxAdaptor.debugAssertChildListIsNonEmptyAndContiguous` | `M L760C3` | — | `a765C5 a!+766C7 a!+771C9` |
| `RenderSliverMultiBoxAdaptor.debugDescribeChildren` | `M L779C3` | — | — |
| [`RenderSliverOffstage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_sliver.dart#L277) | `C L277C3` | `n offstage bool =true` · `n sliver RenderSliver?` | — |
| `RenderSliverOffstage.performLayout` | `M L300C3` | — | `a302C5` |
| `RenderSliverOffstage.hitTest` | `M L311C3` | `P result SliverHitTestResult` · `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| `RenderSliverOffstage.hitTestChildren` | `M L325C3` | `P result SliverHitTestResult` · `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| `RenderSliverOffstage.paint` | `M L341C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderSliverOffstage.visitChildrenForSemantics` | `M L349C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderSliverOffstage.debugFillProperties` | `M L357C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RenderSliverOffstage.debugDescribeChildren` | `M L363C3` | — | — |
| [`RenderSliverOpacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_sliver.dart#L113) | `C L113C3` | `n opacity double =1.0` · `n alwaysIncludeSemantics bool =false` · `n sliver RenderSliver?` | `a120C8` |
| `RenderSliverOpacity.paint` | `M L173C3` | `P context PaintingContext` · `P offset Offset` | `a181C7 a183C7` |
| `RenderSliverOpacity.visitChildrenForSemantics` | `M L190C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderSliverOpacity.debugFillProperties` | `M L197C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderSliverPadding.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_padding.dart#L306) | `C L306C3` | `N padding EdgeInsetsGeometry` · `n textDirection TextDirection?` · `n child RenderSliver?` | `a313C8` |
| `RenderSliverPadding.performLayout` | `M L364C3` | — | — |
| `RenderSliverPadding.debugFillProperties` | `M L370C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderSliverPersistentHeader.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L122) | `C L122C3` | `n child RenderBox?` · `n stretchConfiguration OverScrollHeaderStretchConfiguration?` | — |
| `RenderSliverPersistentHeader.updateChild` | `Mp L180C3` | `P shrinkOffset double` · `P overlapsContent bool` | — |
| `RenderSliverPersistentHeader.markNeedsLayout` | `M L203C3` | — | — |
| `RenderSliverPersistentHeader.layoutChild` | `Mp L211C3` | `P scrollOffset double` · `P maxExtent double` · `n overlapsContent bool =false` | `a+226C9 a233C5 t!+237C7` |
| `RenderSliverPersistentHeader.childMainAxisPosition` | `M L264C3` | `P child RenderObject` | — |
| `RenderSliverPersistentHeader.hitTestChildren` | `M L287C3` | `P result SliverHitTestResult` · `N mainAxisPosition double` · `N crossAxisPosition double` | `a293C5` |
| `RenderSliverPersistentHeader.applyPaintTransform` | `M L305C3` | `P child RenderObject` · `P transform Matrix4` | `a307C5` |
| `RenderSliverPersistentHeader.paint` | `M L311C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderSliverPersistentHeader.describeSemanticsConfiguration` | `M L333C3` | `P config SemanticsConfiguration` | — |
| `RenderSliverPersistentHeader.debugFillProperties` | `M L339C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderSliverPinnedPersistentHeader.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L405) | `C L405C3` | `n child RenderBox? ↑∅` · `n stretchConfiguration OverScrollHeaderStretchConfiguration? ↑∅` · `n showOnScreenConfiguration PersistentHeaderShowOnScreenConfiguration? =PersistentHeaderShowOnScreenConfiguration()` | — |
| `RenderSliverPinnedPersistentHeader.performLayout` | `M L419C3` | — | — |
| `RenderSliverPinnedPersistentHeader.childMainAxisPosition` | `M L447C3` | `P child RenderBox` | — |
| `RenderSliverPinnedPersistentHeader.showOnScreen` | `M L450C3` | `n descendant RenderObject?` · `n rect Rect?` · `n duration Duration =Duration.zero` · `n curve Curve =Curves.ease` | — |
| [`RenderSliverScrollingPersistentHeader.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L353) | `C L353C3` | `n child RenderBox? ↑∅` · `n stretchConfiguration OverScrollHeaderStretchConfiguration? ↑∅` | — |
| `RenderSliverScrollingPersistentHeader.updateGeometry` | `Mp L361C3` | — | — |
| `RenderSliverScrollingPersistentHeader.performLayout` | `M L385C3` | — | — |
| `RenderSliverScrollingPersistentHeader.childMainAxisPosition` | `M L391C3` | `P child RenderBox` | `a393C5 a394C5` |
| [`RenderSliverSemanticsAnnotations.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_sliver.dart#L438) | `C L438C3` | `n child RenderSliver?` · `N properties SemanticsProperties` · `n container bool =false` · `n explicitChildNodes bool =false` · `n excludeSemantics bool =false` · `n blockUserActions bool =false` · `n localeForSubtree Locale?` · `n textDirection TextDirection?` | — |
| [`RenderSliverSingleBoxAdapter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1996) | `C L1996C3` | `n child RenderBox?` | — |
| `RenderSliverSingleBoxAdapter.setupParentData` | `M L2001C3` | `P child RenderObject` | — |
| `RenderSliverSingleBoxAdapter.setChildParentData` | `Mp L2008C3` | `P child RenderObject` · `P constraints SliverConstraints` · `P geometry SliverGeometry` | — |
| `RenderSliverSingleBoxAdapter.hitTestChildren` | `M L2035C3` | `P result SliverHitTestResult` · `N mainAxisPosition double` · `N crossAxisPosition double` | `a2041C5` |
| `RenderSliverSingleBoxAdapter.childMainAxisPosition` | `M L2053C3` | `P child RenderBox` | — |
| `RenderSliverSingleBoxAdapter.applyPaintTransform` | `M L2058C3` | `P child RenderObject` · `P transform Matrix4` | `a2060C5` |
| `RenderSliverSingleBoxAdapter.paint` | `M L2065C3` | `P context PaintingContext` · `P offset Offset` | — |
| [`RenderSliverToBoxAdapter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L2087) | `C L2087C3` | `n child RenderBox? ↑∅` | — |
| `RenderSliverToBoxAdapter.performLayout` | `M L2090C3` | — | `a2105C5 a2106C5` |
| [`RenderSliverVariedExtentList.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fixed_extent_list.dart#L538) | `C L538C3` | `N childManager RenderSliverBoxChildManager` · `N itemExtentBuilder ItemExtentBuilder double? Function(int, SliverLayoutDimensions) F049` | — |
| [`RenderSliverWithKeepAliveMixin.setupParentData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_multi_box_adaptor.dart#L154) | `M L154C3` | `P child RenderObject` | `a158C5` |
| [`RenderStack.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/stack.dart#L375) | `C L375C3` | `n children List<RenderBox>?` · `n alignment AlignmentGeometry =AlignmentDirectional.topStart` · `n textDirection TextDirection?` · `n fit StackFit =StackFit.loose` · `n clipBehavior Clip =Clip.hardEdge` | — |
| `RenderStack.setupParentData` | `M L391C3` | `P child RenderBox` | — |
| `RenderStack.getIntrinsicDimension` | `Ms L481C3` | `P firstChild RenderBox?` · `P mainChildSizeGetter double Function(RenderBox) F289` | `a493C7` |
| `RenderStack.computeMinIntrinsicWidth` | `M L499C3` | `P height double` | — |
| `RenderStack.computeMaxIntrinsicWidth` | `M L507C3` | `P height double` | — |
| `RenderStack.computeMinIntrinsicHeight` | `M L515C3` | `P width double` | — |
| `RenderStack.computeMaxIntrinsicHeight` | `M L523C3` | `P width double` | — |
| `RenderStack.computeDistanceToActualBaseline` | `M L531C3` | `P baseline TextBaseline` | — |
| `RenderStack.layoutPositionedChild` | `Ms L536C3` | `P child RenderBox` · `P childParentData StackParentData` · `P size Size` · `P alignment Alignment` | `a545C5 a546C5` |
| `RenderStack.computeDryBaseline` | `M L594C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderStack.computeDryLayout` | `Mp L616C3` | `P constraints BoxConstraints` | — |
| `RenderStack.performLayout` | `M L674C3` | — | `a694C7` |
| `RenderStack.hitTestChildren` | `M L699C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderStack.paintStack` | `Mp L704C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderStack.paint` | `M L713C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderStack.dispose` | `M L732C3` | — | — |
| `RenderStack.describeApproximatePaintClip` | `M L738C3` | `P child RenderObject` | — |
| `RenderStack.debugFillProperties` | `M L750C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderTable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L362) | `C L362C3` | `n columns int?` · `n rows int?` · `n columnWidths Map<int, TableColumnWidth>?` · `n defaultColumnWidth TableColumnWidth =FlexColumnWidth()` · `N textDirection TextDirection` · `n border TableBorder?` · `n rowDecorations List<Decoration?>?` · `n configuration ImageConfiguration =ImageConfiguration.empty` · `n defaultVerticalAlignment TableCellVerticalAlignment =TableCellVerticalAlignment.top` · `n textBaseline TextBaseline?` · `n children List<List<RenderBox>>?` | `a385C8 a386C8 a387C8` |
| `RenderTable.setColumnWidth` | `M L487C3` | `P column int` · `P value TableColumnWidth` | — |
| `RenderTable.setupParentData` | `M L593C3` | `P child RenderObject` | — |
| `RenderTable.describeSemanticsConfiguration` | `M L600C3` | `P config SemanticsConfiguration` | — |
| `RenderTable.clearSemantics` | `M L612C3` | — | — |
| `RenderTable.assembleSemanticsNode` | `M L619C3` | `P node SemanticsNode` · `P config SemanticsConfiguration` · `P children Iterable<SemanticsNode>` | — |
| `RenderTable.setFlatChildren` | `M L797C3` | `P columns int` · `P cells List<RenderBox?>` | `a809C5 a812C7 a815C9 a828C5 a864C5` |
| `RenderTable.setChildren` | `M L868C3` | `P cells List<List<RenderBox>>?` | `a884C5` |
| `RenderTable.addRow` | `M L887C3` | `P cells List<RenderBox?>` | `a891C5 a892C5` |
| `RenderTable.setChild` | `M L903C3` | `P x int` · `P y int` · `P value RenderBox?` | `a909C5 a910C5` |
| `RenderTable.attach` | `M L925C3` | `P owner PipelineOwner` | — |
| `RenderTable.detach` | `M L933C3` | — | — |
| `RenderTable.visitChildren` | `M L947C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | `a949C5` |
| `RenderTable.redepthChildren` | `Mp L957C3` | — | — |
| `RenderTable.computeMinIntrinsicWidth` | `M L963C3` | `P height double` | `a965C5` |
| `RenderTable.computeMaxIntrinsicWidth` | `M L978C3` | `P height double` | `a980C5` |
| `RenderTable.computeMinIntrinsicHeight` | `M L993C3` | `P width double` | `a997C5` |
| `RenderTable.computeMaxIntrinsicHeight` | `M L1017C3` | `P width double` | — |
| `RenderTable.computeDistanceToActualBaseline` | `M L1023C3` | `P baseline TextBaseline` | `a1027C5` |
| `RenderTable.column` | `M L1031C3` | `P x int` | — |
| `RenderTable.row` | `M L1047C3` | `P y int` | — |
| `RenderTable.getRowBox` | `M L1237C3` | `P row int` | `a1245C5 a1246C5 a1247C5` |
| `RenderTable.computeDryBaseline` | `M L1251C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderTable.computeDryLayout` | `Mp L1282C3` | `P constraints BoxConstraints` | `a1300C15` |
| `RenderTable.performLayout` | `M L1322C3` | — | `a1327C5 a1373C15 a1442C5` |
| `RenderTable.hitTestChildren` | `M L1445C3` | `P result BoxHitTestResult` · `N position Offset` | `a1447C5 a+1456C13` |
| `RenderTable.paint` | `M L1468C3` | `P context PaintingContext` · `P offset Offset` | `a1470C5 a1483C5 a1485C7 a1508C5 a1509C5` |
| `RenderTable.debugFillProperties` | `M L1521C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RenderTable.debugDescribeChildren` | `M L1548C3` | — | — |
| [`RenderTransform.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2527) | `C L2527C3` | `N transform Matrix4` · `n origin Offset?` · `n alignment AlignmentGeometry?` · `n textDirection TextDirection?` · `n transformHitTests bool =true` · `n filterQuality FilterQuality?` · `n child RenderBox?` | — |
| `RenderTransform.setIdentity` | `M L2643C3` | — | — |
| `RenderTransform.rotateX` | `M L2650C3` | `P radians double` | — |
| `RenderTransform.rotateY` | `M L2657C3` | `P radians double` | — |
| `RenderTransform.rotateZ` | `M L2664C3` | `P radians double` | — |
| `RenderTransform.translate` | `M L2671C3` | `P x double` · `p y double =0.0` · `p z double =0.0` | — |
| `RenderTransform.scale` | `M L2678C3` | `P x double` · `p y double?` · `p z double?` | — |
| `RenderTransform.hitTest` | `M L2709C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderTransform.hitTestChildren` | `M L2718C3` | `P result BoxHitTestResult` · `N position Offset` | `a2720C5` |
| `RenderTransform.paint` | `M L2730C3` | `P context PaintingContext` · `P offset Offset` | `a2769C9` |
| `RenderTransform.applyPaintTransform` | `M L2777C3` | `P child RenderBox` · `P transform Matrix4` | — |
| `RenderTransform.debugFillProperties` | `M L2782C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderTreeSliver.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_tree.dart#L109) | `C L109C3` | `N childManager RenderSliverBoxChildManager` · `N itemExtentBuilder ItemExtentBuilder double? Function(int, SliverLayoutDimensions) F049` · `N activeAnimations Map<UniqueKey, ({int fromIndex, int toIndex, double value})>` · `N indentation double` | — |
| `RenderTreeSliver.setupParentData` | `M L175C3` | `P child RenderBox` | — |
| `RenderTreeSliver.dispose` | `M L182C3` | — | — |
| `RenderTreeSliver.performLayout` | `M L191C3` | — | `a193C5` |
| `RenderTreeSliver.getMinChildIndexForScrollOffset` | `M L202C3` | `P scrollOffset double` · `P itemExtent double` | — |
| `RenderTreeSliver.getMaxChildIndexForScrollOffset` | `M L209C3` | `P scrollOffset double` · `P itemExtent double` | — |
| `RenderTreeSliver.childCrossAxisPosition` | `M L276C3` | `P child RenderObject` | — |
| `RenderTreeSliver.indexToLayoutOffset` | `M L282C3` | `P itemExtent double` · `P index int` | `a302C9` |
| `RenderTreeSliver.paint` | `M L316C3` | `P context PaintingContext` · `P offset Offset` | — |
| [`RenderUiKitView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L440) | `C L440C3` | `N viewController UiKitViewController` · `N hitTestBehavior PlatformViewHitTestBehavior` · `N gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` | — |
| `RenderUiKitView.updateGestureRecognizers` | `M L447C3` | `P gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` | `a450C5` |
| `RenderUiKitView.handleEvent` | `M L465C3` | `P event PointerEvent` · `P entry HitTestEntry<HitTestTarget>` | — |
| `RenderUiKitView.detach` | `M L474C3` | — | — |
| `RenderUiKitView.dispose` | `M L480C3` | — | — |
| [`RenderView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L135) | `C L135C3` | `n child RenderBox?` · `n configuration ViewConfiguration?` · `N view FlutterView` | — |
| `RenderView.prepareInitialFrame` | `M L234C3` | — | `a250C5 a254C5 a258C5 a261C5` |
| `RenderView.debugAssertDoesMeetConstraints` | `M L277C3` | — | `a279C5` |
| `RenderView.performResize` | `M L282C3` | — | `a284C5` |
| `RenderView.performLayout` | `M L287C3` | — | `a289C5 a293C5 a294C5` |
| `RenderView.hitTest` | `M L297C3` | `P result HitTestResult` · `N position Offset` | — |
| `RenderView.paint` | `M L316C3` | `P context PaintingContext` · `P offset Offset` | `a321C5` |
| `RenderView.applyPaintTransform` | `M L332C3` | `P child RenderBox` · `P transform Matrix4` | `a334C5` |
| `RenderView.compositeFrame` | `M L339C3` | — | `a351C7 a352C7 a353C7 a359C7 a362C7` |
| `RenderView.updateSemantics` | `M L377C3` | `P update SemanticsUpdate` | — |
| `RenderView.debugFillProperties` | `M L499C3` | `P properties DiagnosticPropertiesBuilder` | `a504C5` |
| `RenderView.debugAddPaintCallback` | `Ms L536C3` | `P callback DebugPaintCallback void Function(PaintingContext, Offset, RenderView) F166` | `a550C5` |
| `RenderView.debugRemovePaintCallback` | `Ms L556C3` | `P callback DebugPaintCallback void Function(PaintingContext, Offset, RenderView) F166` | `a565C5` |
| [`RenderViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L1555) | `C L1555C3` | `n axisDirection AxisDirection ↑=AxisDirection.down` · `N crossAxisDirection AxisDirection` · `N offset ViewportOffset` · `n anchor double =0.0` · `n children List<RenderSliver>?` · `n center RenderSliver?` · `n cacheExtent double? ↑∅` · `n cacheExtentStyle CacheExtentStyle ↑=CacheExtentStyle.pixel` · `n scrollCacheExtent ScrollCacheExtent? ↑∅` · `n paintOrder SliverPaintOrder ↑=SliverPaintOrder.firstIsTop` · `n clipBehavior Clip ↑=Clip.hardEdge` | `a1574C8 a1575C8` |
| `RenderViewport.setupParentData` | `M L1621C3` | `P child RenderObject` | — |
| `RenderViewport.computeDryLayout` | `Mp L1676C3` | `P constraints BoxConstraints` | `a1679C5` |
| `RenderViewport.performLayout` | `M L1690C3` | — | `a1702C7 a1709C5 a1739C5 a!+1741C9 t!+1742C9` |
| `RenderViewport.updateOutOfBandData` | `M L1849C3` | `P growthDirection GrowthDirection` · `P childLayoutGeometry SliverGeometry` | — |
| `RenderViewport.updateChildLayoutOffset` | `M L1862C3` | `P child RenderSliver` · `P layoutOffset double` · `P growthDirection GrowthDirection` | — |
| `RenderViewport.paintOffsetOf` | `M L1872C3` | `P child RenderSliver` | — |
| `RenderViewport.scrollOffsetOf` | `M L1878C3` | `P child RenderSliver` · `P scrollOffsetWithinChild double` | `a1880C5` |
| `RenderViewport.maxScrollObstructionExtentBefore` | `M L1902C3` | `P child RenderSliver` | `a1904C5` |
| `RenderViewport.applyPaintTransform` | `M L1926C3` | `P child RenderObject` · `P transform Matrix4` | — |
| `RenderViewport.computeChildMainAxisPosition` | `M L1933C3` | `P child RenderSliver` · `P parentMainAxisPosition double` | — |
| `RenderViewport.labelForChild` | `M L1961C3` | `P index int` | — |
| `RenderViewport.debugFillProperties` | `M L1969C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderViewportBase.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L414) | `C L414C3` | `n axisDirection AxisDirection =AxisDirection.down` · `N crossAxisDirection AxisDirection` · `N offset ViewportOffset` · `nd cacheExtent double?` · `nd cacheExtentStyle CacheExtentStyle =CacheExtentStyle.pixel` · `n scrollCacheExtent ScrollCacheExtent?` · `n paintOrder SliverPaintOrder =SliverPaintOrder.firstIsTop` · `n clipBehavior Clip =Clip.hardEdge` | `a435C8 a436C8` |
| `RenderViewportBase.describeSemanticsConfiguration` | `M L448C3` | `P config SemanticsConfiguration` | — |
| `RenderViewportBase.visitChildrenForSemantics` | `M L470C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderViewportBase.attach` | `M L682C3` | `P owner PipelineOwner` | — |
| `RenderViewportBase.detach` | `M L688C3` | — | — |
| `RenderViewportBase.debugThrowIfNotCheckingIntrinsics` | `Mp L694C3` | — | `a703C5 a!+705C9 t!+706C9` |
| `RenderViewportBase.computeMinIntrinsicWidth` | `M L724C3` | `P height double` | `a726C5` |
| `RenderViewportBase.computeMaxIntrinsicWidth` | `M L730C3` | `P height double` | `a732C5` |
| `RenderViewportBase.computeMinIntrinsicHeight` | `M L736C3` | `P width double` | `a738C5` |
| `RenderViewportBase.computeMaxIntrinsicHeight` | `M L742C3` | `P width double` | `a744C5` |
| `RenderViewportBase.layoutChildSequence` | `Mp L751C3` | `N child RenderSliver?` · `N scrollOffset double` · `N overlap double` · `N layoutOffset double` · `N remainingPaintExtent double` · `N mainAxisExtent double` · `N crossAxisExtent double` · `N growthDirection GrowthDirection` · `N advance RenderSliver? Function(RenderSliver) F224` · `N remainingCacheExtent double` · `N cacheOrigin double` | `a795C5 a796C5 a813C7 a814C7 a815C7 a816C7 a840C7` |
| `RenderViewportBase.describeApproximatePaintClip` | `M L882C3` | `P child RenderSliver` | — |
| `RenderViewportBase.describeSemanticsClip` | `M L934C3` | `P child RenderSliver?` | — |
| `RenderViewportBase.paint` | `M L965C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderViewportBase.dispose` | `M L987C3` | — | — |
| `RenderViewportBase.debugPaintSize` | `M L1001C3` | `P context PaintingContext` · `P offset Offset` | `a1003C5` |
| `RenderViewportBase.hitTestChildren` | `M L1023C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderViewportBase.getOffsetToReveal` | `M L1053C3` | `P target RenderObject` · `P alignment double` · `n rect Rect?` · `n axis Axis?` | `a1112C7 a1113C7 a1114C7 a1115C7 a1154C7 a1158C5 a1159C5` |
| `RenderViewportBase.computeAbsolutePaintOffset` | `Mp L1230C3` | `P child RenderSliver` · `P layoutOffset double` · `P growthDirection GrowthDirection` | `a1246C5 a1247C5` |
| `RenderViewportBase.debugFillProperties` | `M L1256C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `RenderViewportBase.debugDescribeChildren` | `M L1264C3` | — | — |
| `RenderViewportBase.updateOutOfBandData` | `Map L1299C3` | `P growthDirection GrowthDirection` · `P childLayoutGeometry SliverGeometry` | — |
| `RenderViewportBase.updateChildLayoutOffset` | `Map L1306C3` | `P child RenderSliver` · `P layoutOffset double` · `P growthDirection GrowthDirection` | — |
| `RenderViewportBase.paintOffsetOf` | `Map L1320C3` | `P child RenderSliver` | — |
| `RenderViewportBase.scrollOffsetOf` | `Map L1334C3` | `P child RenderSliver` · `P scrollOffsetWithinChild double` | — |
| `RenderViewportBase.maxScrollObstructionExtentBefore` | `Map L1343C3` | `P child RenderSliver` | — |
| `RenderViewportBase.computeChildMainAxisPosition` | `Map L1352C3` | `P child RenderSliver` · `P parentMainAxisPosition double` | — |
| `RenderViewportBase.labelForChild` | `Map L1378C3` | `P index int` | — |
| `RenderViewportBase.showOnScreen` | `M L1428C3` | `n descendant RenderObject?` · `n rect Rect?` · `n duration Duration =Duration.zero` · `n curve Curve =Curves.ease` | — |
| `RenderViewportBase.showInViewport` | `Ms L1455C3` | `n descendant RenderObject?` · `n rect Rect?` · `N viewport RenderAbstractViewport` · `N offset ViewportOffset` · `n duration Duration =Duration.zero` · `n curve Curve =Curves.ease` | `a1510C7` |
| [`RenderWrap.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/wrap.dart#L223) | `C L223C3` | `n children List<RenderBox>?` · `n direction Axis =Axis.horizontal` · `n alignment WrapAlignment =WrapAlignment.start` · `n spacing double =0.0` · `n runAlignment WrapAlignment =WrapAlignment.start` · `n runSpacing double =0.0` · `n crossAxisAlignment WrapCrossAlignment =WrapCrossAlignment.start` · `n textDirection TextDirection?` · `n verticalDirection VerticalDirection =VerticalDirection.down` · `n clipBehavior Clip =Clip.none` | — |
| `RenderWrap.setupParentData` | `M L497C3` | `P child RenderBox` | — |
| `RenderWrap.computeMinIntrinsicWidth` | `M L504C3` | `P height double` | — |
| `RenderWrap.computeMaxIntrinsicWidth` | `M L520C3` | `P height double` | — |
| `RenderWrap.computeMinIntrinsicHeight` | `M L536C3` | `P width double` | — |
| `RenderWrap.computeMaxIntrinsicHeight` | `M L552C3` | `P width double` | — |
| `RenderWrap.computeDistanceToActualBaseline` | `M L568C3` | `P baseline TextBaseline` | — |
| `RenderWrap.computeDryBaseline` | `M L609C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderWrap.computeDryLayout` | `Mp L643C3` | `P constraints BoxConstraints` | — |
| `RenderWrap.performLayout` | `M L700C3` | — | `a703C5` |
| `RenderWrap.hitTestChildren` | `M L834C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderWrap.paint` | `M L839C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderWrap.dispose` | `M L860C3` | — | — |
| `RenderWrap.debugFillProperties` | `M L866C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RevealedOffset.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L298) | `C L298C3` | `N offset double` · `N rect Rect` | — |
| `RevealedOffset.clampOffset` | `Ms L335C3` | `N leadingEdgeOffset RevealedOffset` · `N trailingEdgeOffset RevealedOffset` · `N currentOffset double` | — |
| `RevealedOffset.toString` | `M L385C3` | — | — |

## rendering · S

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ScrollCacheExtent.pixels`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L45) | `F L45C3` | `P pixels double` | — |
| `ScrollCacheExtent.viewport` | `F L48C3` | `P value double` | — |
| [`Selectable.getTransformTo`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L239) | `Ma L239C3` | `P ancestor RenderObject?` | — |
| `Selectable.dispose` | `Ma L249C3` | — | — |
| [`SelectAllSelectionEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L462) | `C L462C3` | — | — |
| [`SelectedContent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L201) | `C L201C3` | `N plainText String` | — |
| `SelectedContent.debugFillProperties` | `M L209C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SelectedContentRange.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L126) | `C L126C3` | `N startOffset int` · `N endOffset int` | `a128C7` |
| `SelectedContentRange.==` | `M L170C3` | `P other Object` | — |
| `SelectedContentRange.debugFillProperties` | `M L188C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SelectionEdgeUpdateEvent.forStart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L517) | `C L517C3` | `N globalPosition Offset` · `n granularity TextGranularity?` | — |
| `SelectionEdgeUpdateEvent.forEnd` | `C L529C3` | `N globalPosition Offset` · `n granularity TextGranularity?` | — |
| [`SelectionGeometry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L734) | `C L734C3` | `n startSelectionPoint SelectionPoint?` · `n endSelectionPoint SelectionPoint?` · `n selectionRects List<Rect> =list[]` · `N status SelectionStatus` · `N hasContent bool` | `a744C8` |
| `SelectionGeometry.copyWith` | `M L793C3` | `n startSelectionPoint SelectionPoint?` · `n endSelectionPoint SelectionPoint?` · `n selectionRects List<Rect>?` · `n status SelectionStatus?` · `n hasContent bool?` | — |
| `SelectionGeometry.==` | `M L810C3` | `P other Object` | — |
| `SelectionGeometry.debugFillProperties` | `M L831C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SelectionHandler.pushHandleLayers`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L77) | `Ma L77C3` | `P startHandle LayerLink?` · `P endHandle LayerLink?` | — |
| `SelectionHandler.getSelectedContent` | `Ma L92C3` | — | — |
| `SelectionHandler.getSelection` | `Ma L97C3` | — | — |
| `SelectionHandler.dispatchSelectionEvent` | `Ma L102C3` | `P event SelectionEvent` | — |
| [`SelectionPoint.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L845) | `C L845C3` | `N localPosition Offset` · `N lineHeight double` · `N handleType TextSelectionHandleType` | — |
| `SelectionPoint.==` | `M L864C3` | `P other Object` | — |
| `SelectionPoint.debugFillProperties` | `M L883C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SelectionRegistrant.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L283) | `M L283C3` | — | — |
| [`SelectionRegistrar.add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L686) | `Ma L686C3` | `P selectable Selectable` | — |
| `SelectionRegistrar.remove` | `Ma L692C3` | `P selectable Selectable` | — |
| [`SelectionUtils.getResultBasedOnRect`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L314) | `Ms L314C3` | `P targetRect Rect` · `P point Offset` | — |
| `SelectionUtils.adjustDragOffset` | `Ms L334C3` | `P targetRect Rect` · `P point Offset` · `n direction TextDirection =TextDirection.ltr` | — |
| [`SelectParagraphSelectionEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L489) | `C L489C3` | `N globalPosition Offset` · `n absorb bool =false` | — |
| [`SelectWordSelectionEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L477) | `C L477C3` | `N globalPosition Offset` | — |
| [`SemanticsAnnotationsMixin.initSemanticsAnnotations`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L4764) | `M L4764C3` | `N properties SemanticsProperties` · `N container bool` · `N explicitChildNodes bool` · `N excludeSemantics bool` · `N blockUserActions bool` · `N localeForSubtree Locale?` · `N textDirection TextDirection?` | — |
| `SemanticsAnnotationsMixin.visitChildrenForSemantics` | `M L4936C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `SemanticsAnnotationsMixin.describeSemanticsConfiguration` | `M L4944C3` | `P config SemanticsConfiguration` | `a4953C5 a4958C5` |
| [`ShaderMaskLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2214) | `C L2214C3` | `n shader Shader?` · `n maskRect Rect?` · `n blendMode BlendMode?` | — |
| `ShaderMaskLayer.addToScene` | `M L2270C3` | `P builder SceneBuilder` | `a2272C5 a2273C5 a2274C5` |
| `ShaderMaskLayer.debugFillProperties` | `M L2285C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ShapeBorderClipper.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1461) | `C L1461C3` | `N shape ShapeBorder` · `n textDirection TextDirection?` | — |
| `ShapeBorderClipper.getClip` | `M L1478C3` | `P size Size` | — |
| `ShapeBorderClipper.shouldReclip` | `M L1484C3` | `P oldClipper CustomClipper<Path>` | — |
| [`SingleChildLayoutDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L1327) | `C L1327C3` | `n relayout Listenable?` | — |
| `SingleChildLayoutDelegate.getSize` | `M L1334C3` | `P constraints BoxConstraints` | — |
| `SingleChildLayoutDelegate.getConstraintsForChild` | `M L1339C3` | `P constraints BoxConstraints` | — |
| `SingleChildLayoutDelegate.getPositionForChild` | `M L1348C3` | `P size Size` · `P childSize Size` | — |
| `SingleChildLayoutDelegate.shouldRelayout` | `Ma L1359C3` | `P oldDelegate SingleChildLayoutDelegate` | — |
| [`SliverConstraints.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L198) | `C L198C3` | `N axisDirection AxisDirection` · `N growthDirection GrowthDirection` · `N userScrollDirection ScrollDirection` · `N scrollOffset double` · `N precedingScrollExtent double` · `N overlap double` · `N remainingPaintExtent double` · `N crossAxisExtent double` · `N crossAxisDirection AxisDirection` · `N viewportMainAxisExtent double` · `N remainingCacheExtent double` · `N cacheOrigin double` | — |
| `SliverConstraints.copyWith` | `M L214C3` | `n axisDirection AxisDirection?` · `n growthDirection GrowthDirection?` · `n userScrollDirection ScrollDirection?` · `n scrollOffset double?` · `n precedingScrollExtent double?` · `n overlap double?` · `n remainingPaintExtent double?` · `n crossAxisExtent double?` · `n crossAxisDirection AxisDirection?` · `n viewportMainAxisExtent double?` · `n remainingCacheExtent double?` · `n cacheOrigin double?` | — |
| `SliverConstraints.asBoxConstraints` | `M L475C3` | `n minExtent double =0.0` · `n maxExtent double =double.infinity→Infinity` · `n crossAxisExtent double?` | — |
| `SliverConstraints.debugAssertIsValid` | `M L507C3` | `n isAppliedConstraint bool =false` · `n informationCollector InformationCollector Iterable<DiagnosticsNode> Function()? F023` | `a512C5 t!+562C9` |
| `SliverConstraints.==` | `M L577C3` | `P other Object` | `a585C5` |
| `SliverConstraints.toString` | `M L616C3` | — | — |
| [`SliverGeometry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L642) | `C L642C3` | `n scrollExtent double =0.0` · `n paintExtent double =0.0` · `n paintOrigin double =0.0` · `n layoutExtent double?` · `n maxPaintExtent double =0.0` · `n maxScrollObstructionExtent double =0.0` · `n crossAxisExtent double?` · `n hitTestExtent double?` · `n visible bool?` · `n hasVisualOverflow bool =false` · `n scrollOffsetCorrection double?` · `n cacheExtent double?` | `a661C8` |
| `SliverGeometry.copyWith` | `M L667C3` | `n scrollExtent double?` · `n paintExtent double?` · `n paintOrigin double?` · `n layoutExtent double?` · `n maxPaintExtent double?` · `n maxScrollObstructionExtent double?` · `n crossAxisExtent double?` · `n hitTestExtent double?` · `n visible bool?` · `n hasVisualOverflow bool?` · `n cacheExtent double?` | — |
| `SliverGeometry.debugAssertIsValid` | `M L861C3` | `n informationCollector InformationCollector Iterable<DiagnosticsNode> Function()? F023` | `a865C5 t+870C9` |
| `SliverGeometry.toStringShort` | `M L909C3` | — | — |
| `SliverGeometry.debugFillProperties` | `M L912C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`SliverGridDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L295) | `C L295C3` | — | — |
| `SliverGridDelegate.getLayout` | `Ma L299C3` | `P constraints SliverConstraints` | — |
| `SliverGridDelegate.shouldRelayout` | `Ma L302C3` | `P oldDelegate SliverGridDelegate` | — |
| [`SliverGridDelegateWithFixedCrossAxisCount.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L347) | `C L347C3` | `N crossAxisCount int` · `n mainAxisSpacing double =0.0` · `n crossAxisSpacing double =0.0` · `n childAspectRatio double =1.0` · `n mainAxisExtent double?` | `a359C8 a360C8 a361C8 a362C8 a363C8` |
| `SliverGridDelegateWithFixedCrossAxisCount.getLayout` | `M L391C3` | `P constraints SliverConstraints` | `a393C5` |
| `SliverGridDelegateWithFixedCrossAxisCount.shouldRelayout` | `M L410C3` | `P oldDelegate SliverGridDelegateWithFixedCrossAxisCount` | — |
| [`SliverGridDelegateWithMaxCrossAxisExtent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L446) | `C L446C3` | `N maxCrossAxisExtent double` · `n mainAxisSpacing double =0.0` · `n crossAxisSpacing double =0.0` · `n childAspectRatio double =1.0` · `n mainAxisExtent double?` | `a458C8 a459C8 a460C8 a461C8 a462C8` |
| `SliverGridDelegateWithMaxCrossAxisExtent.getLayout` | `M L501C3` | `P constraints SliverConstraints` | `a503C5` |
| `SliverGridDelegateWithMaxCrossAxisExtent.shouldRelayout` | `M L525C3` | `P oldDelegate SliverGridDelegateWithMaxCrossAxisExtent` | — |
| [`SliverGridGeometry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L42) | `C L42C3` | `N scrollOffset double` · `N crossAxisOffset double` · `N mainAxisExtent double` · `N crossAxisExtent double` | — |
| `SliverGridGeometry.getBoxConstraints` | `M L78C3` | `P constraints SliverConstraints` | — |
| `SliverGridGeometry.toString` | `M L88C3` | — | — |
| [`SliverGridLayout.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L131) | `C L131C3` | — | — |
| `SliverGridLayout.getMinChildIndexForScrollOffset` | `Ma L135C3` | `P scrollOffset double` | — |
| `SliverGridLayout.getMaxChildIndexForScrollOffset` | `Ma L138C3` | `P scrollOffset double` | — |
| `SliverGridLayout.getGeometryForChildIndex` | `Ma L141C3` | `P index int` | — |
| `SliverGridLayout.computeMaxScrollOffset` | `Ma L144C3` | `P childCount int` | — |
| [`SliverGridParentData.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L545) | `M L545C3` | — | — |
| [`SliverGridRegularTileLayout.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L172) | `C L172C3` | `N crossAxisCount int` · `N mainAxisStride double` · `N crossAxisStride double` · `N childMainAxisExtent double` · `N childCrossAxisExtent double` · `N reverseCrossAxis bool` | `a183C8 a184C8 a185C8 a186C8 a187C8` |
| `SliverGridRegularTileLayout.getMinChildIndexForScrollOffset` | `M L219C3` | `P scrollOffset double` | — |
| `SliverGridRegularTileLayout.getMaxChildIndexForScrollOffset` | `M L226C3` | `P scrollOffset double` | — |
| `SliverGridRegularTileLayout.getGeometryForChildIndex` | `M L245C3` | `P index int` | — |
| `SliverGridRegularTileLayout.computeMaxScrollOffset` | `M L256C3` | `P childCount int` | — |
| [`SliverHitTestEntry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1036) | `C L1036C3` | `P target RenderSliver` · `N mainAxisPosition double` · `N crossAxisPosition double` | — |
| `SliverHitTestEntry.toString` | `M L1064C3` | — | — |
| [`SliverHitTestResult.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L965) | `C L965C3` | — | — |
| `SliverHitTestResult.wrap` | `C L968C3` | `P result HitTestResult` | — |
| `SliverHitTestResult.addWithAxisOffset` | `M L988C3` | `N paintOffset Offset?` · `N mainAxisOffset double` · `N crossAxisOffset double` · `N mainAxisPosition double` · `N crossAxisPosition double` · `N hitTest SliverHitTest bool Function(SliverHitTestResult, {required double crossAxisPosition, required double mainAxisPosition}) F285` | — |
| [`SliverLayoutDimensions.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L44) | `C L44C3` | `N scrollOffset double` · `N precedingScrollExtent double` · `N viewportMainAxisExtent double` · `N crossAxisExtent double` | — |
| `SliverLayoutDimensions.==` | `M L68C3` | `P other Object` | — |
| `SliverLayoutDimensions.toString` | `M L82C3` | — | — |
| [`SliverLogicalParentData.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1088) | `M L1088C3` | — | — |
| [`SliverMultiBoxAdaptorParentData.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_multi_box_adaptor.dart#L172) | `M L172C3` | — | — |
| [`SliverPhysicalParentData.applyPaintTransform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1132) | `M L1132C3` | `P transform Matrix4` | — |
| `SliverPhysicalParentData.toString` | `M L1141C3` | — | — |
| [`StackParentData.positionedChildConstraints`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/stack.dart#L250) | `M L250C3` | `P stackSize Size` | `a255C5 a265C5 a266C5` |
| `StackParentData.toString` | `M L273C3` | — | — |

## rendering · T

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`TableBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table_border.dart#L19) | `C L19C3` | `n top BorderSide =BorderSide.none` · `n right BorderSide =BorderSide.none` · `n bottom BorderSide =BorderSide.none` · `n left BorderSide =BorderSide.none` · `n horizontalInside BorderSide =BorderSide.none` · `n verticalInside BorderSide =BorderSide.none` · `n borderRadius BorderRadius =BorderRadius.zero` | — |
| `TableBorder.all` | `F L32C3` | `n color Color =Color(4278190080)` · `n width double =1.0` · `n style BorderStyle =BorderStyle.solid` · `n borderRadius BorderRadius =BorderRadius.zero` | — |
| `TableBorder.symmetric` | `C L53C3` | `n inside BorderSide =BorderSide.none` · `n outside BorderSide =BorderSide.none` · `n borderRadius BorderRadius =BorderRadius.zero` | — |
| `TableBorder.scale` | `M L202C3` | `P t double` | — |
| `TableBorder.lerp` | `Ms L228C3` | `P a TableBorder?` · `P b TableBorder?` · `P t double` | — |
| `TableBorder.paint` | `M L254C3` | `P canvas Canvas` · `P rect Rect` · `N rows Iterable<double>` · `N columns Iterable<double>` | `a289C5 a290C5` |
| `TableBorder.==` | `M L336C3` | `P other Object` | — |
| `TableBorder.toString` | `M L358C3` | — | — |
| [`TableCellParentData.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L28) | `M L28C3` | — | — |
| [`TableColumnWidth.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L44) | `C L44C3` | — | — |
| `TableColumnWidth.minIntrinsicWidth` | `Ma L48C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `TableColumnWidth.maxIntrinsicWidth` | `Ma L58C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `TableColumnWidth.flex` | `M L72C3` | `P cells Iterable<RenderBox>` | — |
| `TableColumnWidth.toString` | `M L82C3` | — | — |
| [`TextParentData.detach`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L95) | `M L95C3` | — | — |
| `TextParentData.toString` | `M L102C3` | — | — |
| [`TextSelectionPoint.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L50) | `C L50C3` | `P point Offset` · `P direction TextDirection?` | — |
| `TextSelectionPoint.==` | `M L60C3` | `P other Object` | — |
| `TextSelectionPoint.toString` | `M L71C3` | — | — |
| [`TextureBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/texture.dart#L39) | `C L39C3` | `N textureId int` · `n freeze bool =false` · `n filterQuality FilterQuality =FilterQuality.low` | — |
| `TextureBox.computeDryLayout` | `Mp L86C3` | `P constraints BoxConstraints` | — |
| `TextureBox.hitTestSelf` | `M L92C3` | `P position Offset` | — |
| `TextureBox.paint` | `M L95C3` | `P context PaintingContext` · `P offset Offset` | — |
| [`TextureLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L953) | `C L953C3` | `N rect Rect` · `N textureId int` · `n freeze bool =false` · `n filterQuality FilterQuality =FilterQuality.low` | — |
| `TextureLayer.addToScene` | `M L981C3` | `P builder SceneBuilder` | — |
| `TextureLayer.findAnnotations` | `M L993C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| [`TransformLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2034) | `C L2034C3` | `n transform Matrix4?` · `n offset Offset ↑=Offset.zero` | — |
| `TransformLayer.addToScene` | `M L2066C3` | `P builder SceneBuilder` | `a2068C5` |
| `TransformLayer.findAnnotations` | `M L2094C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| `TransformLayer.applyTransform` | `M L2107C3` | `P child Layer?` · `P transform Matrix4` | `a2109C5 a2110C5` |
| `TransformLayer.debugFillProperties` | `M L2118C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`TreeSliverIndentationType.custom`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_tree.dart#L85) | `Ms L85C3` | `P value double` | `a91C5` |

## rendering · V

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`VerticalCaretMovementRun.moveNext`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L197) | `M L197C3` | — | `a199C5` |
| `VerticalCaretMovementRun.movePrevious` | `M L210C3` | — | `a214C5` |
| `VerticalCaretMovementRun.moveByOffset` | `M L225C3` | `P offset double` | — |
| [`ViewConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/view.dart#L25) | `C L25C3` | `n physicalConstraints BoxConstraints =BoxConstraints(maxWidth 0.0, maxHeight 0.0)` · `n logicalConstraints BoxConstraints =BoxConstraints(maxWidth 0.0, maxHeight 0.0)` · `n devicePixelRatio double =1.0` | — |
| `ViewConfiguration.fromView` | `F L39C3` | `P view FlutterView` | — |
| `ViewConfiguration.toMatrix` | `M L65C3` | — | — |
| `ViewConfiguration.shouldUpdateMatrix` | `M L74C3` | `P oldConfiguration ViewConfiguration` | — |
| `ViewConfiguration.toPhysicalSize` | `M L87C3` | `P logicalSize Size` | — |
| `ViewConfiguration.==` | `M L101C3` | `P other Object` | — |
| `ViewConfiguration.toString` | `M L115C3` | — | — |
| [`ViewportOffset.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport_offset.dart#L101) | `C L101C3` | — | — |
| `ViewportOffset.fixed` | `F L110C3` | `P value double` | — |
| `ViewportOffset.zero` | `F L116C3` | — | — |
| `ViewportOffset.applyViewportDimension` | `Ma L136C3` | `P viewportDimension double` | — |
| `ViewportOffset.applyContentDimensions` | `Ma L161C3` | `P minScrollExtent double` · `P maxScrollExtent double` | — |
| `ViewportOffset.correctBy` | `Ma L188C3` | `P correction double` | — |
| `ViewportOffset.jumpTo` | `Ma L202C3` | `P pixels double` | — |
| `ViewportOffset.animateTo` | `Ma L211C3` | `P to double` · `N duration Duration` · `N curve Curve` | — |
| `ViewportOffset.moveTo` | `M L221C3` | `P to double` · `n duration Duration?` · `n curve Curve?` · `n clamp bool?` | — |
| `ViewportOffset.toString` | `M L263C3` | — | — |
| `ViewportOffset.debugFillDescription` | `M L270C3` | `P description List<String>` | — |
