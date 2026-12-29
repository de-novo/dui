English | [简体中文](../zh-CN/flutter-switches.md) | [한국어](../ko/flutter-switches.md)

# Flutter pattern selection by value

[Decisions](flutter-branches.md) · [Field guide](flutter-branch-fields.md) · [Selector values](flutter-switches.md) · [Finite cases](flutter-branch-finite.md) · [Other patterns](flutter-branch-open.md) · [Replay plan](flutter-branch-runs.md) · [Checks](flutter-guards.md)

[dui `096a34a4b`](https://github.com/de-novo/dui/tree/096a34a4b8012a86056bde36c13030c4a744c2d3) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`selectors.tsv`](../evidence/flutter/3.50.4/branches/selectors.tsv) · [`arms.tsv`](../evidence/flutter/3.50.4/branches/arms.tsv) · [`choices.tsv`](../evidence/flutter/3.50.4/branches/choices.tsv) · [`variants.tsv`](../evidence/flutter/3.50.4/branches/variants.tsv) · [`relations.tsv`](../evidence/flutter/3.50.4/branches/relations.tsv)

For `1,089` of `1,253` switch subjects the declared type supplies a finite set to inspect. Enumerate `4,083` hypothetical inputs. The first matching pattern determines a direct destination for `3,970` inputs and a default for `76` after preceding cases fail. For `37` inputs a guard can change the result. The [finite cases](flutter-branch-finite.md) specify how to vary it. A valid type member can still be unreachable at this site.

| `family` | `switch` | `switchValue` | Arms | Finite sites | `direct` | `default` | `guard` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `public` | 488 | 469 | 3,320 | 957 | 3,476 | 29 | 22 |
| `other` | 48 | 39 | 300 | 87 | 288 | 24 | 7 |
| `external` | 2 | 1 | 11 | 3 | 11 | 0 | 0 |
| `bool` | 6 | 11 | 41 | 17 | 35 | 2 | 4 |
| `record` | 5 | 43 | 201 | 25 | 160 | 21 | 4 |
| `source` | 53 | 88 | 561 | 0 | — | — | — |
| Total | 602 | 651 | 4,434 | 1,089 | 3,970 | 76 | 37 |

Read `public` as `142` enum types in the existing [variant register](flutter-input-defaults.md), `other` as `52` further enum types used by switches and `external` as three dependencies. The additional `variants.tsv` preserves `351` constants on all `79` SDK enum types outside the first register and `11` dependency constants. Together with `911` earlier constants the two registers contain `1,273`. A visible constant on an internal owner need not be exported.

In [external sources](../evidence/flutter/3.50.4/external-sources.tsv), `d01` is Dart and `d12` is `listen`. The `web` prefix refers only to `sky_engine/lib/ui_web/ui_web/browser_detection.dart` in the local SDK snapshot. Exclude [`cb05927`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_platform_web.dart#L51) and [`cb26609`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_web.dart#L169) from mobile use. They account for `9` choices and `9` arms. The separate packages have their own [comparison](flutter-packages.md).

## Read a route

| Key | Rule |
| --- | --- |
| `selectors.tsv` · `subject` · `target` · `nullable` | Join `subject` to an expression. Resolve enums by identity, preserve each positional [record](https://dart.dev/language/records) component, add `null` where nullable. `values` equal to zero means open here. |
| `arms.tsv` · `selector` · `ordinal` · `pattern` | Read in source order. `any` is a logical alternative, `record` matches all positions, `some` requires a non-null value. `v` marks a primitive. `literal`, `binding` and other forms with a location require the source. Inspect `forms` and `bindings` for nested tests. |
| `guard` · `labels` · `empty` · `fallback` | The `55` switch guards and `5` pattern `if` guards point to `cp`. Four explicit statement labels require a separate look at transfers. `fallback` marks `38` default labels plus `85` unguarded untyped wildcards. |
| `destination` · `first` · `second` | Of `920` empty labels, `871` share the next nonempty body and `49` reach `end`. Use the destination's first position. A statement body can transfer control or exit early. |
| `choices.tsv` · `slot` · `identity` · `value` | Each row is one typed value or ordered tuple. `slot` is local to one selector. For enum declaration order use `ordinal` in the matching variant file. |
| `resolution` · `candidates` | Read `arm:mode:destination` in order. A false guard advances to the next candidate. A matched empty label shares a body without testing the next label. `pass` continues after the conditional. |

The `48` pattern conditionals include `38` statements and `10` collection elements. Add `8` rows for [`cb03454`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/menu_anchor.dart#L636) and [`cb03455`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/menu_anchor.dart#L660), each with `4` [animation statuses](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation.dart#L22). Closing returns early when reversing or dismissed. Opening returns early when complete or moving forward. Keep the other `46` conditionals and `164` open switch subjects, including `23` records, for [source checks](flutter-branch-open.md).

## Independent checks

Resolved identities came from the same [analysis setup](flutter-decisions.md) on `714` units. The pattern traversal reported `0` errors, `247` warnings and `877` informational diagnostics. A second pass over the tables reconstructed every finite domain, matched each [pattern](https://dart.dev/language/pattern-types) and checked all `4,091` candidate lists and guard references. This checks transcription and joins with shared source data. It cannot independently verify execution.

The [platform analysis](flutter-platform-choices.md) independently recorded `834` arms at `156` sites. All `937` values, including one nullable case, reach the same source destinations in both readings. Android and iOS differ at `107` sites and share a body at `49`. Both groups need a host comparison.
