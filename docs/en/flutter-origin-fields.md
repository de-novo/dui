English | [简体中文](../zh-CN/flutter-origin-fields.md) | [한국어](../ko/flutter-origin-fields.md)

# Flutter value origin tables

[Results](flutter-origins.md) · [System and engine](flutter-origin-system.md) · [Object values](flutter-origin-objects.md) · [Geometry](flutter-origin-geometry.md) · [Changes over time](flutter-origin-session.md) · [Same names](flutter-origin-spelling.md)

[dui `448fb8562`](https://github.com/de-novo/dui/tree/448fb856256a5aec3d160c156a64726b565a467c) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Use the [registry](flutter-registry-fields.md) and the same [source units](../evidence/flutter/3.50.4/sources.tsv), [member IDs](flutter-implementation-fields.md) and [reference IDs](flutter-handoff-fields.md). The earlier handoff tables publish selected witnesses. Additional rows here use the same full ordering. A dash marks an absent join. Dart values have their own representation.

## Eight tables

| File | Rows | Join and limit |
| --- | --- | --- |
| [`keys`](../evidence/flutter/3.50.4/origins/keys.tsv) | 255 | `fr` retains the original definition, route, conditions, source site, alternatives and decisions. `scenario` joins one control per key. `readFields` counts direct body reads of fields, top-level variables and getters across the declared and selected targets. `nearby` keeps implicit, `this` or `super` receivers. |
| [`dispatch`](../evidence/flutter/3.50.4/origins/dispatch.tsv) | 1,482 | Join `fr + concrete` to the [interface lookup](flutter-implementation-types.md) by owner and name, including the setter suffix. Check `self` or the `ir` route, implementation site and resolved signature. |
| [`bindings`](../evidence/flutter/3.50.4/origins/bindings.tsv) | 231 | Join the selected field to [constructor storage](flutter-registry-storage.md) using `rx` steps. `same` includes the constructor owner among receivers. `child` includes a subtype of that owner. `nested` marks no such relation. Keep the independent `grade` for how the argument reaches storage. |
| [`members`](../evidence/flutter/3.50.4/origins/members.tsv) | 585 | `id` locates an original member, selected body, writer or nearby declaration. Read `paths` and `nearby` in reverse. Counts give mobile body reads, writes, assertions and initializations, then test and example totals with first sites by direction. |
| [`writes`](../evidence/flutter/3.50.4/origins/writes.tsv) | 828 | `subject` and `site` preserve all explicit writes and initializer references among these declarations. `W` is assignment, `S` initialization. `body`, `excluded`, `tests` and `example` remain separate. A constructor field formal can instead appear in [`bindings`](../evidence/flutter/3.50.4/origins/bindings.tsv) . |
| [`spelling`](../evidence/flutter/3.50.4/origins/spelling.tsv) | 49 | `fs` identifies a previous spelling match. Check mobile selection, omission and [default ID](flutter-input-defaults.md). `use` lists parameter occurrences. `forward` and `back` are sets of edges. Only `give` and `take` are ordered paths to `meet`. |
| [`steps`](../evidence/flutter/3.50.4/origins/steps.tsv) | 83 | Follow `hv` from `source` to `target`. Keep argument binding, expression form, optional computation and owner. A called setter may return before assigning. |
| [`uses`](../evidence/flutter/3.50.4/origins/uses.tsv) | 785 | `hr` links `body` to `source`. Keep receiver expression, phase, deferred execution, tests and surrounding operations. `member` contributes `710` references, `input` contributes `51` and `back` contributes `81`, with `57` overlapping `member`. |

## How to repeat the joins

Select [receiver rows](../evidence/flutter/3.50.4/registry/receivers.tsv) with `named = storage = getter = 0`. Separately select [comparison rows](../evidence/flutter/3.50.4/registry/comparisons.tsv) with `match = name`. Their key sets are disjoint. The union has `237` original targets. Use the resolved base types of each concrete class or enum in the mobile selection, including the owner itself. Require the selected receiver type in that chain. Do not expand all uses of an inherited getter.

`243` keys select concrete candidates on `399` types with `905` distinct interface slots and `366` selected targets. There are `8` static keys, `1` extension type representation and `3` base members with no concrete receiver here. Those are `SearchDelegate.leadingWidth`, `ThemeExtension.type` and `ShaderWarmUp.size`. The last group can still have a base implementation.

The field join has `225` distinct inputs. In the first group `204` paths reach `202` inputs with the same owner. In the second, `27` paths include `9` same, `11` subtype and `7` other nested relations. Consider these separately from the spelling search. For spelling, follow mobile body bindings, assignments, initialization and arguments to the first field or local value. From candidate members follow reads through getters, updates and direct result or member calls. Keep a shortest path per reached declaration, including conditional and computed uses. No general alias resolution, return substitution, call order or branch feasibility is assumed. The `33` pairs have `29` distinct field targets. Empty intersections leave the manual source checks in [`FO58–74`](flutter-origin-spelling.md).

## Independent recount

The original and concrete sets contain `433` distinct targets. Add `42` further writers and `110` nearby dependencies. Across these `585` declarations, `33,000` references occupy `32,999` positions. At [`u011:1373C12`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1373) the same operation reads and writes. Separate analyzer exports agreed on the `15,244` SDK reference counts by declaration, source group and kind, and all `647` SDK write or initialization sites. Of those sites `3` belong to excluded files. Test and example references are evidence of usage only.

We read back `4,298` rows. All selected receiver routes, field joins and published paths reconcile with the [pinned tables](flutter-registry.md) and source positions. This review does not establish runtime calls or product support.
