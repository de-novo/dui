English | [简体中文](../zh-CN/flutter-implementation-unread.md) | [한국어](../ko/flutter-implementation-unread.md)

# Flutter inputs with no original read path

[Find a body](flutter-implementations.md) · [Table guide](flutter-implementation-fields.md) · [Parameter changes](flutter-implementation-types.md) · [Missing reads](flutter-implementation-unread.md) · [External overrides](flutter-implementation-samples.md) · [Body checks](flutter-implementation-effects.md) · [Receiver cases](flutter-implementation-cases.md) · [Transfers](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

All `2,176` rows in [`unread.tsv`](../evidence/flutter/3.50.4/implementations/unread.tsv) have `usePath` absent in the [first transfer search](flutter-handoff-limits.md). They belong to `1,357` declarations with `1,351` printed owner paths. Keep the original `input` key. Read `shape` and the `start` to `end` body range separately from `site`, which marks the formal. A declaration without a direct read may still determine a caller's contract.

## One primary outcome per position

| `status` | Count | Next evidence to inspect |
| --- | --- | --- |
| `body` | 1,076 | A different implementation reads the matched input outside assertion and named helper filters. Includes both abstract setters. Verify the receiver. |
| `copy` · `compare` · `debug` | 29 · 1 · 6 | The best alternative is a [named helper](flutter-handoff-fields.md). Check who calls the helper and what its result controls. |
| `assert` · `noRead` · `native` | 6 · 52 · 39 | The preferred match is inside an assertion, has no direct read or ends in a native declaration. Check every alternative before assigning a build-mode limit. |
| `upstream` · `upstreamEmpty` | 666 · 29 | No qualifying other implementation, but the exact argument is also on a base contract. The latter has an empty body. Follow `aligned` to the parent, preserving its ordinal. |
| `ownBody` · `empty` | 44 · 10 | The method has no matched parent slot or alternate receiver implementation. Examine [each default body](flutter-implementation-effects.md). |
| `static` · `function` | 22 · 5 | Inspect the selected static or top-level body. A class override cannot choose a replacement here. |
| `sampleOnly` | 19 | [Only external sample implementations](flutter-implementation-samples.md) were identified with a corresponding slot. |
| `baseField` · `storage` | 30 · 93 | A constructor stores a field. The first group has base-member reads. For the second, inspect callers and external consumers. |
| `ignored` · `stub` | 1 · 1 | [`YearPicker.initialDate` and the I/O context menu child](flutter-handoff-limits.md) have distinct limits. |
| `excluded` | 47 | Outside the mobile units. Includes `34` method, `8` setter, `4` constructor and `1` function inputs. |

## Downward and upward evidence

`alternatives` counts receiver and formal pairs with a different selected declaration. Match `representative` and `ordinal` to the [alternative files](flutter-implementations.md). `target` points to the receiving formal. `refs` counts its direct resolved references. `reader`, `site`, `role`, `exit` and `deferred` give a representative reference, including any nested function boundary. If there is no target position, inspect the dependency profile.

Of `24,194` inputs, `9,175` bind to indexed instance methods or setters. `1,850` have `22,262` alternatives. Of these, `1,209` previously unread positions have `12,453` alternatives. Prefer an ordinary body, field store, copy, comparison, diagnostic, assertion, excluded unit, unread target, native entry, dependency or abstract entry in that order. This ranking locates a useful source. It does not predict the receiver.

`overrides` points to direct parent edges for `783` positions. Only `770` have a matching parent slot in `aligned`. Its dot suffix is the parent ordinal. For example the extra `additionalActiveTrackHeight` in a gapped slider has an overriding method but no corresponding slot on the base method.

## Follow a stored field through a getter

Of `129` constructor positions, `124` lead to `108` distinct fields. [`storage.tsv`](../evidence/flutter/3.50.4/implementations/storage.tsv) records `127` receiver and input combinations for `25` fields on `30` positions. `fields` counts those combinations, with rows repeated per read and a single `noRead` placeholder when a base getter has no qualifying read. Filter by `relation` before reading `use`.

| `relation` | Combinations | Decision |
| --- | --- | --- |
| `self` | 30 | Same receiver type. `29` have reads and `1` has none. Check the actual object. |
| `derived` | 93 | The constructor owner is a supertype of this receiver. Require evidence that this instance is selected. |
| `other` | 4 | Reject as receiver evidence. `LayoutBuilder` and `SliverLayoutBuilder` share storage, as do several dialog routes. |

After exclusion, `25` input positions have at least one ordinary body read. The other `5` have diagnostic or assertion evidence only. [Compare the constraint types](flutter-implementation-cases.md) before binding a callback.
