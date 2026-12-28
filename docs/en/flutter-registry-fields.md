English | [简体中文](../zh-CN/flutter-registry-fields.md) | [한국어](../ko/flutter-registry-fields.md)

# Flutter registry tables and joins

[Registered inputs](flutter-registry.md) · [Read and write](flutter-registry-access.md) · [Field paths](flutter-registry-storage.md) · [Type changes](flutter-registry-values.md) · [Model writes](flutter-registry-writes.md) · [Comparison plan](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Read UTF-8 with literal tabs. The first line names columns. A bare `-` means no recorded value, `0` is a count or false indicator. Read the JSON cells after splitting columns. Keep each leading 0 in keys and bit strings. Commas separate ID lists. Type displays can contain nested commas. Never split types this way.

## Choose a starting key

| File | Rows | Lookup and check |
| --- | --- | --- |
| [`receivers`](../evidence/flutter/3.50.4/registry/receivers.tsv) | 3,740 | Look up `path` or `fr`. The last counts are positions sharing the name, reaching the field, reaching a getter input, and possible properties. The sets overlap. |
| [`sides`](../evidence/flutter/3.50.4/registry/sides.tsv) | 4,051 | Join `fr` and `access`. For `chosen=1` match `target`. For `write` match `writer`. Join `interface` and `selected` to [member profiles](flutter-implementation-fields.md). |
| [`style`](../evidence/flutter/3.50.4/registry/style.tsv) | 1,672 | Reverse the match by declaration `id`. A separate writer can have the same path as the selected member. Preserve the original [selection rule](flutter-style-gaps.md). |
| [`constructors-01`](../evidence/flutter/3.50.4/registry/constructors-01.tsv) · [`constructors-02`](../evidence/flutter/3.50.4/registry/constructors-02.tsv) | 12,968 | Look up `input` across both files. Check `omission` and `defaultID` against [formal positions](flutter-input-paths.md). `additional` preserves the later field search separately from `fields`. |
| [`comparisons`](../evidence/flutter/3.50.4/registry/comparisons.tsv) | 7,363 | One `fs` per `input` and `fr`. Read `spelling`, `owners` and `match` before comparing types. `field` gives the best grade for storage. |
| [`reads`](../evidence/flutter/3.50.4/registry/reads.tsv) | 2,420 | Join `fs` to a read in the getter. Several inputs can share the same `read`. Recheck receiver, branch, timing and execution separately. |
| [`storage-01`](../evidence/flutter/3.50.4/registry/storage-01.tsv) · [`storage-02`](../evidence/flutter/3.50.4/registry/storage-02.tsv) | 14,295 | Join `input` and `field`. `steps` is the selected ordered path. `prior` keeps an earlier path where available. `direct` and `through` are candidate receiver IDs. |
| [`steps-01`](../evidence/flutter/3.50.4/registry/steps-01.tsv) · [`steps-02`](../evidence/flutter/3.50.4/registry/steps-02.tsv) · [`steps-03`](../evidence/flutter/3.50.4/registry/steps-03.tsv) | 18,428 | Follow `rx` in order. A `target` must be the next `source` or final field. `previous` identifies the corresponding [transfers](flutter-handoff-fields.md) including IDs outside the earlier selection. |
| [`expressions`](../evidence/flutter/3.50.4/registry/expressions.tsv) | 3,869 | Join `rx` and `ordinal`. Read the identifier site, enclosing `closures` and inner to outer operations. The operand and final expression can have different types. |
| [`outside`](../evidence/flutter/3.50.4/registry/outside.tsv) · [`more-sources`](../evidence/flutter/3.50.4/registry/more-sources.tsv) | 65 + 5 | Stop at the named external or representation parameter. Keep the dependency version and file hash with the location. |

## From a receiver to a property

| File | Rows | Lookup and check |
| --- | --- | --- |
| [`definitions`](../evidence/flutter/3.50.4/registry/definitions.tsv) | 366 | Use `fromID` to find `fr`, `source`, rule options and `noEffect` values. |
| [`writes`](../evidence/flutter/3.50.4/registry/writes.tsv) | 640 | Read `case` within `write`. Apply `override` to `base` only for a selected case. Use definition options for `single`. Preserve `skip` and a skipped branch separately. |
| [`lookups`](../evidence/flutter/3.50.4/registry/lookups.tsv) | 485 | Join `case` and the JSON string `lookup`. Strip `value:` before decoding a result. Preserve the type. |
| [`readers`](../evidence/flutter/3.50.4/registry/readers.tsv) | 57 | Start `dispatch` under [`dui-native-map/src`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src). `platforms` lists distinct platforms using this kind in the defining table. |
| [`destinations`](../evidence/flutter/3.50.4/registry/destinations.tsv) | 8,474 | Read `fr` and `property` together. Join each `primary`, `mirror` or `also` list to write cases. Reverse the same pair to look for all possible producers. |
| [`gaps`](../evidence/flutter/3.50.4/registry/gaps.tsv) | 905 | Join `fr` to `reason`, `needs` and any `companion` or `separate` decision. |

Start at 0 for [`entries`](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native.v1.json), the arrays under [`platforms/0`](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native-inputs/flutter.v1.json) and indexed write sites. Other numbered local IDs start at `1`. The `order` column keeps precedence as `rank:` and its signed value. Preserve the raw options for keys absent from the summary columns. JSON spelling in a cell can differ from the on-disk whitespace.
