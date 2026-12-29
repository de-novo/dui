English | [简体中文](../zh-CN/flutter-use-gaps.md) | [한국어](../ko/flutter-use-gaps.md)

# Flutter inputs that still need an effect check

[Later decisions for every ID](flutter-decisions.md) retain these original groupings as a baseline.

[Check each remaining declaration](flutter-effect-checks.md) · [Additional callers](flutter-extra-callers.md) · [Getter and setter evidence](flutter-accessors.md)

[Roles](flutter-roles.md) · [Reference rules](flutter-consumers.md) · [Overrides](flutter-dispatch.md) · [Official samples](flutter-sample-uses.md) · [Field review](flutter-field-review.md) · [Proposed checks](flutter-use-scenarios.md)

Keep the input classification at [dui eb08fe8ef](https://github.com/de-novo/dui/tree/eb08fe8ef0aa5f0e572075dff79a73ed46b2039c) unchanged. Use this evidence to decide which question to ask next. Even a positive type match can be unreachable or operate on a different instance. An absent match can be consumed by application code, an implicit operation, a plugin or a native callback.

## The 20,698 unclassified entries

Apply the first matching row. `B` means a matched body operation on the input, including a read, invocation or write. Use the [secondary name filter](flutter-field-uses.md) only to distinguish the next inspection. Keep the original source ID, reason and all other evidence on every row.

| ID | Declarations | Check |
| --- | --- | --- |
| `argument` | 4635 | Constructor formal. Expand the parameter before judging its use. |
| `read` | 9558 | A nonwrite body use outside the secondary filter. Inspect the actual condition, part and value. |
| `support` | 613 | Nonwrite uses confined to copy, comparison or diagnostic groups. Check returned values and invalidation. |
| `write` | 417 | Only writes in the body group. Inspect the setter, early exits and downstream reads. |
| `base` | 3424 | Ancestor contract has a body witness. Apply the receiver screen, including rejected pairs. |
| `outside` | 856 | Only the outside presence check supplies a body witness. Identify the actual app or test and assertion. |
| `guard` | 93 | An assertion reference remains. Check debug and release behavior separately. |
| `none` | 1102 | No preceding class. Apply the remaining review below. |

| First question | Σ | `argument` | `read` | `support` | `write` | `base` | `outside` | `guard` | `none` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `appearance` | 1252 | 607 | 634 | 1 | 7 | 0 | 1 | 0 | 2 |
| `asset` | 20 | 14 | 3 | 0 | 2 | 0 | 0 | 0 | 1 |
| `build` | 341 | 0 | 65 | 0 | 0 | 265 | 7 | 0 | 4 |
| `builder` | 148 | 36 | 107 | 0 | 0 | 1 | 0 | 3 | 1 |
| `callback` | 913 | 236 | 623 | 4 | 21 | 2 | 8 | 1 | 18 |
| `composition` | 1522 | 1075 | 443 | 0 | 3 | 0 | 0 | 0 | 1 |
| `compute` | 4102 | 0 | 1666 | 182 | 0 | 1444 | 362 | 31 | 417 |
| `dependencies` | 29 | 4 | 23 | 0 | 2 | 0 | 0 | 0 | 0 |
| `effect` | 2769 | 0 | 1227 | 52 | 1 | 1222 | 95 | 11 | 161 |
| `environment` | 287 | 98 | 150 | 8 | 27 | 0 | 1 | 0 | 3 |
| `events` | 107 | 29 | 70 | 0 | 2 | 0 | 4 | 0 | 2 |
| `gate` | 652 | 210 | 374 | 5 | 36 | 8 | 6 | 3 | 10 |
| `geometry` | 685 | 349 | 280 | 3 | 37 | 2 | 6 | 0 | 8 |
| `geometry2` | 26 | 8 | 10 | 0 | 7 | 0 | 0 | 0 | 1 |
| `host` | 61 | 46 | 13 | 0 | 2 | 0 | 0 | 0 | 0 |
| `infrastructure` | 350 | 142 | 114 | 41 | 5 | 6 | 23 | 14 | 5 |
| `input` | 1227 | 515 | 597 | 64 | 18 | 1 | 18 | 3 | 11 |
| `modeldata` | 62 | 21 | 37 | 0 | 4 | 0 | 0 | 0 | 0 |
| `opaque` | 78 | 27 | 43 | 1 | 6 | 0 | 0 | 0 | 1 |
| `paint` | 95 | 34 | 41 | 0 | 15 | 0 | 5 | 0 | 0 |
| `payload` | 1182 | 478 | 598 | 16 | 68 | 3 | 11 | 0 | 8 |
| `read` | 2983 | 0 | 1556 | 226 | 0 | 462 | 293 | 23 | 423 |
| `resource` | 76 | 11 | 54 | 3 | 3 | 0 | 5 | 0 | 0 |
| `route` | 59 | 19 | 40 | 0 | 0 | 0 | 0 | 0 | 0 |
| `runtime` | 13 | 5 | 7 | 1 | 0 | 0 | 0 | 0 | 0 |
| `scope` | 56 | 0 | 31 | 0 | 6 | 0 | 0 | 0 | 19 |
| `scroll` | 78 | 32 | 32 | 0 | 7 | 0 | 6 | 0 | 1 |
| `semantics` | 624 | 242 | 256 | 3 | 117 | 0 | 3 | 0 | 3 |
| `state` | 188 | 47 | 138 | 0 | 3 | 0 | 0 | 0 | 0 |
| `stateValue` | 90 | 26 | 64 | 0 | 0 | 0 | 0 | 0 | 0 |
| `temporal` | 16 | 7 | 9 | 0 | 0 | 0 | 0 | 0 | 0 |
| `themes` | 18 | 13 | 5 | 0 | 0 | 0 | 0 | 0 | 0 |
| `time` | 589 | 304 | 248 | 3 | 18 | 8 | 2 | 4 | 2 |
| Σ | 20698 | 4635 | 9558 | 613 | 417 | 3424 | 856 | 93 | 1102 |

## Remaining inspection

In `none`, 1,092 have no matched reference, 7 have declaration context and 3 only structural body references as their highest group. Apply the following ordered checks. They identify the reason to hold a decision. Check mobile applicability independently.

| ID | Declarations | Check | Example |
| --- | --- | --- | --- |
| `scope` | 19 | Scope marker only. Preserve the digest. | — |
| `noExport` | 111 | No export in the reviewed namespace. Confirm the actual import arm. | [`foundation.BitField.[]`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L28) |
| `deprecated` | 35 | Declared deprecated. Inspect the version and replacement independently. | [`dart:ui.ChannelBuffers.drain`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/channel_buffers.dart#L411) |
| `object` | 349 | `toString`, `hashCode` or `==`. Inspect implicit calls and operations through core types. | [`dart:ui.OffsetBase.==`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L78) |
| `external` | 0 | External member. Check a native entry and the actual platform. | — |
| `abstract` | 100 | Abstract member. Locate the concrete implementation or test double. | [`dart:ui.Path.fillType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2918) |
| `debug` | 29 | Name begins with `debug` or `_debug`. Inspect mode and assertions. | [`dart:ui.ImmutableBuffer.debugDisposed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8932) |
| `getter` | 201 | Getter. Follow the stored data and alternate reads. | [`dart:ui.OffsetBase.isInfinite`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L20) |
| `setter` | 21 | Setter. Look for app writes and backing changes. | [`dart:ui.Paint.strokeMiterLimit`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1567) |
| `field` | 42 | Field. Test pending callbacks, payloads and alternate consumers. | [`dart:ui.Tangent.position`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L3574) |
| `top_level_variable` | 2 | Library value. Inspect selection and access through app code. | [`cupertino.cupertinoDesktopTextSelectionControls`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/desktop_text_selection.dart#L97) |
| `call` | 193 | Remaining function or method. Verify operands, implicit dispatch and app calls. | [`dart:ui.OffsetBase.<`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L39) |

An input can satisfy several predicates. For example all 19 external declarations here already have a scope disposition, leaving zero in the later external row. Of 128 abstract members before priority, 100 first match the abstract row. The general object group contains 175 string conversions, 114 hashes and 60 comparisons. Those counts describe the selected rows only.

## Find the remaining evidence

| Library | `guard` | `none` | Methods | Getters | Setters | Other |
| --- | --- | --- | --- | --- | --- | --- |
| `animation` | 1 | 24 | 23 | 1 | 0 | 0 |
| `cupertino` | 0 | 13 | 1 | 6 | 0 | 6 |
| `dart:ui` | 7 | 228 | 116 | 88 | 17 | 7 |
| `foundation` | 3 | 54 | 38 | 12 | 0 | 4 |
| `gestures` | 4 | 22 | 14 | 1 | 0 | 7 |
| `material` | 4 | 154 | 39 | 103 | 0 | 12 |
| `painting` | 10 | 77 | 48 | 28 | 0 | 1 |
| `physics` | 0 | 1 | 1 | 0 | 0 | 0 |
| `rendering` | 38 | 100 | 55 | 37 | 4 | 4 |
| `scheduler` | 4 | 4 | 4 | 0 | 0 | 0 |
| `semantics` | 0 | 54 | 6 | 47 | 1 | 0 |
| `services` | 0 | 83 | 38 | 41 | 0 | 4 |
| `web` | 0 | 19 | 6 | 11 | 2 | 0 |
| `widget_previews` | 0 | 9 | 4 | 0 | 0 | 5 |
| `widgets` | 22 | 260 | 179 | 59 | 2 | 20 |
| Σ | 93 | 1102 | 572 | 434 | 26 | 70 |

The last four columns split `none` only. Its 70 other items are 52 fields, 16 functions and 2 library variables. The 93 `guard` items have 36 methods, 23 getters, 20 library variables, 8 fields and 6 functions. Record the assertion mode even if the same name appears in another owner.

The earlier `base` group precedes the receiver check. Of its 3,424 members, 2,303 have an explicit type fit, 315 an additional implicit fit, 765 remain open, 4 have mismatches with no fit or open site, and 37 show only `super`. [All 3,426 candidates](flutter-dispatch.md) also include 2 style declarations. None is verified solely from that result.

## Similar names, separate decisions

| Path | Question |
| --- | --- |
| [`SemanticsConfiguration.isButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L6628) | Check read and write separately. The [render path](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L4979) can invoke the setter, which updates the flag collection. The [node update](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L3847) copies flags. A missing getter reference cannot rule out a button flag. Verify the resulting node, action and native announcement separately. |
| [`ButtonStyleButton.enabled`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L242) | A missing press callback still permits a long press. Trace both nullable callbacks before testing the [disabled state](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L358), [focus](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L562) and [semantics](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L594). |
| [`Path.fillType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2921) | Keep an abstract read or write distinct from backend storage and a fill drawn on a contour. Check a self-intersection and the exact fill rule in the [paint path](flutter-paint.md). |

## The 8,109 aliases

The 346 type aliases have 52 body type matches, 275 declaration matches as first group and 19 without a matched reference. Resolve the aliased type at the call site. The 7,763 field formals are [accounted for separately](flutter-field-uses.md). Of these, 7,495 reach a field with an ordinary read directly and 5 only with expansion, 129 reach only fields with grouped reads or no reads and have at least one grouped read, and 134 have no reached field read. A field formal can still affect state, layout, appearance, gestures or semantics.
## Style candidates and conversion paths

Cross the [matrix check](flutter-style-gaps.md) with the consumer groups. `scope` is outside the reviewed export set. For the 23 public candidates marked `missing` keep the missing path regardless of the consumer. Across all rows 100 write-only witnesses are setters. Their bodies can change storage, geometry or paint before any getter is read. Check the receiver and invalidation explicitly.

| Group | Σ | `read` | `support` | `write` | `none` |
| --- | --- | --- | --- | --- | --- |
| `bundle` | 50 | 47 | 0 | 3 | 0 |
| `linked` | 1451 | 1363 | 2 | 76 | 10 |
| `missing` | 23 | 22 | 0 | 1 | 0 |
| `noWrites` | 38 | 28 | 0 | 7 | 3 |
| `scope` | 6 | 2 | 0 | 2 | 2 |
| `unconverted` | 104 | 89 | 1 | 11 | 3 |
| Σ | 1672 | 1551 | 3 | 100 | 18 |

Of the 23 public candidates missing a conversion path, 22 have a read and 1 has only writes. None of those 23 belongs to the group of 18 without a body reference.

For the 18 without a body reference, no example matches. There are 2 with ancestor uses, 6 with test reads and 3 with test writes. The other 7 still need a concrete consumer. Also inspect 3 with only grouped reads. The last column links a test body reference. Verify the input and target separately for the same name on widget, render object and painter.

| Input | Kind | Matrix | Group | Sources | Test |
| --- | --- | --- | --- | --- | --- |
| [`dart:ui.Paint.imageFilter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1693) | `SETTER` | `linked` | `none` | — | — |
| [`cupertino.CupertinoCheckbox.inactiveColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/checkbox.dart#L240) | `FIELD` | `linked` | `none` | — | — |
| [`cupertino.CupertinoModalPopupRoute.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L1184) | `FIELD` | `linked` | `base` | [2300](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2300) | — |
| [`cupertino.CupertinoTextFormFieldRow.padding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L267) | `FIELD` | `linked` | `none` | — | — |
| [`material.NavigationRailDestination.indicatorColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L1145) | `FIELD` | `linked` | `none` | — | — |
| [`material.NavigationRailDestination.indicatorShape`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_rail.dart#L1148) | `FIELD` | `linked` | `none` | — | — |
| [`material.Stepper.margin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/stepper.dart#L350) | `FIELD` | `linked` | `testRead` | — | [1173](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/stepper_test.dart#L1173) |
| [`widgets.RawWebImage.fit`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_web_image_io.dart#L38) | `FIELD` | `scope` | `none` | — | — |
| [`widgets.RawWebImage.alignment`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_web_image_io.dart#L41) | `FIELD` | `scope` | `none` | — | — |
| [`widgets.PageRouteBuilder.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L143) | `FIELD` | `linked` | `base` | [2300](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2300) | — |
| [`widgets.RouteBarrierDetails.barrierColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2872) | `FIELD` | `unconverted` | `testRead` | — | [2874](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/routes_test.dart#L2874) |
| [`widgets.TwoDimensionalScrollView.clipBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_scroll_view.dart#L150) | `FIELD` | `noWrites` | `testRead` | — | [114](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L114) |
| [`widgets.TwoDimensionalViewport.verticalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L192) | `FIELD` | `linked` | `testRead` | — | [153](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L153) |
| [`widgets.TwoDimensionalViewport.horizontalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L214) | `FIELD` | `unconverted` | `testRead` | — | [151](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L151) |
| [`widgets.TwoDimensionalViewport.clipBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L242) | `FIELD` | `noWrites` | `testRead` | — | [159](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L159) |
| [`widgets.RenderTwoDimensionalViewport.horizontalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L614) | `SETTER` | `unconverted` | `testWrite` | — | [171](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L171) |
| [`widgets.RenderTwoDimensionalViewport.verticalAxisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L654) | `SETTER` | `linked` | `testWrite` | — | [173](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L173) |
| [`widgets.RenderTwoDimensionalViewport.clipBehavior`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/two_dimensional_viewport.dart#L775) | `SETTER` | `noWrites` | `testWrite` | — | [178](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/widgets/two_dimensional_utils.dart#L178) |
| [`material.ThemeData.dialogBackgroundColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1472) | `FIELD` | `linked` | `support` | [1721](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1721) | [252](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/theme_data_test.dart#L252) |
| [`material.ThemeData.indicatorColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1479) | `FIELD` | `linked` | `support` | [1722](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1722) | [1224](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/tab_bar_theme_test.dart#L1224) |
| [`widgets.FixedScrollMetrics.axisDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_metrics.dart#L213) | `FIELD` | `unconverted` | `support` | [1606](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1606) | — |
