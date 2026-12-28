English | [简体中文](../zh-CN/flutter-registry.md) | [한국어](../ko/flutter-registry.md)

# Flutter registry in both directions

[Trace theme and style inputs on screen](flutter-bundles.md) · [Scenarios](flutter-bundle-cases.md)

[Trace values missing a constructor match](flutter-origins.md)

[Table guide](flutter-registry-fields.md) · [Read and write](flutter-registry-access.md) · [Field paths](flutter-registry-storage.md) · [Type changes](flutter-registry-values.md) · [Model writes](flutter-registry-writes.md) · [Comparison plan](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**Which value reaches the model?** A name can refer to a constructor argument, a field, a calculated result or a setter. Start with the receiver at the call site. Check storage and readback separately, then follow the defining rule and its conditions. Use the [evidence record](flutter-evidence.md) for the result of any later run.

## Follow a cursor width

| Step | Where to look | Decision |
| --- | --- | --- |
| `1` | [`constructors-01`](../evidence/flutter/3.50.4/registry/constructors-01.tsv) · [`comparisons`](../evidence/flutter/3.50.4/registry/comparisons.tsv) | Find `TextField.new` input `sdk26699.38` and `TextFormField.new` input `sdk26851.44`. Both declare `double` with `dv121`. Compare omission, `6` and `10` logical pixels. |
| `2` | `fs04310` · `fs04330` · [`expressions`](../evidence/flutter/3.50.4/registry/expressions.tsv) | `rx07523` stores the first value. In the [form builder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L279), `rx07673` supplies the second to the first constructor. Preserve the closure at `u340:216C19`. Both paths lead to `sdk26809`. |
| `3` | [`receivers`](../evidence/flutter/3.50.4/registry/receivers.tsv) · [`sides`](../evidence/flutter/3.50.4/registry/sides.tsv) | `fr2267` selects [`TextField.cursorWidth`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L646). Its original declaration label was `unclassified`. The explicit registration is separate evidence. |
| `4` | [`definitions`](../evidence/flutter/3.50.4/registry/definitions.tsv) · [`writes`](../evidence/flutter/3.50.4/registry/writes.tsv) · [`destinations`](../evidence/flutter/3.50.4/registry/destinations.tsv) | At `entries/712`, `rw181` has a single `ra182` write. Follow [`dp`](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/foundation/kinds.rs#L283) to `caretWidth`. Check the target field, unit, part, state, winner and provenance. |
| `5` | [GPUI](flutter-model.md) · [Host](flutter-host-evidence.md) | Join the same value and state on both sides. A recorded result for one property does not identify which constructor supplied it. The [CLI boundary](flutter-migration.md) still applies. |

## Reconcile the counts

The [pinned tables](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native-inputs/flutter.v1.json) and [defining entries](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native.v1.json) yield `3,740` receiver keys. All resolve on `797` exported owners in the mobile selection. Count each key once by its selected member. The original reader label belongs to a declaration. Shared declarations repeat across keys.

| Route | `style` | `unclassified` | `privateOwner` | `container` | Total |
| --- | --- | --- | --- | --- | --- |
| `linked` | 1,375 | 1,173 | 20 | 0 | 2,568 |
| `bundle` | 47 | 171 | 0 | 0 | 218 |
| `noWrites` | 30 | 17 | 2 | 0 | 49 |
| `unconverted` | 92 | 779 | 33 | 1 | 905 |
| Total | 1,544 | 2,140 | 55 | 1 | 3,740 |

Use [`style`](../evidence/flutter/3.50.4/registry/style.tsv) in reverse. Of `1,672` [style candidates](flutter-style-gaps.md), `1,542` are selected fields and `101` are distinct setters behind a registered read key. Review the [`23` missing public paths](flutter-missing-paths.md) individually. Keep `6` unexported alternatives outside that number. A name-only match would hide the writer and duplicate two inherited selections.

## What this check establishes

Read back `79,803` rows in `21` [tables](flutter-registry-fields.md). Repeated official analyzer queries with the [same overlay](flutter-implementations.md) matched the earlier `2,617` value signatures and the receiver interfaces. The constructor scans agree on `714` units and diagnostics. The `8,474` distinct receiver and property pairs reconstructed from the rules match the [matrix](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/support-matrix.v1.json) in both directions.

These are static joins. Reachable branches, invocation, selected runtime type, effective style, output and independent comparison remain `unverified` for each proposed case. No app, build, host or renderer ran for this review. Keep [#1495](https://github.com/de-novo/dui/issues/1495), [#2038](https://github.com/de-novo/dui/issues/2038) and [#2048](https://github.com/de-novo/dui/issues/2048) open as separate gates.
