English | [简体中文](../zh-CN/flutter-fixtures.md) | [한국어](../ko/flutter-fixtures.md)

# Flutter fixture evidence by input

[Choose a comparison by screen effect](flutter-screen-effects.md) · [Rules and context](flutter-screen-fields.md)

[Indirect matches](flutter-fixture-joins.md) · [Writes and aliases](flutter-fixture-style.md) · [474 paths](flutter-fixture-cases.md) · [431 follow-ups](flutter-fixture-followup.md)

[dui `407ff46a8`](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528) · [Flutter `3.50.4`](flutter-audit.md)

**Use the tables to find an example to inspect.** They reconcile the [905 unconverted paths](flutter-declarations.md) with style, content and surroundings cases. Of these, 461 appear by name under `proves`, 13 more occur as structured inputs and 431 need another starting point. These are stored examples. No converter, application or test ran in this review.

## What is recorded

Scan the 83 JSON files directly under [styles](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles), [content](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content) and [surroundings](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings). Select the eight files with a Flutter platform or input prefix. File codes refer to one-based positions. For `SM` use the original mixed-platform row numbers `782–1301`. These locators do not add new [scenario IDs](flutter-scenario-index.md).

| ID | File | Cases | Pointers | Labels | Distinct | `unconverted` |
| --- | --- | --- | --- | --- | --- | --- |
| SC | [`native-surroundings/flutter.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json) | 316 | 352 | 352 | 344 | 298 |
| SE | [`native-surroundings/flutter-edit-scroll.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-edit-scroll.json) | 15 | 18 | 18 | 18 | 0 |
| SF | [`native-surroundings/flutter-font-settings.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-font-settings.json) | 166 | 166 | 166 | 166 | 0 |
| SP | [`native-surroundings/flutter-text-paint.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-text-paint.json) | 3 | 3 | 3 | 3 | 0 |
| CC | [`native-content/flutter.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json) | 274 | 515 | 520 | 476 | 163 |
| CW | [`native-content/flutter-words.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter-words.json) | 43 | 120 | 120 | 120 | 0 |
| ST | [`native-styles/flutter.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/flutter.json) | 15 | 0 | 0 | 0 | 0 |
| SM | [`native-styles/samples.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json) | 520 | 0 | 0 | 0 | 0 |
| — | Total | 1,352 | 1,174 | 1,179 | 1,126 | 461 |

All `1,174` locations resolve in the stored JSON. Each surroundings pointer starts at the case. Each content pointer starts at `widget`. Split at `/` and use zero-based array indices within a case. The empty path selects the whole widget. Two pointers in [CC6](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L29) and [CC61](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L304) have empty label lists. Five point to two names each and one to three names. Count each label once per position, then deduplicate by full spelling. The six nonempty file label sets are disjoint.

## Read the evidence separately

| Key | Meaning in this revision |
| --- | --- |
| M | A named label and the input spelling both occur in one case. Check the exact argument, occurrence and output. |
| D | Both occur, only in different cases. Never join them as one observation. |
| P | Label only under the exact input search. Check the nested value, owner, alternate constructor or derived effect. |
| I | Input occurrence only. A dependency can participate without a dedicated assertion. |
| A | Neither, but a sample can reach the [alias comparison](flutter-fixture-style.md) under its current preconditions. |
| – | None of those signals. Check other test code, generated combinations, SDK callers and original evidence. |

## Reconcile the style registry

| Set | M | D | P | I | A | – | Total |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `linked` | 238 | 0 | 0 | 346 | 1,947 | 37 | 2,568 |
| `bundles` | 0 | 0 | 0 | 17 | 0 | 201 | 218 |
| `noWrites` | 3 | 0 | 0 | 4 | 42 | 0 | 49 |
| `unconverted` | 393 | 3 | 65 | 13 | 0 | 431 | 905 |
| All | 634 | 3 | 65 | 380 | 1,989 | 669 | 3,740 |

For the `905` unconverted spellings, the same comparison by [reason](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native-inputs/flutter.v1.json#L6233) follows. The `218` [separate rules](flutter-migration.md) are inside this population. The `218` [bundle paths](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native-inputs/flutter.v1.json#L5521) above are disjoint.

| Set | M | D | P | I | A | – | Total |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `surroundings` | 259 | 0 | 32 | 0 | 0 | 0 | 291 |
| `element` | 102 | 3 | 26 | 0 | 0 | 0 | 131 |
| `context` | 29 | 0 | 7 | 0 | 0 | 51 | 87 |
| `component` | 1 | 0 | 0 | 1 | 0 | 118 | 120 |
| `not-visual` | 1 | 0 | 0 | 12 | 0 | 262 | 275 |
| `resource` | 1 | 0 | 0 | 0 | 0 | 0 | 1 |

## Reproduce the input search

1. Build the [3,740 spelling set](flutter-model.md). Compare exact strings after removing the leading `Flutter/` in style IDs. For names take the string or each array member at `proves`. Keep class labels and other outside names. Of 1,126 names, 702 intersect the registry and 424 are outside.
2. Take `input` from each style fact or sample, plus names in sample `with`. For surroundings use the first item of each `facts` or `around` tuple. Within those tuple values, style values and the content `widget`, recurse through objects and arrays. Keep explicit `api` strings and pair each string `type` with each direct key in its `arguments` object using a dot. Keep named constructors intact.
3. Exclude `proves`, expected output, incidental strings, untyped keys and generated companions from this input search. Count the distinct case and path pairs before joining labels by case. The 1,739 input spellings include 1,017 registry matches and 722 outside. A name can be outside while still affecting the screen.
4. For remaining names check [alias conditions](flutter-fixture-style.md). Preserve all other cases for the [next source check](flutter-fixture-followup.md). The table excludes hand-written harness inputs, motion traces, control measurements and [host archives](flutter-host-evidence.md). They answer different questions.

## What the harness can establish

| Source | Comparison | Boundary |
| --- | --- | --- |
| [`CC` · `CW`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.test.mjs#L11) | Compare converted content with `gives`. The [converter](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.mjs#L22) supplies empty style results at its style callback. The [pointer test](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.test.mjs#L37) checks existence and a nonempty final name. | A [whole widget](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.mjs#L65) checks available control places or child content. A [field comparison](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.mjs#L79) also needs a visible difference after changing or removing the field. Inspect open results first. |
| [`SC` · `SE` · `SF` · `SP`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/surroundings.test.mjs#L10) | [Recompute](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/surroundings-proofs.mjs#L37) styles, parts, state or drawing commands. Compare the result with `gives`. [Remove](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/surroundings-proofs.mjs#L66) the named place and require a change. | Each surrounding dependency is also removed separately. Its absence should leave an open result. A changed command does not by itself verify pixels. |
| [`ST`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/convert.test.mjs#L499) · [`SM`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/native-samples.mjs#L348) | Compare ordered property and value outputs and unresolved counts, or select a sample part. The [Rust test](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-core/tests/native_style_fixtures.rs#L55) checks recorded model values. | Verify the source winner, unit, state, output and actual CLI wiring independently. Check [omitted companions](flutter-fixture-style.md) before replay. |
