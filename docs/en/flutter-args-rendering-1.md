English | [简体中文](../zh-CN/flutter-args-rendering-1.md) | [한국어](../ko/flutter-args-rendering-1.md)

# Flutter arguments · `rendering 1`

[Lookup and notation](flutter-arguments.md) · [Callback IDs](flutter-signatures.md) · [Enums](flutter-enums.md) · [Checks](flutter-checks.md)

Flutter 3.50.4. Each group links its first declaration. Read lines and columns in that file. `N` and `P` are required named and positional inputs. `n` and `p` are optional. `↑` follows a super parameter, `→` a factory target, `∅` no expression there, `?` an implementation to inspect. `a` and `t` in the last column locate assertions and throws.

## rendering · A

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`AlignmentGeometryTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/tweens.dart#L64) | `C L64C3` | `n begin AlignmentGeometry? ↑∅` · `n end AlignmentGeometry? ↑∅` | — |
| `AlignmentGeometryTween.lerp` | `M L70C3` | `P t double` | — |
| [`AlignmentTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/tweens.dart#L42) | `C L42C3` | `n begin Alignment? ↑∅` · `n end Alignment? ↑∅` | — |
| `AlignmentTween.lerp` | `M L48C3` | `P t double` | — |
| [`AnnotatedRegionLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2916) | `C L2916C3` | `P value T` · `n size Size?` · `n offset Offset?` · `n opaque bool =false` | — |
| `AnnotatedRegionLayer.findAnnotations` | `M L2967C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| `AnnotatedRegionLayer.debugFillProperties` | `M L3009C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`AnnotationEntry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L32) | `C L32C3` | `N annotation T` · `N localPosition Offset` | — |
| `AnnotationEntry.toString` | `M L43C3` | — | — |
| [`AnnotationResult.add`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L60) | `M L60C3` | `P entry AnnotationEntry<T>` | — |
| [`applyGrowthDirectionToAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L151) | `T L151C1` | `P axisDirection AxisDirection` · `P growthDirection GrowthDirection` | — |
| [`applyGrowthDirectionToScrollDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L170) | `T L170C1` | `P scrollDirection ScrollDirection` · `P growthDirection GrowthDirection` | — |

