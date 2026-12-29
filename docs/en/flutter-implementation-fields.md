English | [简体中文](../zh-CN/flutter-implementation-fields.md) | [한국어](../ko/flutter-implementation-fields.md)

# Flutter receiver tables and consistency checks

[Find a body](flutter-implementations.md) · [Table guide](flutter-implementation-fields.md) · [Parameter changes](flutter-implementation-types.md) · [Missing reads](flutter-implementation-unread.md) · [External overrides](flutter-implementation-samples.md) · [Body checks](flutter-implementation-effects.md) · [Receiver cases](flutter-implementation-cases.md) · [Transfers](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Use the [shared files](flutter-implementations.md) and [source identities](flutter-record-fields.md). A method name alone cannot identify a declaration. Record its defining location and side, receiver, generic substitution and resolved target. A dash means no entry, `0` and `1` encode booleans in flag columns. All ordinals start at `1`. Source ranges exclude the end.

## Lookup keys

| Set | Read together | Interpretation |
| --- | --- | --- |
| `owners` | `owner` · `site` · `kind` · `mobile` · `public` · `exported` | Declaration ID, position, receiver class, unit selection, public name and export evidence. `constructors` includes analyzer-supplied constructors. Inspect `slots`, `publicSlots` and `localSlots` independently. |
| `members` | `member` · `declaration` · `owner` · `kind` · `origin` · `shape` · `initial` | `im` represents a signature on one declaration side. Synthetic accessor locations map to the field. `initial` points to the profile on its declaring SDK owner when available. |
| `lookups` | `owner` · `name` · `interface` · `inherited` · `selected` | Query the analyzer's [interface and inherited concrete maps](https://pub.dev/documentation/analyzer/latest/dart_element_element/InterfaceElement-class.html). Then query the receiver type for the concrete method, getter or setter from the defining library. Use `status` before treating it as executable. |
| `overrides` | `edge` · `local` · `base` | `io` records one [direct override](https://pub.dev/documentation/analyzer/latest/dart_element_element/InterfaceElement/getOverridden.html). Compare from the substituted base toward the local declaration. A repeated source pair can have several inheritance paths. |
| `routes` | `route` · `owner` · `base` · `contextual` · `interface` · `selected` | `ir` records a locally declared supertype member for a concrete receiver. Apply the receiver's supertype arguments first. Then compare the specialized member to the selected one. Include inherited implementations that declare no new override on this receiver. |
| `comparisons` · `positions` · `parameters` | `comparison` · `member` · `ordinal` | `same` means an identical member profile. For an `ic` comparison read [parameter changes](flutter-implementation-types.md). |

A name beginning with a spreadsheet operator is prefixed with `name:`. A setter key ends in `=`. For unary negation use the analyzer key `unary-`. Using the display name `-` instead changes `13` lookup results and misses `11` contextual base matches. The other `3` unary slots are abstract declarations without a concrete lookup on their owners.

## Reconcile scopes

| Check | Counts and limits |
| --- | --- |
| [Access paths](flutter-access-paths.md) | Of `57,275` instance paths, `56,563` on exported SDK owners match location, side, local flag, signature and abstract status. The other `712` have dependency owners. The full scan adds `1,310` public slots on `91` unexported public SDK owners and `41,727` on private owners. |
| [Direct pairs](flutter-dispatch.md) | All `10,142` rows match the previous declaration scan in order. `962` point outside the SDK set. The remaining `9,180` give `9,115` distinct source, target and side triples. |
| `routes` | `2,611` concrete owners have at least one route. Of `101,578` routes, `3,745` change the base profile under substitution. Comparing declarations, `74,048` retain the same identity, `27,507` change and `23` lack a lookup. A route can still return an abstract target. |
| `members` | `38,904` profiles include `230` dependency profiles and `26` extension type representations. `native` marks an external declaration. A getter load or setter store does not establish a visible change. |

Reuse [external targets](../evidence/flutter/3.50.4/external-targets.tsv) and [source IDs](../evidence/flutter/3.50.4/external-sources.tsv) for `x` and `d`. Additional `ix` and `id` rows link from the shared table. The embedded `_js_types/js_types.dart` matches the pinned SDK's `_internal/js_shared/lib/js_types.dart` byte for byte. These entries retain the denominator across all units. Only the mobile unit selection contributes to mobile claims.

## Recheck the result

Repeat with the pinned analyzer and [overlay](flutter-decisions.md). The two final scans agree on all `714` units, `0` errors, `247` warnings, `877` informational diagnostics, owner and lookup records, direct overrides, receiver routes and pair tests. A second API query through the instantiated supertype interface map matched the resolved declaration and function type for every route. Reading back `51` shared files checked `367,364` rows, `45,559` distinct source positions and all receiver, slot and comparison joins. The evidence is static, and both API queries use the same analyzer.
