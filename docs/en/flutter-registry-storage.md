English | [简体中文](../zh-CN/flutter-registry-storage.md) | [한국어](../ko/flutter-registry-storage.md)

# Flutter constructor fields and delayed dependencies

[Registered inputs](flutter-registry.md) · [Table guide](flutter-registry-fields.md) · [Read and write](flutter-registry-access.md) · [Type changes](flutter-registry-values.md) · [Model writes](flutter-registry-writes.md) · [Comparison plan](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`constructors-01`](../evidence/flutter/3.50.4/registry/constructors-01.tsv) · [`constructors-02`](../evidence/flutter/3.50.4/registry/constructors-02.tsv) · [`storage-01`](../evidence/flutter/3.50.4/registry/storage-01.tsv) · [`storage-02`](../evidence/flutter/3.50.4/registry/storage-02.tsv)

A constructor can forward an argument, build another object or capture a value that will be read only when a callback runs. Find all three for [`TextFormField.cursorWidth`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L216) at `sdk26851.44`. Its `double` may reach `TextField.cursorWidth`. It also participates in building a child and is captured by `FormField.builder`. Neither the child nor the builder has type `double`.

## Reconstruct a path

[`steps-01`](../evidence/flutter/3.50.4/registry/steps-01.tsv) · [`steps-02`](../evidence/flutter/3.50.4/registry/steps-02.tsv) · [`steps-03`](../evidence/flutter/3.50.4/registry/steps-03.tsv) · [`expressions`](../evidence/flutter/3.50.4/registry/expressions.tsv)

1. Start at the [constructor input](flutter-input-paths.md). Use `sdk` with its parameter ordinal. An internal constructor or field can use a [file and location](flutter-record-fields.md) key. Keep the mobile selection flag. Of `18,428` steps, `32` are in excluded units.
2. Follow `rx` across the files. A binding is a field formal, super parameter or redirect. A further edge can lead to an initializer or another constructor argument. Within that expression count all references by element identity. Keep separate sites even when the target repeats.
3. Compare the outer expression to the contextual type after substitution. All `3,869` indexed occurrences passed the analyzer's strict assignment query. Check the inner reference type, operation, branch and closure separately.
4. Minimize the weakest link in the order below, then path length, then the ordered `rx` list. A bound field and a plain reference have equal cost. At every rank check for a closure surrounding the receiving site.

| Grade | Steps | Earlier endpoints | Added | Meaning |
| --- | --- | --- | --- | --- |
| `bind` · `plain` | 14,712 + 1,521 | 12,086 | 0 | Bound or simple identifier. Check timing even when identity survives. |
| `checked` | 7 | 12 | 0 | A cast or null check can fail. |
| `selected` | 332 | 383 | 0 | Follow the selected operand, fallback or arm. |
| `computed` | 106 | 120 | 0 | The earlier [transfer graph](flutter-handoffs.md) found a calculation. |
| `nested` | 1,528 | 1,160 | 312 | The expression contains the source under another operation, including a test, read, construction or call. |
| `callback` | 222 | 6 | 216 | All captured references at this step sit under a function expression within the supplied expression. |

## Why the two counts differ

The original dependency search stopped before direct function literals and large arguments at or above `2,000` source units. It reached `13,767` distinct argument and field pairs. The narrower [transfer](flutter-handoff-fields.md) rules reconnect `12,601` of these within constructors. The other `1,166` are accounted for by the enclosing expressions. A reference in a condition can change the choice without supplying the result.

The new search keeps those arguments. It adds `528` pairs from `369` inputs across `14` constructors, reaching `11` fields. They include `182` captures by `FormField.builder` and `154` dependencies on [`_SemanticsBase.properties`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4178). The only field newly reached anywhere is `SystemContextMenu.onSystemHide` from `sdk46119.2`. None adds a registered field or a matched getter read. Keep the original IDs and both path columns.

Of `14,295` pairs, `1` earlier path changes under the new ranking. For [`StrutStyle.fromTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L350) input `sdk29354.12` check both `rx08618` and `rx08619`. The package value can affect the chosen family through interpolation and through the later initializer. Preserve the actual winning string and package.

## Trace the limits

In `expressions`, `687` references have an enclosing function. Read `closures` from inner to outer. `marker` summarizes one operation. `operations` and `contexts` retain the sequence. For every context read operation, resolved name, detail and type. `resolved` lists indexed destinations only. Recheck the exact reference at `read`. A bare line and column use the start file.

Stop at [`outside`](../evidence/flutter/3.50.4/registry/outside.tsv) for `65` occurrences from `59` formals. Of these, `11` refer to representation constructors of [`_AxisSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L20) in two libraries including [wrap](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/wrap.dart#L23). The other `54` are in Dart or pinned dependencies. Use [external units](flutter-access-bases.md) and [`more-sources`](../evidence/flutter/3.50.4/registry/more-sources.tsv) for the target. All passed the same assignment query. No storage inside those targets was inferred.
