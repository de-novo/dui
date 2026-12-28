English | [简体中文](../zh-CN/flutter-registry-writes.md) | [한국어](../ko/flutter-registry-writes.md)

# Flutter definitions, choices and model writes

[Registered inputs](flutter-registry.md) · [Table guide](flutter-registry-fields.md) · [Read and write](flutter-registry-access.md) · [Field paths](flutter-registry-storage.md) · [Type changes](flutter-registry-values.md) · [Comparison plan](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`receivers`](../evidence/flutter/3.50.4/registry/receivers.tsv) · [`definitions`](../evidence/flutter/3.50.4/registry/definitions.tsv) · [`writes`](../evidence/flutter/3.50.4/registry/writes.tsv) · [`lookups`](../evidence/flutter/3.50.4/registry/lookups.tsv) · [`readers`](../evidence/flutter/3.50.4/registry/readers.tsv) · [`destinations`](../evidence/flutter/3.50.4/registry/destinations.tsv) · [`gaps`](../evidence/flutter/3.50.4/registry/gaps.tsv)

Begin with `fr` for the actual receiver. The `366` [definitions](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native.v1.json) share rules with `2,251` aliases. They cover `2,568` linked keys and `49` without direct writes. The [other inputs](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native-inputs/flutter.v1.json) include `218` bundles and `905` assessed gaps. A bundle has no direct write here. It can expose child inputs after expansion.

## Retain the receiving part and state

For a known key the [lookup](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/inputs/mod.rs#L224) selects its own registration. Resolve a single alias via `fromID`. Keep the input context. The [expansion](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/inputs/bundles.rs#L123) joins nonempty parts by `/`. Start with incoming `on`, append the alias or bundle `localOn`, then the definition `ruleOn` and the incoming `inner`. Append the registration state to the earlier state. The table's `on` and `state` show only registration additions.

Of the aliases `807` add a part, `269` add a state, `133` do both. Check `5` where the alias and definition both add parts. Keep `divider/line` on `CupertinoListSection.additionalDividerMargin` and `dividerMargin`, `leading/indicator` on `CupertinoListTile.leadingSize`, and `track/thumb` on `RawScrollbar.trackRadius` and `ScrollbarPainter.trackRadius`. Confirm the actual target separately.

## Expand the choices before counting

| Stage | Count | Check |
| --- | --- | --- |
| `rw` | 612 | `188` single, `423` indexed, `1` list. Keep rule options alongside each site. |
| `ra` | 640 | `593` fixed sites and `47` cases on `19` other sites. The [selector](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/resolution/bindings.rs#L11) distinguishes missing input. Read `fallback` where specified. |
| `select` · `fixed` | 634 | For a chosen object, [overlay](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/inputs/declarations/catalog.rs#L36) its keys on the base. Keep the `6` skipped choices for negative checks. |
| `values` | 485 | Spread over `207` active alternatives. A further `62` have `constant`. Review the [`57` registered kinds](flutter-conversion.md) with units and guards. |
| Destinations | 694 | `634` primary, `4` mirrored and `56` additional mentions. Follow the [matrix collector](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/tools/check/src/matrix/sources.rs#L65). Deduplicate into `651` definition and property pairs on `360` definitions. |

For `fr2273` the companion `fr2272` controls `ra185` and `ra186`. With obscuring off, the write is skipped. For `fr3219` the companion `fr3215` has `4` selected cases, `ra398` through `ra401`, and `5` skipped cases, `ra402` through `ra406`. Missing uses the string key `null` in this rule. Record missing, an explicit null and an unknown name separately.

## Rebuild both directions

Expand aliases and deduplicate by receiver and property. Of `8,474` pairs, `8,380` have only a primary mention. Another `88` rely on `also` alone, such as `position`, `top` and `transform` at `fr0528`. Only a mirror names `4` more pairs, including `right` at `fr3445`. Both mechanisms of primary and mirror name the remaining `2` at `fr1893`, where `ra158` and `ra159` exchange sides. Verify the real direction and final winner with a competing input on the same part.

The `6` empty write lists belong to `fr3155`, `fr3215`, `fr3256`, `fr3280`, `fr3315` and `fr3548`. They have `43` aliases. Check each supplied value against the actual [`noEffect` list](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/resolution/bindings.rs#L194). A different value needs its own evidence. The separate-rule column identifies `216` surroundings and `2` drawing paths within the `905` gaps. `111` component inputs point to a registered name in `needs`. Treat that as a question about the surrounding object. Attribute a write only with the consumer, unit and winning value in hand.
