English | [简体中文](../zh-CN/flutter-implementation-cases.md) | [한국어](../ko/flutter-implementation-cases.md)

# Flutter receiver and invocation cases

[Find a body](flutter-implementations.md) · [Table guide](flutter-implementation-fields.md) · [Parameter changes](flutter-implementation-types.md) · [Missing reads](flutter-implementation-unread.md) · [External overrides](flutter-implementation-samples.md) · [Body checks](flutter-implementation-effects.md) · [Receiver cases](flutter-implementation-cases.md) · [Transfers](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

All cases below are proposed checks. Keep an independent [official host observation](flutter-host-evidence.md), the mapped model facts and the rendered result separate. Record selected SDK revision, assertion mode, target platform, receiver identity, entry method, parameter ordinal, event order and any thrown error. Pin the parent geometry, text scaler, locale, theme and clock. Change one input at a time.

## Stored field and callable getter

Filter [`storage.tsv`](../evidence/flutter/3.50.4/implementations/storage.tsv) by `input` and `relation`. The first two rows below share storage `sdk41703` and an [abstract getter read](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/layout_builder.dart#L232) at `u605:232C67`. Comparing only those identifiers would put a sliver argument into a box callback.

| Input | Receiver and route | Control and observation |
| --- | --- | --- |
| `sdk41709.2` | [`LayoutBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/layout_builder.dart#L381) · `ir079239` · `im32910` → `im32908` | Hold the key, constrain width to `320` then `480`. Inspect `BoxConstraints` at invocation, the selected subtree and child size after layout. Reject `ir093937` for this receiver. |
| `sdk45885.2` | [`SliverLayoutBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_layout_builder.dart#L29) · `ir093937` · `im37070` → `im37068` | Hold cross-axis width and change scroll offset. Log `SliverConstraints`, remaining paint extent and returned sliver geometry. Reject `ir079239`. |
| `sdk43220.2` | [`PreferredSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L3048) · `ir086153` · `im02291` → `im34859` | Keep the child unchanged. Change preferred height, then top padding and `Scaffold.primary` separately. Record the reported size, parent maximum and actual child rectangle. |

## Nullable clamp, required runtime value

Follow `sdk33083.4` to `ir088849` on `ScrollPositionWithSingleContext`. Compare `im05971` with `im05893` in `ic07087`. Both `clamp` slots accept null at the type level. [The selected body](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L962) checks it before forwarding the adjusted target to [the base method](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport_offset.dart#L229). Prepare a valid attached position with established extents `0` and `100`, start at `50` and request `150`.

| Input | Source expectation | Independent check |
| --- | --- | --- |
| Omitted or `true` | The selected implementation defaults to true and forwards `100`. | Try the lower boundary and both exact limits as well. |
| `false` | Forwards `150` unchanged. | Record the requested offset and the value after any physics correction independently. |
| `null` | Assertion failure when active. Otherwise the null assertion is reached before forwarding. | Confirm that no valid request reached the next method in that attempt. |
| `duration` | Null and zero select a jump. A positive duration selects animation and a missing curve falls back to `Curves.ease`. | Hold the target fixed and record start, intermediate, completion and settled offsets. |

## Pointer event and missing-member controls

For the [two hit test receivers](flutter-implementations.md) keep the pointer location fixed and record the actual hit path from the host. Compare the [box method](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L3161) with the [sliver method](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1887) and [base declaration](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3977). An empty method does not cancel other entries in the path. Reject a mismatched entry when comparing traces. Record consumption and redraw independently.

| Receiver | Abstract results | Members to distinguish |
| --- | --- | --- |
| [`_WidgetInputBorderMapper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material_state.dart#L498) | 7 | `copyWith` · `paint` · `isOutline` · `scale` · `getOuterPath` · `getInnerPath` · `dimensions` |
| [`_WidgetOutlinedBorderMapper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L708) | 5 | `copyWith` · `scale` · `getOuterPath` · `getInnerPath` · `paint` |
| [`_WidgetMouseCursorMapper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L476) | 1 | `debugDescription` |
| [`_MulticastCanvas`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L107) | 6 | `restoreToCount` · `getTransform` · `clipRSuperellipse` · `getLocalClipBounds` · `getDestinationClipBounds` · `drawRSuperellipse` |

For the first three receivers, resolve the state property first and inspect the returned object or null. A direct missing-member invocation reaches a [throwing fallback](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L1042). The inspector canvas instead [delegates to its superclass](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_inspector.dart#L331). Require a call trace and actual result before reporting any of these paths as a successful operation. All such outcomes remain `unverified`.
