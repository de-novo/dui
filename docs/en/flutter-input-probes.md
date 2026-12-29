English | [简体中文](../zh-CN/flutter-input-probes.md) | [한국어](../ko/flutter-input-probes.md)

# Flutter value comparisons by position

[Position lookup](flutter-input-paths.md) · [Omission and null](flutter-input-defaults.md) · [Enum lists](flutter-enums.md) · [Existing cases](flutter-argument-cases.md)

[dui `756beee0e`](https://github.com/de-novo/dui/tree/756beee0ef1d747d103c7885ea95736e0f1b4133) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Use `probe` to select the first change, keeping other inputs fixed except where a documented dependency requires a pair. Counts are disjoint by outer type or a selected exact class name. The columns count all positions, constructor positions and positions where the analyzer accepts literal null. Every proposed observation remains `unverified` here.

| Case | Positions | Constructors | Accept null | What to compare |
| --- | --- | --- | --- | --- |
| `binary` | 2085 | 1493 | 478 | Compare both values. For a nullable flag, inspect inheritance and indeterminate state separately. |
| `enum` | 1932 | 1192 | 788 | Vary one publicly selectable member at a time. Check the receiving switch, platform and theme before merging equivalent results. |
| `number` | 3612 | 1860 | 1142 | Keep the unit. For each known bound test equality, the nearest valid side and the rejected side. Check finiteness and coupled bounds independently. |
| `time` | 270 | 151 | 94 | Pin the clock, calendar and locale. Compare endpoints, zero duration when legal, and a changed tick or day. |
| `text` | 1060 | 637 | 580 | Keep content fixed for scale and direction probes. Then vary emptiness, wrapping or a match as permitted by the actual text or pattern type. |
| `record` | 1 | 1 | 1 | Compare an absent pair against a complete pair. Change one member with the other held fixed where permitted. |
| `sequence` | 667 | 385 | 257 | Check element types, lengths, order and duplicates. For typed bytes retain offsets, units and alignment. |
| `generic` | 226 | 68 | 87 | Instantiate the bound at the source call, then compare valid and rejected members of that instantiated type. |
| `callback` | 1602 | 1149 | 1124 | Compare registration with invocation, payload, returned value and any later rebuild. Check absence only where legal. |
| `notify` | 408 | 251 | 218 | Fix the initial value and owner. Compare a signal, replacement and detachment. For futures include completion or error. |
| `resolved` | 337 | 236 | 336 | Compare empty and reachable combined states. Record the resolver result, fallback and controller update separately. |
| `environment` | 1135 | 122 | 134 | Keep the same widget input while varying one inherited setting. Cross-check a local override. |
| `geometry` | 1880 | 739 | 720 | Compare tight and loose bounds, directional resolution or transform coordinates, as appropriate. Separate layout from paint and hit regions. |
| `paint` | 2614 | 1727 | 2206 | Compare an explicit value and its inherited alternative. Retain color space, alpha, edge order, radius and clip context where applicable. |
| `child` | 2012 | 1508 | 1325 | Hold ancestry fixed. Compare identity, replacement or parent relationship. Preserve key and slot separately. |
| `typed` | 4330 | 1442 | 1538 | Other class. Follow the exact type, constructor or producer and its consuming member. Infer no numeric interval, callback payload or visual effect from this label. |
| `dynamic` | 22 | 7 | 22 | Trace casts, tests and lookups in the consumer. An untyped entry point can still reject a value downstream. |
| `void` | 1 | 0 | 1 | [`PopupMenuDivider.represents`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/popup_menu.dart#L162) has a required `void` position and a constant false body. Check the result independently of argument effects. |

## Inside a signature

A nested [type table](flutter-input-paths.md) extends `key` with the full `input` and `part` path. Follow periods from left to right. Numbering starts at one. `presence` is required or optional for callback parameters. `kind`, `type`, `typeSource`, `alias` and `aliasSource` describe that part. The `suffix` values `none` and `question` record type spelling after resolution. A generic can still require substitution.

- [`sdk02418.5`](../evidence/flutter/3.50.4/nested/cupertino-01.tsv) in `CupertinoApp.routes` has `type1` for the string key and `type2` for the builder. `type2.arg1` is a context. `type2.return` is a widget. Registering a route alone cannot demonstrate that it was visited.
- [`sdk02835.16`](../evidence/flutter/3.50.4/nested/cupertino-01.tsv) in `CupertinoDatePicker.selectionOverlayBuilder` allows an absent builder and a nullable result. When called, `arg2:columnCount` and `arg3:selectedIndex` are required named inputs. Test all three decisions separately.
- [`sdk36146.2`](../evidence/flutter/3.50.4/nested/services.tsv) in `RawFloatingCursorPoint.startLocation` is a nullable record. `field1` is `Offset` and `field2` is `TextPosition`. Neither individual position accepts null.

Across 2,974 inputs, 5,152 parts reach a maximum depth of 4. In addition to 1,602 direct callback positions, 44 inputs contain 45 nested callback types. The 5 inputs typed only as `Function` or `Function?` stay in `typed` because no concrete signature is supplied.

## Finite choices

Join `typeSource` to `owner` in the [variant table](../evidence/flutter/3.50.4/variants.tsv). Read `path`, `name` and the zero-based [declaration order](https://dart.dev/language/enums) `ordinal`. Use `id` and `site` to locate the declaration. Check `public` and `deprecated` before choosing a value. The index does not define a wire encoding.

224 enums contain 910 public items and one private `ContentSensitivity._unknown`. Keep the private item for source accounting only. 1,932 direct inputs use 189 enum types. Another 130 nested occurrences in 128 inputs use 25 types. The type sets can overlap. Test the public alternatives that pass local checks, with omission and explicit null separately where allowed.
