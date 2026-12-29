English | [简体中文](../zh-CN/flutter-sdk-checks.md) | [한국어](../ko/flutter-sdk-checks.md)

# Flutter engine and framework constructor checks

153 explicit constructors, 296 assertions and 18 throw sites in the [Flutter 3.50.4 review](flutter-checks.md). Follow each declaration link to the file. Numbers after each [test family](flutter-checks.md) are source lines in that file. `c` adds a column when two sites share a line. Test every site and the combination.

`assert-throw` marks an exception inside an assertion and `throw` one outside. See [conditions and exception paths](flutter-guard-cases.md). Nested checks can run later or only in a selected branch. No row certifies reachability, release behavior, public export or conversion.

See also [widgets, Material and Cupertino](flutter-widget-checks.md). Desktop or platform-only cases remain scoped to their original targets.

## `animation`

| Constructor | Test family and source line |
| --- | --- |
| [`AnimationController.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L235) | `relation` 263 · `debug` 264 |
| [`AnimationController.unbounded`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L269) | `debug` 295 |
| [`CatmullRomCurve.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L931) | `helper` 953 |
| [`CatmullRomCurve.precompute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L967) | `helper` 972 |
| [`CatmullRomSpline.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L716) | `bound` 747 · `nonnegative` 748 · `count` 749 |
| [`CatmullRomSpline.precompute`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L757) | `bound` 766 · `nonnegative` 767 · `count` 768 |
| [`CurvedAnimation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L388) | `debug` 390 |
| [`TrainHoppingAnimation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L508) | `debug` 518 · `relation` 526 · `needs` 533 |
| [`TweenSequence.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween_sequence.dart#L46) | `count` 53 · `positive` 60 |
| [`TweenSequenceItem.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween_sequence.dart#L122) | `positive` 125 |

## `dart:ui`

| Constructor | Test family and source line |
| --- | --- |
| [`DisplayCornerRadii.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2813) | `nonnegative` 2819, 2820, 2821, 2822 |
| [`DisplayFeature.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2692) | `mode` 2693 |
| [`FontFeature.characterVariant`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L348) | `bound` 384, 385 |
| [`FontFeature.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L204) | `text` 216 · `nonnegative` 217 |
| [`FontFeature.notationalForms`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L578) | `nonnegative` 607 |
| [`FontFeature.stylisticSet`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L773) | `bound` 818, 819 |
| [`FontFeature.swash`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L878) | `nonnegative` 907 |
| [`FontVariation.italic`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1052) | `nonnegative` 1067 · `bound` 1068 |
| [`FontVariation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1030) | `text` 1040 · `bound` 1041 |
| [`FontVariation.opticalSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1071) | `positive` 1095 |
| [`FontVariation.slant`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1097) | `bound` 1114, 1115 |
| [`FontVariation.weight`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1131) | `bound` 1147c44, 1147c64 |
| [`FontVariation.width`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1118) | `nonnegative` 1129 |
| [`FontWeight.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L63) | `bound` 66, 67 |
| [`Gradient.linear`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5041) | `geometry` 5074, 5075, 5076 |
| [`Gradient.radial`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5088) | `geometry` 5131, 5132, 5154 |
| [`Gradient.sweep`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5173) | `geometry` 5234, 5236 · `relation` 5235 |
| [`ImageFilter.matrix`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4387) | `throw` 4396 |
| [`ImageFilter.shader`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4410) | `throw` 4469, 4484 |
| [`ImageShader.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5340) | `lifetime` 5366 · `throw` 5369, 5380 |
| [`Locale.fromSubtags`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2915) | `text` 2936, 2938, 2939 |
| [`Locale.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2879) | `text` 2912 |
| [`Shadow.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8674) | `nonnegative` 8688 |
| [`TargetImageSize.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2612) | `positive` 2617, 2618 |
| [`TextRange.collapsed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2658) | `bound` 2661 |
| [`TextRange.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2644) | `bound` 2655, 2656 |
| [`TextStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L1742) | `choice` 1795 |
| [`Vertices.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6593) | `throw` 6643, 6646, 6677 · `index` 6648 · `assert-throw` 6652 |
| [`Vertices.raw`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6681) | `throw` 6733, 6738, 6741, 6758 · `index` 6743 · `assert-throw` 6747 |

## `foundation`

| Constructor | Test family and source line |
| --- | --- |
| [`AggregatedTimedBlock.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/timeline.dart#L238) | `nonnegative` 243 |
| [`BindingBase.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/binding.dart#L145) | `debug` 155, 160, 165, 167, 169 |
| [`BitField.filled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L15) | `bound` 17 |
| [`BitField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L12) | `bound` 13 |
| [`DiagnosticsNode.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L1464) | `text` 1474 |
| [`DiagnosticsProperty.lazy`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2591) | `mode` 2616 |
| [`FlagProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2174) | `needs` 2186 |
| [`FlutterError.fromParts`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L783) | `count` 833 · `mode` 837 · `helper` 860 · `assert-throw` 896 |
| [`ObjectFlagProperty.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L2374) | `needs` 2386 |
| [`TimedBlock.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/timeline.dart#L159) | `relation` 164 |
| [`WriteBuffer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/serialization.dart#L18) | `positive` 24 |

## `gestures`

| Constructor | Test family and source line |
| --- | --- |
| [`DragEndDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/drag_details.dart#L206) | `geometry` 216 |
| [`DragUpdateDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/drag_details.dart#L117) | `geometry` 128 |
| [`ForcePressGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/force_press.dart#L121) | `relation` 140 |
| [`GestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L130) | `debug` 145 |
| [`LeastSquaresSolver.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/lsq_solver.dart#L89) | `count` 91, 92 |
| [`MultiDragPointerState.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multidrag.dart#L39) | `debug` 42 |
| [`PointerCancelEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L2515) | `mode` 2537 |
| [`PointerDownEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L1499) | `mode` 1521 |
| [`PointerEnterEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L1214) | `mode` 1239 |
| [`PointerExitEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L1360) | `mode` 1385 |
| [`PointerMoveEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L1612) | `mode` 1637 |
| [`PointerUpEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/events.dart#L1726) | `mode` 1751 |
| [`PrimaryPointerGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/recognizer.dart#L612) | `bound` 622, 628 |
| [`ScaleUpdateDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/scale.dart#L158) | `nonnegative` 172, 173, 174 |
| [`SerialTapCancelDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L688) | `positive` 691 |
| [`SerialTapDownDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L622) | `positive` 631 |
| [`SerialTapUpDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/multitap.dart#L720) | `positive` 728 |
| [`TapDragEndDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L366) | `geometry` 373 |
| [`TapDragUpdateDetails.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L251) | `geometry` 265 |

## `painting`

| Constructor | Test family and source line |
| --- | --- |
| [`BorderRadiusGeometry.horizontal`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/border_radius.dart#L43) | `choice` 54 |
| [`BorderSide.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/borders.dart#L66) | `nonnegative` 74 |
| [`BoxDecoration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_decoration.dart#L82) | `needs` 102 |
| [`CircleBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/circle_border.dart#L38) | `nonnegative` 40 · `bound` 44 |
| [`HSLColor.fromAHSL`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/colors.dart#L247) | `nonnegative` 252, 254, 256, 258 · `bound` 253, 255, 257, 259 |
| [`HSVColor.fromAHSV`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/colors.dart#L79) | `nonnegative` 84, 86, 88, 90 · `bound` 85, 87, 89, 91 |
| [`ImageChunkEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L285) | `nonnegative` 287, 288 |
| [`ImageInfo.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_stream.dart#L40) | `debug` 46 |
| [`InlineSpanSemanticsInformation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/inline_span.dart#L59) | `mode` 71 |
| [`LinearBorderEdge.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/linear_border.dart#L34) | `bound` 39 |
| [`ResizeImage.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1260) | `needs` 1276 |
| [`ShapeDecoration.fromBoxDecoration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/shape_decoration.dart#L78) | `geometry` 93, 100 |
| [`ShapeDecoration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/shape_decoration.dart#L66) | `choice` 76 |
| [`StarBorder.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/star_border.dart#L47) | `nonnegative` 57, 59, 61, 68 · `bound` 58, 60, 62, 69, 70 · `relation` 63 |
| [`StarBorder.polygon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/star_border.dart#L74) | `nonnegative` 81, 83 · `bound` 82, 84, 85 |
| [`StrutStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L292) | `positive` 315 · `nonnegative` 316 · `needs` 317 |
| [`TextAlignVertical.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/alignment.dart#L743) | `bound` 744 |
| [`TextPainter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L621) | `helper` 645 · `positive` 646 · `mode` 647 · `debug` 656 |
| [`TextSpan.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_span.dart#L75) | `needs` 93 |
| [`TextStyle.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L469) | `choice` 511, 512 · `finite` 514 |

## `physics`

| Constructor | Test family and source line |
| --- | --- |
| [`BoundedFrictionSimulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/friction_simulation.dart#L173) | `relation` 181 |
| [`ClampedSimulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/clamped_simulation.dart#L29) | `relation` 39, 40 |
| [`FrictionSimulation.through`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/friction_simulation.dart#L60) | `relation` 77, 78, 79 |
| [`GravitySimulation.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/gravity_simulation.dart#L57) | `nonnegative` 72 |
| [`SpringDescription.withDurationAndBounce`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/spring_simulation.dart#L46) | `date` 74 |

## `rendering`

| Constructor | Test family and source line |
| --- | --- |
| [`ClipPathLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1868) | `mode` 1874 |
| [`ClipRRectLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1693) | `mode` 1699 |
| [`ClipRSuperellipseLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1782) | `mode` 1788 |
| [`ClipRectLayer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1601) | `mode` 1609 |
| [`Layer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L145) | `debug` 147 |
| [`PersistentHeaderShowOnScreenConfiguration.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L56) | `relation` 61 |
| [`PipelineOwner.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L1021) | `debug` 1032 |
| [`PlatformViewRenderBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L714) | `bound` 719 |
| [`RenderAspectRatio.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L465) | `positive` 469 · `finite` 470 |
| [`RenderBackdropFilter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1213) | `needs` 1226 · `choice` 1230 |
| [`RenderConstrainedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L229) | `helper` 233 |
| [`RenderEditable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L273) | `positive` 334, 335 · `relation` 336 · `mode` 340, 344 · `text` 348 · `nonnegative` 349, 350 · `needs` 375 |
| [`RenderFlex.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L417) | `nonnegative` 433 |
| [`RenderFractionallySizedOverflowBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L1132) | `nonnegative` 1145, 1146 |
| [`RenderIntrinsicWidth.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L639) | `positive` 644, 645 |
| [`RenderLimitedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L359) | `nonnegative` 368, 369 |
| [`RenderListWheelViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/list_wheel_viewport.dart#L150) | `positive` 167, 168, 170, 172, 173 · `bound` 169, 171 · `mode` 174 |
| [`RenderObject.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2011) | `debug` 2013 |
| [`RenderOpacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L887) | `bound` 891 |
| [`RenderPadding.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L127) | `geometry` 131 |
| [`RenderParagraph.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L334) | `helper` 361 · `positive` 362 · `mode` 363 |
| [`RenderPhysicalModel.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2134) | `nonnegative` 2147 |
| [`RenderPhysicalShape.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2280) | `nonnegative` 2292 |
| [`RenderPositionedBox.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/shifted_box.dart#L392) | `nonnegative` 399, 400 |
| [`RenderSliverConstrainedCrossAxis.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_sliver.dart#L401) | `nonnegative` 406 |
| [`RenderSliverFillViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L34) | `positive` 40 |
| [`RenderSliverMultiBoxAdaptor.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_multi_box_adaptor.dart#L206) | `debug` 208 |
| [`RenderSliverOpacity.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_sliver.dart#L113) | `bound` 120 |
| [`RenderSliverPadding.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_padding.dart#L306) | `geometry` 313 |
| [`RenderTable.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/table.dart#L362) | `nonnegative` 385, 386 · `choice` 387 |
| [`RenderViewport.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L1555) | `bound` 1574 · `needs` 1575 |
| [`RenderViewportBase.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L414) | `geometry` 435 · `needs` 436 |
| [`SelectedContentRange.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L126) | `nonnegative` 128 |
| [`SelectionGeometry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L734) | `mode` 744 |
| [`SliverGeometry.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L642) | `bound` 661 |
| [`SliverGridDelegateWithFixedCrossAxisCount.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L347) | `positive` 359, 362 · `nonnegative` 360, 361, 363 |
| [`SliverGridDelegateWithMaxCrossAxisExtent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L446) | `positive` 458, 461 · `nonnegative` 459, 460, 462 |
| [`SliverGridRegularTileLayout.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L172) | `positive` 183 · `nonnegative` 184, 185, 186, 187 |

## `scheduler`

| Constructor | Test family and source line |
| --- | --- |
| [`Ticker.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/ticker.dart#L79) | `debug` 85, 89 |

## `semantics`

| Constructor | Test family and source line |
| --- | --- |
| [`AttributedString.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L873) | `text` 881, 882, 884 |
| [`CustomSemanticsAction.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L790) | `text` 794 |
| [`CustomSemanticsAction.overridingAction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L798) | `text` 805 |
| [`OrdinalSortKey.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L7306) | `finite` 7310, 7311 |
| [`SemanticsData.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1102) | `needs` 1141, 1145, 1149, 1153, 1157, 1161, 1166 · `bound` 1165 |
| [`SemanticsHintOverrides.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1662) | `text` 1664, 1665 |
| [`SemanticsOwner.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5020) | `debug` 5022 |
| [`SemanticsProperties.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1720) | `choice` 1805, 1809, 1813, 1817, 1821 · `bound` 1825 · `needs` 1829 |

## `services`

| Constructor | Test family and source line |
| --- | --- |
| [`AndroidMotionEvent.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L454) | `count` 471, 472 |
| [`KeyHelper.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_linux.dart#L197) | `throw` 208 |
| [`LengthLimitingTextInputFormatter.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L448) | `bound` 454 |
| [`MouseCursorManager.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/mouse_cursor.dart#L22) | `mode` 26 |
| [`RawFloatingCursorPoint.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L978) | `needs` 984 |
| [`RawKeyEvent.fromMessage`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard.dart#L378) | `throw` 489, 497 |
| [`RawKeyEventDataLinux.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_linux.dart#L33) | `bound` 46 |
| [`RestorationBucket.child`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L556) | `lifetime` 568 · `debug` 573, 577 |
| [`RestorationBucket.empty`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L505) | `debug` 515, 519 |
| [`RestorationBucket.root`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/restoration.dart#L522) | `debug` 549, 553 |
| [`TextEditingDelta.fromJSON`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing_delta.dart#L62) | `text` 129, 133, 145, 159, 163 · `mode` 272 |
| [`TextEditingValue.fromJSON`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1014) | `text` 1027, 1028 |
