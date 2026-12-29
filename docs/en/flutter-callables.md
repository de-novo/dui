English | [简体中文](../zh-CN/flutter-callables.md) | [한국어](../ko/flutter-callables.md)

# Flutter callable parameters and outcomes

[Signature lookup](flutter-signatures.md) · [Outcome cases](flutter-callback-scenarios.md) · [Argument flow](flutter-values.md) · [Constructor checks](flutter-checks.md) · [Transitions](flutter-transitions.md)

Use the [declaration baseline](flutter-declarations.md) with Flutter 3.50.4, Dart 3.14.4 and analyzer 14.8.0. For each resolved parameter of the 23,623 listed positions, match its element and declaration, then descend into function arguments, return types, record fields and type arguments. Preserve element identity, alias identity, generic binding, nullability and namedness. There were no invalid or depth-truncated types in this traversal. The SDK resolution caveats still apply.

## Direct parameter types

| Analyzer category | Constructors | Other listed positions | Total |
| --- | --- | --- | --- |
| `class` | 10551 | 9468 | 20019 |
| `enum` | 1192 | 636 | 1828 |
| `callback` | 1149 | 384 | 1533 |
| `generic` | 68 | 151 | 219 |
| `dynamic` | 7 | 15 | 22 |
| `record` | 1 | 0 | 1 |
| `void` | 0 | 1 | 1 |
| Σ | 12,968 | 10,655 | 23,623 |

The two library setters contribute two positions here and no direct callbacks. Member setters have no such parameter list in the snapshot. Inspect their 571 inputs separately. A record in [`RawFloatingCursorPoint.startLocation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L992) keeps an ordered offset and text position with an outer nullable marker. The [`void` input](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/popup_menu.dart#L162) is a divider matching hook. Neither represents a callback.

Five further class positions use [`Function`](https://api.dart.dev/dart-core/Function-class.html) or `Function?`. These are `PluginUtilities.getCallbackHandle` and the `catchError` and `then` error handlers on `SynchronousFuture` and `TickerFuture`. The declaration alone leaves their detailed call shape open. A custom object with a `call` method also needs its own resolved member and invocation evidence.

## Required, nullable and named

| Scope | Positions | Required | Nullable | Both | Aliased | Displays | Alias names | Alias IDs | Declarations |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Constructors | 1149 | 218 | 956 | 78 | 1127 | 239 | 223 | 224 | 452 |
| Methods | 350 | 287 | 85 | 23 | 321 | 97 | 73 | 73 | 319 |
| Functions | 34 | 15 | 18 | 0 | 31 | 22 | 18 | 18 | 25 |
| Listed inputs | 1533 | 520 | 1059 | 101 | 1479 | 321 | 276 | 278 | 796 |
| Member setters separately | 69 | 69 | 65 | 65 | 69 | 21 | 23 | 23 | 69 |

Read [requiredness](https://dart.dev/language/functions) at two levels. For example 78 constructor positions are required and nullable, 53 are optional named and nonnullable. Only one optional positional callback occurs on those constructors. Within the 1,149 constructor callbacks there are 1,131 required positional, 36 required named and 24 optional named arguments. A required callback parameter may itself accept a nullable input and return a nullable result.

| Scope | 0 | 1 | 2 | 3 | 4 | 5 | 6 | Named inputs | Optional inputs | Nullable inputs | Nullable result |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Constructors | 348 | 535 | 183 | 51 | 24 | 7 | 1 | 21 | 9 | 128 | 102 |
| Methods | 108 | 168 | 48 | 16 | 9 | 0 | 1 | 22 | 18 | 57 | 13 |
| Functions | 2 | 17 | 11 | 3 | 1 | 0 | 0 | 1 | 1 | 7 | 0 |
| Listed inputs | 458 | 720 | 242 | 70 | 34 | 7 | 2 | 44 | 28 | 192 | 115 |
| Member setters separately | 40 | 25 | 2 | 2 | 0 | 0 | 0 | 0 | 0 | 2 | 1 |

The numbered columns count callback positions by declared argument count. The last four flags overlap. Of 115 nullable results in the listed inputs, 77 also have a nullable outer function. For the remaining 38, the callback is nonnullable and its return can still be null. The constructor subset splits 102 into 72 and 30.

## Return shapes and nesting

| Result | Constructors | Methods | Functions | Listed inputs | Member setters separately |
| --- | --- | --- | --- | --- | --- |
| `void` | 755 | 188 | 7 | 950 | 59 |
| `Widget` | 172 | 22 | 16 | 210 | 0 |
| `bool` | 49 | 34 | 2 | 85 | 4 |
| `int` | 23 | 7 | 1 | 31 | 0 |
| `double` | 18 | 3 | 0 | 21 | 1 |
| `String` | 17 | 1 | 0 | 18 | 0 |
| `Color` | 1 | 0 | 0 | 1 | 0 |
| `Future` | 13 | 42 | 1 | 56 | 0 |
| `FutureOr` | 6 | 8 | 4 | 18 | 0 |
| `Iterable` | 6 | 8 | 0 | 14 | 0 |
| `List` | 10 | 0 | 0 | 10 | 0 |
| `other` | 79 | 37 | 3 | 119 | 5 |

Group by the outer return name, including nullable results. Entries under `other` include routes, locale, geometry, enum decisions and type parameters. Of 210 widget results, 24 allow null. Of 56 futures, 2 allow a null future. A future completing with a nullable value, a null future, an error and a pending computation have different consequences. [`FutureOr`](https://api.dart.dev/dart-async/FutureOr-class.html) can resolve synchronously or through a future. A `void` result gives no evidence of side effects or lack of asynchronous work.

There are 1,575 function type occurrences inside the 23,623 inputs. Keep 1,533 roots, 34 more inside those signatures and 8 inside map types. In constructors alone, 17 root signatures contain 18 nested functions. The only directly generic function among the listed inputs is [`WidgetsApp.pageRouteBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L256). Bind its type parameter at the call and distinguish the supplied inner builder from the page route it returns.

