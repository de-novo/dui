English | [简体中文](../zh-CN/flutter-sample-uses.md) | [한국어](../ko/flutter-sample-uses.md)

# Flutter input use in examples and tests

[Framework references](flutter-consumers.md) · [Cases](flutter-use-scenarios.md) · [Host evidence](flutter-host-evidence.md)

[Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock) · [Examples](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/pubspec.yaml) · [Tests](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/flutter_test_config.dart) · [Toolchain](flutter-consumers.md)

The two source checks are independent of the framework reference count. Both use the same analyzer and snapshot. They can reveal a consumer outside the library. They cannot independently verify behavior or measure product support. No examples, tests or application builds ran.

## Source control

1. Select every Dart unit under `packages/flutter/examples/api/lib` and `packages/flutter/test` at the pinned commit. Match the file bytes with the archive. Retain relative paths, the package boundary and [the referenced layer example](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/examples/layers/rendering/custom_coordinate_systems.dart#L1). Resolve against the 695 framework units, the original embedder mapping, official SDK helpers and source dependencies checked against the workspace lock. Keep generated data private.
2. Reject units with error diagnostics and report other diagnostics. Isolating tests from their package and omitting the relative example produced 2 errors and 2,481 warnings. Restoring the original source layout removed both classes without suppressions. The table is limited to the selected units. The [separate engine diagnostics](flutter-declarations.md) remain.
3. Keep the same target identity and operation rules. For outside presence use `S` on a formal and `B` on another declaration. Declaration mentions alone and assertions give no such flag. Include closures and helper code even when a test is skipped. Preserve each flag separately.

| Observation | Examples | Tests |
| --- | --- | --- |
| Dart | 581 | 998 |
| Error / warning | 0 / 0 | 0 / 0 |
| `deprecated_member_use` | 553 | 1022 |
| `todo` | 11 | 63 |
| All reference records | 57659 | 725371 |
| Matched reader references | 55216 | 695275 |
| Additional indexed references | 2407 | 29473 |
| Implicit constructors | 16 | 499 |
| Kind conflicts | 20 | 112 |
| Outside the index | 0 | 12 |
| Matched reader identities | 4706 | 19044 |
| Outside presence | 3874 | 16940 |
| Of which parameters | 1977 | 7723 |
| Of which other declarations | 1897 | 9217 |
| Created constructors including shorthand | 665 | 1595 |

The examples have 581 unqualified `runApp` sites resolving to the [framework entry](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1832). Deprecated library diagnostics split into 495 Material and 58 Cupertino references. Keep these examples with the bundled SDK. The [standalone audit](flutter-package-deltas.md) has its own package identities. Test source contains 14,081 unqualified `testWidgets` sites, 2,836 `test` sites and 77,492 `expect` sites. These are syntactic sites. A loop can register many tests and a condition can skip one.

## Where the library has no match

Restrict the comparison to `N` in the [framework census](flutter-consumers.md). Each row partitions distinct identities. Two outside sites for the same declaration still count once. A supplied formal need never reach a field.

| Group | N | Examples only | Both | Tests only | Neither |
| --- | --- | --- | --- | --- | --- |
| `alias` | 3383 | 67 | 499 | 1405 | 1412 |
| `container` | 520 | 33 | 230 | 186 | 71 |
| `style` | 18 | 0 | 0 | 9 | 9 |
| `unclassified` | 6867 | 32 | 184 | 1774 | 4877 |
| `value` | 10380 | 151 | 73 | 198 | 9958 |
| Σ | 21168 | 283 | 986 | 3572 | 16327 |

## Outside evidence by form

`E` and `T` count outside presence in examples and tests. `E+` and `T+` count the subset without an equivalent body operation or argument supply in the framework. That subset can have an assertion or another reference kind. The final pair of columns intersects with `N`.

| Group | Declarations | E | T | E+ | T+ | E ∩ N | T ∩ N |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `dart-alias` | 346 | 0 | 0 | 0 | 0 | 0 | 0 |
| `dart-class` | 2359 | 0 | 0 | 0 | 0 | 0 | 0 |
| `dart-constructor` | 2132 | 692 | 1682 | 264 | 427 | 263 | 416 |
| `dart-enum-value` | 910 | 162 | 700 | 6 | 48 | 5 | 30 |
| `dart-field` | 18496 | 528 | 2827 | 227 | 302 | 224 | 283 |
| `dart-function` | 133 | 24 | 89 | 10 | 42 | 9 | 28 |
| `dart-getter` | 2988 | 159 | 1262 | 15 | 364 | 14 | 350 |
| `dart-library-getter` | 21 | 3 | 5 | 0 | 0 | 0 | 0 |
| `dart-library-setter` | 2 | 1 | 2 | 0 | 1 | 0 | 0 |
| `dart-method` | 7101 | 306 | 2320 | 57 | 820 | 53 | 799 |
| `dart-parameter` | 12398 | 1977 | 7723 | 936 | 3471 | 699 | 2613 |
| `dart-setter` | 571 | 13 | 226 | 1 | 30 | 1 | 30 |
| `dart-variable` | 207 | 9 | 104 | 2 | 29 | 1 | 9 |
| Σ | 47664 | 3874 | 16940 | 1518 | 5534 | 1269 | 4558 |

## Outside readers of stored details

Among the [122 fields](flutter-field-review.md) reached by arguments whose field set has no body read, the examples read 5. The tests read 37. Three fields appear on both sides. Each row below gives the first example read and the first test read where available. A test that reads a value from a widget may check only construction.

| Field | Example | Test |
| --- | --- | --- |
| [`foundation.Summary.text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/annotations.dart#L117) | — | [21](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/annotations_test.dart#L21) |
| [`foundation.Category.sections`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/annotations.dart#L50) | — | [12](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/annotations_test.dart#L12) |
| [`foundation.DocumentationIcon.url`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/annotations.dart#L80) | — | [16](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/annotations_test.dart#L16) |
| [`foundation.DiagnosticsBlock.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3535) | — | [369](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/assertions_test.dart#L369) |
| [`gestures.ScaleStartDetails.kind`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/scale.dart#L144) | — | [1841](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/scale_test.dart#L1841) |
| [`gestures.TapMoveDetails.delta`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap.dart#L128) | — | [1121](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/gestures/tap_test.dart#L1121) |
| [`material.Stepper.margin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L350) | — | [1173](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1173) |
| [`material.ControlsDetails.onStepContinue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L87) | [35](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/material/stepper/stepper.controls_builder.0.dart#L35) | [320](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L320) |
| [`material.ControlsDetails.onStepCancel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L92) | [39](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/material/stepper/stepper.controls_builder.0.dart#L39) | [324](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L324) |
| [`rendering.RenderSliverPinnedPersistentHeader.showOnScreenConfiguration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L417) | — | [137](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/sliver_persistent_header_test.dart#L137) |
| [`services.AssetMetadata.main`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_manifest.dart#L163) | — | [66](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/asset_manifest_test.dart#L66) |
| [`services.RawKeyEventDataAndroid.repeatCount`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/raw_keyboard_android.dart#L151) | — | [1386](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/raw_keyboard_test.dart#L1386) |
| [`widgets.DismissUpdateDetails.direction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L241) | — | [56](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/dismissible_test.dart#L56) |
| [`widgets.DismissUpdateDetails.reached`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L244) | — | [57](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/dismissible_test.dart#L57) |
| [`widgets.DismissUpdateDetails.previousReached`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L250) | — | [58](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/dismissible_test.dart#L58) |
| [`widgets.DismissUpdateDetails.progress`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L259) | — | [59](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/dismissible_test.dart#L59) |
| [`widgets.DraggableDetails.wasAccepted`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L589) | — | [1723](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L1723) |
| [`widgets.DraggableDetails.velocity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L593) | — | [1724](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L1724) |
| [`widgets.DraggableDetails.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L597) | — | [1726](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L1726) |
| [`widgets.DragTargetDetails.data`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L606) | [80](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/drag_target/draggable.0.dart#L80) | [117](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L117) |
| [`widgets.DragTargetDetails.offset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/drag_target.dart#L610) | — | [83](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/draggable_test.dart#L83) |
| [`widgets.PageRouteBuilder.maintainState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L149) | — | [52](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/test_page_tester_test.dart#L52) |
| [`widgets.RouteBarrierDetails.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2872) | — | [2874](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/routes_test.dart#L2874) |
| [`widgets.RouteBarrierDetails.barrierLabel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2878) | — | [2876](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/routes_test.dart#L2876) |
| [`widgets.RouteBarrierDetails.barrierDismissible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2883) | — | [2875](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/routes_test.dart#L2875) |
| [`widgets.EditableTextTapUpOutsideIntent.focusNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L434) | [92](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/text_editing_intents/editable_text_tap_up_outside_intent.0.dart#L92) | — |
| [`widgets.EditableTextTapUpOutsideIntent.pointerUpEvent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text_editing_intents.dart#L437) | [85](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/text_editing_intents/editable_text_tap_up_outside_intent.0.dart#L85) | — |
| [`widgets.TwoDimensionalScrollView.clipBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L150) | — | [114](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L114) |
| [`widgets.TwoDimensionalScrollView.delegate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L83) | — | [111](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L111) |
| [`widgets.TwoDimensionalScrollView.cacheExtent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L90) | — | [112](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L112) |
| [`widgets.TwoDimensionalScrollView.cacheExtentStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L97) | — | [113](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L113) |
| [`widgets.TwoDimensionalViewport.verticalOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L181) | — | [152](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L152) |
| [`widgets.TwoDimensionalViewport.verticalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L192) | — | [153](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L153) |
| [`widgets.TwoDimensionalViewport.horizontalOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L203) | — | [150](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L150) |
| [`widgets.TwoDimensionalViewport.horizontalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L214) | — | [151](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L151) |
| [`widgets.TwoDimensionalViewport.mainAxis`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L222) | — | [154](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L154) |
| [`widgets.TwoDimensionalViewport.cacheExtent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L229) | — | [1016](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_scroll_view_test.dart#L1016) |
| [`widgets.TwoDimensionalViewport.cacheExtentStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L236) | — | [1017](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_scroll_view_test.dart#L1017) |
| [`widgets.TwoDimensionalViewport.clipBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L242) | — | [159](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L159) |

The controls example connects the two callbacks to [separate buttons](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/material/stepper/stepper.controls_builder.0.dart#L35). The [drag example](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/drag_target/draggable.0.dart#L80) reads the delivered data. The [outside-tap example](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/examples/api/lib/widgets/text_editing_intents/editable_text_tap_up_outside_intent.0.dart#L92) uses a focus node. Check delivery, resulting state and frame separately. In the [margin test](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1169) the local variable is a `Stepper`. Its field comparison at [the expectation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1173) cannot settle [content geometry](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L797).