## rendering · B

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`BackdropFilterLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2318) | `C L2318C3` | `n filter ImageFilter?` · `n blendMode BlendMode =BlendMode.srcOver` | — |
| `BackdropFilterLayer.addToScene` | `M L2372C3` | `P builder SceneBuilder` | `a2374C5` |
| `BackdropFilterLayer.debugFillProperties` | `M L2385C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`BackdropKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2308) | `C L2308C3` | — | — |
| [`BaselineOffset.+`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L995) | `M L995C3` | `P offset double` | — |
| `BaselineOffset.minOf` | `M L1002C3` | `P other BaselineOffset` | — |
| [`BoxConstraints.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L101) | `C L101C3` | `n minWidth double =0.0` · `n maxWidth double =double.infinity→Infinity` · `n minHeight double =0.0` · `n maxHeight double =double.infinity→Infinity` | — |
| `BoxConstraints.tight` | `C L109C3` | `P size Size` | — |
| `BoxConstraints.tightFor` | `C L116C3` | `n width double?` · `n height double?` | — |
| `BoxConstraints.tightForFinite` | `C L129C3` | `n width double =double.infinity→Infinity` · `n height double =double.infinity→Infinity` | — |
| `BoxConstraints.loose` | `C L144C3` | `P size Size` | — |
| `BoxConstraints.expand` | `C L151C3` | `n width double?` · `n height double?` | — |
| `BoxConstraints.fromViewConstraints` | `C L161C3` | `P constraints ViewConstraints` | — |
| `BoxConstraints.copyWith` | `M L184C3` | `n minWidth double?` · `n maxWidth double?` · `n minHeight double?` · `n maxHeight double?` | — |
| `BoxConstraints.deflate` | `M L199C3` | `P edges EdgeInsetsGeometry` | `a201C5` |
| `BoxConstraints.loosen` | `M L214C3` | — | `a216C5` |
| `BoxConstraints.enforce` | `M L220C3` | `P constraints BoxConstraints` | — |
| `BoxConstraints.tighten` | `M L231C3` | `n width double?` · `n height double?` | — |
| `BoxConstraints.widthConstraints` | `M L253C3` | — | — |
| `BoxConstraints.heightConstraints` | `M L257C3` | — | — |
| `BoxConstraints.constrainWidth` | `M L261C3` | `p width double =double.infinity→Infinity` | `a264C5` |
| `BoxConstraints.constrainHeight` | `M L268C3` | `p height double =double.infinity→Infinity` | `a271C5` |
| `BoxConstraints.constrain` | `M L285C3` | `P size Size` | `a294C5` |
| `BoxConstraints.constrainDimensions` | `M L301C3` | `P width double` · `P height double` | — |
| `BoxConstraints.constrainSizeAndAttemptToPreserveAspectRatio` | `M L310C3` | `P size Size` | `a320C7 a356C5` |
| `BoxConstraints.isSatisfiedBy` | `M L427C3` | `P size Size` | `a429C5` |
| `BoxConstraints.*` | `M L436C3` | `P factor double` | — |
| `BoxConstraints./` | `M L446C3` | `P factor double` | — |
| `BoxConstraints.~/` | `M L456C3` | `P factor double` | — |
| `BoxConstraints.%` | `M L466C3` | `P value double` | — |
| `BoxConstraints.lerp` | `Ms L476C3` | `P a BoxConstraints?` · `P b BoxConstraints?` · `P t double` | `a497C5 a498C5 a499C5 a504C5 a509C5 a514C5` |
| `BoxConstraints.debugAssertIsValid` | `M L547C3` | `n isAppliedConstraint bool =false` · `n informationCollector InformationCollector Iterable<DiagnosticsNode> Function()? F023` | `a552C5 t+554C9 a!+572C9 a!+622C7` |
| `BoxConstraints.normalize` | `M L628C3` | — | — |
| `BoxConstraints.==` | `M L646C3` | `P other Object` | `a648C5 a655C5` |
| `BoxConstraints.toString` | `M L669C3` | — | — |
| [`BoxHitTestEntry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L948) | `C L948C3` | `P target RenderBox` · `P localPosition Offset` | — |
| `BoxHitTestEntry.toString` | `M L954C3` | — | — |
| [`BoxHitTestResult.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L722) | `C L722C3` | — | — |
| `BoxHitTestResult.wrap` | `C L725C3` | `P result HitTestResult` | — |
| `BoxHitTestResult.addWithPaintTransform` | `M L744C3` | `N transform Matrix4?` · `N position Offset` · `N hitTest BoxHitTest bool Function(BoxHitTestResult, Offset) F097` | — |
| `BoxHitTestResult.addWithPaintOffset` | `M L819C3` | `N offset Offset?` · `N position Offset` · `N hitTest BoxHitTest bool Function(BoxHitTestResult, Offset) F097` | — |
| `BoxHitTestResult.addWithRawTransform` | `M L853C3` | `N transform Matrix4?` · `N position Offset` · `N hitTest BoxHitTest bool Function(BoxHitTestResult, Offset) F097` | — |
| `BoxHitTestResult.addWithOutOfBandPosition` | `M L890C3` | `n paintOffset Offset?` · `n paintTransform Matrix4?` · `n rawTransform Matrix4?` · `N hitTest BoxHitTestWithOutOfBandPosition bool Function(BoxHitTestResult) F279` | `a924C5 a935C7 a937C7` |
| [`BoxParentData.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L972) | `M L972C3` | — | — |

## rendering · C

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ChildLayoutHelper.dryLayoutChild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layout_helper.dart#L34) | `Ms L34C3` | `P child RenderBox` · `P constraints BoxConstraints` | — |
| `ChildLayoutHelper.layoutChild` | `Ms L51C3` | `P child RenderBox` · `P constraints BoxConstraints` | — |
| `ChildLayoutHelper.getDryBaseline` | `Ms L69C3` | `P child RenderBox` · `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `ChildLayoutHelper.getBaseline` | `Ms L78C3` | `P child RenderBox` · `P constraints BoxConstraints` · `P baseline TextBaseline` | `a82C5 a83C5` |
| [`ClearSelectionEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L469) | `C L469C3` | — | — |
| [`ClipPathLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1868) | `C L1868C3` | `n clipPath Path?` · `n clipBehavior Clip =Clip.antiAlias` | `a1874C7` |
| `ClipPathLayer.describeClipBounds` | `M L1889C3` | — | — |
| `ClipPathLayer.findAnnotations` | `M L1905C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| `ClipPathLayer.addToScene` | `M L1917C3` | `P builder SceneBuilder` | `a1919C5 a1921C5` |
| `ClipPathLayer.debugFillProperties` | `M L1940C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ClipRectLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1601) | `C L1601C3` | `n clipRect Rect?` · `n clipBehavior Clip =Clip.hardEdge` | `a1609C7` |
| `ClipRectLayer.describeClipBounds` | `M L1624C3` | — | — |
| `ClipRectLayer.findAnnotations` | `M L1644C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| `ClipRectLayer.addToScene` | `M L1656C3` | `P builder SceneBuilder` | `a1658C5 a1660C5` |
| `ClipRectLayer.debugFillProperties` | `M L1679C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ClipRRectLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1693) | `C L1693C3` | `n clipRRect RRect?` · `n clipBehavior Clip =Clip.antiAlias` | `a1699C7` |
| `ClipRRectLayer.describeClipBounds` | `M L1714C3` | — | — |
| `ClipRRectLayer.findAnnotations` | `M L1730C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| `ClipRRectLayer.addToScene` | `M L1742C3` | `P builder SceneBuilder` | `a1744C5 a1746C5` |
| `ClipRRectLayer.debugFillProperties` | `M L1765C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ClipRSuperellipseLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1782) | `C L1782C3` | `n clipRSuperellipse RSuperellipse?` · `n clipBehavior Clip =Clip.antiAlias` | `a1788C7` |
| `ClipRSuperellipseLayer.describeClipBounds` | `M L1803C3` | — | — |
| `ClipRSuperellipseLayer.findAnnotations` | `M L1819C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| `ClipRSuperellipseLayer.addToScene` | `M L1831C3` | `P builder SceneBuilder` | `a1833C5 a1835C5` |
| `ClipRSuperellipseLayer.debugFillProperties` | `M L1854C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ColorFilterLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1949) | `C L1949C3` | `n colorFilter ColorFilter?` | — |
| `ColorFilterLayer.addToScene` | `M L1969C3` | `P builder SceneBuilder` | `a1971C5` |
| `ColorFilterLayer.debugFillProperties` | `M L1980C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`Constraints.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L904) | `C L904C3` | — | — |
| `Constraints.debugAssertIsValid` | `M L914C3` | `n isAppliedConstraint bool =false` · `n informationCollector InformationCollector Iterable<DiagnosticsNode> Function()? F023` | `a939C5` |
| [`ContainerLayer.supportsRasterization`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1101) | `M L1101C3` | — | — |
| `ContainerLayer.buildScene` | `M L1111C3` | `P builder SceneBuilder` | — |
| `ContainerLayer.dispose` | `M L1151C3` | — | — |
| `ContainerLayer.updateSubtreeNeedsAddToScene` | `M L1158C3` | — | — |
| `ContainerLayer.findAnnotations` | `M L1169C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| `ContainerLayer.attach` | `M L1187C3` | `P owner Object` | `a1189C5` |
| `ContainerLayer.detach` | `M L1198C3` | — | `a1200C5` |
| `ContainerLayer.append` | `M L1216C3` | `P child Layer` | `a1218C5 a1219C5 a1220C5 a1221C5 a1222C5 a1223C5 a1224C5 a1225C5 a1226C5 a1227C5 a!+1232C7 a1243C5` |
| `ContainerLayer.redepthChildren` | `M L1270C3` | — | — |
| `ContainerLayer.redepthChild` | `Mp L1279C3` | `P child Layer` | `a1285C5` |
| `ContainerLayer.removeAllChildren` | `M L1339C3` | — | `a1341C5 a1347C7` |
| `ContainerLayer.addToScene` | `M L1356C3` | `P builder SceneBuilder` | — |
| `ContainerLayer.addChildrenToScene` | `M L1361C3` | `P builder SceneBuilder` | — |
| `ContainerLayer.applyTransform` | `M L1376C3` | `P child Layer?` · `P transform Matrix4` | `a1408C5` |
| `ContainerLayer.depthFirstIterateChildren` | `Mt L1411C3` | — | — |
| `ContainerLayer.debugDescribeChildren` | `M L1429C3` | — | — |
| [`ContainerParentDataMixin.detach`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L4357) | `M L4357C3` | — | `a4360C5 a4364C5` |
| [`ContainerRenderObjectMixin.debugValidateChild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L4422) | `M L4422C3` | `P child RenderObject` | `a4429C5 t!+4431C9` |
| `ContainerRenderObjectMixin.insert` | `M L4508C3` | `P child ChildType` · `n after ChildType?` | `a4513C5 a4514C5 a4518C5 a4519C5 a4520C5 a4522C5` |
| `ContainerRenderObjectMixin.add` | `M L4531C3` | `P child ChildType` | — |
| `ContainerRenderObjectMixin.addAll` | `M L4536C3` | `P children List<ChildType>?` | — |
| `ContainerRenderObjectMixin.remove` | `M L4566C3` | `P child ChildType` | — |
| `ContainerRenderObjectMixin.removeAll` | `M L4574C3` | — | — |
| `ContainerRenderObjectMixin.move` | `M L4592C3` | `P child ChildType` · `n after ChildType?` | `a4598C5 a4599C5 a4600C5 a4601C5` |
| `ContainerRenderObjectMixin.attach` | `M L4611C3` | `P owner PipelineOwner` | — |
| `ContainerRenderObjectMixin.detach` | `M L4622C3` | — | — |
| `ContainerRenderObjectMixin.redepthChildren` | `M L4633C3` | — | — |
| `ContainerRenderObjectMixin.visitChildren` | `M L4643C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `ContainerRenderObjectMixin.childBefore` | `M L4659C3` | `P child ChildType` | `a4661C5` |
| `ContainerRenderObjectMixin.childAfter` | `M L4666C3` | `P child ChildType` | `a4668C5` |
| `ContainerRenderObjectMixin.debugDescribeChildren` | `M L4673C3` | — | — |
| [`CustomClipper.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1400) | `C L1400C3` | `n reclip Listenable?` | — |
| `CustomClipper.addListener` | `M L1407C3` | `P listener VoidCallback void Function() F003` | — |
| `CustomClipper.removeListener` | `M L1415C3` | `P listener VoidCallback void Function() F003` | — |
| `CustomClipper.getClip` | `Ma L1424C3` | `P size Size` | — |
| `CustomClipper.getApproximateClipRect` | `M L1428C3` | `P size Size` | — |
| `CustomClipper.shouldReclip` | `Ma L1438C3` | `P oldClipper CustomClipper<T>` | — |
| `CustomClipper.toString` | `M L1455C3` | — | — |
| [`CustomPainter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L150) | `C L150C3` | `n repaint Listenable?` | — |
| `CustomPainter.addListener` | `M L157C3` | `P listener VoidCallback void Function() F003` | — |
| `CustomPainter.removeListener` | `M L165C3` | `P listener VoidCallback void Function() F003` | — |
| `CustomPainter.paint` | `Ma L174C3` | `P canvas Canvas` · `P size Size` | — |
| `CustomPainter.shouldRebuildSemantics` | `M L224C3` | `P oldDelegate CustomPainter` | — |
| `CustomPainter.shouldRepaint` | `Ma L246C3` | `P oldDelegate CustomPainter` | — |
| `CustomPainter.hitTest` | `M L273C3` | `P position Offset` | — |
| `CustomPainter.toString` | `M L288C3` | — | — |
| [`CustomPainterSemantics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L308) | `C L308C3` | `n key Key?` · `N rect Rect` · `N properties SemanticsProperties` · `n transform Matrix4?` · `n tags Set<SemanticsTag>?` | — |