| Map input | Resolved display |
| --- | --- |
| [`cupertino.CupertinoApp.new.routes`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L163) | `Map<String, Widget Function(BuildContext)>` |
| [`cupertino.CupertinoTabView.new.routes`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/tab_view.dart#L51) | `Map<String, Widget Function(BuildContext)>?` |
| [`material.MaterialApp.new.routes`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L232) | `Map<String, Widget Function(BuildContext)>` |
| [`semantics.SemanticsProperties.new.customSemanticsActions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1802) | `Map<CustomSemanticsAction, void Function()>?` |
| [`widgets.WidgetsApp.new.routes`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L348) | `Map<String, Widget Function(BuildContext)>` |
| [`widgets.SliverSemantics.new.customSemanticsActions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4503) | `Map<CustomSemanticsAction, void Function()>?` |
| [`widgets.Semantics.new.customSemanticsActions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7892) | `Map<CustomSemanticsAction, void Function()>?` |
| [`widgets.CallbackShortcuts.new.bindings`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L1179) | `Map<ShortcutActivator, void Function()>` |

## Alias identity and other declarations


Compare [type aliases](https://dart.dev/language/typedefs) by declaration identity before comparing substituted signatures. The 276 names identify 278 elements. The [developer timeline alias](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/timeline.dart#L97) is referenced from outside the inventoried alias set. Two spelling collisions account for the other difference.

- [`RefreshCallback` in Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/refresh_indicator.dart#L41) and [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/refresh.dart#L226) both return `Future<void>` with no arguments. Their controls have separate arming, layout and completion conditions.
- [`ImageDecoderCallback` in the engine](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2274) accepts an image and returns `void`. [The painting alias](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L208) accepts an immutable buffer and an optional target-size function and returns `Future<Codec>`. A name match can reverse the direction of data flow.

Separately, direct function types appear on 773 fields, 9 variables, 95 getter results, 12 method results and 328 of 346 aliases. These 1,217 declaration shapes contain 41 further function occurrences. Seven other fields and two getter results contain nested functions. This gives 1,267 occurrences in the separate shape inventory. The same callback can cross all these positions. Do not sum them as events.

For conversion, retain reference, trigger, guard, payload schema, result channel, effect evidence and invalidation separately. Use the [model review](flutter-model.md) for supported destinations. Unknown application closures stay unresolved. A declaration cannot supply an observed value, rebuild, frame or validation verdict.
