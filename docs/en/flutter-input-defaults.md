English | [简体中文](../zh-CN/flutter-input-defaults.md) | [한국어](../ko/flutter-input-defaults.md)

# Flutter omission, defaults and null

[Position lookup](flutter-input-paths.md) · [Value checks](flutter-input-probes.md) · [Assertions](flutter-checks.md) · [Omitted arguments and selected receivers](flutter-omitted-inputs.md)

[dui `756beee0e`](https://github.com/de-novo/dui/tree/756beee0ef1d747d103c7885ea95736e0f1b4133) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

First determine what the caller can supply. Then follow the actual default source, the constructor or override that receives it, the branch that reads the input and any environment lookup. A parameter default alone cannot establish a rendered winner.

## Call boundary

| Case | Positions | Constructors | Accept null | What to compare |
| --- | --- | --- | --- | --- |
| `required` | 10701 | 2479 | 1133 | Reject omission. Exercise an explicit null only where the declared type admits it. |
| `local` | 3130 | 2647 | 117 | Use the local constant. Contrast an equal explicit value and a different valid value. |
| `super-default` | 499 | 499 | 15 | Follow the supplying ancestor, then try a local override at the call site. |
| `super-null` | 1560 | 1560 | 1560 | Follow the parent parameter with no expression. Compare the downstream null branch. |
| `target-default` | 47 | 47 | 1 | Follow the redirect target and its effective constant after type substitution. |
| `target-null` | 95 | 95 | 92 | The recipient gets null by omission. Recheck the public type before passing null. |
| `implicit` | 8035 | 5641 | 8035 | Optional without a supplying expression here. Trace how the body treats null. |
| `no-body` | 127 | 0 | 98 | No expression in an abstract or external method. Identify the actual implementation before naming a default. |

`required` and `literalNull` are independent. The strict [Dart null check](https://dart.dev/null-safety/understanding-null-safety) agrees with the subtype test at this declaration for every row. `yes` covers 11,051 positions including 1,133 required inputs. `no` covers 13,069. Two further results also reject a bare null at the declaration.

- `generic` covers 73 inputs. Substitute the actual type arguments and repeat the check. A potentially nullable type parameter cannot guarantee that every instantiation accepts null.
- `representation` covers [`BaselineOffset.minOf`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L1008), `sdk29855.1`. The [extension type](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985) wraps `double?`. Pass `BaselineOffset.noBaseline` to test an absent baseline. A bare null fails this signature.

## Trace an omitted input

`defaultSource` resolves the expression provider. `defaultID` joins the [constant table](../evidence/flutter/3.50.4/default-values.tsv). `value` repeats the compact display. For 206 redirected inputs, `redirect`, `targetType` and `targetNull` identify the recipient by named label or positional order with generic substitution. Of these, 64 inputs are required. Caller and target null checks differ for exactly 3 inputs.

| Call and key | Decision and control |
| --- | --- |
| [`AlertDialog.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L508) · `sdk11277.23` | Omit `insetPadding` or pass an `EdgeInsets`. Only the [target](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L983) admits `EdgeInsets?`. Do not substitute explicit null for omission. |
| [`SearchAnchor.bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L210) · `sdk25162.35` · `sdk25162.36` | Repeat independently for `searchController` and `textCapitalization`. Only the [target](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1259) accepts null for each. |
| [`Key.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart#L44) · `sdk06509.1` | `ValueKey<String>` fixes the target input to `String`. Replacing it with an unconstrained type parameter would lose this restriction. |
| [`CupertinoDialogRoute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L1475) · `sdk05116.3` | [Inherited](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2597) `barrierDismissible` is `true`. Compare explicit `false`. Verify barrier interaction separately. |
| [`TextField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L291) · `sdk26699.38` | `cursorWidth` uses `dv121`, a local `2.0`. Compare explicit `2.0` under the same scale and focus before varying the width. |
| [`LongPressGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/long_press.dart#L283) · `sdk07381.2` | `postAcceptSlopTolerance` has the sole explicit null constant `dv168`. Keep the source expression even when the omitted value and explicit null agree. |
| [`DiagnosticsSerializationDelegate.copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3649) · `sdk06504.1` | Optional `subtreeDepth` rejects null. The abstract signature supplies no expression. Do not borrow the [constructor](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3655) value. |

## Interpreting constants

The analyzer recovered known constant values for 3,676 positions at 3,145 distinct supplying sites. Each type was assignable at the receiving declaration. This checks neither dependent assertions nor runtime consumption. 476 records group constant summaries with their origins. The grouping is specific to this pin.

- Read `id`, `kind`, `type` and `typeSource` together. The prefix `v:` marks display data. Brackets list positional values then named values as `key=value`. Strings use JSON quoting. `construction` gives a structured summary for certain named references. These summaries omit object internals.
- `reference` names the immediate symbol when known. `origins` retains referenced symbols including nested ones. Compare `dv019` with `dv310`. Both display the same color, only the first records a nested constant. Compare `dv325` and `dv344`. Their private scaler types have different declaration sites.
- For all 706 enum defaults, `enumTarget` joins the [variant ID](../evidence/flutter/3.50.4/variants.tsv). 140 summaries select 139 items. Two [named defaults](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L1278) lead to `parentScope` and `stop` for ordinary and directional route traversal respectively.
- `uses` counts positions, `sourceCount` counts providers within the group and `sample` locates one provider. Verify a specific input with its own source. Treat any further fallback, theme, interaction and drawing result as `unverified` until independently observed.
