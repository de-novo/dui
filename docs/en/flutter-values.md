English | [简体中文](../zh-CN/flutter-values.md) | [한국어](../ko/flutter-values.md)

# Flutter values, forwarding and validation

[Find any widget by name](flutter-widget-lookup.md) · [Trace an input](flutter-widget-counts.md) · [Lookup cases](flutter-widget-comparisons.md)

[Find a parameter by declaration](flutter-arguments.md) · [Enum domains](flutter-enums.md) · [Constructor omissions](flutter-construction.md)

At [5258b2fc4](https://github.com/de-novo/dui/tree/5258b2fc41663a053874630ab7315eadf954910b), repeat the [declaration review](flutter-declarations.md) on Flutter 3.50.4. For any argument ask four questions. Can the caller omit it, can the caller pass null, what does the target store, and under which conditions does the widget use that value? Preserve all four answers.

## Constructor coverage

The 2,132 explicit records contain 1,990 generative constructors and 142 factories. Of these, 51 generative constructors call another constructor of the same class and 72 factories redirect. The sole external factory belongs to the out-of-scope web records. Keep these counts tied to the snapshot.

Compare the analyzer constructor list with the source collector. Among exported owners another 434 public implicit entries comprise 98 concrete classes, 118 abstract classes and 218 enums. Only the concrete group supplies ordinary zero-argument construction candidates. Check constructability before proposing a case. The [`BaselineOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart) extension type also has a public primary constructor outside the explicit records. It takes a required positional `double?`. Null means no baseline and differs from 0.

## Omission follows the target

[Dart redirecting factories](https://dart.dev/tools/diagnostics/default_value_in_redirecting_factory_constructor) cannot specify defaults. Resolve `redirectedConstructor`, match named arguments by label and positional arguments by index, then follow any super parameters. A factory can declare a narrower input type. Preserve both signatures, substitutions and the selected conditional import.

| Omission path | All calls | Constructors | No receiver path |
| --- | --- | --- | --- |
| Required | 10,130 | 2,479 | 1,981 |
| Local expression | 3,130 | 2,647 | 1,609 |
| Super expression | 499 | 499 | 490 |
| Super without expression | 1,560 | 1,560 | 1,530 |
| Factory target expression | 47 | 47 | 43 |
| Factory target without expression | 95 | 95 | 59 |
| Abstract or external method without expression | 127 | 0 | 0 |
| Other optional without expression | 8,035 | 5,641 | 2,704 |
| Σ | 23,623 | 12,968 | 8,416 |

Of the 206 redirecting factory parameters, 64 are required and 142 optional. For the latter, 47 reach a default expression and 95 reach a nullable target without one. The 127 parameter occurrences on methods split into 120 abstract and 7 external. Inspect the concrete implementation for an invocation. A locally declared method default can also be overridden.

- [`EdgeInsetsGeometry.only`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/edge_insets.dart) · Named sides pass to `EdgeInsets.only`. Omit each in turn and compare with explicit 0.0. An explicit null is invalid.
- [`AlertDialog.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart) · The caller's optional `insetPadding` excludes null while the target accepts null on omission. Check the platform branch, theme and view insets before comparing geometry.
- [`SearchAnchor.bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart) · `searchController` and `textCapitalization` also widen at the target. Track controller ownership and the search bar theme independently. [`Key`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart) passes a `String` to a generic target. Keep the type argument.

## Value domains

Use the analyzer's outer type after alias resolution. Classify functions and enums first. Use exact displayed type names for simple types, and the outer name for `List / Set / Map / Iterable` and `WidgetStateProperty`. The question mark column measures the outer nullability suffix only. The last column counts occurrences directly referenced in a local assertion.

| Outer type | Arguments | Required | `?` | Assertion |
| --- | --- | --- | --- | --- |
| `bool` | 1,493 | 81 | 324 | 91 |
| `double` | 1,430 | 327 | 612 | 417 |
| `int` | 430 | 130 | 137 | 118 |
| Enum | 1,192 | 116 | 498 | 62 |
| `Color` | 1,159 | 77 | 1,019 | 59 |
| Function | 1,149 | 218 | 956 | 68 |
| `Key` | 733 | 1 | 732 | 3 |
| `Widget` | 670 | 293 | 389 | 38 |
| `String` | 605 | 162 | 421 | 52 |
| Collection | 372 | 144 | 167 | 59 |
| `WidgetStateProperty` | 205 | 1 | 204 | 3 |
| `Duration` | 123 | 28 | 40 | 8 |
| Other | 3,407 | 901 | 2,131 | 274 |
| Σ | 12,968 | 2,479 | 7,630 | 1,252 |

- 218 required arguments accept null. Also track 7 optional `dynamic` arguments without a question mark. For generic types use the app's substitution before deciding what null means.
- 157 enum owners supply 621 declared values to the constructor domains. Enumerate by owner and revision. Test optional null and omission separately. Never treat all members of an enum as reachable for every widget.
- Of 1,149 functions, 755 return `void`, 148 return `Widget` and 24 return `Widget?`. Record arguments, returned subtree, null, side effects and re-entry separately. Function presence alone cannot supply the result.
- For numbers preserve the dimension and predicate. Try the exact endpoint and its neighbors. Where a floating input accepts non-finite values at the type level, inspect the predicate and downstream layout or paint separately. For strings and collections exercise empty, single, repeated, missing and reordered values.

## Follow an argument to a field

Use a directed graph of resolved argument and field identities. Add field formals, super formals, redirect targets and constructor initializer assignments. For a nested constructor call bind the actual argument to `correspondingParameter`. A single unchanged identifier can pass a value. An expression only establishes dependency. Visit each formal once per walk. Stop at calls to ordinary methods, callbacks, object mutation and native boundaries. No reachability or evaluation is implied.

Apply the first matching row. A registered field can have several receivers. Its presence provides a lead, without proving that any particular receiver appears at runtime.

| Evidence | Arguments | Follow-up |
|---|---|---|
| Receiver name | 4,552 | Compare backing field, setter and getter |
| Registered declaring field via `super` | 283 | Check overrides |
| Other direct pass to a registered field | 199 | `Radius.circular` supplies both axes |
| Dependency on an expression reaching a registered field | 168 | `Rect.fromCircle` needs center and radius |
| Other field reached | 7,404 | Inspect use as content, state, layout, behavior or a resource |
| No field reached, local assertion | 34 | Check the remaining body and native calls |
| Other reference or forwarding | 323 | Inspect ordinary calls, assignments and captures |
| No matching use | 5 | Inspect each exception below |

The 5 exceptions are 3 arguments on the excluded [`BitField` variant](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_web.dart), the deprecated [`YearPicker.initialDate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart) and the [IO context menu](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart) constructor's `child`. The picker documents that the old value has no effect. Keep the others scoped to their exact source identities.

## Assertion and exception evidence

Collect the analyzer's assertion and throw nodes, including closures, under their enclosing declaration. Of 5,811 assertions in all units, 998 belong to 468 snapshot constructors. They have 614 different condition texts. Of the 882 initializer assertions and 116 statement assertions, 881 and 44 respectively refer directly to a local parameter. A check may instead depend on a field, context or platform. A debug assertion does not specify release handling.

| Library | Constructors | `assert` | `throw` | Local | Forwarded | Derived | No link |
| --- | --- | --- | --- | --- | --- | --- | --- |
| animation | 46 | 18 | 0 | 12 | 1 | 0 | 79 |
| cupertino | 101 | 108 | 0 | 126 | 9 | 1 | 878 |
| dart:ui | 136 | 48 | 14 | 47 | 10 | 31 | 305 |
| foundation | 68 | 17 | 1 | 13 | 22 | 0 | 204 |
| gestures | 85 | 23 | 0 | 27 | 5 | 2 | 451 |
| material | 423 | 309 | 2 | 491 | 14 | 1 | 4,699 |
| painting | 132 | 57 | 0 | 54 | 13 | 4 | 345 |
| physics | 12 | 8 | 0 | 13 | 0 | 0 | 33 |
| rendering | 208 | 77 | 0 | 80 | 7 | 0 | 596 |
| scheduler | 4 | 2 | 0 | 0 | 0 | 0 | 3 |
| semantics | 21 | 25 | 0 | 30 | 1 | 0 | 114 |
| services | 102 | 21 | 3 | 13 | 1 | 6 | 238 |
| web | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| widget_previews | 6 | 0 | 0 | 0 | 0 | 0 | 14 |
| widgets | 787 | 285 | 39 | 346 | 127 | 11 | 3,491 |
| Σ | 2,132 | 998 | 59 | 1,252 | 210 | 56 | 11,450 |

The last 4 columns partition arguments by first evidence of a condition. Follow direct references, then unchanged forwarding, then expression dependencies. The remaining 11,450 have no such link. Their domains may still depend on a setter, renderer, nested object, runtime data, method call or platform contract.

Of 618 throw expressions, 59 occur under 39 snapshot constructors. Of these 10 are inside assertions. The remaining 49 include 27 `UnsupportedError`, 11 `ArgumentError`, 6 `Exception`, 3 `FlutterError` and 2 `StateError` expressions. They include desktop and platform-specific code. Keep the enclosing branch and call path. A count does not predict whether an invocation throws.

## Boundary protocol

For each [boundary case](flutter-boundaries.md), preserve the exact constructor, whether each input was omitted, the effective target, the values of other inputs and the stage at which a difference appears. Run valid neighbors independently from invalid inputs. A compile error, debug assertion, thrown error, platform limitation and unexpected image require different reports. A missing result stays unconfirmed.