## rendering · D

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`debugAssertAllRenderVarsUnset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/debug.dart#L317) | `T L317C1` | `P reason String` · `n debugCheckIntrinsicSizesOverride bool =false` | `a+329C3 t!+348C7` |
| [`debugCheckHasBoundedAxis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/debug.dart#L355) | `T L355C1` | `P axis Axis` · `P constraints BoxConstraints` | `a+362C3 t!+367C13 t!+386C13 t!+396C13 t!+415C13` |
| [`debugDumpLayerTree`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/binding.dart#L772) | `T L772C1` | — | — |
| [`debugDumpPipelineOwnerTree`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/binding.dart#L821) | `T L821C1` | — | — |
| [`debugDumpRenderObjectSemanticsTree`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L6711) | `T L6711C1` | — | — |
| [`debugDumpRenderTree`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/binding.dart#L752) | `T L752C1` | — | — |
| [`debugDumpSemanticsTree`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/binding.dart#L805) | `T L805C1` | `p childOrder DebugSemanticsDumpOrder =DebugSemanticsDumpOrder.traversalOrder` | — |
| [`DebugOverflowIndicatorMixin.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/debug_overflow_indicator.dart#L117) | `M L117C3` | — | — |
| `DebugOverflowIndicatorMixin.paintOverflowIndicator` | `M L279C3` | `P context PaintingContext` · `P offset Offset` · `P containerRect Rect` · `P childRect Rect` · `n overflowHints List<DiagnosticsNode>?` | — |
| `DebugOverflowIndicatorMixin.reassemble` | `M L333C3` | — | `a337C5` |
| [`debugPaintPadding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/debug.dart#L281) | `T L281C1` | `P canvas Canvas` · `P outerRect Rect` · `P innerRect Rect?` · `n outlineWidth double =2.0` | `a+300C3` |
| [`DiagnosticsDebugCreator.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L6896) | `C L6896C3` | `P value Object` | — |
| [`DirectionallyExtendSelectionEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L633) | `C L633C3` | `N dx double` · `N isEnd bool` · `N direction SelectionExtendDirection` | — |
| `DirectionallyExtendSelectionEvent.copyWith` | `M L654C3` | `n dx double?` · `n isEnd bool?` · `n direction SelectionExtendDirection?` | — |

## rendering · F

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`FixedColumnWidth.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L137) | `C L137C3` | `P value double` | — |
| `FixedColumnWidth.minIntrinsicWidth` | `M L143C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `FixedColumnWidth.maxIntrinsicWidth` | `M L148C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `FixedColumnWidth.toString` | `M L153C3` | — | — |
| [`FlexColumnWidth.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L198) | `C L198C3` | `p value double =1.0` | — |
| `FlexColumnWidth.minIntrinsicWidth` | `M L206C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `FlexColumnWidth.maxIntrinsicWidth` | `M L211C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `FlexColumnWidth.flex` | `M L216C3` | `P cells Iterable<RenderBox>` | — |
| `FlexColumnWidth.toString` | `M L221C3` | — | — |
| [`FlexParentData.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L144) | `M L144C3` | — | — |
| [`flipScrollDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport_offset.dart#L73) | `T L73C1` | `P direction ScrollDirection` | — |
| [`FloatingHeaderSnapConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L486) | `C L486C3` | `n curve Curve =Curves.ease` · `n duration Duration =Duration(milliseconds 300)` | — |
| [`FlowDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flow.dart#L65) | `C L65C3` | `n repaint Listenable?` | — |
| `FlowDelegate.getSize` | `M L70C3` | `P constraints BoxConstraints` | — |
| `FlowDelegate.getConstraintsForChild` | `M L82C3` | `P i int` · `P constraints BoxConstraints` | — |
| `FlowDelegate.paintChildren` | `Ma L97C3` | `P context FlowPaintingContext` | — |
| `FlowDelegate.shouldRelayout` | `M L115C3` | `P oldDelegate FlowDelegate` | — |
| `FlowDelegate.shouldRepaint` | `Ma L121C3` | `P oldDelegate FlowDelegate` | — |
| `FlowDelegate.toString` | `M L136C3` | — | — |
| [`FlowPaintingContext.getChildSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flow.dart#L36) | `Ma L36C3` | `P i int` | — |
| `FlowPaintingContext.paintChild` | `Ma L41C3` | `P i int` · `n transform Matrix4 ?` · `n opacity double =1.0` | — |
| [`FollowerLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2592) | `C L2592C3` | `N link LayerLink` · `n showWhenUnlinked bool? =true` · `n unlinkedOffset Offset? =Offset.zero` · `n linkedOffset Offset? =Offset.zero` | — |
| `FollowerLayer.findAnnotations` | `M L2670C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| `FollowerLayer.getLastTransform` | `M L2689C3` | — | — |
| `FollowerLayer.addToScene` | `M L2844C3` | `P builder SceneBuilder` | `a2846C5` |
| `FollowerLayer.applyTransform` | `M L2876C3` | `P child Layer?` · `P transform Matrix4` | `a2878C5` |
| `FollowerLayer.debugFillProperties` | `M L2886C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`FractionalOffsetTween.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/tweens.dart#L19) | `C L19C3` | `n begin FractionalOffset? ↑∅` · `n end FractionalOffset? ↑∅` | — |
| `FractionalOffsetTween.lerp` | `M L25C3` | `P t double` | — |
| [`FractionColumnWidth.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L162) | `C L162C3` | `P value double` | — |
| `FractionColumnWidth.minIntrinsicWidth` | `M L170C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `FractionColumnWidth.maxIntrinsicWidth` | `M L178C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `FractionColumnWidth.toString` | `M L186C3` | — | — |

## rendering · G

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`GranularlyExtendSelectionEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L557) | `C L557C3` | `N forward bool` · `N isEnd bool` · `N granularity TextGranularity` | — |

## rendering · I

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`ImageFilterConfig.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/image_filter_config.dart#L60) | `F L60C3` | `P filter ImageFilter` | — |
| `ImageFilterConfig.blur` | `F L81C3` | `n sigmaX double →=0.0` · `n sigmaY double →=0.0` · `n tileMode TileMode →=TileMode.clamp` · `n bounded bool →=false` | — |
| `ImageFilterConfig.compose` | `F L116C3` | `N outer ImageFilterConfig` · `N inner ImageFilterConfig` | — |
| `ImageFilterConfig.resolve` | `Ma L127C3` | `P context ImageFilterContext` | — |
| `ImageFilterConfig.toString` | `M L147C3` | — | — |
| [`ImageFilterContext.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/image_filter_config.dart#L19) | `C L19C3` | `N bounds Rect` | — |
| [`ImageFilterLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1989) | `C L1989C3` | `n imageFilter ImageFilter?` · `n offset Offset ↑=Offset.zero` | — |
| `ImageFilterLayer.addToScene` | `M L2009C3` | `P builder SceneBuilder` | `a2011C5` |
| `ImageFilterLayer.debugFillProperties` | `M L2021C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`IntrinsicColumnWidth.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L95) | `C L95C3` | `n flex double?` | — |
| `IntrinsicColumnWidth.minIntrinsicWidth` | `M L105C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `IntrinsicColumnWidth.maxIntrinsicWidth` | `M L114C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `IntrinsicColumnWidth.flex` | `M L125C3` | `P cells Iterable<RenderBox>` | — |
| `IntrinsicColumnWidth.toString` | `M L128C3` | — | — |

## rendering · L

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`Layer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L145) | `C L145C3` | — | `a147C5` |
| `Layer.supportsRasterization` | `M L184C3` | — | — |
| `Layer.describeClipBounds` | `M L196C3` | — | — |
| `Layer.addCompositionCallback` | `M L200C3` | `P callback CompositionCallback void Function(Layer) F162` | `a+231C7 a+236C7 a+242C7` |
| `Layer.dispose` | `Mpt L298C3` | — | `a320C5 a321C5 a328C5 a!+329C7 a337C5` |
| `Layer.markNeedsAddToScene` | `Mpt L374C3` | — | `a378C5 a379C5 a384C5` |
| `Layer.debugMarkClean` | `Mt L394C3` | — | `a400C5 a401C5` |
| `Layer.updateSubtreeNeedsAddToScene` | `Mpt L484C3` | — | `a496C5` |
| `Layer.attach` | `M L515C3` | `P owner Object` | `a525C5` |
| `Layer.detach` | `M L529C3` | — | `a539C5 a541C5` |
| `Layer.redepthChildren` | `Mp L553C3` | — | — |
| `Layer.remove` | `M L572C3` | — | `a577C5` |
| `Layer.findAnnotations` | `Mp L581C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| `Layer.find` | `M L640C3` | `P localPosition Offset` | — |
| `Layer.findAllAnnotations` | `M L666C3` | `P localPosition Offset` | — |
| `Layer.addToScene` | `Map L692C3` | `P builder SceneBuilder` | — |
| `Layer.toStringShort` | `M L724C3` | — | — |
| `Layer.debugFillProperties` | `M L727C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`LayerHandle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L784) | `C L784C3` | `p _layer T?` | — |
| `LayerHandle.toString` | `M L814C3` | — | — |
| [`LayerLink.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2465) | `M L2465C3` | `n minLevel DiagnosticLevel =DiagnosticLevel.info` | — |
| [`LeaderLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2477) | `C L2477C3` | `N link LayerLink` · `n offset Offset =Offset.zero` | — |
| `LeaderLayer.attach` | `M L2522C3` | `P owner Object` | — |
| `LeaderLayer.detach` | `M L2528C3` | — | — |
| `LeaderLayer.findAnnotations` | `M L2534C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| `LeaderLayer.addToScene` | `M L2543C3` | `P builder SceneBuilder` | — |
| `LeaderLayer.applyTransform` | `M L2559C3` | `P child Layer?` · `P transform Matrix4` | — |
| `LeaderLayer.debugFillProperties` | `M L2573C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`ListWheelChildManager.childExistsAt`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/list_wheel_viewport.dart#L39) | `Ma L39C3` | `P index int` | — |
| `ListWheelChildManager.createChild` | `Ma L46C3` | `P index int` · `N after RenderBox?` | — |
| `ListWheelChildManager.removeChild` | `Ma L53C3` | `P child RenderBox` | — |

## rendering · M

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`MaxColumnWidth.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L236) | `C L236C3` | `P a TableColumnWidth` · `P b TableColumnWidth` | — |
| `MaxColumnWidth.minIntrinsicWidth` | `M L245C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `MaxColumnWidth.maxIntrinsicWidth` | `M L253C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `MaxColumnWidth.flex` | `M L261C3` | `P cells Iterable<RenderBox>` | — |
| `MaxColumnWidth.toString` | `M L273C3` | — | — |
| [`MinColumnWidth.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L288) | `C L288C3` | `P a TableColumnWidth` · `P b TableColumnWidth` | — |
| `MinColumnWidth.minIntrinsicWidth` | `M L297C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `MinColumnWidth.maxIntrinsicWidth` | `M L305C3` | `P cells Iterable<RenderBox>` · `P containerWidth double` | — |
| `MinColumnWidth.flex` | `M L313C3` | `P cells Iterable<RenderBox>` | — |
| `MinColumnWidth.toString` | `M L325C3` | — | — |
| [`MouseTracker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/mouse_tracker.dart#L161) | `C L161C3` | `P hitTestInView MouseTrackerHitTest HitTestResult Function(Offset, int) F206` | — |
| `MouseTracker.updateWithEvent` | `M L287C3` | `P event PointerEvent` · `P hitTestResult HitTestResult?` | `a+329C11` |
| `MouseTracker.updateAllDevices` | `M L356C3` | — | — |
| `MouseTracker.debugDeviceActiveCursor` | `Mt L386C3` | `P device int` | — |
| [`MultiChildLayoutDelegate.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_layout.dart#L123) | `C L123C3` | `n relayout Listenable?` | — |
| `MultiChildLayoutDelegate.hasChild` | `M L133C3` | `P childId Object` | — |
| `MultiChildLayoutDelegate.layoutChild` | `M L142C3` | `P childId Object` · `P constraints BoxConstraints` | `a150C5 t!+152C9 t!+158C9 a!+164C9 t!+166C9` |
| `MultiChildLayoutDelegate.positionChild` | `M L184C3` | `P childId Object` · `P offset Offset` | `a192C5 t!+194C9` |
| `MultiChildLayoutDelegate.getSize` | `M L273C3` | `P constraints BoxConstraints` | — |
| `MultiChildLayoutDelegate.performLayout` | `Ma L284C3` | `P size Size` | — |
| `MultiChildLayoutDelegate.shouldRelayout` | `Ma L291C3` | `P oldDelegate MultiChildLayoutDelegate` | — |
| `MultiChildLayoutDelegate.toString` | `M L299C3` | — | — |
| [`MultiChildLayoutParentData.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_layout.dart#L22) | `M L22C3` | — | — |

## rendering · O

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`OffsetLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1459) | `C L1459C3` | `n offset Offset =Offset.zero` | — |
| `OffsetLayer.findAnnotations` | `M L1481C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| `OffsetLayer.applyTransform` | `M L1490C3` | `P child Layer?` · `P transform Matrix4` | `a1492C5` |
| `OffsetLayer.addToScene` | `M L1496C3` | `P builder SceneBuilder` | — |
| `OffsetLayer.debugFillProperties` | `M L1512C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `OffsetLayer.toImage` | `M L1526C3` | `P bounds Rect` · `n pixelRatio double =1.0` | — |
| `OffsetLayer.toImageSync` | `M L1560C3` | `P bounds Rect` · `n pixelRatio double =1.0` | — |
| [`OpacityLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L2134) | `C L2134C3` | `n alpha int?` · `n offset Offset ↑=Offset.zero` | — |
| `OpacityLayer.addToScene` | `M L2160C3` | `P builder SceneBuilder` | `a2162C5 a2173C5 a2182C7 a2189C7` |
| `OpacityLayer.debugFillProperties` | `M L2200C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`OverScrollHeaderStretchConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L38) | `C L38C3` | `n stretchTriggerOffset double =100.0` · `n onStretchTrigger AsyncCallback Future<void> Function()? F054` | — |

## rendering · P

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`PaintingContext.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L96) | `Cp L96C3` | `P _containerLayer ContainerLayer` · `P estimatedBounds Rect` | — |
| `PaintingContext.repaintCompositedChild` | `Ms L113C3` | `P child RenderObject` · `n debugAlsoPaintedParent bool =false` | `a125C5` |
| `PaintingContext.updateLayerProperties` | `Ms L189C3` | `P child RenderObject` | `a201C5 a202C5 a203C5 a207C5 a212C5 a218C5` |
| `PaintingContext.debugInstrumentRepaintCompositedChild` | `Ms L222C3` | `P child RenderObject` · `n debugAlsoPaintedParent bool =false` · `N customContext PaintingContext` | `a235C5` |
| `PaintingContext.paintChild` | `M L245C3` | `P child RenderObject` · `P offset Offset` | `a251C5 a262C7` |
| `PaintingContext.appendLayer` | `Mp L295C3` | `P layer Layer` | `a306C5` |
| `PaintingContext.addCompositionCallback` | `M L368C3` | `P callback CompositionCallback void Function(Layer) F162` | — |
| `PaintingContext.stopRecordingIfNeeded` | `Mp L384C3` | — | `a400C5` |
| `PaintingContext.setIsComplexHint` | `M L423C3` | — | — |
| `PaintingContext.setWillChangeHint` | `M L441C3` | — | — |
| `PaintingContext.addLayer` | `M L459C3` | `P layer Layer` | — |
| `PaintingContext.pushLayer` | `M L478C3` | `P childLayer ContainerLayer` · `P painter PaintingContextCallback void Function(PaintingContext, Offset) F032` · `P offset Offset` · `n childPaintBounds Rect?` | — |
| `PaintingContext.createChildContext` | `Mp L527C3` | `P childLayer ContainerLayer` · `P bounds Rect` | — |
| `PaintingContext.pushClipRect` | `M L535C3` | `P needsCompositing bool` · `P offset Offset` · `P clipRect Rect` · `P painter PaintingContextCallback void Function(PaintingContext, Offset) F032` · `n clipBehavior Clip =Clip.hardEdge` · `n oldLayer ClipRectLayer?` | — |
| `PaintingContext.pushClipRRect` | `M L598C3` | `P needsCompositing bool` · `P offset Offset` · `P bounds Rect` · `P clipRRect RRect` · `P painter PaintingContextCallback void Function(PaintingContext, Offset) F032` · `n clipBehavior Clip =Clip.antiAlias` · `n oldLayer ClipRRectLayer?` | — |
| `PaintingContext.pushClipRSuperellipse` | `M L645C3` | `P needsCompositing bool` · `P offset Offset` · `P bounds Rect` · `P clipRSuperellipse RSuperellipse` · `P painter PaintingContextCallback void Function(PaintingContext, Offset) F032` · `n clipBehavior Clip =Clip.antiAlias` · `n oldLayer ClipRSuperellipseLayer?` | — |
| `PaintingContext.pushClipPath` | `M L699C3` | `P needsCompositing bool` · `P offset Offset` · `P bounds Rect` · `P clipPath Path` · `P painter PaintingContextCallback void Function(PaintingContext, Offset) F032` · `n clipBehavior Clip =Clip.antiAlias` · `n oldLayer ClipPathLayer?` | — |
| `PaintingContext.pushColorFilter` | `M L746C3` | `P offset Offset` · `P colorFilter ColorFilter` · `P painter PaintingContextCallback void Function(PaintingContext, Offset) F032` · `n oldLayer ColorFilterLayer?` | — |
| `PaintingContext.pushTransform` | `M L774C3` | `P needsCompositing bool` · `P offset Offset` · `P transform Matrix4` · `P painter PaintingContextCallback void Function(PaintingContext, Offset) F032` · `n oldLayer TransformLayer?` | — |
| `PaintingContext.pushOpacity` | `M L819C3` | `P offset Offset` · `P alpha int` · `P painter PaintingContextCallback void Function(PaintingContext, Offset) F032` · `n oldLayer OpacityLayer?` | — |
| `PaintingContext.toString` | `M L851C3` | — | — |
| [`ParentData.detach`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L59) | `Mp L59C3` | — | — |
| `ParentData.toString` | `M L64C3` | — | — |
| [`PerformanceOverlayLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1033) | `C L1033C3` | `N overlayRect Rect` · `N optionsMask int` | — |
| `PerformanceOverlayLayer.addToScene` | `M L1053C3` | `P builder SceneBuilder` | — |
| `PerformanceOverlayLayer.findAnnotations` | `M L1058C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| [`PersistentHeaderShowOnScreenConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L56) | `C L56C3` | `n minShowOnScreenExtent double =double.negativeInfinity→-Infinity` · `n maxShowOnScreenExtent double =double.infinity→Infinity` | `a61C8` |
| [`PictureLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L825) | `C L825C3` | `P canvasBounds Rect` | — |
| `PictureLayer.dispose` | `M L886C3` | — | — |
| `PictureLayer.addToScene` | `M L892C3` | `P builder SceneBuilder` | `a894C5` |
| `PictureLayer.debugFillProperties` | `M L903C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `PictureLayer.findAnnotations` | `M L916C3` | `P result AnnotationResult<S>` · `P localPosition Offset` · `N onlyFirst bool` | — |
| [`PipelineManifold.requestVisualUpdate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L1865) | `Ma L1865C3` | — | — |
| [`PipelineOwner.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L1021) | `C L1021C3` | `n onNeedVisualUpdate VoidCallback void Function()? F001` · `n onSemanticsOwnerCreated VoidCallback void Function()? F001` · `n onSemanticsUpdate SemanticsUpdateCallback void Function(SemanticsUpdate)? F318` · `n onSemanticsOwnerDisposed VoidCallback void Function()? F001` | `a1032C5` |
| `PipelineOwner.requestVisualUpdate` | `M L1065C3` | — | — |
| `PipelineOwner.flushLayout` | `M L1131C3` | — | `a1141C7 a1155C5 a1161C9 a1183C7 a1190C7 a1196C7` |
| `PipelineOwner.flushCompositingBits` | `M L1236C3` | — | `a1254C5` |
| `PipelineOwner.flushPaint` | `M L1287C3` | — | `a1297C7 a1312C7 a1321C9 a1324C13 a1338C7 a1343C7` |
| `PipelineOwner.ensureSemantics` | `Md L1381C3` | `n listener VoidCallback void Function()? F001` | — |
| `PipelineOwner.flushSemantics` | `M L1451C3` | — | `a1471C5 a1472C5 a1508C7 a!+1509C9 a1646C7 a1661C7 a1665C7 a1670C7` |
| `PipelineOwner.debugDescribeChildren` | `M L1680C3` | — | — |
| `PipelineOwner.debugFillProperties` | `M L1687C3` | `P properties DiagnosticPropertiesBuilder` | — |
| `PipelineOwner.attach` | `M L1706C3` | `P manifold PipelineManifold` | `a1712C5` |
| `PipelineOwner.detach` | `M L1722C3` | — | `a1728C5` |
| `PipelineOwner.adoptChild` | `M L1747C3` | `P child PipelineOwner` | `a1766C5 a1767C5 a1768C5` |
| `PipelineOwner.dropChild` | `M L1778C3` | `P child PipelineOwner` | `a1786C5 a1787C5 a1788C5` |
| `PipelineOwner.visitChildren` | `M L1798C3` | `P visitor PipelineOwnerVisitor void Function(PipelineOwner) F312` | — |
| `PipelineOwner.dispose` | `M L1808C3` | — | `a1816C5 a1817C5 a1818C5 a1819C5 a1820C5` |
| [`PlaceholderSpanIndexSemanticsTag.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L59) | `C L59C3` | `P index int` | — |
| `PlaceholderSpanIndexSemanticsTag.==` | `M L69C3` | `P other Object` | — |
| [`PlatformViewLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1006) | `C L1006C3` | `N rect Rect` · `N viewId int` | — |
| `PlatformViewLayer.supportsRasterization` | `M L1017C3` | — | — |
| `PlatformViewLayer.addToScene` | `M L1022C3` | `P builder SceneBuilder` | — |
| [`PlatformViewRenderBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L714) | `C L714C3` | `N controller PlatformViewController` · `N hitTestBehavior PlatformViewHitTestBehavior` · `N gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` | `a719C8` |
| `PlatformViewRenderBox.updateGestureRecognizers` | `M L744C3` | `P gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` | — |
| `PlatformViewRenderBox.computeDryLayout` | `Mp L781C3` | `P constraints BoxConstraints` | — |
| `PlatformViewRenderBox.paint` | `M L787C3` | `P context PaintingContext` · `P offset Offset` | — |
| `PlatformViewRenderBox.describeSemanticsConfiguration` | `M L792C3` | `P config SemanticsConfiguration` | — |

## rendering · R

| Declaration | Kind and location | Parameters in order | Local checks |
| --- | --- | --- | --- |
| [`RelativeRect.fromLTRB`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/stack.dart#L29) | `C L29C3` | `P left double` · `P top double` · `P right double` · `P bottom double` | — |
| `RelativeRect.fromSize` | `C L32C3` | `P rect Rect` · `P container Size` | — |
| `RelativeRect.fromRect` | `C L41C3` | `P rect Rect` · `P container Rect` | — |
| `RelativeRect.fromDirectional` | `F L59C3` | `N textDirection TextDirection` · `N start double` · `N top double` · `N end double` · `N bottom double` | — |
| `RelativeRect.shift` | `M L110C3` | `P offset Offset` | — |
| `RelativeRect.inflate` | `M L120C3` | `P delta double` | — |
| `RelativeRect.deflate` | `M L125C3` | `P delta double` | — |
| `RelativeRect.intersect` | `M L130C3` | `P other RelativeRect` | — |
| `RelativeRect.toRect` | `M L140C3` | `P container Rect` | — |
| `RelativeRect.toSize` | `M L150C3` | `P container Size` | — |
| `RelativeRect.lerp` | `Ms L159C3` | `P a RelativeRect?` · `P b RelativeRect?` · `P t double` | — |
| `RelativeRect.==` | `M L183C3` | `P other Object` | — |
| `RelativeRect.toString` | `M L198C3` | — | — |
| [`RelayoutWhenSystemFontsChangeMixin.systemFontsDidChange`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L4700) | `Mp L4700C3` | — | — |
| `RelayoutWhenSystemFontsChangeMixin.attach` | `M L4743C3` | `P owner PipelineOwner` | `a4749C5` |
| `RelayoutWhenSystemFontsChangeMixin.detach` | `M L4753C3` | — | `a4755C5` |
| [`RenderAbsorbPointer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L3931) | `C L3931C3` | `n child RenderBox?` · `n absorbing bool =true` | — |
| `RenderAbsorbPointer.hitTest` | `M L3951C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderAbsorbPointer.describeSemanticsConfiguration` | `M L3956C3` | `P config SemanticsConfiguration` | — |
| `RenderAbsorbPointer.debugFillProperties` | `M L3962C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderAbstractViewport.maybeOf`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L187) | `Ms L187C3` | `P object RenderObject?` | — |
| `RenderAbstractViewport.of` | `Ms L207C3` | `P object RenderObject?` | `a220C5 t!+222C9` |
| `RenderAbstractViewport.getOffsetToReveal` | `Ma L236C3` | `P target RenderObject` · `P alignment double` · `n rect Rect? ?` · `n axis Axis? ?` | — |
| [`RenderAligningShiftedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L291) | `C L291C3` | `n alignment AlignmentGeometry =Alignment.center` · `N textDirection TextDirection?` · `n child RenderBox?` | — |
| `RenderAligningShiftedBox.alignChild` | `Mp L355C3` | — | `a365C5 a366C5 a367C5 a368C5` |
| `RenderAligningShiftedBox.debugFillProperties` | `M L373C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderAndroidView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L78) | `C L78C3` | `N viewController AndroidViewController` · `N hitTestBehavior PlatformViewHitTestBehavior` · `N gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` · `n clipBehavior Clip =Clip.hardEdge` | — |
| `RenderAndroidView.computeDryLayout` | `Mp L154C3` | `P constraints BoxConstraints` | — |
| `RenderAndroidView.performResize` | `M L160C3` | — | — |
| `RenderAndroidView.paint` | `M L223C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderAndroidView.dispose` | `M L257C3` | — | — |
| `RenderAndroidView.describeSemanticsConfiguration` | `M L282C3` | `P config SemanticsConfiguration` | — |
| [`RenderAnimatedOpacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1121) | `C L1121C3` | `N opacity Animation<double>` · `n alwaysIncludeSemantics bool =false` · `n child RenderBox?` | — |
| [`RenderAnimatedOpacityMixin.updateCompositedLayer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1001) | `M L1001C3` | `N oldLayer OpacityLayer?` | — |
| `RenderAnimatedOpacityMixin.attach` | `M L1052C3` | `P owner PipelineOwner` | — |
| `RenderAnimatedOpacityMixin.detach` | `M L1059C3` | — | — |
| `RenderAnimatedOpacityMixin.paintsChild` | `M L1081C3` | `P child RenderObject` | `a1083C5` |
| `RenderAnimatedOpacityMixin.paint` | `M L1087C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderAnimatedOpacityMixin.visitChildrenForSemantics` | `M L1095C3` | `P visitor RenderObjectVisitor void Function(RenderObject) F007` | — |
| `RenderAnimatedOpacityMixin.debugFillProperties` | `M L1102C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderAnimatedSize.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/animated_size.dart#L63) | `C L63C3` | `N vsync TickerProvider` · `N duration Duration` · `n reverseDuration Duration?` · `n curve Curve =Curves.linear` · `n alignment AlignmentGeometry ↑=Alignment.center` · `n textDirection TextDirection? ↑∅` · `n child RenderBox? ↑∅` · `n clipBehavior Clip =Clip.hardEdge` · `n onEnd VoidCallback void Function()? F001` | — |
| `RenderAnimatedSize.attach` | `M L215C3` | `P owner PipelineOwner` | — |
| `RenderAnimatedSize.detach` | `M L231C3` | — | — |
| `RenderAnimatedSize.performLayout` | `M L244C3` | — | — |
| `RenderAnimatedSize.computeDryLayout` | `Mp L278C3` | `P constraints BoxConstraints` | — |
| `RenderAnimatedSize.paint` | `M L384C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderAnimatedSize.computeDryBaseline` | `M L402C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderAnimatedSize.dispose` | `M L422C3` | — | — |
| [`RenderAnnotatedRegion.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L4636) | `C L4636C3` | `N value T` · `N sized bool` · `n child RenderBox?` | — |
| `RenderAnnotatedRegion.paint` | `M L4674C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderAnnotatedRegion.dispose` | `M L4686C3` | — | — |
| [`RenderAppKitView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L489) | `C L489C3` | `N viewController AppKitViewController` · `N hitTestBehavior PlatformViewHitTestBehavior` · `N gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` | — |
| `RenderAppKitView.updateGestureRecognizers` | `M L501C3` | `P gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` | — |
| [`RenderAspectRatio.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L465) | `C L465C3` | `n child RenderBox?` · `N aspectRatio double` | `a469C7 a470C7` |
| `RenderAspectRatio.computeMinIntrinsicWidth` | `M L490C3` | `P height double` | — |
| `RenderAspectRatio.computeMaxIntrinsicWidth` | `M L498C3` | `P height double` | — |
| `RenderAspectRatio.computeMinIntrinsicHeight` | `M L506C3` | `P width double` | — |
| `RenderAspectRatio.computeMaxIntrinsicHeight` | `M L514C3` | `P width double` | — |
| `RenderAspectRatio.computeDryLayout` | `Mp L582C3` | `P constraints BoxConstraints` | — |
| `RenderAspectRatio.computeDryBaseline` | `M L588C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderAspectRatio.performLayout` | `M L593C3` | — | — |
| `RenderAspectRatio.debugFillProperties` | `M L599C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderBackdropFilter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1213) | `C L1213C3` | `n child RenderBox?` · `n filter ImageFilter?` · `n filterConfig ImageFilterConfig?` · `n blendMode BlendMode =BlendMode.srcOver` · `n enabled bool =true` · `n backdropKey BackdropKey?` | `a1226C8 a1230C8` |
| `RenderBackdropFilter.paint` | `M L1336C3` | `P context PaintingContext` · `P offset Offset` | `a1348C7 a1354C7` |
| `RenderBackdropFilter.debugFillProperties` | `M L1363C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderBaseline.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L1529) | `C L1529C3` | `n child RenderBox?` · `N baseline double` · `N baselineType TextBaseline` | — |
| `RenderBaseline.computeDryLayout` | `Mp L1573C3` | `P constraints BoxConstraints` | — |
| `RenderBaseline.computeDryBaseline` | `M L1583C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderBaseline.performLayout` | `M L1594C3` | — | — |
| `RenderBaseline.debugFillProperties` | `M L1605C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderBlockSemantics.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L4224) | `C L4224C3` | `n child RenderBox?` · `n blocking bool =true` | — |
| `RenderBlockSemantics.describeSemanticsConfiguration` | `M L4240C3` | `P config SemanticsConfiguration` | — |
| `RenderBlockSemantics.debugFillProperties` | `M L4246C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderBox.setupParentData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L1578) | `M L1578C3` | `P child RenderObject` | — |
| `RenderBox.getMinIntrinsicWidth` | `M L1635C3` | `P height double` | `a1652C5 t!+1654C9` |
| `RenderBox.computeMinIntrinsicWidth` | `Mp L1669C3` | `P height double` | — |
| `RenderBox.getMaxIntrinsicWidth` | `M L1775C3` | `P height double` | `a1794C5 t!+1796C9` |
| `RenderBox.computeMaxIntrinsicWidth` | `Mp L1811C3` | `P height double` | — |
| `RenderBox.getMinIntrinsicHeight` | `M L1853C3` | `P width double` | `a1871C5 t!+1873C9` |
| `RenderBox.computeMinIntrinsicHeight` | `Mp L1888C3` | `P width double` | — |
| `RenderBox.getMaxIntrinsicHeight` | `M L1928C3` | `P width double` | `a1947C5 t!+1949C9` |
| `RenderBox.computeMaxIntrinsicHeight` | `Mp L1964C3` | `P width double` | — |
| `RenderBox.getDryLayout` | `M L2006C3` | `P constraints BoxConstraints` | — |
| `RenderBox.computeDryLayout` | `Mp L2045C3` | `P constraints BoxConstraints` | `a2077C5` |
| `RenderBox.getDryBaseline` | `M L2093C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | `a2131C5` |
| `RenderBox.computeDryBaseline` | `Mp L2154C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | `a2188C5` |
| `RenderBox.debugCannotComputeDryLayout` | `M L2206C3` | `n reason String?` · `n error FlutterError?` | `a2221C5 a2222C5 a!+2225C11 t!+2226C11 a!+2233C9 t!+2234C9` |
| `RenderBox.debugAdoptSize` | `M L2374C3` | `P value Size` | `a2389C5 t!+2393C13 t!+2419C13` |
| `RenderBox.debugResetSize` | `M L2444C3` | — | — |
| `RenderBox.getDistanceToBaseline` | `M L2456C3` | `P baseline TextBaseline` · `n onlyReal bool =false` | `a2478C5 a2482C5 a2483C5 a2494C5 a2499C7` |
| `RenderBox.getDistanceToActualBaseline` | `Mp L2507C3` | `P baseline TextBaseline` | `a2515C5` |
| `RenderBox.computeDistanceToActualBaseline` | `Mp L2527C3` | `P baseline TextBaseline` | `a2554C5` |
| `RenderBox.debugAssertDoesMeetConstraints` | `M L2565C3` | — | `a2567C5 t!+2579C9 t!+2626C9 t!+2643C9 a!+2659C9 t!+2735C11 t!+2760C11` |
| `RenderBox.markNeedsLayout` | `M L2844C3` | — | — |
| `RenderBox.performResize` | `M L2868C3` | — | `a2877C5` |
| `RenderBox.performLayout` | `M L2880C3` | — | `a2882C5 t!+2884C9` |
| `RenderBox.hitTest` | `M L2897C3` | `P result BoxHitTestResult` · `N position Offset` | `a2922C5 t!+2925C11 t!+2941C9` |
| `RenderBox.hitTestSelf` | `Mp L2966C3` | `P position Offset` | — |
| `RenderBox.hitTestChildren` | `Mp L2982C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderBox.applyPaintTransform` | `M L3008C3` | `P child RenderObject` · `P transform Matrix4` | `a3020C5 a3021C5 t!+3023C9` |
| `RenderBox.globalToLocal` | `M L3046C3` | `P point Offset` · `n ancestor RenderObject?` | — |
| `RenderBox.localToGlobal` | `M L3108C3` | `P point Offset` · `n ancestor RenderObject?` | — |
| `RenderBox.handleEvent` | `M L3138C3` | `P event PointerEvent` · `P entry BoxHitTestEntry` | — |
| `RenderBox.debugHandleEvent` | `M L3167C3` | `P event PointerEvent` · `P entry HitTestEntry<HitTestTarget>` | `a3189C5` |
| `RenderBox.debugPaint` | `M L3203C3` | `P context PaintingContext` · `P offset Offset` | `a3205C5` |
| `RenderBox.debugPaintSize` | `Mpt L3235C3` | `P context PaintingContext` · `P offset Offset` | `a3241C5` |
| `RenderBox.debugPaintBaselines` | `Mp L3251C3` | `P context PaintingContext` · `P offset Offset` | `a3256C5` |
| `RenderBox.debugPaintPointers` | `Mp L3283C3` | `P context PaintingContext` · `P offset Offset` | `a3292C5` |
| `RenderBox.debugFillProperties` | `M L3301C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderBoxContainerDefaultsMixin.defaultComputeDistanceToFirstActualBaseline`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L3319) | `M L3319C3` | `P baseline TextBaseline` | `a3324C5` |
| `RenderBoxContainerDefaultsMixin.defaultComputeDistanceToHighestActualBaseline` | `M L3337C3` | `P baseline TextBaseline` | `a3342C5` |
| `RenderBoxContainerDefaultsMixin.defaultHitTestChildren` | `M L3355C3` | `P result BoxHitTestResult` · `N position Offset` | `a+3373C11` |
| `RenderBoxContainerDefaultsMixin.defaultPaint` | `M L3385C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderBoxContainerDefaultsMixin.getChildrenAsList` | `M L3400C3` | — | — |
| [`RenderClipOval.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1901) | `C L1901C3` | `n child RenderBox? ↑∅` · `n clipper CustomClipper<Rect>? ↑∅` · `n clipBehavior Clip ↑=Clip.antiAlias` | — |
| `RenderClipOval.hitTest` | `M L1923C3` | `P result BoxHitTestResult` · `N position Offset` | `a1926C5` |
| `RenderClipOval.paint` | `M L1941C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderClipOval.debugPaintSize` | `M L1964C3` | `P context PaintingContext` · `P offset Offset` | `a1966C5` |
| [`RenderClipPath.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1998) | `C L1998C3` | `n child RenderBox? ↑∅` · `n clipper CustomClipper<Path>? ↑∅` · `n clipBehavior Clip ↑=Clip.antiAlias` | — |
| `RenderClipPath.hitTest` | `M L2011C3` | `P result BoxHitTestResult` · `N position Offset` | `a2015C7` |
| `RenderClipPath.paint` | `M L2023C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderClipPath.debugPaintSize` | `M L2046C3` | `P context PaintingContext` · `P offset Offset` | `a2048C5` |
| [`RenderClipRect.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1621) | `C L1621C3` | `n child RenderBox? ↑∅` · `n clipper CustomClipper<Rect>? ↑∅` · `n clipBehavior Clip ↑=Clip.antiAlias` | — |
| `RenderClipRect.hitTest` | `M L1632C3` | `P result BoxHitTestResult` · `N position Offset` | `a1636C7` |
| `RenderClipRect.paint` | `M L1644C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderClipRect.debugPaintSize` | `M L1666C3` | `P context PaintingContext` · `P offset Offset` | `a1668C5` |
| [`RenderClipRRect.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1690) | `C L1690C3` | `n child RenderBox? ↑∅` · `n borderRadius BorderRadiusGeometry =BorderRadius.zero` · `n clipper CustomClipper<RRect>? ↑∅` · `n clipBehavior Clip ↑=Clip.antiAlias` · `n textDirection TextDirection?` | — |
| `RenderClipRRect.hitTest` | `M L1736C3` | `P result BoxHitTestResult` · `N position Offset` | `a1740C7` |
| `RenderClipRRect.paint` | `M L1748C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderClipRRect.debugPaintSize` | `M L1771C3` | `P context PaintingContext` · `P offset Offset` | `a1773C5` |
| [`RenderClipRSuperellipse.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1797) | `C L1797C3` | `n child RenderBox? ↑∅` · `n borderRadius BorderRadiusGeometry =BorderRadius.zero` · `n clipper CustomClipper<RSuperellipse>? ↑∅` · `n clipBehavior Clip ↑=Clip.antiAlias` · `n textDirection TextDirection?` | — |
| `RenderClipRSuperellipse.hitTest` | `M L1842C3` | `P result BoxHitTestResult` · `N position Offset` | `a1846C7` |
| `RenderClipRSuperellipse.paint` | `M L1854C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderClipRSuperellipse.debugPaintSize` | `M L1877C3` | `P context PaintingContext` · `P offset Offset` | `a1879C5` |
| [`RenderConstrainedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L229) | `C L229C3` | `n child RenderBox?` · `N additionalConstraints BoxConstraints` | `a233C7` |
| `RenderConstrainedBox.computeMinIntrinsicWidth` | `M L249C3` | `P height double` | `a255C5` |
| `RenderConstrainedBox.computeMaxIntrinsicWidth` | `M L262C3` | `P height double` | `a268C5` |
| `RenderConstrainedBox.computeMinIntrinsicHeight` | `M L275C3` | `P width double` | `a281C5` |
| `RenderConstrainedBox.computeMaxIntrinsicHeight` | `M L288C3` | `P width double` | `a294C5` |
| `RenderConstrainedBox.computeDryBaseline` | `M L301C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderConstrainedBox.performLayout` | `M L306C3` | — | — |
| `RenderConstrainedBox.computeDryLayout` | `Mp L317C3` | `P constraints BoxConstraints` | — |
| `RenderConstrainedBox.debugPaintSize` | `M L324C3` | `P context PaintingContext` · `P offset Offset` | `a327C5` |
| `RenderConstrainedBox.debugFillProperties` | `M L337C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderConstrainedOverflowBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L630) | `C L630C3` | `n child RenderBox? ↑∅` · `n minWidth double?` · `n maxWidth double?` · `n minHeight double?` · `n maxHeight double?` · `n fit OverflowBoxFit =OverflowBoxFit.max` · `n alignment AlignmentGeometry ↑=Alignment.center` · `n textDirection TextDirection? ↑∅` | — |
| `RenderConstrainedOverflowBox.computeDryLayout` | `Mp L725C3` | `P constraints BoxConstraints` | — |
| `RenderConstrainedOverflowBox.computeDryBaseline` | `M L734C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderConstrainedOverflowBox.performLayout` | `M L750C3` | — | `a756C11 a764C11` |
| `RenderConstrainedOverflowBox.debugFillProperties` | `M L771C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderConstraintsTransformBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L827) | `C L827C3` | `N alignment AlignmentGeometry` · `N textDirection TextDirection?` · `N constraintsTransform BoxConstraintsTransform BoxConstraints Function(BoxConstraints) F080` · `n child RenderBox? ↑∅` · `n clipBehavior Clip =Clip.none` | — |
| `RenderConstraintsTransformBox.computeMinIntrinsicHeight` | `M L869C3` | `P width double` | — |
| `RenderConstraintsTransformBox.computeMaxIntrinsicHeight` | `M L876C3` | `P width double` | — |
| `RenderConstraintsTransformBox.computeMinIntrinsicWidth` | `M L883C3` | `P height double` | — |
| `RenderConstraintsTransformBox.computeMaxIntrinsicWidth` | `M L890C3` | `P height double` | — |
| `RenderConstraintsTransformBox.computeDryLayout` | `Mp L897C3` | `P constraints BoxConstraints` | — |
| `RenderConstraintsTransformBox.computeDryBaseline` | `M L904C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderConstraintsTransformBox.performLayout` | `M L926C3` | — | `a932C7` |
| `RenderConstraintsTransformBox.paint` | `M L948C3` | `P context PaintingContext` · `P offset Offset` | `a970C5` |
| `RenderConstraintsTransformBox.dispose` | `M L988C3` | — | — |
| `RenderConstraintsTransformBox.describeApproximatePaintClip` | `M L994C3` | `P child RenderObject` | — |
| `RenderConstraintsTransformBox.toStringShort` | `M L1006C3` | — | — |
| [`RenderCustomMultiChildLayoutBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_layout.dart#L317) | `C L317C3` | `n children List<RenderBox>?` · `N delegate MultiChildLayoutDelegate` | — |
| `RenderCustomMultiChildLayoutBox.setupParentData` | `M L322C3` | `P child RenderBox` | — |
| `RenderCustomMultiChildLayoutBox.attach` | `M L348C3` | `P owner PipelineOwner` | — |
| `RenderCustomMultiChildLayoutBox.detach` | `M L354C3` | — | — |
| `RenderCustomMultiChildLayoutBox.computeMinIntrinsicWidth` | `M L369C3` | `P height double` | — |
| `RenderCustomMultiChildLayoutBox.computeMaxIntrinsicWidth` | `M L378C3` | `P height double` | — |
| `RenderCustomMultiChildLayoutBox.computeMinIntrinsicHeight` | `M L387C3` | `P width double` | — |
| `RenderCustomMultiChildLayoutBox.computeMaxIntrinsicHeight` | `M L396C3` | `P width double` | — |
| `RenderCustomMultiChildLayoutBox.computeDryLayout` | `Mp L405C3` | `P constraints BoxConstraints` | — |
| `RenderCustomMultiChildLayoutBox.performLayout` | `M L411C3` | — | — |
| `RenderCustomMultiChildLayoutBox.paint` | `M L417C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderCustomMultiChildLayoutBox.hitTestChildren` | `M L422C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| [`RenderCustomPaint.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L383) | `C L383C3` | `n painter CustomPainter?` · `n foregroundPainter CustomPainter?` · `n preferredSize Size =Size.zero` · `n isComplex bool =false` · `n willChange bool =false` · `n child RenderBox?` | — |
| `RenderCustomPaint.computeMinIntrinsicWidth` | `M L510C3` | `P height double` | — |
| `RenderCustomPaint.computeMaxIntrinsicWidth` | `M L518C3` | `P height double` | — |
| `RenderCustomPaint.computeMinIntrinsicHeight` | `M L526C3` | `P width double` | — |
| `RenderCustomPaint.computeMaxIntrinsicHeight` | `M L534C3` | `P width double` | — |
| `RenderCustomPaint.attach` | `M L542C3` | `P owner PipelineOwner` | — |
| `RenderCustomPaint.detach` | `M L549C3` | — | — |
| `RenderCustomPaint.hitTestChildren` | `M L556C3` | `P result BoxHitTestResult` · `N position Offset` | — |
| `RenderCustomPaint.hitTestSelf` | `M L564C3` | `P position Offset` | — |
| `RenderCustomPaint.performLayout` | `M L569C3` | — | — |
| `RenderCustomPaint.computeSizeForNoChild` | `M L575C3` | `P constraints BoxConstraints` | — |
| `RenderCustomPaint.paint` | `M L635C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderCustomPaint.describeSemanticsConfiguration` | `M L663C3` | `P config SemanticsConfiguration` | — |
| `RenderCustomPaint.assembleSemanticsNode` | `M L678C3` | `P node SemanticsNode` · `P config SemanticsConfiguration` · `P children Iterable<SemanticsNode>` | `a684C5 t!+686C9` |
| `RenderCustomPaint.clearSemantics` | `M L722C3` | — | — |
| `RenderCustomPaint.debugFillProperties` | `M L1139C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderCustomSingleChildLayoutBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L1388) | `C L1388C3` | `n child RenderBox?` · `N delegate SingleChildLayoutDelegate` | — |
| `RenderCustomSingleChildLayoutBox.attach` | `M L1412C3` | `P owner PipelineOwner` | — |
| `RenderCustomSingleChildLayoutBox.detach` | `M L1418C3` | — | — |
| `RenderCustomSingleChildLayoutBox.computeMinIntrinsicWidth` | `M L1432C3` | `P height double` | — |
| `RenderCustomSingleChildLayoutBox.computeMaxIntrinsicWidth` | `M L1441C3` | `P height double` | — |
| `RenderCustomSingleChildLayoutBox.computeMinIntrinsicHeight` | `M L1450C3` | `P width double` | — |
| `RenderCustomSingleChildLayoutBox.computeMaxIntrinsicHeight` | `M L1459C3` | `P width double` | — |
| `RenderCustomSingleChildLayoutBox.computeDryLayout` | `Mp L1468C3` | `P constraints BoxConstraints` | — |
| `RenderCustomSingleChildLayoutBox.computeDryBaseline` | `M L1474C3` | `P constraints BoxConstraints` · `P baseline TextBaseline` | — |
| `RenderCustomSingleChildLayoutBox.performLayout` | `M L1496C3` | — | `a1501C7` |
| [`RenderDarwinPlatformView.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L304) | `C L304C3` | `N viewController T` · `N hitTestBehavior PlatformViewHitTestBehavior` · `N gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` | — |
| `RenderDarwinPlatformView.computeDryLayout` | `Mp L346C3` | `P constraints BoxConstraints` | — |
| `RenderDarwinPlatformView.paint` | `M L352C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderDarwinPlatformView.hitTest` | `M L357C3` | `P result BoxHitTestResult` · `n position Offset?` | — |
| `RenderDarwinPlatformView.hitTestSelf` | `M L366C3` | `P position Offset` | — |
| `RenderDarwinPlatformView.describeSemanticsConfiguration` | `M L394C3` | `P config SemanticsConfiguration` | — |
| `RenderDarwinPlatformView.attach` | `M L404C3` | `P owner PipelineOwner` | — |
| `RenderDarwinPlatformView.detach` | `M L410C3` | — | — |
| `RenderDarwinPlatformView.updateGestureRecognizers` | `Ma L416C3` | `P gestureRecognizers Set<Factory<OneSequenceGestureRecognizer>>` | — |
| [`RenderDecoratedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2386) | `C L2386C3` | `N decoration Decoration` · `n position DecorationPosition =DecorationPosition.background` · `n configuration ImageConfiguration =ImageConfiguration.empty` · `n child RenderBox?` | — |
| `RenderDecoratedBox.detach` | `M L2444C3` | — | — |
| `RenderDecoratedBox.dispose` | `M L2457C3` | — | — |
| `RenderDecoratedBox.hitTestSelf` | `M L2463C3` | `P position Offset` | — |
| `RenderDecoratedBox.paint` | `M L2468C3` | `P context PaintingContext` · `P offset Offset` | `a2474C7 a2479C7 t!+2481C11` |
| `RenderDecoratedBox.debugFillProperties` | `M L2517C3` | `P properties DiagnosticPropertiesBuilder` | — |
| [`RenderDecoratedSliver.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/decorated_sliver.dart#L14) | `C L14C3` | `N decoration Decoration` · `n position DecorationPosition =DecorationPosition.background` · `n configuration ImageConfiguration =ImageConfiguration.empty` | — |
| `RenderDecoratedSliver.attach` | `M L71C3` | `P owner PipelineOwner` | — |
| `RenderDecoratedSliver.detach` | `M L77C3` | — | — |
| `RenderDecoratedSliver.dispose` | `M L84C3` | — | — |
| `RenderDecoratedSliver.paint` | `M L91C3` | `P context PaintingContext` · `P offset Offset` | — |
| `RenderDecoratedSliver.debugFillProperties` | `M L113C3` | `P properties DiagnosticPropertiesBuilder` | — |
