English | [简体中文](../zh-CN/flutter-declarations.md) | [한국어](../ko/flutter-declarations.md)

# Flutter declarations and their owners

Follow the 905 paths by [fixture evidence](flutter-fixtures.md). Start with [474 paths with a label or input](flutter-fixture-cases.md) or [431 paths for SDK follow-up](flutter-fixture-followup.md).

[Index reconciliation](flutter-index.md) traces API pages, inherited reads, writes and generated names.

The [value review](flutter-values.md) follows redirecting factories and separates declarations without bodies. Of 8,304 other optional arguments, 142 redirect and 127 require an implementation lookup.

At [e5bb9ca82](https://github.com/de-novo/dui/tree/e5bb9ca8248160234433312a6c603f4bb4cad820), all 3,740 Flutter paths in the [matrix](../../rules/support-matrix.v1.json) have a source target. They lead to 3,678 distinct targets on 797 receiver types. A path can name a setter, an inherited read or a static member. Use the receiver to identify what the app wrote and the resolved member to identify what it reads. Keep both.

## Repeat the comparison

Use the [audit snapshot](flutter-audit.md), Flutter 3.50.4, Dart 3.14.4 and analyzer 14.8.0. Resolve the 695 framework files and 19 `dart:ui` files with the [workspace dependencies](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock) and the shipped `sky_engine` embedding map. Join by file and declaration start, including annotations. Read each public entry library's `exportNamespace` and the receiver's `interfaceMembers`. Resolve implicit accessors to their fields. Keep setter, getter and explicit constructor identities distinct.

| Check | Result | Interpretation |
|---|---|---|
| Source join | 35,266 + 12,398 = 47,664 | Declarations plus parameter records. No unmatched identities. |
| 13 libraries + `dart:ui` | 6,572 → 2,974 | Export entries → distinct targets. 2,945 in scope, 29 from dependencies and SDK libraries. |
| Exported name or owner | 46,852 / 47,664 | 812 outside these namespaces. 91 of 2,359 type records and 62 of 2,132 constructors fall outside. |
| Access restrictions | 696 | Among exported declarations, 595 protected only, 72 visible for testing only, 29 both. Check the calling library. |
| Setter arguments | 571 | Member setters store the type on the setter record, outside the 23,623 callable argument count. 554 have exported owners. |

The 695 files matched the [framework revision](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/pubspec.yaml) byte for byte. They produced 0 errors and 247 warnings. The shipped `dart:nativewrappers` mapping to `_empty.dart` left 237 errors in `dart:ui`. A separate in-memory comparison using the same Dart SDK's `nativewrappers.dart` had 0 errors. Export, member and argument records were byte-identical, but 29 ancestry lists and 36 super constructor targets changed. Retain the original diagnostics. Native connections and device behavior remain unconfirmed.

## Read and write paths

Choose an instance read first, then a write if no read exists, then the static declaration. Of 3,731 instance reads, 308 also have a public setter. Keep both when following assignments.

| Access | Paths | Evidence |
|---|---|---|
| Local read | 3,645 | 2,998 fields + 647 getters |
| Inherited read | 85 | 35 fields + 50 getters |
| Extension type | 1 | `rendering.BaselineOffset.offset` |
| Write only | 1 | `rendering.RenderTransform.transform` |
| Static | 8 | 6 fields + 2 getters |

The earlier 80 indirect names resolve to 79 inherited reads and 1 extension representation. Another 6 names had local setters but inherited reads. Trace `begin` and `end` of [the 3 arc tweens](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart) back to `Tween`. For `painting.NetworkImage.scale`, the exported interface and the 2 internal implementations share a path. Only the interface belongs to the public comparison.

## What callers can supply

Dart [3.12 and later](https://dart.dev/language/constructors) expose a public label for a named private initializing formal. Of the 570 underscored spellings, 539 change at the call site and 31 are positional. Compare by named label or positional index within a constructor. For the historical path audit only, use the analyzer name for both. Never remove underscores from arbitrary identifiers.

| Path result | Source spelling | Analyzer name | Same field confirmed |
|---|---|---|---|
| Destination | 3,016 | 3,122 | 2,721 |
| `unconverted` | 886 | 1,052 | 701 |
| `bundles` | 308 | 311 | 212 |
| `noWrites` | 58 | 67 | 55 |
| No receiver path | 8,700 | 8,416 | 6,013 |

The last column requires an exported owner and a receiver member resolving to the field at the end of the `this` or `super` chain. A private backing field and a public computed getter can differ. For example, follow [`ColorScheme.primaryContainer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart) from the public label through private storage and the getter's fallback. Of 4,552 name matches, 863 lack this identity proof, including 2 internal `NetworkImage` parameters.

| Library | Arguments | Destination | `unconverted` | `bundles` + `noWrites` | Absent | Of absent, owner outside exports |
| --- | --- | --- | --- | --- | --- | --- |
| animation | 92 | 0 | 5 | 0 | 87 | 0 |
| cupertino | 1014 | 273 | 60 | 17 | 664 | 0 |
| dart:ui | 393 | 2 | 93 | 0 | 298 | 0 |
| foundation | 239 | 0 | 7 | 0 | 232 | 6 |
| gestures | 485 | 0 | 12 | 0 | 473 | 0 |
| material | 5205 | 1997 | 482 | 282 | 2444 | 0 |
| painting | 416 | 70 | 118 | 5 | 223 | 8 |
| physics | 46 | 0 | 0 | 0 | 46 | 0 |
| rendering | 683 | 171 | 81 | 12 | 419 | 0 |
| scheduler | 3 | 0 | 0 | 0 | 3 | 0 |
| semantics | 145 | 0 | 0 | 0 | 145 | 0 |
| services | 258 | 11 | 17 | 0 | 230 | 0 |
| widget_previews | 14 | 0 | 0 | 0 | 14 | 0 |
| widgets | 3975 | 598 | 177 | 62 | 3138 | 192 |
| Σ | 12968 | 3122 | 1052 | 378 | 8416 | 206 |

The 8,416 occurrences give 7,066 receiver spellings. They include 4,389 direct field formals, 2,436 super formals and 1,591 other arguments. Independently, 1,128 have function types, 547 enum types and 6,741 other types. Check callbacks for builders and actions before inferring a visual value.

Of the 2,436 super formals, 283 end on a registered field. The declaring owner gives 126 destinations, 126 reasons, 15 bundles and 16 `noWrites`. The receiver also reads that field in 282 cases. Inspect the override for `DiagnosticableTreeNode.style` separately. Keep the other 8,133 occurrences without a confirmed registration by these two tests. Initializers, factories, callbacks and indirect reads still need their own evidence.

## Omitted arguments

Start with `isRequired`. For optional arguments prefer the local default clause, then follow `superConstructorParameter` to the first specified default. Record null separately from an absent expression and from the effective value after construction.

| Category | Callable arguments | Constructors | Of those without receiver path |
|---|---|---|---|
| Required | 10,130 | 2,479 | 1,981 |
| Local expression | 3,130 | 2,647 | 1,609 |
| Inherited expression | 499 | 499 | 490 |
| Forwarded, implicit null | 1,560 | 1,560 | 1,530 |
| Other optional, no local expression | 8,304 | 5,783 | 2,806 |

All 3,130 local and 499 inherited expressions returned analyzer constant objects. Only 1 local expression explicitly supplied null, `LongPressGestureRecognizer.postAcceptSlopTolerance`. Of the local expressions, 95 occur on super formals. [`ListView.reverse`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart) inherits false. `TextField.decoration` defaults to an object. Neither a constant's type nor its source spelling determines the themed result.

## What the 905 reasons leave open

Intersect the [registry](../../rules/input/native-inputs/flutter.v1.json) with `separateRules` and the exact `proves` labels in the 316 [surroundings cases](../../fixtures/native-surroundings/flutter.json). The two evidence columns overlap. They measure registration and fixture references only.

| Reason | Paths | `separateRules` | `proves` | Next evidence |
| --- | --- | --- | --- | --- |
| `surroundings` | 291 | 216 | 291 | Resolve `SafeArea.top` using view padding and descendant context. |
| `not-visual` | 275 | 0 | 0 | Keep `Text.data` as content and `RenderBox.size` as observed layout. |
| `element` | 131 | 0 | 0 | Vary `Switch.materialTapTargetSize` and measure hit and paint separately. |
| `component` | 120 | 0 | 0 | Join `Gradient.colors` with stops, direction and the enclosing paint. |
| `context` | 87 | 2 | 7 | `ShaderMask.shaderCallback` needs the actual bounds and returned shader. |
| `resource` | 1 | 0 | 0 | Record `RenderImage.image` identity, decode, frame and failure separately. |

The 218 separate rules use 63 distinct rule settings. All appear among 298 matching fixture labels. Of 687 paths outside those rules, 80 still appear in that fixture and 607 do not. These 218 paths and the 218 bundles are disjoint. Check other content, drawing and control routes per case. No fixture ran here.

## Apply the results to scenarios

- [C08](flutter-scenarios.md) · [`Switch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart) requires both `value` and nullable `onChanged`. Neither has a style path. A null callback disables interaction. A non-null callback only proposes a value. Wait for the parent to commit.
- C13 · [`TextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart) has a direct `cursorWidth` link. Track selection and composing ranges on the controller, resolve `enabled` separately and compare a focused editable caret.
- C20 · [`LinearProgressIndicator`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart) inherits `valueColor`. `trackGap` has an element reason. `value` and `semanticsValue` have no receiver paths. Compare null and 0 independently at a fixed clock.

Keep `completeStyleCount` null. This audit establishes source identity and default expressions. A converted value, a visible result and a verified transition each need independent evidence.
