English | [简体中文](../zh-CN/flutter-index.md) | [한국어](../ko/flutter-index.md)

# Flutter API index reconciliation

[Find an export, read, write or inherited method by owner](flutter-access-paths.md)

Start with the [declaration snapshot](flutter-declarations.md), the [DUI baseline](https://github.com/de-novo/dui/tree/b5051446b8247014b84a1c2dc8966b543a77f2dd) and the independent [API index](https://api.flutter.dev/flutter/index.json). The index downloaded on 2026-12-28 (KST) has 92,965 entries and SHA-256 `ce831bac47dbd3719dc3691ebdb4daa7b38ca2fe72f32193718a47a4f61b3c6b`. It is mutable. Its exact build revision is unconfirmed. Use the local digest to detect drift and the pinned SDK for signatures.

## Recreate the lookup

1. Accept only `qualifiedName` roots equal to the following 14 namespaces. Keep library links. Match a complete first segment. An earlier exclusion by dotted prefix left one out-of-scope library heading among 5,080 candidates. The corrected count is 5,079.
2. Bind each root to its SDK library. Resolve its first identifier in the analyzer export namespace. For instance members use the interface including inherited members, with separate getter and setter keys. For statics, inspect only the named owner. For a [constructor](https://dart.dev/language/constructors), remove the repeated owner and resolve `new` or the named constructor. Preserve implicit and primary constructors.
3. Keep the documentation kind. For operators remove the `operator ` prefix while preserving `unary-` and `[]=`. All 13 unary negations would otherwise risk collision with subtraction. Use declaration owner, source position and arity to disambiguate. Preserve private origins when a public receiver exposes a member.
4. For a property choose the readable declaration if present, otherwise the setter. Also retain the independent write target. Link a synthesized field accessor to the field and a generic member to its base declaration. Keep the resolved type after substitution.

| Root | Index | Same non-parameter name | Parameter only | No exact name |
| --- | --- | --- | --- | --- |
| `animation` | 377 | 302 | 0 | 75 |
| `cupertino` | 2591 | 2388 | 0 | 203 |
| `dart:ui` | 1384 | 1047 | 8 | 329 |
| `foundation` | 589 | 492 | 2 | 95 |
| `gestures` | 892 | 720 | 0 | 172 |
| `material` | 14897 | 14172 | 2 | 723 |
| `painting` | 1329 | 1005 | 0 | 324 |
| `physics` | 70 | 56 | 0 | 14 |
| `rendering` | 3576 | 2316 | 26 | 1234 |
| `scheduler` | 116 | 89 | 0 | 27 |
| `semantics` | 475 | 424 | 0 | 51 |
| `services` | 2210 | 1971 | 0 | 239 |
| `widget_previews` | 46 | 39 | 0 | 7 |
| `widgets` | 7415 | 5775 | 54 | 1586 |
| Σ | 35967 | 30796 | 92 | 5079 |

14 library pages and 35,953 symbols survive. Every symbol has an analyzer owner in these namespaces. All 92 parameter-only matches resolve through a nonpublic ancestor. The index omits most inherited paths, so membership cannot decide availability.

## Where the 5,079 differences went

| Resolution | Rows |
| --- | --- |
| Explicit constructor with repeated owner | 2063 |
| Implicit constructor | 168 |
| Extension type primary constructor | 1 |
| Local operator under its symbol | 332 |
| Inherited from a public SDK owner | 1743 |
| Inherited from a private SDK owner | 270 |
| `dart:core` | 261 |
| `listen` | 5 |
| Generated enum `values` | 221 |
| Extension representation field | 1 |
| Library heading | 14 |

The [BaselineOffset](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985) pair consists of `new` and `offset`. The 168 implicit constructor links include 98 on concrete classes and 70 on abstract classes. The [language rules](https://dart.dev/language/class-modifiers) still govern direct construction, subclassing and factories.

The [workspace lock](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L673) pins `listen` 1.0.1. The 5 unmatched paths there are `addListener` and `removeListener` on [SelectionRegistrant](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L260) and [PopNavigatorRouterDelegateMixin](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1606), plus `SelectionRegistrant.value`. A sixth read, `TextEditingController.value`, already matched a same-name setter. Other external reads come from [dart:core](https://api.dart.dev/dart-core/Object-class.html).

Among 395 operator entries, 332 are local, 4 have public ancestors, 2 have private ancestors and 57 resolve to core. Keep operator inputs and return types even if a constant expression folds.

## Read and write on different owners


Of 10,504 property entries, 10,500 can be read, 878 have both accessors and 4 are write only. Among pairs, 785 are local, 80 share an inherited owner and 13 split as shown. The separate 11,875 constant entries use static getters.

| Receiver | Read | Write |
| --- | --- | --- |
| `material.MaterialPointArcTween.begin` | `Tween.begin` | `MaterialPointArcTween.begin` |
| `material.MaterialPointArcTween.end` | `Tween.end` | `MaterialPointArcTween.end` |
| `material.MaterialRectArcTween.begin` | `Tween.begin` | `MaterialRectArcTween.begin` |
| `material.MaterialRectArcTween.end` | `Tween.end` | `MaterialRectArcTween.end` |
| `material.MaterialRectCenterArcTween.begin` | `Tween.begin` | `MaterialRectCenterArcTween.begin` |
| `material.MaterialRectCenterArcTween.end` | `Tween.end` | `MaterialRectCenterArcTween.end` |
| `rendering.RenderBackdropFilter.layer` | `RenderBackdropFilter.layer` | `RenderObject.layer` |
| `rendering.RenderFollowerLayer.layer` | `RenderFollowerLayer.layer` | `RenderObject.layer` |
| `rendering.RenderShaderMask.layer` | `RenderShaderMask.layer` | `RenderObject.layer` |
| `widgets.FocusScopeNode.descendantsAreFocusable` | `FocusScopeNode.descendantsAreFocusable` | `FocusNode.descendantsAreFocusable` |
| `widgets.RestorableEnum.value` | `RestorableValue.value` | `RestorableEnum.value` |
| `widgets.RestorableEnumN.value` | `RestorableValue.value` | `RestorableEnumN.value` |
| `widgets.TextEditingController.value` | `ValueNotifier.value` | `TextEditingController.value` |

Write only

`rendering.PlatformViewRenderBox.hitTestBehavior`, `rendering.RenderTransform.transform`, `services.ServicesBinding.systemContextMenuClient`, `widgets.WidgetInspectorService.isSelectMode`

[TextEditingController](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L300) checks composing bounds in debug before forwarding. Test selection, composing, notifications and listener re-entry separately. [Tween](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L267) endpoints may be updated through a [subclass setter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart#L154). [RestorableEnum](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L615) also specializes writes. A name match to a setter gives no evidence of the current value.

## Forward check from the SDK


Use source identities for this direction. Out of 47,664 records, reserve 12,398 parameter records for [call analysis](flutter-values.md). Map index symbols to the remaining 35,266 identities. Keep both accessors of member pages and the selected top-level export of library properties. Deduplicate accessor links to a field. Generated, external and inherited names do not create new source identities.

| Records | Result |
| --- | --- |
| 33,732 | At least one index link. Compare the member identity and direction before reusing it. |
| 636 | Outside the selected exports. Includes 80 records outside the mobile scope. Retain the other 556 for provenance and recheck availability. |
| 887 | Public enum values on the owner pages. See below. |
| 2 | Enum constructors for [CheckedState](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1084) and [Tristate](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1122). Keep the finite values as inputs. |
| 5 | Constructors on [PositionedGestureDetails](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/gesture_details.dart#L19), [DragGestureRecognizer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/monodrag.dart#L81), [BaseTapAndDragGestureRecognizer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L750), [IOSSystemContextMenuItemData](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3162), [IOSSystemContextMenuItem](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/system_context_menu.dart#L244). One abstract interface and four sealed classes. No direct instance from these generative constructors. |
| 2 | Top-level writes for [debugDefaultTargetPlatformOverride](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/platform.dart#L106) and [timeDilation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L45) share their read names. Pair them by export key, including the setter suffix. |
| 2 | [WidgetsBinding.windowingOwner](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1785) read and [write](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1811) carry `@internal`. Preserve the windowing condition and restrict use. |

A second count takes the 2,268 exported SDK type owners once each, without duplicating imports. Enumerate public analyzer slots before testing applicability. Indexing one slot per owner, scope, access kind and name gives 72,631. A further 788 come from dependency or core owners and stay separate. A slot can be abstract, protected, synthetic or unavailable to application code.

| Scope | Analyzer | Indexed | Outside index |
| --- | --- | --- | --- |
| Constructors | 2505 | 2232 | 273 |
| Static | 13563 | 12676 | 887 |
| Local instance | 16518 | 16516 | 2 |
| Inherited instance | 40045 | 2464 | 37581 |
| Σ | 72631 | 33888 | 38743 |

The 273 unindexed constructor slots include the 7 explicit declarations above and 266 implicit slots on 218 enums and 48 abstract class owners. The 37,581 unindexed inherited slots consist of 23,561 methods, 13,011 reads and 1,009 writes. A class implementing or inheriting one declaration can therefore expose many more access paths than its index entries suggest.

## Enum pages and applicability

For each of the 221 indexed enum owners fetch the linked API page and read its ordered value anchors. The 888 names include 887 public values, all in source order, and one private sentinel. To compare the page capture, sort pairs of qualified name and lowercase SHA-256 of the HTML by name, encode as a compact JSON array of arrays in UTF-8 with no trailing newline and hash it. The capture digest is `9dc9845ff12f2676cf4dc88aa4aa3607a075cd76971fff5ac59a6d237c4a640f`.

[ContentSensitivity](https://api.flutter.dev/flutter/services/ContentSensitivity.html) lists `autoSensitive`, `sensitive`, `notSensitive` and `_unknown`. The [declaration](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L37) makes the last name private. Preserve its position in `values`. Check [isSupported](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L134) before platform calls. The [read](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/sensitive_content.dart#L106) throws `UnsupportedError` for this sentinel. Treat null and out-of-range channel results as separate boundary cases.

The other 23 out of 910 public-spelling values belong to 3 owners outside the selected exports. Retain [AccessibilityEvaluationType](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_accessibility_evaluations.dart#L37), [WindowDragEdge](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_linux.dart#L282) and [WindowPositionerAnchor](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_window_positioner.dart#L23) as conditional source evidence.

## Receiver regression

Join the [3,740 receiver paths](flutter-declarations.md) to the index, then compare analyzer target positions. 3,736 match through the same spelling and target, including 3,727 instance reads, 8 static reads and 1 write-only member. The remaining 4 are `color` and `valueColor` on `CircularProgressIndicator` and `LinearProgressIndicator`. Both owners inherit the same [two fields](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart#L100). Assert 4 paths and 2 source identities. Recheck the actual winning value for each selected state. No application, conversion or pixel result follows from this lookup.
