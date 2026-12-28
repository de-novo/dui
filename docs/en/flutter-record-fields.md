English | [简体中文](../zh-CN/flutter-record-fields.md) | [한국어](../ko/flutter-record-fields.md)

# Flutter source record fields

[All declaration tables](flutter-records.md) · [Inventory decisions](flutter-roles.md) · [Unresolved effects](flutter-use-gaps.md)

[dui `4c1b3ecc1`](https://github.com/de-novo/dui/tree/4c1b3ecc1c96b51a2786585e7e941bec8e514c62) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Start with [the original reader](flutter-audit.md), then join the [tab-separated files](flutter-records.md). The source positions are one-based. For instance, `u339:646C16` means unit `u339`, line `646` and column `16`. A declaration may start at its documentation or annotation. A reference location is a token in the consuming file. A dash is an absent entry in this comparison.

[Source files](../evidence/flutter/3.50.4/sources.tsv) are ordered by original file path within each source collection. `u` covers 714 SDK units, `e` covers 581 official example units and `t` covers 998 official test units. Each entry gives the path at the pinned Flutter commit, line count, SHA-256 of the source bytes and source link. Resolve `bin/cache/pkg/sky_engine/lib/ui/` under `engine/src/flutter/lib/ui/`.

| Columns | How to read them |
| --- | --- |
| `id` · `path` · `form` · `site` | Join on `id` within this edition. Restore the original identity with the source table and the line and column. `form` omits the common `dart-` prefix. |
| `parent` | Declaring constructor for its formal or declaring type for a member. Follow both hops to distinguish constructors on a shared owner. |
| `exported` · `mobile` | Independent flags for [export evidence](flutter-index.md) and [file reachability](flutter-mobile-scope.md). Check visibility and platform branches again at the point of use. |
| `area` · `inventory` · `reason` · `review` | [Source area](flutter-areas.md), original [reader decision and reason](flutter-roles.md), then ordered questions from the resolved type. These are separate from a demonstrated effect. |
| `type` | Analyzer display signature for a callable, result for a getter, incoming type for a setter, value type for a field or parameter. Classes carry their declaration kind and aliases their target types from the reader. Inspect [the formal positions](flutter-arguments.md) for order, required arguments, defaults and constraints. |
| `trace` · `field` | Follow the [argument review](flutter-values.md). Separately follow field-formal and super-parameter chains. The final field is another reader ID in 9,712 cases, a source location outside the reader in 200, and absent from this chain in 2,486. Check other initializers and [forwarding](flutter-field-uses.md). |
| `registration` · `receivers` | All distinct existing [style decisions](flutter-declarations.md) and receiver spellings that selected this declaration. For many-to-one cases look up the original receiver separately. Preserve [aliases](flutter-alias-types.md). |

## Reference evidence

Match resolved token, element kind and formal owner as in [the reference study](flutter-consumers.md). Count each recorded reference. `first` is the first nonempty category in table order, even if a different kind occurs earlier in a file. The first four categories each have a sample operation and location in the corresponding singular column. Preserve the [diagnostic limits](flutter-declarations.md) of the pinned reader.

| `first` | Count field | Operation | References | First | First among `unclassified` |
| --- | --- | --- | --- | --- | --- |
| `read` | `reads` | Read, invocation, operation or construction | 164,099 | 17,636 | 12,109 |
| `write` | `writes` | Write or pattern write | 2,712 | 517 | 417 |
| `supply` | `supplies` | Argument label, positional supply or initialization | 118,744 | 4,980 | 1,100 |
| `guard` | `guards` | Assertion reference | 11,537 | 915 | 196 |
| `type` | `types` | Type use or type declaration target in a body | 88,259 | 1,760 | 0 |
| `declared` | `declarations` | Other declaration context | 52,031 | 688 | 9 |
| `absent` | — | No match in these SDK references | 0 | 21,168 | 6,867 |
| Total | — | — | 437,382 | 47,664 | 20,698 |

`example` and `test` record an external argument supply for a parameter and a body operation for other targets. The 3,874 and 16,940 respective source IDs overlap. Together they reach 17,430 IDs, including 8,011 of the original 20,698. They do not tell us whether an assertion inspected that value. Follow [outside use](flutter-sample-uses.md), [override candidates](flutter-dispatch.md) and [additional callers](flutter-effect-checks.md) separately.

The original decision is independent of the remaining evidence. Among the 20,698, 2,112 have registered receiver spellings. Of the same 20,698, 20,145 have an exported declaration or owner, 417 are in reached files without that exposure and 136 are outside the selected mobile imports. Keep all rows until a source-specific decision explains the limit.

## Recount from the repository root

The first command should print `47664 20698`. The second should return the two `material.Switch.value` parameter rows and the field row.

```sh
awk -F '\t' 'FNR > 1 {n += 1; m += ($9 == "unclassified")} END {print n, m}' docs/evidence/flutter/3.50.4/declarations/*.tsv
grep -F 'material.Switch.value' docs/evidence/flutter/3.50.4/declarations/material-12.tsv
```
