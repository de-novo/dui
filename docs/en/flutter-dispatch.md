English | [简体中文](../zh-CN/flutter-dispatch.md) | [한국어](../ko/flutter-dispatch.md)

# Flutter overrides and receiver checks

[Compare concrete lookups and override parameters](flutter-implementations.md).

[Framework census](flutter-consumers.md) · [Open uses](flutter-use-gaps.md) · [Independent checks](flutter-use-scenarios.md)

[`Text.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L722) has no direct incoming reference in the matched framework scan. The [element](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5907) invokes [`StatelessWidget.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L535). The analyzer accepts `Text` for that receiver type. To establish an actual invocation, also show that the selected frame builds the corresponding element with that widget.

## Recover the inherited contract

1. For each interface inspect locally declared entries in `interfaceMembers`. Query [`getOverridden`](https://pub.dev/documentation/analyzer/latest/dart_element_element/InterfaceElement/getOverridden.html) by its analyzer name. Keep method, getter and setter sides separate. Map synthesized accessors to the original field and retain the side on the edge. Preserve owner and abstract status.
2. Of 10,142 results, 962 end outside the scanned roots. The remaining 9,180 yield 9,115 distinct pairs when counting by source, target and side. Follow edges transitively on that side. Exclude cycles. A parent declaration mentioned in an assertion alone gives no body witness.
3. For a getter or field require a nonwrite body use of an ancestor getter or field. For a setter require a write to the corresponding side. For methods include all `B` operations, including operator uses and method references. Enter the table below only once per declaration.

| Side | Raw | Pairs | Local source in reader |
| --- | --- | --- | --- |
| `METHOD` | 7431 | 6708 | 3594 |
| `GETTER` | 2695 | 2393 | 960 |
| `SETTER` | 16 | 14 | 9 |

Mark each original declaration `direct` for a witness one edge away, `indirect` for one only farther away, `no-hit` for in-scope ancestors without such a witness and `none` for no indexed ancestor in the selected side. This marker is independent of the declaration's own body references. In the following table `B` takes precedence. The remaining columns show the markers only for declarations without `B`. The field row includes enum values. The getter and setter rows include library declarations.

| Group | Declarations | B | `direct` | `indirect` | `no-hit` | `none` |
| --- | --- | --- | --- | --- | --- | --- |
| `METHOD` | 7101 | 3142 | 2777 | 154 | 160 | 868 |
| `GETTER` | 3009 | 1797 | 451 | 11 | 38 | 712 |
| `SETTER` | 573 | 509 | 6 | 0 | 0 | 58 |
| `FIELD` | 19406 | 8858 | 25 | 2 | 0 | 10521 |
| Σ | 30089 | 14306 | 3259 | 167 | 198 | 12159 |

3,426 declarations with no `B` have an ancestor witness. The shortest path takes one edge for 3,259, two for 154 and three for 13. Of these declarations 17 are abstract methods. Counts can include a method that only calls its base. A matching name at this stage has no runtime verdict.

## Check the receiver at each site

Expand 1,039 ancestor targets and 6,417 distinct use records against candidate declarations. For the 110,963 combinations, use the following ordered screen. Only a positive [`isSubtypeOf`](https://pub.dev/documentation/analyzer/latest/dart_element_type_system/TypeSystem/isSubtypeOf.html) result qualifies a pair for `fits`. The analyzer compares the candidate owner's [`thisType`](https://pub.dev/documentation/analyzer/latest/dart_element_element/InterfaceElement/thisType.html) to the static type of the explicit receiver. A positive answer does not establish instantiation, branch, actual runtime type or even invocation of a method reference.

Use the actual receiver of a method or property, the identifier prefix, or the left or unary operand for an operator. On assignment inspect the left target including index access. Keep explicit `super` calls out of the virtual call candidates. In this check a closed type is an analyzer `InterfaceType` with recursively closed arguments. Keep other types open. A negative result rules out the tested owner type at this site. An app subclass with another interface requires a new check.

| ID | Check | METHOD | GETTER | SETTER | FIELD | Σ |
| --- | --- | --- | --- | --- | --- | --- |
| `super` | Explicit base access | 97763 | 65 | 18 | 0 | 97846 |
| `implicitOrOther` | No explicit receiver recovered by these rules | 1447 | 440 | 0 | 33 | 1920 |
| `abstractOrMixin` | Owner outside concrete nonsealed class or enum | 1884 | 102 | 0 | 1 | 1987 |
| `genericOwner` | Owner type still open | 906 | 521 | 0 | 12 | 1439 |
| `unknownReceiver` | Receiver type unavailable or open | 246 | 20 | 12 | 0 | 278 |
| `fits` | Positive subtype test | 5360 | 1504 | 18 | 46 | 6928 |
| `different` | Negative subtype test | 307 | 109 | 147 | 2 | 565 |

Count a declaration once, first with a fit, otherwise open if any unresolved pair remains. The last group has only explicit base accesses. No declaration ended with only mismatches or a mixture of base accesses and mismatches.

| Group | Σ | `fits` | Open | `super` |
| --- | --- | --- | --- | --- |
| `METHOD` | 2931 | 1927 | 970 | 34 |
| `GETTER` | 462 | 363 | 96 | 3 |
| `SETTER` | 6 | 4 | 2 | 0 |
| `FIELD` | 27 | 9 | 18 | 0 |
| Σ | 3426 | 2303 | 1086 | 37 |

## High-value checks by method

| Name | Σ | `fits` | Open | `super` |
| --- | --- | --- | --- | --- |
| `createState` | 217 | 183 | 34 | 0 |
| `build` | 183 | 169 | 14 | 0 |
| `performLayout` | 51 | 0 | 51 | 0 |
| `paint` | 91 | 35 | 56 | 0 |
| `describeSemanticsConfiguration` | 17 | 13 | 4 | 0 |
| `handleEvent` | 14 | 6 | 8 | 0 |
| `didUpdateWidget` | 17 | 13 | 4 | 0 |
| `dispose` | 57 | 44 | 12 | 1 |
| `debugFillProperties` | 373 | 358 | 15 | 0 |

These are selected names within the preceding population. The next links give a representative path and the access category at that specific ancestor site. Follow the resolved target and receiver, including the exact setter side, before probing any state change.

| Candidate | Ancestor | Reference site | Access | Result |
| --- | --- | --- | --- | --- |
| [`widgets.Text.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L722) | [`widgets.StatelessWidget.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L535) | [`widgets.StatelessElement.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5907) | `invoke` | `fits` |
| [`material.Checkbox.createState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/checkbox.dart#L409) | [`widgets.StatefulWidget.createState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L783) | [`widgets.StatefulElement.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5920) | `invoke` | `fits` |
| [`widgets.Padding.updateRenderObject`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L2343) | [`widgets.RenderObjectWidget.updateRenderObject`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1921) | [`widgets.RenderObjectElement._performRebuild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6861) | `invoke` | `fits` |
| [`dart:ui.ImageShader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5384) | [`dart:ui.Shader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4854) | [`dart:ui.ImageShader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5386) | `invoke` | `super` |
| [`cupertino.CupertinoPageRoute.title`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L328) | [`cupertino.CupertinoRouteTransitionMixin.title`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L100) | [`cupertino._NavigationBarStaticComponents._derivedTitle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/nav_bar.dart#L1979) | `read` | `genericOwner` |
| [`material.MaterialPointArcTween.end`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart#L161) | [`animation.Tween.end`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L285) | [`cupertino._CupertinoButtonState._setTween`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L360) | `write` | `different` |
| [`widgets.PageRouteBuilder.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L143) | [`widgets.ModalRoute.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L1765) | [`widgets.ModalRoute.buildModalBarrier`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2300) | `read` | `implicitOrOther` |
| [`rendering.RenderAnimatedSize.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/animated_size.dart#L244) | [`rendering.RenderObject.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2996) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `invoke` | `implicitOrOther` |
| [`material.UnderlineInputBorder.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_border.dart#L235) | [`material.InputBorder.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_border.dart#L65) | [`material._InputBorderPainter.paint`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L155) | `invoke` | `fits` |
| [`rendering.RenderCustomPaint.describeSemanticsConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L663) | [`rendering.RenderObject.describeSemanticsConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3818) | [`rendering._SemanticsConfigurationProvider.original`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L5396) | `invoke` | `fits` |
| [`painting.TextSpan.handleEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_span.dart#L271) | [`gestures.HitTestTarget.handleEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/hit_test.dart#L45) | [`gestures.GestureBinding.dispatchEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/binding.dart#L508) | `invoke` | `fits` |

The [opacity tween](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L324) is `Tween<double>`. Its [write to the endpoint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L360) cannot select the [`Tween<Offset>` implementation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart#L34) on that exact receiver. Conversely, [`ImageShader.dispose`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5386) explicitly invokes its base. A downstream check must retain these rejected pairs even when another location has a compatible receiver.
## Second pass for unqualified calls

The first pass leaves all 51 layout overrides open. [Layout](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2929) and [layout without resize](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) use a bare call. Check [`this`](https://dart.dev/language/classes) for an unqualified, noncascade method invocation bound to a nonstatic method and a known enclosing interface. Require a missing [explicit target](https://pub.dev/documentation/analyzer/latest/dart_ast_ast/MethodInvocation-class.html). Retain the same closed-type and owner checks. Other implicit accesses stay open.

Of 1,920 unresolved receiver pairs this rechecks 1,287 at 477 sites for 679 declarations. 618 pairs fit and 249 fail the owner test. 209 remain open for abstract or mixin owners, 66 for open owner types and 145 for other receiver types. No original explicit result changed.

| Group | Σ | Explicit fit | New implicit fit | Open | Mismatch present | `super` |
| --- | --- | --- | --- | --- | --- | --- |
| `createState` | 217 | 183 | 0 | 34 | 0 | 0 |
| `build` | 183 | 169 | 2 | 12 | 0 | 0 |
| `performLayout` | 51 | 0 | 46 | 5 | 0 | 0 |
| `paint` | 91 | 35 | 47 | 9 | 0 | 0 |
| `describeSemanticsConfiguration` | 17 | 13 | 0 | 4 | 0 | 0 |
| `handleEvent` | 14 | 6 | 0 | 8 | 0 | 0 |
| `didUpdateWidget` | 17 | 13 | 0 | 4 | 0 | 0 |
| `dispose` | 57 | 44 | 1 | 11 | 0 | 1 |
| `debugFillProperties` | 373 | 358 | 0 | 15 | 0 | 0 |
| All names | 3426 | 2303 | 315 | 767 | 4 | 37 |

The last two columns have neither a fit nor an unresolved site. One contains at least one type mismatch and the other only explicit base calls. The new layout fits include [`RenderAnimatedSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/animated_size.dart#L245). Keep these outstanding layout owners and the negative receiver examples available for rechecks.

| Group | Candidate | Example site | Receiver |
| --- | --- | --- | --- |
| `different` | [`cupertino.CupertinoDynamicColor.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L1090) | [`foundation.DiagnosticableTree.toStringShallow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3380) | `DiagnosticableTree` |
| `different` | [`foundation.FlutterErrorDetails.toString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/assertions.dart#L735) | [`foundation.DiagnosticableTree.toStringShallow`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3380) | `DiagnosticableTree` |
| `open` | [`rendering.RenderBox.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L2880) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
| `open` | [`rendering.RenderSliverScrollingPersistentHeader.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L385) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
| `open` | [`rendering.RenderSliverPinnedPersistentHeader.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L419) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
| `open` | [`rendering.RenderSliverFloatingPersistentHeader.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L649) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
| `different` | [`widgets.FixedExtentMetrics.copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L344) | [`widgets.ScrollPosition._isMetricsChanged`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L632) | `ScrollPosition` |
| `different` | [`widgets.PageMetrics.copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L301) | [`widgets.ScrollPosition._isMetricsChanged`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L632) | `ScrollPosition` |
| `open` | [`widgets.RenderTwoDimensionalViewport.performLayout`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L1324) | [`rendering.RenderObject._layoutWithoutResize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L2777) | `RenderObject` |
