English | [简体中文](../zh-CN/flutter-guards.md) | [한국어](../ko/flutter-guards.md)

# Flutter checks across the SDK

[All source decisions and value paths](flutter-branches.md)

[Site lookup](flutter-guards.md) · [Columns and rules](flutter-guard-fields.md) · [Worked controls](flutter-guard-runs.md) · [Rethrows](flutter-rethrows.md) · [Constructor tests](flutter-predicates.md)

[dui `1620d9deb`](https://github.com/de-novo/dui/tree/1620d9deb64b0aa56e2f20b23b3c8529b5359647) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`sites.tsv`](../evidence/flutter/3.50.4/guards/sites.tsv) · [`nested.tsv`](../evidence/flutter/3.50.4/guards/nested.tsv) · [`expressions.tsv`](../evidence/flutter/3.50.4/guards/expressions.tsv) · [`atoms.tsv`](../evidence/flutter/3.50.4/guards/atoms.tsv) · [`numbers.tsv`](../evidence/flutter/3.50.4/guards/numbers.tsv)

Start with the first check that can prevent the requested operation. A [constructor](flutter-predicates.md) may accept the input and still leave layout, paint, interaction or a platform response subject to later checks. These records cover explicit syntax in the pinned framework and `dart:ui`. A source path is a candidate. No app, widget suite, build or target runtime ran in this analysis.

## Look up a failure

1. Find a [declaration](flutter-records.md) in `sites.tsv` by `owner` or use the exact unit and position. For an [input](flutter-input-paths.md), match its full key in `expressions.tsv` and `sites.tsv`. A mention in diagnostic text can be irrelevant to the decision.
2. Check mode, prior exits and enclosing branches. Follow `inner` to `nested.tsv` for local decisions inside an assertion. Match `condition` or `expression` to the grouping in `expressions.tsv`. Keep the operand order in `atoms.tsv`.
3. Use `numbers.tsv` for a single scalar comparison. Restore other operands, nullability, input default and parent constraints before judging the full path. Compare with the [official host](flutter-host.md), then review [conversion](flutter-conversion.md) and [drawing](flutter-model.md) separately.

## Reconcile all locations

| Owner group | `assert` | `throw` | `rethrow` | Total |
| --- | --- | --- | --- | --- |
| Public constructor register | 998 | 59 | 0 | 1057 |
| Other constructor targets already linked | 24 | 1 | 0 | 25 |
| Remaining snapshot owners | 2421 | 325 | 3 | 2749 |
| Other source owners | 2368 | 233 | 6 | 2607 |
| Σ | 5811 | 618 | 9 | 6438 |

The [previous register](../evidence/flutter/3.50.4/constructor-sites.tsv) covers `1082` locations. The new index includes those keys and a further `5356` locations. All rows resolve to `3557` distinct enclosing declarations in `486` source units. The last row before the total includes `156` sites in other constructors. Snapshot membership describes the reader. The [mobile file selection](flutter-mobile-scope.md) retains `5799` assertions, `611` throws and `9` rethrows. Keep the remaining `19` sites for accounting.

Of `5811` assertions, `1022` are initializers and `4789` statements. `120` are themselves inside another assertion. Of `618` throws, `257` sit inside an assertion and `361` outside. Of `9` rethrows, `1` sits inside and `8` outside. The ancestor walk continues through local functions. Stopping at the nearest function misses the outer assertions for [box constraints](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L552) and [sliver geometry](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L865).

## Independent checks

- Revisited `714` units using the [pinned analyzer inputs](flutter-decisions.md). Matched owner, kind, location and static operand type at all `6429` earlier sites plus the assertion condition display at every assertion. The resolution pass reported `0` errors, `247` warnings and `877` informational diagnostics. Repeated walks use the same official analyzer. They provide no independent runtime observation.
- Matched all `2648` input and assertion pairs across `2162` formal positions to the original `directChecks`. Surrounding expressions bring the referenced positions to `2262`. Adding references inside thrown values brings them to `2272`. A reference can describe a failure without causing it.
- Rechecked `20` identifier sites with no ordinary target. `18` are named [record fields](https://dart.dev/language/records) by receiver type, including [text boundaries](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L1721). Two are nullable function calls in [paint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L252) and [rebuild](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5527). They keep their locations instead of a fabricated SDK ID.

Implicit exceptions, failures represented only by returned values, native internals and indirect effects require separate evidence. In particular, [assertion settings](https://dart.dev/language/error-handling#assert) affect whether the enclosed code is evaluated. Being outside an assertion does not prove release reachability. A helper can still have assertion-only callers.
