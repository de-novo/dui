English | [简体中文](../zh-CN/flutter-bundle-fields.md) | [한국어](../ko/flutter-bundle-fields.md)

# Flutter theme evidence guide

[Results](flutter-bundles.md) · [Screen cases](flutter-bundle-cases.md) · [Selection rules](flutter-bundle-controls.md) · [Other UI inputs](flutter-bundle-extra.md)

[dui `cbc1b4b28`](https://github.com/de-novo/dui/tree/cbc1b4b280e4852ecb0be588dfd56065b34fcb37) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Use `fr` from the [registry](flutter-registry-fields.md), `sdk` and source locations from [records](flutter-record-fields.md), `im` from [implementations](flutter-implementation-fields.md) and [input paths](flutter-handoff-fields.md). Local IDs apply only to these `17` tab-separated tables (`27,434` rows). Keep any leading 0. A dash marks no entry. Lists use commas unless the column carries a path, type, source or JSON.

| Data | Rows | Key and interpretation |
| --- | --- | --- |
| [`roots`](../evidence/flutter/3.50.4/bundles/roots.tsv) | 218 | `fr`. Source and projected types, optional operation, nullability, parents and receiver options. `paths` includes nested uses. `roots`, range and output counts use this starting input only. |
| [`paths-01`](../evidence/flutter/3.50.4/bundles/paths-01.tsv) · [`paths-02`](../evidence/flutter/3.50.4/bundles/paths-02.tsv) | 7,000 + 4,618 | `fp`. Read `trail` and `edges` in order. `steps` describes access, `nullable` lists declared nullable inputs. `relation` gives priority to any missing step, then target nullability. `route` and `destinations` refer to the terminal. |
| [`fields`](../evidence/flutter/3.50.4/bundles/fields.tsv) | 3,145 | `fe`. Parent and member. Compare `raw` and `value` getters against the registered member after accounting for the operation. |
| [`owners`](../evidence/flutter/3.50.4/bundles/owners.tsv) · [`getters`](../evidence/flutter/3.50.4/bundles/getters.tsv) | 164 + 2,271 | `id`, `pg`. Types used by roots or concrete comparisons. Only relevant reads. `fr` is the name match, `reached` shares a declaration. `extra` points to a separate UI check. |
| [`receivers`](../evidence/flutter/3.50.4/bundles/receivers.tsv) · [`overrides`](../evidence/flutter/3.50.4/bundles/overrides.tsv) | 165 + 2,332 | `fb` groups by resulting type, expected owner and concrete alternative. Join with `fr` to check its field. A type can participate in multiple comparisons. |
| [`resolvers`](../evidence/flutter/3.50.4/bundles/resolvers.tsv) | 78 | `fr`. Declared `resolve` signature, return type, occurrences and direct parent count. |
| [`shared`](../evidence/flutter/3.50.4/bundles/shared.tsv) | 5,119 | Repeated groups by root, part, state and key. `paths` lists every path, `leaves` lists distinct terminals. A path can appear under several properties. |
| [`states`](../evidence/flutter/3.50.4/bundles/states.tsv) · [`controls`](../evidence/flutter/3.50.4/bundles/controls.tsv) | 38 + 201 | Literal state, normalized words and example. `qr` links actual [rule entries](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/control-parts.v1.json) selected by either hypothetical lookup. `holderLinks` and `leafLinks` count paths per row. |

| Data | Rows | Additional UI checks |
| --- | --- | --- |
| [`extra`](../evidence/flutter/3.50.4/bundles/extra.tsv) · [`inputs`](../evidence/flutter/3.50.4/bundles/inputs.tsv) | 109 + 1,009 | `fm`. Additional member or constructor name and its `FA` case. Join by `input` across `74` constructors with arguments. Keep name, stored field, getter and use evidence distinct. |
| [`secondary`](../evidence/flutter/3.50.4/bundles/secondary.tsv) | 843 | `fr` or `fm`. Indexed from 0 for [content](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/content.v1.json), [motion](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/motion-inputs.v1.json) and [context](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/native-surroundings.v1.json) positions. Whole path patterns for the first two and exact names for context. `first` and `also` describe order within a table. |
| [`decoration`](../evidence/flutter/3.50.4/bundles/decoration.tsv) | 60 | Union of UI getters on the field and theme data. `read` locates theme reads in `applyDefaults` only. |
| [`contrast`](../evidence/flutter/3.50.4/bundles/contrast.tsv) | 64 | `ftm`. Presence bits, environment and ordered alternatives. `selected` is the SDK branch. `forced`, `system` and `other` describe the mapping tool's forced root, system base and additional look. `new` and `usual` need separate default evidence. |

## Recheck

1. From the [Flutter inputs](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/native-inputs/flutter.v1.json) match every `of` to registered members with that qualified owner. Follow nested groups to a terminal, checking cycles. Starting from terminals and following the reverse edges must reproduce the identical set of `11,618` ordered paths. Keep aggregates separate from individual path counts.
2. Use the [pinned analyzer setup](flutter-registry-access.md). Check the actual, post-operation and expected getter, plus each indexed mobile concrete subtype of the post-operation type. The left type is the source. Read each bit string as equality, subtype both ways, strict assignability both ways, subtype both ways after non-null promotion, then null accepted on left and right. Each pair starts left to right. Missing lookup has no bits.
3. Cross-check declaration and implementation IDs, constructor storage, rule patterns, state vocabulary and part keys. Recompute repeated groups and each brightness case. The source comparison used the [same snapshot](flutter-registry.md) and matched all `4,051` registered access signatures. Recheck project-specific overrides in a future observation.
