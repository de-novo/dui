English | [简体中文](../zh-CN/flutter-screen-fields.md) | [한국어](../ko/flutter-screen-fields.md)

# Flutter screen evidence tables

[Screen effects](flutter-screen-effects.md)

[dui `aad4cc321`](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

The 10 tables have 6,459 data rows. Read them as tab-separated text. A dash means absent. Positions start at 0 inside arrays. Case IDs and the `fc` rule numbers start at 1. Keep source order where a later fact can win. All links use the [reviewed revision](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea).

## Join by full path and position

| File | Rows | Meaning |
| --- | --- | --- |
| [`inputs`](../evidence/flutter/3.50.4/effects/inputs.tsv) | 905 | One [registry](flutter-registry-fields.md) `fr` key per entry. `reason` and `group` preserve the old decision. `route` and `op` name a separate path. `role` is the earlier SDK reading. `inspect` and `when` select the new comparison. |
| [`families`](../evidence/flutter/3.50.4/effects/families.tsv) | 139 | Join `family` to the localized `page` and anchor. `keys` lists assessed spellings by ID. For `FX` the last columns include all registered inputs and matching cases, even when `assessed` is 0. |
| [`operations`](../evidence/flutter/3.50.4/effects/operations.tsv) | 74 | One operation per `fx`. Entry, calculation and fixture counts. `possible` collects property names across the example cases. A combined case appears at each matching operation. |
| [`bindings`](../evidence/flutter/3.50.4/effects/bindings.tsv) | 427 | Index `rule` and `slot` in [Flutter rules](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/rules/input/native-surroundings.v1.json). `options` preserves the remaining fields. `tags` are exact labels on whole facts, `facts` includes unlabeled supplies too. |
| [`cases`](../evidence/flutter/3.50.4/effects/cases.tsv) | 500 | [Fixture IDs](flutter-fixtures.md) `SC`, `SE`, `SF` and `SP`. `source` points to the original example. `expected` describes the stored `gives` list. |
| [`facts`](../evidence/flutter/3.50.4/effects/facts.tsv) | 902 | `F` marks 623 primary facts, `A` marks 279 surrounding facts. Keep `on`, `unit` and `direction`. A lexical rule match on `around` cannot start dispatch. |
| [`readers`](../evidence/flutter/3.50.4/effects/readers.tsv) | 593 | Distinct fact paths. Join `input` including part suffix. `site` uses [source units](flutter-record-fields.md). `observe` identifies public lookup alternatives to a constructor argument. |
| [`choices`](../evidence/flutter/3.50.4/effects/choices.tsv) | 381 | Occurrences of `api` inside primary values. Join by `fact` and `location`. `eligible` means the written name can select a rule. Nested code and callback results remain conditional. |
| [`targets`](../evidence/flutter/3.50.4/effects/targets.tsv) | 1,359 | Join `case`, `group`, `role` and `index`. Keep 1,346 style occurrences across 91 [properties](flutter-paint-evidence.md) separate from 13 drawing commands. `directProperty` tests name membership only. |
| [`labels`](../evidence/flutter/3.50.4/effects/labels.tsv) | 1,179 | One `proves` label at each location, including 539 surroundings and 640 content labels. `parent` records the receiving path or enclosing value. Follow `location` from the case for surroundings and from the widget for content. |

## Where calculations live

| `decision` | Operations | Rules | Inputs | Assessed | Trace |
| --- | --- | --- | --- | --- | --- |
| `direct` | 40 | 249 | 265 | 69 | [Adapter](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/flutter.mts#L5) to the [Flutter dispatch](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/crates/dui-native-map/src/flutter/mod.rs#L268) in Rust. |
| `delegated` | 25 | 84 | 105 | 99 | The handler prepares inputs and uses other Rust calculations, including [viewport](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/crates/dui-native-map/src/placement/viewport/mod.rs#L124), [direction](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/crates/dui-native-map/src/resolution/controls/direction.rs#L70) and [notch](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/crates/dui-native-map/src/drawing/notch.rs#L147). |
| `adapter` | 9 | 55 | 57 | 48 | The immediate choice or arithmetic remains in [paired facts](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/paired-facts.mjs#L7) or [returned values](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/callback-results.mjs#L15). Shared helpers and later conversion are separate. |

All 388 rules have disjoint inputs here. The 427 spellings include 205 linked keys, 216 assessed keys, 3 `noWrites` keys (icon and theme scaling, selection controls) and 3 outside the registry (carousel initial and leading items, scrolled-under state). They have 436 matching whole-fact labels over 461 primary uses. A rule may emit, modify or suppress a different property. Use [tooling boundaries](flutter-migration.md) for CLI reach.

At the [conversion boundary](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/scripts/platforms/convert.mjs#L162), distinguish [value selection](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/chosen-values.mjs#L54) from [operation order](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/surroundings.mjs#L101). Record source positions. A previous rule can consume or replace a later input. In the [context reader](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/surroundings.mjs#L88), check platform and part, last match and then [physical conversion](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/surroundings.mjs#L73). For `SC099-A0` the name matches `FX61` while the case uses `FX41`.

## Account for all examples

- 418 cases have one operation on primary paths. Another 8 combine operations, with 5 clip and callback pairs and 3 wheel pairs. Empty expected outputs in 14 clip cases require checking intentional removal first.
- 49 have a named value candidate and no direct operation. These cover system 19, shade 14, appearance 9, theme 6 and progress 1. Of 381 nested API names, 332 have no such rule. An eligible name alone cannot prove selection.
- 21 cases have linked primary style keys with neither match. 4 take the [drawing path](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/scripts/platforms/surroundings-proofs.mjs#L37) via `size`. See `SC234–237` for mask and canvas distinctions.
- Of 593 paths, 549 are registry keys and 3 are outside bindings with an SDK target. Another 32 are direct SDK reads or calls, 4 qualify `RenderBox.size` by part. Resolve [inherited brightness](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L455) and the [public argument](../evidence/flutter/3.50.4/inputs/cupertino-02.tsv) `sdk04414.2` separately. Its [private storage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/interface_level.dart#L44) has public lookup via [`of`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/interface_level.dart#L51). The remaining 3 are supplied font families, underline metrics and an Android neutral color.

## What a join proves

| `match` | Inputs | Interpretation |
| --- | --- | --- |
| `M` | 393 | Same case has an exact label and input spelling. Of these 226 point to a whole fact, 132 to an argument, 33 to a nested value and 2 to an accessor. |
| `D` | 3 | Color scheme labels in `CC137` have exact inputs in other cases. Preserve the constructor name in `parent`. |
| `P` | 65 | Label only. Inspect nested values, aliases and receiving types in [fixture joins](flutter-fixture-joins.md). |
| `I` | 13 | Input only. Require an isolated contrast before attributing a visible change. |
| `none` | 431 | Neither match in these fixtures. Use the SDK comparison in [`families`](../evidence/flutter/3.50.4/effects/families.tsv) when the screen needs it. |

`hits` counts structured input occurrences across the [8 fixture files](flutter-fixtures.md). `content` lists exact type-member spellings in the content rules for 16 entries. `ownerChoice` records a possible rule on the owner. Neither establishes a winning value. For the 905 entries, 872 have SDK IDs and 33 point to internal source positions. A missing registry key in [`facts`](../evidence/flutter/3.50.4/effects/facts.tsv) may have an independent SDK match in [`readers`](../evidence/flutter/3.50.4/effects/readers.tsv).

For future replay the [surroundings check](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/scripts/platforms/surroundings-proofs.mjs#L66) requires a complete result, a difference after deleting the exact labeled location and an open result after removing each context item separately. The [content check](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/scripts/platforms/input-proofs.mjs#L79) has its own whole-widget and alternative rules. This review checked source links, field matches and stored expectations only. Execution, app accessibility and pixel agreement remain `unverified`.
