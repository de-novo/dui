English | [简体中文](../zh-CN/flutter-implementations.md) | [한국어](../ko/flutter-implementations.md)

# Flutter implementation lookup by receiver

[Find a body](flutter-implementations.md) · [Table guide](flutter-implementation-fields.md) · [Parameter changes](flutter-implementation-types.md) · [Missing reads](flutter-implementation-unread.md) · [External overrides](flutter-implementation-samples.md) · [Body checks](flutter-implementation-effects.md) · [Receiver cases](flutter-implementation-cases.md) · [Transfers](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**Resolve the receiver before applying a parameter rule.** The same `handleEvent` interface accepts a general hit test entry. On a box or sliver the selected methods require different entry types. These are alternative static paths. An observed event also requires an actual receiver and hit result.

| Receiver | Look up | Interface | Selected declaration | Parameter 2 |
| --- | --- | --- | --- | --- |
| `RenderFlex` [`sdk30254`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L365) | `lookups-07` | `im03749` [`sdk30908`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3975) | `im03748` [`sdk29892`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L3138) | `ic04731` · `BoxHitTestEntry` |
| `RenderSliverList` [`sdk32418`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_list.dart#L15) | `lookups-10` | `im03749` [`sdk30908`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3975) | `im05148` [`sdk32228`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1886) | `ic04733` · `SliverHitTestEntry` |

Join the selected `im` to `members`. Read the `ic` row in `positions` for the second parameter. Both rows say `narrower` and mark covariance. Verify event routing using [the receiver cases](flutter-implementation-cases.md). For an input with no [value path](flutter-handoffs.md), start in `unread` and follow its alternative receiver or storage reference first.

## Shared evidence

| Set | Rows | Parts | Purpose |
| --- | --- | --- | --- |
| `unread` | 2,176 | [`unread.tsv`](../evidence/flutter/3.50.4/implementations/unread.tsv) | One disposition for each input without a use path. |
| `alternatives` | 22,262 | [`01`](../evidence/flutter/3.50.4/implementations/alternatives-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/alternatives-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/alternatives-03.tsv) | Public parameters on other implementations, including previously linked inputs. |
| `storage` | 401 | [`storage.tsv`](../evidence/flutter/3.50.4/implementations/storage.tsv) | Field candidates and all recorded base uses for `30` constructor positions. |
| `samples` | 4,449 | [`samples.tsv`](../evidence/flutter/3.50.4/implementations/samples.tsv) | Parameter slots on concrete example and test methods. |
| `owners` | 3,918 | [`owners.tsv`](../evidence/flutter/3.50.4/implementations/owners.tsv) | Resolved SDK interface owners including private types. |
| `lookups` | 138,948 | [`01`](../evidence/flutter/3.50.4/implementations/lookups-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/lookups-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/lookups-03.tsv) · [`04`](../evidence/flutter/3.50.4/implementations/lookups-04.tsv) · [`05`](../evidence/flutter/3.50.4/implementations/lookups-05.tsv) · [`06`](../evidence/flutter/3.50.4/implementations/lookups-06.tsv) · [`07`](../evidence/flutter/3.50.4/implementations/lookups-07.tsv) · [`08`](../evidence/flutter/3.50.4/implementations/lookups-08.tsv) · [`09`](../evidence/flutter/3.50.4/implementations/lookups-09.tsv) · [`10`](../evidence/flutter/3.50.4/implementations/lookups-10.tsv) · [`11`](../evidence/flutter/3.50.4/implementations/lookups-11.tsv) · [`12`](../evidence/flutter/3.50.4/implementations/lookups-12.tsv) · [`13`](../evidence/flutter/3.50.4/implementations/lookups-13.tsv) · [`14`](../evidence/flutter/3.50.4/implementations/lookups-14.tsv) · [`15`](../evidence/flutter/3.50.4/implementations/lookups-15.tsv) · [`16`](../evidence/flutter/3.50.4/implementations/lookups-16.tsv) | Interface, inherited concrete candidate and analyzer lookup. |
| `members` | 38,904 | [`01`](../evidence/flutter/3.50.4/implementations/members-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/members-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/members-03.tsv) · [`04`](../evidence/flutter/3.50.4/implementations/members-04.tsv) · [`05`](../evidence/flutter/3.50.4/implementations/members-05.tsv) | Declaration, side and resolved signature under type substitution. |
| `parameters` | 22,351 | [`01`](../evidence/flutter/3.50.4/implementations/parameters-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/parameters-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/parameters-03.tsv) | Formal slots on those member profiles, including synthesized setters. |
| `overrides` | 10,142 | [`01`](../evidence/flutter/3.50.4/implementations/overrides-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/overrides-02.tsv) | Direct override evidence with multiplicity. |
| `routes` | 101,578 | [`01`](../evidence/flutter/3.50.4/implementations/routes-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/routes-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/routes-03.tsv) · [`04`](../evidence/flutter/3.50.4/implementations/routes-04.tsv) · [`05`](../evidence/flutter/3.50.4/implementations/routes-05.tsv) · [`06`](../evidence/flutter/3.50.4/implementations/routes-06.tsv) · [`07`](../evidence/flutter/3.50.4/implementations/routes-07.tsv) · [`08`](../evidence/flutter/3.50.4/implementations/routes-08.tsv) · [`09`](../evidence/flutter/3.50.4/implementations/routes-09.tsv) · [`10`](../evidence/flutter/3.50.4/implementations/routes-10.tsv) · [`11`](../evidence/flutter/3.50.4/implementations/routes-11.tsv) · [`12`](../evidence/flutter/3.50.4/implementations/routes-12.tsv) | Base declaration evaluated for a concrete receiver. |
| `comparisons` | 12,171 | [`01`](../evidence/flutter/3.50.4/implementations/comparisons-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/comparisons-02.tsv) | Directed function type comparisons. |
| `positions` | 10,007 | [`01`](../evidence/flutter/3.50.4/implementations/positions-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/positions-02.tsv) | Paired, additional and unmatched formals. |
| `more-targets` | 48 | [`more-targets.tsv`](../evidence/flutter/3.50.4/implementations/more-targets.tsv) | Additional external IDs. |
| `more-sources` | 9 | [`more-sources.tsv`](../evidence/flutter/3.50.4/implementations/more-sources.tsv) | Additional Dart sources. |

## Which lookup can name a candidate

The `3,918` owners include `3,107` nonabstract classes and `303` enums. Keep the `377` abstract classes, `105` mixins and `26` extension types as type contexts. Their `18,514` rows remain `typeOnly`. The `3,410` concrete types have `120,434` instance lookups including members on private owners. The two columns below partition those lookups by member visibility.

| `status` | Public | Private | Interpretation |
| --- | --- | --- | --- |
| `local` | 22,614 | 8,945 | Same profile and owner. |
| `inherited` | 63,623 | 24,690 | Same profile on a different owner. |
| `other` | 204 | 0 | Lookup selects a different declaration. Verify parameter and body changes. |
| `abstract` | 19 | 0 | The analyzer returns an abstract target. Inspect [missing-method behavior](flutter-implementation-cases.md). |
| `noLookup` | 0 | 339 | Private names only. `303` are the enum name field and `36` concern other owners. Keep unresolved. |
| Total | 86,460 | 33,974 | [Export visibility](flutter-access-paths.md) requires a separate check. |

The `204` differences span `181` owners, with `189` methods, `11` getters and `4` setters. All select an inherited implementation. `157` concern `handleEvent`, split between `119` box and `38` sliver paths. These counts measure lookup identity. They say nothing about which path ran, style conversion or successful painting.
